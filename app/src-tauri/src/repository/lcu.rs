//! Client for the League Client API (LCU), the REST API the League client
//! (not the game) serves on localhost. Used for champion select, which a
//! spectator of a custom game sees live, so the draft can be shown on stream.
//!
//! The LCU is unofficial: Riot gives no support or notice of changes. Where it
//! listens and its password change on every client start; they are read from
//! the client's `lockfile`, or from the `LeagueClientUx` command line.
//!
//! `DEV_LCU_URL` (e.g. `http://localhost:3999/lcu`, the mock) skips all of that;
//! so does `DEV_LOL_API_URL` pointing at the mock, whose `/lcu` is then used.

use std::{env, path::PathBuf, sync::Mutex, time::Duration};

use serde::{de::DeserializeOwned, Deserialize};

const REQUEST_TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Debug, thiserror::Error)]
pub enum LcuError {
    #[error("League クライアントが見つかりません（起動していないか、lockfile が読めません）")]
    NotRunning,
    #[error("League クライアントに接続できません: {0}")]
    Request(#[from] reqwest::Error),
    #[error("League クライアントがステータス {0} を返しました")]
    Status(reqwest::StatusCode),
}

/// Where the LCU listens and how to log in to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Credentials {
    /// `https://127.0.0.1:<port>`, no trailing slash.
    pub base_url: String,
    /// `None` for the mock (no auth); otherwise the `riot` user's password.
    pub password: Option<String>,
}

/// Parses a `lockfile`: `LeagueClient:<pid>:<port>:<password>:<protocol>`.
pub fn parse_lockfile(text: &str) -> Option<Credentials> {
    let parts: Vec<&str> = text.trim().split(':').collect();
    let [_, _, port, password, protocol] = parts[..] else {
        return None;
    };
    port.parse::<u16>().ok()?;
    Some(Credentials {
        base_url: format!("{protocol}://127.0.0.1:{port}"),
        password: Some(password.to_string()),
    })
}

/// Parses the `LeagueClientUx` command line, which carries
/// `--app-port=<port>` and `--remoting-auth-token=<password>`.
pub fn parse_command_line(text: &str) -> Option<Credentials> {
    let arg = |name: &str| {
        let key = format!("--{name}=");
        let start = text.find(&key)? + key.len();
        let rest = &text[start..];
        let end = rest.find(['"', ' ', '\n', '\r']).unwrap_or(rest.len());
        Some(rest[..end].to_string())
    };
    let port: u16 = arg("app-port")?.parse().ok()?;
    let password = arg("remoting-auth-token")?;
    Some(Credentials {
        base_url: format!("https://127.0.0.1:{port}"),
        password: Some(password),
    })
}

/// Where the lockfile usually is, `LCU_LOCKFILE` first.
fn lockfile_candidates() -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = env::var_os("LCU_LOCKFILE")
        .map(PathBuf::from)
        .into_iter()
        .collect();
    if cfg!(windows) {
        paths.push(r"C:\Riot Games\League of Legends\lockfile".into());
    }
    if cfg!(target_os = "macos") {
        paths.push("/Applications/League of Legends.app/Contents/LoL/lockfile".into());
    }
    paths
}

/// The `LeagueClientUx` process's command line, for installs in other places.
#[cfg(windows)]
fn client_command_line() -> Option<String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let out = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "Get-CimInstance Win32_Process -Filter \"name='LeagueClientUx.exe'\" | Select-Object -ExpandProperty CommandLine",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(not(windows))]
fn client_command_line() -> Option<String> {
    let out = std::process::Command::new("ps")
        .args(["-A", "-o", "args="])
        .output()
        .ok()?;
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .find(|l| l.contains("LeagueClientUx") && l.contains("--app-port="))
        .map(str::to_string)
}

/// The mock's LCU: `DEV_LCU_URL`, or else next to the game client mock
/// (`DEV_LOL_API_URL=http://localhost:3999/liveclientdata` -> `http://localhost:3999/lcu`),
/// so pointing the app at the mock takes one variable.
fn dev_url(lcu_url: Option<String>, live_client_url: Option<String>) -> Option<String> {
    let url = lcu_url.or_else(|| {
        let live = live_client_url?;
        let origin = live.trim_end_matches('/').strip_suffix("/liveclientdata")?;
        Some(format!("{origin}/lcu"))
    })?;
    Some(url.trim_end_matches('/').to_string())
}

