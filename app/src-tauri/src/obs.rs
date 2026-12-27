//! Switching OBS's scenes from the app, over obs-websocket (built into OBS 28
//! and later; protocol v5).
//!
//! - [`Obs::run`] keeps a connection to the OBS on this PC while it is turned
//!   on, and follows its scenes: the list and the one on air.
//! - Each of the app's screens has a [`Role`]; the Control Panel says which
//!   OBS scene is which, and switches by role.
//! - When the replay scene has played everything, OBS goes back to the scene
//!   it came from ([`Obs::replay_ended`]).
//! - Optionally champion select and the start of the game switch the scene
//!   too ([`AutoScenes`]).
//!
//! The password stays in this module and its settings file: the state given
//! to the Control Panel only says whether there is one.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::{engine::general_purpose::STANDARD, Engine};
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tokio::net::TcpStream;
use tokio::sync::{mpsc, oneshot, watch};
use tokio_tungstenite::{connect_async, tungstenite::Message, MaybeTlsStream, WebSocketStream};

/// OBS's own default.
const DEFAULT_PORT: u16 = 4455;
/// Connecting and each request give up after this long.
const TIMEOUT: Duration = Duration::from_secs(3);
/// Between tries while OBS can't be reached.
const RETRY: Duration = Duration::from_secs(3);
/// Event categories wanted: Config (scene collections) and Scenes.
const EVENTS: u32 = (1 << 1) | (1 << 2);
/// The close code for a wrong (or missing) password.
const AUTHENTICATION_FAILED: u16 = 4009;
/// The request status code for a scene that doesn't exist.
const RESOURCE_NOT_FOUND: i64 = 600;
/// Champion select or the game has to be gone this long before it counts as
/// starting again (a failed poll isn't a new game).
const REARM: Duration = Duration::from_secs(10);

/// The app's screens, each with a scene in OBS.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, rename = "ObsRole"))]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Draft,
    Game,
    Replay,
    Result,
}

/// The name of each screen's scene in OBS; the README's names at first.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(default)]
pub struct ObsScenes {
    pub draft: String,
    pub game: String,
    pub replay: String,
    pub result: String,
}

impl Default for ObsScenes {
    fn default() -> Self {
        Self {
            draft: "バンピック".to_string(),
            game: "インゲーム".to_string(),
            replay: "リプレイ".to_string(),
            result: "リザルト".to_string(),
        }
    }
}

impl ObsScenes {
    fn name(&self, role: Role) -> &str {
        match role {
            Role::Draft => &self.draft,
            Role::Game => &self.game,
            Role::Replay => &self.replay,
            Role::Result => &self.result,
        }
    }

    fn name_mut(&mut self, role: Role) -> &mut String {
        match role {
            Role::Draft => &mut self.draft,
            Role::Game => &mut self.game,
            Role::Replay => &mut self.replay,
            Role::Result => &mut self.result,
        }
    }
}

/// Saved in the app's data folder.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    enabled: bool,
    port: u16,
    password: String,
    scenes: ObsScenes,
    auto_return: bool,
    auto_scenes: bool,
    /// Where the files to set up OBS were last saved.
    files_folder: Option<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            port: DEFAULT_PORT,
            password: String::new(),
            scenes: ObsScenes::default(),
            auto_return: true,
            auto_scenes: false,
            files_folder: None,
        }
    }
}

/// What the Control Panel shows about OBS.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct ObsState {
    /// Turned on from the Control Panel.
    pub enabled: bool,
    pub connected: bool,
    /// Why there is no connection.
    pub error: Option<String>,
    pub port: u16,
    pub has_password: bool,
    /// Every scene in OBS, in OBS's order.
    pub scenes: Vec<String>,
    /// The scene on air.
    pub current: Option<String>,
    /// Which scene is which screen.
    pub roles: ObsScenes,
    /// Leave the replay scene once everything has played.
    pub auto_return: bool,
    /// Switch when champion select and the game start.
    pub auto_scenes: bool,
}

struct Request {
    kind: &'static str,
    data: Value,
    reply: oneshot::Sender<Result<(), String>>,
}

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

