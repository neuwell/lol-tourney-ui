pub mod game_events;
pub mod lcu;
pub mod players;
pub mod stats;

use std::{env, time::Duration};

use serde::de::DeserializeOwned;

use game_events::GameEvents;
use players::Player;
use stats::Stats;

const DEFAULT_BASE_URL: &str = "https://127.0.0.1:2999/liveclientdata";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Debug, thiserror::Error)]
pub enum LiveClientError {
    #[error("failed to reach the game client: {0}")]
    Request(#[from] reqwest::Error),
    #[error("game client responded with status {0}")]
    Status(reqwest::StatusCode),
}

/// Client for the Game Client API (Live Client Data) served by the running game.
///
/// The base URL defaults to `https://127.0.0.1:2999/liveclientdata` and can be
/// overridden with `DEV_LOL_API_URL` (e.g. to point at the mock server).
pub struct LiveClient {
    http: reqwest::Client,
    base_url: String,
}

impl LiveClient {
    pub fn from_env() -> Result<Self, reqwest::Error> {
        let base_url = env::var("DEV_LOL_API_URL").unwrap_or_else(|_| DEFAULT_BASE_URL.to_string());
        Self::new(base_url)
    }

    pub fn new(base_url: String) -> Result<Self, reqwest::Error> {
        // The game serves HTTPS with a Riot self-signed certificate.
        let http = reqwest::Client::builder()
            .danger_accept_invalid_certs(true)
            .timeout(REQUEST_TIMEOUT)
            .build()?;
        log::info!("live client base url: {base_url}");
        Ok(Self { http, base_url })
    }

    async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T, LiveClientError> {
        let url = format!("{}/{}", self.base_url.trim_end_matches('/'), path);
        let res = self.http.get(&url).send().await?;
        let status = res.status();
        if !status.is_success() {
            return Err(LiveClientError::Status(status));
        }
        Ok(res.json().await?)
    }

    pub async fn game_stats(&self) -> Result<Stats, LiveClientError> {
        self.get("gamestats").await
    }

    pub async fn event_data(&self) -> Result<GameEvents, LiveClientError> {
        self.get("eventdata").await
    }

    pub async fn player_list(&self) -> Result<Vec<Player>, LiveClientError> {
        self.get("playerlist").await
    }

    /// The game's Replay API (`/replay/...`, next to `/liveclientdata`):
    /// spectating and replays only, and only with `EnableReplayApi=1` in the
    /// game's `game.cfg`.
    fn replay_url(&self, path: &str) -> String {
        let base = self.base_url.trim_end_matches('/');
        let root = base.strip_suffix("/liveclientdata").unwrap_or(base);
        format!("{root}/replay/{path}")
    }

    /// What the spectator screen shows (`/replay/render`).
    pub async fn render(&self) -> Result<serde_json::Value, LiveClientError> {
        let res = self.http.get(self.replay_url("render")).send().await?;
        if !res.status().is_success() {
            return Err(LiveClientError::Status(res.status()));
        }
        Ok(res.json().await?)
    }

    /// Changes what the spectator screen shows: only the fields given.
    pub async fn set_render(
        &self,
        change: &serde_json::Value,
    ) -> Result<serde_json::Value, LiveClientError> {
        let res = self
            .http
            .post(self.replay_url("render"))
            .json(change)
            .send()
            .await?;
        if !res.status().is_success() {
            return Err(LiveClientError::Status(res.status()));
        }
        Ok(res.json().await?)
    }

    /// Plays camera keyframes (`/replay/sequence`): the game moves the camera
    /// between them by itself, every frame. `{}` removes them.
    pub async fn set_sequence(
        &self,
        sequence: &serde_json::Value,
    ) -> Result<serde_json::Value, LiveClientError> {
        let res = self
            .http
            .post(self.replay_url("sequence"))
            .json(sequence)
            .send()
            .await?;
        if !res.status().is_success() {
            return Err(LiveClientError::Status(res.status()));
        }
        Ok(res.json().await?)
    }

    /// The game time shown, in seconds (`/replay/playback`): what keyframes
    /// are timed by. It stops while the game is paused.
    pub async fn playback_time(&self) -> Result<Option<f64>, LiveClientError> {
        let res = self.http.get(self.replay_url("playback")).send().await?;
        if !res.status().is_success() {
            return Err(LiveClientError::Status(res.status()));
        }
        let playback: serde_json::Value = res.json().await?;
        Ok(playback["time"].as_f64())
    }

    /// The champions on the map with their positions (`/replay/objects`,
    /// undocumented).
    pub async fn heroes(&self) -> Result<serde_json::Value, LiveClientError> {
        let url = self.replay_url("objects?types=hero");
        let res = self.http.get(url).send().await?;
        if !res.status().is_success() {
            return Err(LiveClientError::Status(res.status()));
        }
        Ok(res.json().await?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(serde::Deserialize)]
    struct MockDb {
        gamestats: Stats,
        eventdata: GameEvents,
        playerlist: Vec<Player>,
    }

    /// The mock data mirrors the real API shape, so it must parse with our types.
    #[test]
    fn parses_mock_api_responses() {
        let db: MockDb = serde_json::from_str(include_str!("../../../mock/db.json")).unwrap();
        assert_eq!(db.gamestats.game_mode, "CLASSIC");
        assert!(!db.eventdata.game_events.is_empty());
        assert_eq!(db.eventdata.game_events[0].event_name, "GameStart");
        assert_eq!(db.playerlist.len(), 10);
        let turret = db
            .eventdata
            .game_events
            .iter()
            .find(|e| e.event_name == "TurretKilled")
            .unwrap();
        assert!(turret.turret_killed.is_some());
        assert!(turret.killer_name.is_some());
    }

    #[test]
    fn serializes_events_in_camel_case_for_frontend() {
        let events: GameEvents = serde_json::from_str(
            r#"{"Events":[{"EventID":1,"EventName":"GameStart","EventTime":0.0}]}"#,
        )
        .unwrap();
        let json = serde_json::to_value(&events).unwrap();
        assert_eq!(json["events"][0]["eventID"], 1);
        assert_eq!(json["events"][0]["eventName"], "GameStart");
    }

    /// Needs `yarn mock` running; run with `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn fetches_from_mock_server() {
        let client = LiveClient::new("http://localhost:3999/liveclientdata".to_string()).unwrap();
        tauri::async_runtime::block_on(async {
            assert!(client.game_stats().await.unwrap().game_time >= 0.0);
            assert!(!client.event_data().await.unwrap().game_events.is_empty());
            assert_eq!(client.player_list().await.unwrap().len(), 10);
        });
    }
}