fn discover() -> Option<Credentials> {
    if let Some(base_url) = dev_url(
        env::var("DEV_LCU_URL").ok(),
        env::var("DEV_LOL_API_URL").ok(),
    ) {
        return Some(Credentials {
            base_url,
            password: None,
        });
    }
    lockfile_candidates()
        .iter()
        .find_map(|p| {
            std::fs::read_to_string(p)
                .ok()
                .as_deref()
                .and_then(parse_lockfile)
        })
        .or_else(|| {
            client_command_line()
                .as_deref()
                .and_then(parse_command_line)
        })
}

pub struct LcuClient {
    http: reqwest::Client,
    /// Found on first use and forgotten when a request fails (the client may
    /// have restarted on another port).
    credentials: Mutex<Option<Credentials>>,
}

impl LcuClient {
    pub fn new() -> Result<Self, reqwest::Error> {
        // The LCU serves HTTPS with a Riot self-signed certificate.
        let http = reqwest::Client::builder()
            .danger_accept_invalid_certs(true)
            .timeout(REQUEST_TIMEOUT)
            .build()?;
        Ok(Self {
            http,
            credentials: Mutex::new(None),
        })
    }

    fn credentials(&self) -> Result<Credentials, LcuError> {
        let mut cached = self.credentials.lock().unwrap();
        if cached.is_none() {
            *cached = discover();
            if let Some(c) = cached.as_ref() {
                log::info!("LCU found at {}", c.base_url);
            }
        }
        cached.clone().ok_or(LcuError::NotRunning)
    }

    /// GET `path`; `Ok(None)` on 404 (e.g. not in champion select).
    pub async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<Option<T>, LcuError> {
        let creds = self.credentials()?;
        let mut req = self.http.get(format!("{}{}", creds.base_url, path));
        if let Some(password) = &creds.password {
            req = req.basic_auth("riot", Some(password));
        }
        let res = match req.send().await {
            Ok(res) => res,
            Err(e) => {
                *self.credentials.lock().unwrap() = None;
                return Err(e.into());
            }
        };
        match res.status() {
            reqwest::StatusCode::NOT_FOUND => Ok(None),
            s if s.is_success() => Ok(Some(res.json().await?)),
            s => Err(LcuError::Status(s)),
        }
    }

    /// The champion select in progress, or `None` outside of one.
    pub async fn champ_select(&self) -> Result<Option<ChampSelectSession>, LcuError> {
        self.get("/lol-champ-select/v1/session").await
    }

    /// The lobby the client is in, or `None`. It stays there during champion
    /// select, until the game starts.
    pub async fn lobby(&self) -> Result<Option<Lobby>, LcuError> {
        self.get("/lol-lobby/v2/lobby").await
    }

    /// Where the client is in the game flow: `None`, `Lobby`, `ChampSelect`,
    /// `GameStart`, `InProgress`, `EndOfGame`, ...
    pub async fn gameflow_phase(&self) -> Result<Option<String>, LcuError> {
        self.get("/lol-gameflow/v1/gameflow-phase").await
    }