pub struct Obs {
    host: String,
    settings_file: PathBuf,
    settings: Mutex<Settings>,
    /// Marked changed when the connection has to be made anew.
    reconnect: watch::Sender<()>,
    tx: watch::Sender<ObsState>,
    /// To the open connection, if there is one.
    requests: Mutex<Option<mpsc::Sender<Request>>>,
    /// The scene on air before the current one.
    previous: Mutex<Option<String>>,
}

impl Obs {
    pub fn new(settings_file: PathBuf) -> Self {
        let settings = std::fs::read_to_string(&settings_file)
            .ok()
            .and_then(|json| serde_json::from_str::<Settings>(&json).ok())
            .unwrap_or_default();
        let obs = Self {
            host: std::env::var("OBS_HOST").unwrap_or_else(|_| "127.0.0.1".to_string()),
            settings_file,
            settings: Mutex::new(settings.clone()),
            reconnect: watch::Sender::new(()),
            tx: watch::Sender::new(ObsState::default()),
            requests: Mutex::new(None),
            previous: Mutex::new(None),
        };
        obs.show_settings(&settings);
        obs
    }

    pub fn snapshot(&self) -> ObsState {
        self.tx.borrow().clone()
    }

    pub fn subscribe(&self) -> watch::Receiver<ObsState> {
        self.tx.subscribe()
    }

    fn update(&self, change: impl FnOnce(&mut ObsState)) {
        self.tx.send_if_modified(|s| {
            let before = s.clone();
            change(s);
            *s != before
        });
    }

    fn show_settings(&self, settings: &Settings) {
        self.update(|s| {
            s.enabled = settings.enabled;
            s.port = settings.port;
            s.has_password = !settings.password.is_empty();
            s.roles = settings.scenes.clone();
            s.auto_return = settings.auto_return;
            s.auto_scenes = settings.auto_scenes;
        });
    }

    fn change_settings(&self, change: impl FnOnce(&mut Settings)) {
        let settings = {
            let mut settings = self.settings.lock().unwrap();
            change(&mut settings);
            settings.clone()
        };
        if let Ok(json) = serde_json::to_string_pretty(&settings) {
            if let Err(e) = std::fs::write(&self.settings_file, json) {
                log::warn!("{}: {e}", self.settings_file.display());
            }
        }
        self.show_settings(&settings);
    }

    pub fn set_enabled(&self, on: bool) {
        self.change_settings(|s| s.enabled = on);
        self.reconnect.send_replace(());
    }

    /// `password`: `None` keeps the saved one.
    pub fn set_connection(&self, port: u16, password: Option<String>) {
        self.change_settings(|s| {
            s.port = port;
            if let Some(password) = password {
                s.password = password;
            }
        });
        self.reconnect.send_replace(());
    }

    pub fn set_role(&self, role: Role, scene: String) {
        self.change_settings(|s| *s.scenes.name_mut(role) = scene);
    }

    pub fn set_auto_return(&self, on: bool) {
        self.change_settings(|s| s.auto_return = on);
    }

    pub fn set_auto_scenes(&self, on: bool) {
        self.change_settings(|s| s.auto_scenes = on);
    }

    pub fn files_folder(&self) -> Option<PathBuf> {
        self.settings.lock().unwrap().files_folder.clone()
    }

    pub fn set_files_folder(&self, folder: PathBuf) {
        self.change_settings(|s| s.files_folder = Some(folder));
    }

    /// Whether that screen's scene is on air.
    fn on_air(&self, role: Role) -> bool {
        let s = self.tx.borrow();
        s.current.as_deref() == Some(s.roles.name(role))
    }

    /// Puts that screen's scene on air.
    pub async fn show(&self, role: Role) -> Result<(), String> {
        let name = self.tx.borrow().roles.name(role).to_string();
        self.show_scene(&name).await
    }