    /// A player's Riot ID by summoner ID, for when champion select hides it.
    pub async fn summoner_name(&self, summoner_id: u64) -> Result<Option<String>, LcuError> {
        let s: Option<Summoner> = self
            .get(&format!("/lol-summoner/v1/summoners/{summoner_id}"))
            .await?;
        Ok(s.map(|s| {
            if s.game_name.is_empty() {
                s.display_name
            } else {
                s.game_name
            }
        })
        .filter(|n| !n.is_empty()))
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Summoner {
    #[serde(default)]
    game_name: String,
    #[serde(default)]
    display_name: String,
}

/// `/lol-champ-select/v1/session`. Only the fields the draft needs are read.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChampSelectSession {
    #[serde(default)]
    pub game_id: u64,
    /// Turns in order; each inner list is the actions taken at the same time
    /// (one each in tournament draft). Future turns are listed too.
    #[serde(default)]
    pub actions: Vec<Vec<Action>>,
    /// For a spectator: blue side (team 1). Players carry their `team` anyway.
    #[serde(default)]
    pub my_team: Vec<Member>,
    #[serde(default)]
    pub their_team: Vec<Member>,
    #[serde(default)]
    pub timer: Timer,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Action {
    #[serde(default)]
    pub actor_cell_id: i64,
    /// 0 until a champion is hovered or locked.
    #[serde(default)]
    pub champion_id: i32,
    #[serde(default)]
    pub completed: bool,
    #[serde(default)]
    pub is_in_progress: bool,
    /// `ban`, `pick`, `ten_bans_reveal`, ...
    #[serde(rename = "type", default)]
    pub kind: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Member {
    #[serde(default)]
    pub cell_id: i64,
    #[serde(default)]
    pub champion_id: i32,
    /// 1 = blue side, 2 = red side.
    #[serde(default)]
    pub team: i32,
    #[serde(default)]
    pub game_name: String,
    #[serde(default)]
    pub summoner_id: u64,
    #[serde(default)]
    pub puuid: String,
    /// `top`, `jungle`, `middle`, `bottom`, `utility`, or empty: the other
    /// team's in a custom game, so for a spectator possibly everyone's. The
    /// lobby has them then (`Lobby`).
    #[serde(default)]
    pub assigned_position: String,
    #[serde(default)]
    pub spell1_id: u64,
    #[serde(default)]
    pub spell2_id: u64,
    /// `<championId><3-digit skin number>`, e.g. 103015.
    #[serde(default)]
    pub selected_skin_id: i64,
}

/// `/lol-lobby/v2/lobby`: the roles picked in a custom game's lobby (since
/// patch 26.1). It also holds chat credentials: never log it whole.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Lobby {
    #[serde(default)]
    pub game_config: LobbyGameConfig,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LobbyGameConfig {
    /// Blue side, in lobby order. Empty outside of custom games.
    #[serde(default)]
    pub custom_team100: Vec<LobbyMember>,
    /// Red side.
    #[serde(default)]
    pub custom_team200: Vec<LobbyMember>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LobbyMember {
    /// Empty for an AI player.
    #[serde(default)]
    pub puuid: String,
    #[serde(default)]
    pub is_bot: bool,
    /// The role a player picked: `TOP`, `JUNGLE`, `MIDDLE`, `BOTTOM`,
    /// `UTILITY`; also `FILL`, `UNSELECTED` or empty.
    #[serde(default)]
    pub first_position_preference: String,
    /// An AI player's role, `NONE` for a player.
    #[serde(default)]
    pub bot_position: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Timer {
    #[serde(default)]
    pub adjusted_time_left_in_phase: i64,
    #[serde(default)]
    pub internal_now_in_epoch_ms: i64,
    #[serde(default)]
    pub total_time_in_phase: i64,
    #[serde(default)]
    pub is_infinite: bool,
    /// `PLANNING`, `BAN_PICK`, `FINALIZATION`, `GAME_STARTING`.
    #[serde(default)]
    pub phase: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_lockfile() {
        let c = parse_lockfile("LeagueClient:12345:54321:s3cr3t-Pass_word:https\n").unwrap();
        assert_eq!(c.base_url, "https://127.0.0.1:54321");
        assert_eq!(c.password.as_deref(), Some("s3cr3t-Pass_word"));
        assert!(parse_lockfile("garbage").is_none());
        assert!(parse_lockfile("LeagueClient:1:notaport:pw:https").is_none());
    }

    #[test]
    fn reads_command_line() {
        let line = r#""C:/Riot Games/League of Legends/LeagueClientUx.exe" "--riotclient-auth-token=x" "--app-port=50123" "--remoting-auth-token=AbC-123_x" "--locale=ja_JP""#;
        let c = parse_command_line(line).unwrap();
        assert_eq!(c.base_url, "https://127.0.0.1:50123");
        assert_eq!(c.password.as_deref(), Some("AbC-123_x"));
        let unquoted = "/x/LeagueClientUx --app-port=1 --remoting-auth-token=tok --foo";
        assert_eq!(
            parse_command_line(unquoted).unwrap().password.as_deref(),
            Some("tok")
        );
        assert!(parse_command_line("LeagueClientUx --locale=ja_JP").is_none());
    }

    #[test]
    fn dev_url_defaults_to_next_to_the_game_client_mock() {
        let s = |v: &str| Some(v.to_string());
        assert_eq!(
            dev_url(None, s("http://localhost:4999/liveclientdata/")),
            s("http://localhost:4999/lcu")
        );
        assert_eq!(
            dev_url(
                s("http://other:1/lcu/"),
                s("http://localhost:4999/liveclientdata")
            ),
            s("http://other:1/lcu")
        );
        // Some other game client URL (a real one, or not the mock's shape): no guess.
        assert_eq!(dev_url(None, s("https://127.0.0.1:2999/x")), None);
        assert_eq!(dev_url(None, None), None);
    }

    #[test]
    fn parses_mock_session() {
        let s: ChampSelectSession =
            serde_json::from_str(include_str!("../../../mock/lcu/session.json")).unwrap();
        assert_eq!(s.my_team.len() + s.their_team.len(), 10);
        assert_eq!(
            s.actions
                .iter()
                .flatten()
                .filter(|a| a.kind == "ban")
                .count(),
            10
        );
        assert_eq!(
            s.actions
                .iter()
                .flatten()
                .filter(|a| a.kind == "pick")
                .count(),
            10
        );
    }
}