    async fn show_scene(&self, name: &str) -> Result<(), String> {
        let Some(requests) = self.requests.lock().unwrap().clone() else {
            return Err("OBS に接続していません".to_string());
        };
        let (reply, answer) = oneshot::channel();
        let request = Request {
            kind: "SetCurrentProgramScene",
            data: json!({ "sceneName": name }),
            reply,
        };
        let lost = || "OBS との接続が切れました".to_string();
        requests.send(request).await.map_err(|_| lost())?;
        match tokio::time::timeout(TIMEOUT, answer).await {
            Ok(Ok(result)) => result.map_err(|e| format!("シーン「{name}」: {e}")),
            Ok(Err(_)) => Err(lost()),
            Err(_) => Err("OBS から返事がありません".to_string()),
        }
    }

    /// Whether a new clip can go on air: the replay page only loads what to
    /// play when its scene comes on.
    pub fn check_can_air_replay(&self) -> Result<(), String> {
        let s = self.tx.borrow();
        if !s.connected {
            return Err("OBS に接続していません".to_string());
        }
        if !s.scenes.contains(&s.roles.replay) {
            return Err(format!("シーン「{}」が OBS にありません", s.roles.replay));
        }
        if s.current.as_ref() == Some(&s.roles.replay) {
            return Err(
                "リプレイのシーンを表示中です。別のシーンに戻してから押してください".to_string(),
            );
        }
        Ok(())
    }

    /// The replay page has played everything: back to the scene before it.
    /// Nothing happens if the operator has already left the replay scene.
    pub async fn replay_ended(&self) {
        let Some(scene) = self.return_scene() else {
            return;
        };
        if let Err(e) = self.show_scene(&scene).await {
            log::warn!("obs: not back from the replay: {e}");
        }
    }

    fn return_scene(&self) -> Option<String> {
        let s = self.tx.borrow();
        if !s.auto_return || s.current.as_ref() != Some(&s.roles.replay) {
            return None;
        }
        let previous = self.previous.lock().unwrap().clone();
        previous
            .filter(|p| *p != s.roles.replay && s.scenes.contains(p))
            .or_else(|| Some(s.roles.game.clone()))
    }

    /// Looks at what the League client and the game are doing, for the
    /// automatic switches. Called every half second.
    pub async fn follow(&self, auto: &mut AutoScenes, in_champ_select: bool, in_game: bool) {
        let wanted = auto.next(
            Instant::now(),
            in_champ_select,
            in_game,
            self.on_air(Role::Draft),
        );
        let Some(role) = wanted else { return };
        {
            let s = self.tx.borrow();
            if !s.connected || !s.auto_scenes {
                return;
            }
        }
        if let Err(e) = self.show(role).await {
            log::warn!("obs: automatic switch to {role:?}: {e}");
        }
    }

    /// Keeps the connection while it is turned on.
    pub async fn run(&self) {
        let mut reconnect = self.reconnect.subscribe();
        loop {
            reconnect.borrow_and_update();
            let settings = self.settings.lock().unwrap().clone();
            if !settings.enabled {
                self.disconnected(None);
                if reconnect.changed().await.is_err() {
                    return;
                }
                continue;
            }
            let ended = tokio::select! {
                e = self.session(&settings) => e,
                _ = reconnect.changed() => {
                    self.disconnected(None);
                    continue;
                }
            };
            self.disconnected(Some(ended));
            tokio::select! {
                _ = tokio::time::sleep(RETRY) => {}
                _ = reconnect.changed() => {}
            }
        }
    }

    fn disconnected(&self, error: Option<String>) {
        *self.requests.lock().unwrap() = None;
        *self.previous.lock().unwrap() = None;
        self.update(|s| {
            s.connected = false;
            s.error = error;
            s.scenes.clear();
            s.current = None;
        });
    }

    /// One connection, until it ends; says why it did.
    async fn session(&self, settings: &Settings) -> String {
        let mut socket = match tokio::time::timeout(TIMEOUT, self.identify(settings)).await {
            Ok(Ok(socket)) => socket,
            Ok(Err(e)) => return e,
            Err(_) => return "OBS から返事がありません".to_string(),
        };
        let (tx, mut requests) = mpsc::channel::<Request>(8);
        let mut waiting: HashMap<String, oneshot::Sender<Result<(), String>>> = HashMap::new();
        let mut next_id = 0u64;
        if let Err(e) = send(&mut socket, scene_list()).await {
            return e;
        }
        loop {
            tokio::select! {
                message = receive(&mut socket) => {
                    let message = match message {
                        Ok(m) => m,
                        Err(e) => return e,
                    };
                    let d = &message["d"];
                    match message["op"].as_u64() {
                        Some(5) => {
                            if self.event(d) {
                                if let Err(e) = send(&mut socket, scene_list()).await {
                                    return e;
                                }
                            }
                        }
                        Some(7) if d["requestType"] == "GetSceneList" => {
                            // Fails while OBS changes its scene collection;
                            // an event follows when it is done.
                            if d["requestStatus"]["result"] == true {
                                self.scene_list(&d["responseData"]);
                                // Only now can scenes be switched.
                                *self.requests.lock().unwrap() = Some(tx.clone());
                            }
                        }
                        Some(7) => {
                            let id = d["requestId"].as_str().unwrap_or_default();
                            if let Some(reply) = waiting.remove(id) {
                                let _ = reply.send(request_result(&d["requestStatus"]));
                            }
                        }
                        _ => {}
                    }
                }
                Some(request) = requests.recv() => {
                    // Requests whose sender gave up.
                    waiting.retain(|_, reply| !reply.is_closed());
                    next_id += 1;
                    let id = next_id.to_string();
                    let message = json!({ "op": 6, "d": {
                        "requestType": request.kind,
                        "requestId": id,
                        "requestData": request.data,
                    }});
                    waiting.insert(id, request.reply);
                    if let Err(e) = send(&mut socket, message).await {
                        return e;
                    }
                }
            }
        }
    }

    /// Connects and goes through obs-websocket's greeting.
    async fn identify(&self, settings: &Settings) -> Result<Socket, String> {
        let url = format!("ws://{}:{}", self.host, settings.port);
        let (mut socket, _) = connect_async(&url).await.map_err(|e| {
            log::debug!("obs: {url}: {e}");
            "OBS が見つかりません（起動と WebSocket の設定を確認）".to_string()
        })?;
        let hello = receive(&mut socket).await?;
        let mut identify = json!({ "rpcVersion": 1, "eventSubscriptions": EVENTS });
        let auth = &hello["d"]["authentication"];
        if let (Some(challenge), Some(salt)) = (auth["challenge"].as_str(), auth["salt"].as_str()) {
            if settings.password.is_empty() {
                return Err("OBS の WebSocket サーバーのパスワードを入れてください".to_string());
            }
            identify["authentication"] = authentication(&settings.password, salt, challenge).into();
        }
        send(&mut socket, json!({ "op": 1, "d": identify })).await?;
        let identified = receive(&mut socket).await?;
        if identified["op"] != 2 {
            return Err("OBS から想定外の返事が来ました".to_string());
        }
        Ok(socket)
    }

    /// Takes in an event; true when the scene list has to be read again.
    fn event(&self, d: &Value) -> bool {
        let data = &d["eventData"];
        match d["eventType"].as_str() {
            Some("CurrentProgramSceneChanged") => {
                if let Some(name) = data["sceneName"].as_str() {
                    self.set_current(name);
                }
                false
            }
            Some("SceneNameChanged") => {
                if let (Some(old), Some(new)) =
                    (data["oldSceneName"].as_str(), data["sceneName"].as_str())
                {
                    self.renamed(old, new);
                }
                true
            }
            Some(
                "SceneCreated"
                | "SceneRemoved"
                | "SceneListChanged"
                | "CurrentSceneCollectionChanged",
            ) => true,
            _ => false,
        }
    }

    fn set_current(&self, name: &str) {
        let before = self.tx.borrow().current.clone();
        if before.as_deref() != Some(name) {
            *self.previous.lock().unwrap() = before;
            self.update(|s| s.current = Some(name.to_string()));
        }
    }

    /// A scene renamed in OBS keeps its role.
    fn renamed(&self, old: &str, new: &str) {
        let rename = |name: &mut String| {
            if name == old {
                *name = new.to_string();
            }
        };
        if let Some(previous) = self.previous.lock().unwrap().as_mut() {
            rename(previous);
        }
        self.update(|s| {
            if let Some(current) = s.current.as_mut() {
                rename(current);
            }
        });
        let has_role = [Role::Draft, Role::Game, Role::Replay, Role::Result]
            .iter()
            .any(|&r| self.tx.borrow().roles.name(r) == old);
        if has_role {
            self.change_settings(|s| {
                for role in [Role::Draft, Role::Game, Role::Replay, Role::Result] {
                    rename(s.scenes.name_mut(role));
                }
            });
        }
    }

    fn scene_list(&self, data: &Value) {
        // OBS sends the bottom of its list first.
        let scenes: Vec<String> = data["scenes"]
            .as_array()
            .into_iter()
            .flatten()
            .rev()
            .filter_map(|s| Some(s["sceneName"].as_str()?.to_string()))
            .collect();
        if let Some(current) = data["currentProgramSceneName"].as_str() {
            self.set_current(current);
        }
        self.update(|s| {
            s.connected = true;
            s.error = None;
            s.scenes = scenes;
        });
    }
}

fn scene_list() -> Value {
    json!({ "op": 6, "d": { "requestType": "GetSceneList", "requestId": "scenes" } })
}

fn request_result(status: &Value) -> Result<(), String> {
    if status["result"] == true {
        return Ok(());
    }
    Err(match status["code"].as_i64() {
        Some(RESOURCE_NOT_FOUND) => "OBS にありません".to_string(),
        code => format!(
            "OBS が切り替えられませんでした（{} {}）",
            code.unwrap_or_default(),
            status["comment"].as_str().unwrap_or_default()
        ),
    })
}

/// base64(sha256(base64(sha256(password + salt)) + challenge))
fn authentication(password: &str, salt: &str, challenge: &str) -> String {
    let hash = |text: String| STANDARD.encode(Sha256::digest(text.as_bytes()));
    let secret = hash(format!("{password}{salt}"));
    hash(format!("{secret}{challenge}"))
}

async fn send(socket: &mut Socket, message: Value) -> Result<(), String> {
    socket
        .send(Message::text(message.to_string()))
        .await
        .map_err(|e| format!("OBS との接続が切れました: {e}"))
}

/// The next message; an error once the connection is closed.
async fn receive(socket: &mut Socket) -> Result<Value, String> {
    loop {
        match socket.next().await {
            Some(Ok(Message::Text(text))) => {
                return serde_json::from_str(&text).map_err(|e| e.to_string())
            }
            Some(Ok(Message::Close(Some(frame))))
                if u16::from(frame.code) == AUTHENTICATION_FAILED =>
            {
                return Err("OBS の WebSocket サーバーのパスワードが違います".to_string())
            }
            Some(Ok(Message::Close(_))) | None => {
                return Err("OBS との接続が切れました".to_string())
            }
            Some(Ok(_)) => {}
            Some(Err(e)) => return Err(format!("OBS との接続が切れました: {e}")),
        }
    }
}

/// Something that goes on and off, and whether it has just started.
#[derive(Default)]
struct Start {
    /// `None` until first seen: what is already going on when the app opens
    /// hasn't just started.
    last_on: Option<Option<Instant>>,
}

impl Start {
    fn started(&mut self, now: Instant, on: bool) -> bool {
        let started = on
            && match self.last_on {
                None => false,
                Some(None) => true,
                Some(Some(last)) => now.duration_since(last) >= REARM,
            };
        if on {
            self.last_on = Some(Some(now));
        } else if self.last_on.is_none() {
            self.last_on = Some(None);
        }
        started
    }
}

/// When to switch by itself: to the draft when champion select starts, and
/// from the draft to the game when the game starts (from any other scene the
/// operator has chosen something else).
#[derive(Default)]
pub struct AutoScenes {
    champ_select: Start,
    game: Start,
}

impl AutoScenes {
    fn next(
        &mut self,
        now: Instant,
        in_champ_select: bool,
        in_game: bool,
        on_draft: bool,
    ) -> Option<Role> {
        let select = self.champ_select.started(now, in_champ_select);
        let game = self.game.started(now, in_game);
        if select {
            Some(Role::Draft)
        } else if game && on_draft {
            Some(Role::Game)
        } else {
            None
        }
    }
}

/// Follows the tracker for the automatic switches.
pub async fn run_auto_scenes(obs: Arc<Obs>, tracker: Arc<crate::state::Tracker>) {
    let state = tracker.subscribe();
    let mut auto = AutoScenes::default();
    let mut tick = tokio::time::interval(Duration::from_millis(500));
    loop {
        tick.tick().await;
        let (select, game) = {
            let s = state.borrow();
            let playing = s.game.as_ref().is_some_and(|g| g.game_time > 0.0);
            (s.lcu.in_champ_select, s.connected && playing)
        };
        obs.follow(&mut auto, select, game).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;
    use tokio_tungstenite::accept_async;
    use tokio_tungstenite::tungstenite::protocol::CloseFrame;

    const PASSWORD: &str = "supersecretpassword";
    const SALT: &str = "lM1GncleQOaCu9lT1yeUZhFYnqhsLLP1G5lAGo3ixaI=";
    const CHALLENGE: &str = "+IxH4CnCiqpX1rM9scsNynZzbOe4KhDeYcTNS3PDaeY=";

    fn obs(name: &str, port: u16, password: &str) -> Arc<Obs> {
        let file =
            std::env::temp_dir().join(format!("obs-test-{name}-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let mut obs = Obs::new(file);
        obs.host = "127.0.0.1".to_string();
        obs.set_connection(port, Some(password.to_string()));
        obs.set_enabled(true);
        Arc::new(obs)
    }

    /// An OBS with the README's scenes, for as many connections as come.
    async fn fake_obs() -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            loop {
                let (stream, _) = listener.accept().await.unwrap();
                let mut ws = accept_async(stream).await.unwrap();
                let hello = json!({ "op": 0, "d": { "rpcVersion": 1,
                    "authentication": { "challenge": CHALLENGE, "salt": SALT } } });
                ws.send(Message::text(hello.to_string())).await.unwrap();
                let mut scenes = ["リザルト", "リプレイ", "インゲーム", "バンピック"];
                let mut current = "インゲーム".to_string();
                while let Some(Ok(Message::Text(text))) = ws.next().await {
                    let m: Value = serde_json::from_str(&text).unwrap();
                    let d = &m["d"];
                    let mut out = vec![];
                    if m["op"] == 1 {
                        if d["authentication"] != authentication(PASSWORD, SALT, CHALLENGE) {
                            let frame = CloseFrame {
                                code: AUTHENTICATION_FAILED.into(),
                                reason: "".into(),
                            };
                            let _ = ws.close(Some(frame)).await;
                            break;
                        }
                        out.push(json!({ "op": 2, "d": { "negotiatedRpcVersion": 1 } }));
                    } else {
                        let mut status = json!({ "result": true, "code": 100 });
                        let mut data = Value::Null;
                        if d["requestType"] == "GetSceneList" {
                            data = json!({ "currentProgramSceneName": current,
                                "scenes": scenes.iter().map(|s| json!({ "sceneName": s })).collect::<Vec<_>>() });
                        } else {
                            let name = d["requestData"]["sceneName"].as_str().unwrap();
                            if name == "rename" {
                                // Not OBS: the test's way to rename a scene there.
                                scenes[1] = "Replay";
                                current = "Replay".to_string();
                                out.push(json!({ "op": 5, "d": { "eventType": "SceneNameChanged",
                                    "eventData": { "oldSceneName": "リプレイ", "sceneName": "Replay" } } }));
                            } else if scenes.contains(&name) {
                                current = name.to_string();
                                out.push(json!({ "op": 5, "d": { "eventType": "CurrentProgramSceneChanged",
                                    "eventData": { "sceneName": name } } }));
                            } else {
                                status =
                                    json!({ "result": false, "code": 600, "comment": "No source" });
                            }
                        }
                        out.push(json!({ "op": 7, "d": { "requestType": d["requestType"],
                            "requestId": d["requestId"], "requestStatus": status, "responseData": data } }));
                    }
                    for m in out {
                        ws.send(Message::text(m.to_string())).await.unwrap();
                    }
                }
            }
        });
        port
    }

    async fn wait(obs: &Obs, what: impl FnMut(&ObsState) -> bool) -> ObsState {
        let mut rx = obs.subscribe();
        let state = tokio::time::timeout(Duration::from_secs(5), rx.wait_for(what))
            .await
            .expect("state not reached")
            .unwrap()
            .clone();
        state
    }

    #[tokio::test]
    async fn switches_scenes_and_comes_back_from_the_replay() {
        let obs = obs("switch", fake_obs().await, PASSWORD);
        let runner = obs.clone();
        tokio::spawn(async move { runner.run().await });
        let state = wait(&obs, |s| s.connected).await;
        assert_eq!(
            state.scenes,
            ["バンピック", "インゲーム", "リプレイ", "リザルト"]
        );
        assert_eq!(state.current.as_deref(), Some("インゲーム"));

        // Not on the replay scene: a replay ending changes nothing.
        obs.show(Role::Result).await.unwrap();
        obs.replay_ended().await;
        assert!(obs.on_air(Role::Result));

        // Back to where it came from, not always to the game.
        obs.check_can_air_replay().unwrap();
        obs.show(Role::Replay).await.unwrap();
        assert!(obs.check_can_air_replay().is_err());
        obs.replay_ended().await;
        assert!(obs.on_air(Role::Result));

        obs.show(Role::Replay).await.unwrap();
        obs.set_auto_return(false);
        obs.replay_ended().await;
        assert!(obs.on_air(Role::Replay));

        obs.set_role(Role::Game, "ない".to_string());
        let error = obs.show(Role::Game).await.unwrap_err();
        assert_eq!(error, "シーン「ない」: OBS にありません");

        // Renamed in OBS: the role, and what is on air, follow.
        obs.show_scene("rename").await.unwrap();
        let state = wait(&obs, |s| s.scenes.iter().any(|n| n == "Replay")).await;
        assert_eq!(state.roles.replay, "Replay");
        assert!(obs.on_air(Role::Replay));

        obs.set_enabled(false);
        let state = wait(&obs, |s| !s.connected).await;
        assert_eq!(state.error, None);
        assert!(obs.show(Role::Game).await.is_err());
    }

    #[tokio::test]
    async fn says_when_the_password_is_wrong_and_connects_once_fixed() {
        let port = fake_obs().await;
        let obs = obs("password", port, "wrong");
        let runner = obs.clone();
        tokio::spawn(async move { runner.run().await });
        let state = wait(&obs, |s| s.error.is_some()).await;
        assert!(state.error.unwrap().contains("パスワードが違います"));
        obs.set_connection(port, Some(PASSWORD.to_string()));
        wait(&obs, |s| s.connected).await;
    }

    #[test]
    fn settings_are_kept_and_the_password_is_not_shown() {
        let obs = obs("settings", 4460, PASSWORD);
        obs.set_role(Role::Draft, "Draft".to_string());
        obs.set_connection(4461, None);
        let again = Obs::new(obs.settings_file.clone());
        assert_eq!(again.settings.lock().unwrap().password, PASSWORD);
        let state = again.snapshot();
        assert!(state.enabled && state.has_password);
        assert_eq!((state.port, state.roles.draft.as_str()), (4461, "Draft"));
        assert!(!serde_json::to_string(&state).unwrap().contains(PASSWORD));
    }

    #[test]
    fn switches_by_itself_once_per_champion_select_and_game() {
        let start = Instant::now();
        let at = |s: u64| start + Duration::from_secs(s);
        let mut auto = AutoScenes::default();
        assert_eq!(auto.next(at(0), false, false, false), None);
        assert_eq!(auto.next(at(1), true, false, false), Some(Role::Draft));
        // A failed poll, then the same champion select again.
        assert_eq!(auto.next(at(2), false, false, false), None);
        assert_eq!(auto.next(at(3), true, false, false), None);
        assert_eq!(auto.next(at(100), false, true, true), Some(Role::Game));
        assert_eq!(auto.next(at(101), false, true, true), None);
        // The next champion select, and a game started from another scene.
        assert_eq!(auto.next(at(200), true, false, false), Some(Role::Draft));
        assert_eq!(auto.next(at(300), false, true, false), None);

        // Already in a game when the app opens.
        let mut auto = AutoScenes::default();
        assert_eq!(auto.next(at(0), false, true, true), None);
    }
}
