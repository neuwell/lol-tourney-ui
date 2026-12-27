//! The single source of truth for what the Control Panel and the viewer show.
//!
//! One background task polls the game client and publishes a [`ViewState`]
//! snapshot through a `watch` channel; every consumer (Tauri windows, viewer
//! WebSocket clients) subscribes to that channel instead of polling itself.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Duration;

use std::sync::atomic::Ordering;
#[cfg(test)]
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tokio::sync::watch;
use tokio::time::MissedTickBehavior;

use crate::keys::GameKey;
use crate::ocr::{Announcement, Language, Objective, OcrStatus};
use crate::repository::lcu::LcuClient;
use crate::repository::{game_events::GameEvent, players::Player, LiveClient};
use crate::usecase::barons;
use crate::usecase::buffs;
use crate::usecase::camps;
use crate::usecase::champions::ChampionNames;
use crate::usecase::draft::{self, Draft};
use crate::usecase::dragons;
use crate::usecase::gold::{GoldBook, ScoreboardReading};
use crate::usecase::result::{self, GameResult};
use crate::usecase::side::TeamSide;
use crate::usecase::spectator::{self, Pick, SpectatorStatus, StatusMode, TargetSource};
use crate::usecase::timeline::{OwnEvent, Timeline};
use crate::usecase::{baron, base, drake, roster, scoreboard};

const POLL_INTERVAL: Duration = Duration::from_secs(1);
/// How often the spectator screen is read (and kept set for broadcasting).
/// Once set it rarely changes, so seldom.
const SPECTATOR_INTERVAL: Duration = Duration::from_secs(5);
/// How long each champion's status shows before the next one's.
const STATUS_INTERVAL: Duration = Duration::from_secs(6);
/// How often that champion is checked to still be the selected one: the
/// game's auto camera takes the selection away, and the status is gone from
/// the screen until it is made again. (A `/replay/sequence` holds it without
/// a gap, but then neither the auto camera nor the mouse moves the camera.)
const STATUS_CHECK: Duration = Duration::from_millis(50);
/// How often the champion the camera is on is looked for by position.
const TARGET_CHECK: Duration = Duration::from_millis(500);
/// How long until a picked champion is selected again when the game hasn't
/// taken it (dead champions can't be selected).
const PICK_RETRY: Duration = Duration::from_secs(1);
/// The clean screen changes the game's interface and the overlay's stats
/// panel this far apart.
const CLEAN_STAGGER: Duration = Duration::from_secs(1);
/// A camera move sends the position this often (about 30 times a second:
/// the camera travels further than the zoom changes, so more often).
const CAMERA_STEP: Duration = Duration::from_millis(33);
/// How often an orbit looks at the game time, for its end.
const ORBIT_CHECK: Duration = Duration::from_millis(200);
/// After a zoom change, the game may still read as before for a moment: not
/// a change by hand.
const ZOOM_SETTLE: Duration = Duration::from_secs(1);
/// Champion select moves faster than the game state: a hover lasts a moment.
const DRAFT_POLL_INTERVAL: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, Default, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct ViewState {
    /// Whether polling of the game client is turned on from the Control Panel.
    pub tracking: bool,
    /// Whether the last poll reached the game client.
    pub connected: bool,
    pub last_error: Option<String>,
    /// The last game data received; kept while disconnected.
    pub game: Option<GameView>,
    pub teams: Teams,
    /// The best-of-3 or -5 the game is part of, and the games each side has won.
    pub series: Series,
    /// Whether the overlay shows the player stats panel (toggled from the Control Panel).
    pub show_player_stats: bool,
    /// Base colour of the overlay's panels (`#rrggbb`), picked in the Control Panel.
    pub overlay_background: String,
    /// Reading the announcement banner (OCR): settings and what it last saw.
    pub ocr: OcrStatus,
    /// The League client (LCU), where champion select is read from.
    pub lcu: LcuStatus,
    /// The last champion select seen; kept after it ends, until the next one.
    pub draft: Option<Draft>,
    /// The spectator screen (the game's Replay API): its broadcast setting,
    /// the clean screen, the zoom and the camera.
    pub spectator: SpectatorStatus,
    /// The last game, for the result scene; kept until the next game starts.
    pub result: Option<GameResult>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct LcuStatus {
    /// Whether the last request reached the League client.
    pub connected: bool,
    /// Whether a champion select is in progress.
    pub in_champ_select: bool,
    pub error: Option<String>,
}

/// Deep dark grey.
pub const DEFAULT_OVERLAY_BACKGROUND: &str = "#1c1d22";

/// `#rrggbb` only, so the value can go straight into CSS.
fn is_hex_colour(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct GameView {
    pub game_time: f64,
    pub next_drake: drake::NextDrakeStatus,
    pub next_baron: baron::NextBaronStatus,
    pub scoreboard: scoreboard::Scoreboard,
    pub dragons: dragons::Dragons,
    /// Inhibitors and nexus turrets of each team.
    pub bases: base::Bases,
    pub barons: barons::Barons,
    /// Baron and Elder buffs while they last.
    pub buffs: buffs::Buffs,
    pub roster: roster::Roster,
    pub events: Vec<GameEvent>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Teams {
    pub blue: String,
    pub red: String,
}

/// The wins go with the side a team is on now: [`Tracker::swap_sides`] moves
/// them along with the names.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Series {
    /// 1 (nothing is shown), 3 or 5.
    pub best_of: u32,
    pub blue: u32,
    pub red: u32,
}

impl Default for Series {
    fn default() -> Self {
        Self {
            best_of: 1,
            blue: 0,
            red: 0,
        }
    }
}

impl Series {
    /// With no more wins than it takes to win the series.
    fn checked(self) -> Result<Self, String> {
        if !matches!(self.best_of, 1 | 3 | 5) {
            return Err(format!("BO{} には対応していません", self.best_of));
        }
        let needed = self.best_of / 2 + 1;
        Ok(Self {
            blue: self.blue.min(needed),
            red: self.red.min(needed),
            ..self
        })
    }
}

/// What is kept of a match between the app's runs.
#[derive(Serialize, Deserialize)]
struct SavedMatch {
    teams: Teams,
    series: Series,
}

impl Default for Teams {
    fn default() -> Self {
        Self {
            blue: "Blue".to_string(),
            red: "Red".to_string(),
        }
    }
}

impl Follow {
    fn log(&mut self, what: String, detail: &str) {
        if self.logged != what {
            log::info!("spectator: {what}{detail}");
            self.logged = what;
        }
    }
}

/// Whether the champions' status is to show by itself: not while one is picked
/// by hand, and the clean screen hides it.
/// No camera shot is on: the picks and the status may move the camera.
fn usual_camera(s: &ViewState) -> bool {
    s.spectator.camera.is_empty() || s.spectator.camera == "default"
}

fn shows_status(s: &ViewState) -> bool {
    s.tracking
        && s.connected
        && usual_camera(s)
        && s.spectator.cycle_status
        && s.spectator.pick.is_none()
        && !s.spectator.clean_wanted
        && !s.spectator.clean
}

/// Keeping the champion picked by hand selected.
struct Hold {
    pick: Pick,
    /// The game has reported it as selected since it was last sent.
    reported: bool,
    /// When it is sent again if the game hasn't.
    retry: tokio::time::Instant,
    /// When the camera is logged next: twice, to tell whether it follows
    /// (`cameraAttached` read back doesn't prove it).
    log: Vec<tokio::time::Instant>,
}

/// Following the champion the game's auto camera is on.
#[derive(Default)]
struct Follow {
    /// The one whose status shows.
    target: Option<Player>,
    /// The game has reported it as selected since it was.
    reported: bool,
    /// When the positions are looked at next.
    look: Option<tokio::time::Instant>,
    /// The last thing logged about finding it, to say it once.
    logged: String,
}

pub struct Tracker {
    client: LiveClient,
    lcu: LcuClient,
    /// Riot IDs looked up for players champion select doesn't name, by summoner id.
    draft_names: std::sync::Mutex<HashMap<u64, String>>,
    /// Champions by display name, for players without a usable internal name.
    champion_names: std::sync::Mutex<ChampionNames>,
    /// What was logged about such players, to say it once.
    champions_logged: std::sync::Mutex<HashSet<String>>,
    tx: watch::Sender<ViewState>,
    /// Objectives the app recorded itself (banner, Control Panel) this game,
    /// merged with the API's events at each poll.
    timeline: std::sync::Mutex<Timeline>,
    /// Where the timeline is saved, so it survives a restart mid-game.
    timeline_file: std::sync::Mutex<Option<PathBuf>>,
    /// The last announcement recorded from the banner, so it can be undone.
    last_recorded: std::sync::Mutex<Option<OwnEvent>>,
    /// Total and shutdown gold read from the spectator scoreboard.
    gold: std::sync::Mutex<GoldBook>,
    /// The latest player list, to match scoreboard rows to players.
    players: std::sync::Mutex<Vec<Player>>,
    /// Where the result is saved, so it survives a restart; and the raw
    /// end-of-game stats next to it (`last-eog.json`), for checking.
    result_file: std::sync::Mutex<Option<PathBuf>>,
    /// Where the team names and the series are saved.
    match_file: std::sync::Mutex<Option<PathBuf>>,
    /// The zoom being changed (each change counts up; an older one stops),
    /// and until when: the broadcast setting leaves the field of view alone meanwhile.
    zoom_until: std::sync::Mutex<Option<std::time::Instant>>,
    /// The camera move on its way (each shot counts up; an older one stops).
    camera_generation: std::sync::atomic::AtomicU64,
    /// Keyframes sent to the game (`/replay/sequence`), to take off.
    sequence_on: std::sync::atomic::AtomicBool,
    /// Fetching the match history after the game: when last tried, and how
    /// many times.
    match_tries: std::sync::Mutex<(Option<std::time::Instant>, u32)>,
    /// When the game being watched started (by this PC's clock, from its
    /// game time when it began or when the app connected to it), for the
    /// replays' folder; kept until another game.
    game_started: std::sync::Mutex<Option<std::time::SystemTime>>,
}

/// After the game, the match history is asked for this often…
const MATCH_RETRY: Duration = Duration::from_secs(5);
/// …this many times (10 minutes) before giving up on it.
const MATCH_TRIES: u32 = 120;

/// A team's gold: the sum of its players' totals, once every one of them is known.
fn team_gold(team: &[roster::PlayerView]) -> Option<u32> {
    if team.is_empty() {
        return None;
    }
    team.iter().map(|p| p.total_gold).sum()
}

/// A client that comes up with the game time below this (seconds) and a
/// `GameStart` event is a game starting: the app's own takes start afresh.
const GAME_START_WINDOW_SECS: f64 = 90.0;

/// API events this far (seconds) past the polled game time still count: the
/// two are fetched one after the other. Beyond it, they are from after the
/// time a replay was rewound to.
const EVENT_TIME_SLACK_SECS: f64 = 3.0;

impl Tracker {
    pub fn new(client: LiveClient, lcu: LcuClient) -> Self {
        Self {
            client,
            lcu,
            draft_names: Default::default(),
            champion_names: Default::default(),
            champions_logged: Default::default(),
            timeline: Default::default(),
            timeline_file: Default::default(),
            last_recorded: Default::default(),
            gold: Default::default(),
            players: Default::default(),
            result_file: Default::default(),
            match_file: Default::default(),
            zoom_until: Default::default(),
            camera_generation: Default::default(),
            sequence_on: Default::default(),
            match_tries: Default::default(),
            game_started: Default::default(),
            tx: watch::Sender::new(ViewState {
                show_player_stats: true,
                overlay_background: DEFAULT_OVERLAY_BACKGROUND.to_string(),
                ocr: OcrStatus {
                    state: "off".to_string(),
                    ..OcrStatus::default()
                },
                spectator: SpectatorStatus {
                    zoom: "normal".to_string(),
                    camera_keys: true,
                    ..SpectatorStatus::default()
                },
                ..ViewState::default()
            }),
        }
    }

    /// Adds a language's champion names (Data Dragon's `champion.json`).
    pub fn add_champion_names(&self, json: &str) -> Result<(), String> {
        let mut names = self.champion_names.lock().unwrap();
        names.add(json).map_err(|e| e.to_string())
    }

    pub fn snapshot(&self) -> ViewState {
        self.tx.borrow().clone()
    }

    pub fn subscribe(&self) -> watch::Receiver<ViewState> {
        self.tx.subscribe()
    }

    pub fn set_tracking(&self, tracking: bool) {
        self.tx.send_if_modified(|s| {
            let changed = s.tracking != tracking;
            s.tracking = tracking;
            changed
        });
    }

    /// Keeps the game's interface set for broadcasting while on (applied at
    /// once and again whenever it differs, e.g. a new game).
    pub async fn set_auto_ui(&self, on: bool) {
        self.tx.send_modify(|s| s.spectator.auto_ui = on);
        if on {
            self.keep_spectator_ui().await;
        }
    }

    /// The clean screen: the game's interface down to the minimap, and the
    /// overlay's stats panel slides away (the Viewer reads `spectator.clean`).
    ///
    /// The game's interface changes its bottom part while it hides or comes
    /// back, so the overlay's stats panel covers it: on, the game's interface
    /// hides first and the panel a moment later; off, the panel comes back
    /// first and the game's interface a moment later.
    pub async fn set_clean_screen(&self, on: bool) -> Result<(), String> {
        self.tx.send_modify(|s| s.spectator.clean_wanted = on);
        let still_wanted = || self.tx.borrow().spectator.clean_wanted == on;
        if on {
            self.send_clean_ui(true).await?;
            tokio::time::sleep(CLEAN_STAGGER).await;
            if still_wanted() {
                self.tx.send_modify(|s| s.spectator.stats_hidden = true);
            }
        } else {
            self.tx.send_modify(|s| s.spectator.stats_hidden = false);
            tokio::time::sleep(CLEAN_STAGGER).await;
            if still_wanted() {
                self.send_clean_ui(false).await?;
            }
        }
        Ok(())
    }

    /// The game's interface with or without the clean screen.
    async fn send_clean_ui(&self, on: bool) -> Result<(), String> {
        let auto = self.tx.borrow().spectator.auto_ui;
        let change = if auto {
            spectator::broadcast_ui(on)
        } else {
            spectator::clean_ui(on)
        };
        self.tx.send_modify(|s| s.spectator.clean = on);
        self.send_render(change).await
    }

    /// Ends a camera shot, if one is on: its move stops, the game's keyframes
    /// come off. The camera stays where it is (the caller moves it).
    pub async fn stop_shot(&self) {
        self.camera_generation.fetch_add(1, Ordering::SeqCst);
        if self.sequence_on.swap(false, Ordering::SeqCst) {
            match self.client.set_sequence(&serde_json::json!({})).await {
                Ok(_) => log::info!("spectator: camera keyframes off"),
                Err(e) => log::warn!("spectator: couldn't take the camera keyframes off: {e}"),
            }
        }
        self.tx.send_if_modified(|s| {
            let changed = !usual_camera(s);
            s.spectator.camera = "default".to_string();
            changed
        });
    }

    /// The usual camera back, at the zoom chosen.
    async fn usual_camera_back(&self) -> Result<(), String> {
        self.stop_shot().await;
        let zoom = self.tx.borrow().spectator.zoom.clone();
        let fov = spectator::zoom_fov(&zoom).unwrap_or(spectator::NORMAL_FOV);
        self.send_render(spectator::default_camera(fov)).await
    }

    /// A camera shot: "default" (the usual camera back), "blue_spawn" or
    /// "dragon_pit". While one is on, the picks and the status leave the
    /// camera alone.
    pub async fn set_camera(&self, shot: &str) -> Result<(), String> {
        if shot == "default" {
            return self.usual_camera_back().await;
        }
        let orbit = spectator::camera_orbit(shot);
        let m = spectator::camera_move(shot);
        if orbit.is_none() && m.is_none() {
            return Err(format!("unknown shot {shot}"));
        }
        // A shot right after the game starts (still loading) once froze the
        // game: not in the first seconds.
        let game_time = self.tx.borrow().game.as_ref().map(|g| g.game_time);
        if game_time.is_some_and(|t| t < spectator::SHOT_AFTER_SECS) {
            return Err(format!(
                "ゲーム開始から {} 秒間は使えません",
                spectator::SHOT_AFTER_SECS
            ));
        }
        // A newer shot (or back to the usual camera) stops one on its way.
        self.stop_shot().await;
        let generation = self.camera_generation.load(Ordering::SeqCst);
        self.tx
            .send_modify(|s| s.spectator.camera = shot.to_string());
        if let Some(orbit) = orbit {
            return self.play_orbit(&orbit, generation).await;
        }
        let Some(m) = m else { return Ok(()) };
        let start = std::time::Instant::now();
        loop {
            if self.camera_generation.load(Ordering::SeqCst) != generation {
                return Ok(()); // another shot took over
            }
            let t = start.elapsed().as_secs_f64() / m.secs;
            self.send_render(spectator::camera_move_at(&m, t)).await?;
            if t >= 1.0 {
                return Ok(());
            }
            tokio::time::sleep(CAMERA_STEP).await;
        }
    }

    /// Plays an orbit: the free camera where it starts, then its keyframes,
    /// which the game plays by itself. When the game time reaches the end
    /// (it stops while the game is paused), the usual camera comes back.
    async fn play_orbit(&self, orbit: &spectator::Orbit, generation: u64) -> Result<(), String> {
        let now = self.client.playback_time().await.ok().flatten();
        let start = now
            .or_else(|| self.tx.borrow().game.as_ref().map(|g| g.game_time))
            .unwrap_or(0.0);
        let ours = || self.camera_generation.load(Ordering::SeqCst) == generation;
        let sent = async {
            self.send_render(spectator::orbit_start(orbit)).await?;
            if !ours() {
                return Ok(());
            }
            self.sequence_on.store(true, Ordering::SeqCst);
            let keys = spectator::orbit_sequence(orbit, start);
            self.client.set_sequence(&keys).await.map(|_| ()).map_err(|e| {
                format!("カメラの動きを送れません（観戦中で、game.cfg に EnableReplayApi=1 が必要です）: {e}")
            })
        }
        .await;
        if let Err(e) = sent {
            let _ = self.usual_camera_back().await;
            self.tx.send_modify(|s| s.spectator.error = Some(e.clone()));
            return Err(e);
        }
        log::info!(
            "spectator: orbit from game time {start:.1}s for {}s",
            orbit.secs
        );
        let end = start + orbit.secs;
        let began = std::time::Instant::now();
        loop {
            tokio::time::sleep(ORBIT_CHECK).await;
            if !ours() {
                return Ok(()); // another shot or the usual camera took over
            }
            let done = match self.client.playback_time().await {
                // Also when the replay was moved back before it.
                Ok(Some(t)) => t >= end || t < start - 1.0,
                // Not told: by this PC's clock.
                _ => began.elapsed().as_secs_f64() >= orbit.secs,
            };
            if done {
                break;
            }
        }
        if !ours() {
            return Ok(());
        }
        log::info!("spectator: orbit done, back to the usual camera");
        self.usual_camera_back().await
    }

    /// The usual camera's zoom ("tele", "normal" or "wide"), changed at once:
    /// steps in between looked shaky on the real game. "free" leaves the field
    /// of view to whoever spectates.
    pub async fn set_zoom(&self, zoom: &str) -> Result<(), String> {
        if zoom == "free" {
            self.tx.send_modify(|s| s.spectator.zoom = zoom.to_string());
            return Ok(());
        }
        let fov = spectator::zoom_fov(zoom).ok_or_else(|| format!("unknown zoom {zoom}"))?;
        self.tx.send_modify(|s| s.spectator.zoom = zoom.to_string());
        if !usual_camera(&self.tx.borrow()) {
            return Ok(());
        }
        *self.zoom_until.lock().unwrap() = Some(std::time::Instant::now() + ZOOM_SETTLE);
        self.send_render(serde_json::json!({ "fieldOfView": fov }))
            .await
    }

    /// Sends a change to `/replay/render`; the error is shown too.
    async fn send_render(&self, change: serde_json::Value) -> Result<(), String> {
        let result = self.client.set_render(&change).await.map_err(|e| {
            format!("観戦画面を変更できません（観戦中で、game.cfg に EnableReplayApi=1 が必要です）: {e}")
        });
        let error = result.as_ref().err().cloned();
        self.tx.send_if_modified(|s| {
            let changed = s.spectator.error != error || s.spectator.available != error.is_none();
            s.spectator.error = error.clone();
            s.spectator.available = error.is_none();
            changed
        });
        result.map(|_| ())
    }

    /// Reads the spectator screen; with the broadcast setting on, sends what
    /// differs from it.
    async fn keep_spectator_ui(&self) {
        let current = self.client.render().await;
        let (auto, clean, zoom, usual_camera) = {
            let s = self.tx.borrow();
            (
                s.spectator.auto_ui,
                s.spectator.clean,
                s.spectator.zoom.clone(),
                usual_camera(&s),
            )
        };
        let available = current.is_ok();
        self.tx.send_if_modified(|s| {
            let changed = s.spectator.available != available;
            s.spectator.available = available;
            if !available {
                s.spectator.error = None;
            }
            changed
        });
        let (true, Ok(current)) = (auto, current) else {
            return;
        };
        let mut want = spectator::broadcast_ui(clean);
        // The zoom too, unless a camera shot is on or it has only just been changed.
        let zooming = self
            .zoom_until
            .lock()
            .unwrap()
            .is_some_and(|until| std::time::Instant::now() < until);
        if let (true, false, Some(fov)) = (usual_camera, zooming, spectator::zoom_fov(&zoom)) {
            let now = current
                .get("fieldOfView")
                .and_then(serde_json::Value::as_f64);
            if spectator::changed_by_hand(now, fov) {
                // Whoever spectates changed it: theirs from now on.
                log::info!("spectator: field of view changed by hand ({now:?}), zoom left free");
                self.tx
                    .send_modify(|s| s.spectator.zoom = "free".to_string());
            } else {
                want["fieldOfView"] = serde_json::json!(fov);
            }
        }
        let diff = spectator::differences(&current, &want);
        if !diff.is_empty() {
            log::info!("spectator: setting the interface for broadcasting: {diff:?}");
            let _ = self.send_render(serde_json::Value::Object(diff)).await;
        }
    }

    /// Shows the champions' status in turn, or stops and selects nothing.
    pub async fn set_cycle_status(&self, on: bool) -> Result<(), String> {
        self.tx.send_modify(|s| s.spectator.cycle_status = on);
        {
            let s = self.tx.borrow();
            if on || s.spectator.pick.is_some() || s.spectator.selection_sent.is_none() {
                return Ok(());
            }
        }
        self.tx.send_modify(|s| s.spectator.selection_sent = None);
        self.send_render(spectator::select("")).await
    }

    /// Picks a champion by hand: the game selects them (status, and the camera
    /// if wanted) until another is picked or `None` lets go, which leaves the
    /// camera to the game again.
    pub async fn set_pick(&self, pick: Option<Pick>) -> Result<(), String> {
        let Some(pick) = pick else {
            let had_camera = self
                .tx
                .borrow()
                .spectator
                .pick
                .as_ref()
                .is_some_and(|p| p.camera);
            self.tx.send_modify(|s| {
                s.spectator.pick = None;
                s.spectator.selection_sent = None;
                s.spectator.taken_back = 0;
            });
            let sent = self.send_render(spectator::release_pick()).await;
            if had_camera {
                self.press_camera_key(GameKey::DirectedCamera).await;
            }
            return sent;
        };
        let name = self
            .pick_name(&pick)
            .ok_or_else(|| format!("{} が見つかりません", pick.champion))?;
        // A camera shot ends: the pick moves the camera (or shows the status).
        self.stop_shot().await;
        // "Free" leaves the field of view as the game has it.
        let current = if pick.camera && self.pick_fov(None).is_none() {
            self.client.render().await.ok()
        } else {
            None
        };
        let fov = self
            .pick_fov(current.as_ref())
            .unwrap_or(spectator::NORMAL_FOV);
        if pick.camera {
            // The manual camera first, so the auto camera doesn't take it back.
            self.press_camera_key(GameKey::ManualCamera).await;
        }
        self.tx.send_modify(|s| {
            s.spectator.pick = Some(pick.clone());
            s.spectator.selection_sent = Some(name.clone());
            s.spectator.target_source = None;
        });
        self.send_render(spectator::select_pick(&name, &pick, fov))
            .await
    }

    /// When the game being watched started; `None` before the app has seen one.
    pub fn game_started(&self) -> Option<std::time::SystemTime> {
        *self.game_started.lock().unwrap()
    }

    pub fn set_camera_keys(&self, on: bool) {
        self.tx.send_modify(|s| {
            s.spectator.camera_keys = on;
            s.spectator.key_error = None;
        });
    }

    /// Presses one of the game's camera keys in its window, if that is on
    /// ([`crate::keys`]); a failure shows in the Control Panel.
    async fn press_camera_key(&self, key: GameKey) {
        if !self.tx.borrow().spectator.camera_keys {
            return;
        }
        let pressed = tokio::task::spawn_blocking(move || crate::keys::press(key))
            .await
            .unwrap_or_else(|e| Err(e.to_string()));
        match &pressed {
            Ok(()) => log::info!("spectator: pressed {} in the game", key.label()),
            Err(e) => log::warn!("spectator: couldn't press {} in the game: {e}", key.label()),
        }
        self.tx.send_if_modified(|s| {
            let error = pressed.err();
            let changed = s.spectator.key_error != error;
            s.spectator.key_error = error;
            changed
        });
    }

    /// The field of view a pick's camera gets: the zoom chosen in the Control
    /// Panel (30, 50 or 60), or with "free" the one in the game's `render`.
    fn pick_fov(&self, render: Option<&serde_json::Value>) -> Option<f64> {
        let zoom = self.tx.borrow().spectator.zoom.clone();
        spectator::zoom_fov(&zoom).or_else(|| render?.get("fieldOfView")?.as_f64())
    }

    fn pick_name(&self, pick: &Pick) -> Option<String> {
        let players = self.players.lock().unwrap();
        pick.player(&players)
            .and_then(spectator::selection_name)
            .map(str::to_string)
    }

    /// One look at whether the picked champion is still selected, selecting
    /// them again if the game's auto camera took that away.
    async fn hold_pick(&self, hold: &mut Option<Hold>, pick: Pick) {
        let now = tokio::time::Instant::now();
        if !hold.as_ref().is_some_and(|h| h.pick == pick) {
            // Just sent by `set_pick`.
            *hold = Some(Hold {
                pick: pick.clone(),
                reported: false,
                retry: now + PICK_RETRY,
                log: vec![now + PICK_RETRY * 5, now + PICK_RETRY],
            });
        }
        let Some(hold) = hold else { return };
        let Ok(render) = self.client.render().await else {
            return;
        };
        if hold.log.last().is_some_and(|&at| at <= now) {
            hold.log.pop();
            log::info!(
                "spectator: picked {:?}; the game: {}, {}, attached {}, camera at {}; all: {}",
                pick.champion,
                render["selectionName"],
                render["cameraMode"],
                render["cameraAttached"],
                render["cameraPosition"],
                render,
            );
        }
        // The camera no longer following them counts as taken away too.
        let let_go = pick.camera
            && (render["cameraAttached"] == false
                || render["cameraMode"]
                    .as_str()
                    .is_some_and(|mode| mode != spectator::PICK_CAMERA));
        let selected = !let_go && {
            let players = self.players.lock().unwrap();
            let name = render.get("selectionName").and_then(|n| n.as_str());
            match (
                name.and_then(|n| spectator::player_called(n, &players)),
                pick.player(&players),
            ) {
                (Some(selected), Some(picked)) => spectator::same_player(selected, picked),
                _ => false,
            }
        };
        if selected {
            hold.reported = true;
            return;
        }
        if !hold.reported && now < hold.retry {
            return;
        }
        if hold.reported {
            // Held, then taken away: the game's auto camera is on behind it.
            self.tx.send_modify(|s| s.spectator.taken_back += 1);
            let taken = self.tx.borrow().spectator.taken_back;
            if taken == 1 || taken.is_multiple_of(20) {
                log::info!(
                    "spectator: the game took {:?} away ({taken} times); the game: {}, {}, attached {}",
                    pick.champion,
                    render["selectionName"],
                    render["cameraMode"],
                    render["cameraAttached"],
                );
            }
        }
        hold.reported = false;
        hold.retry = now + PICK_RETRY;
        let Some(name) = self.pick_name(&pick) else {
            return;
        };
        // Let go, or another picked, while the game was answering.
        if self.tx.borrow().spectator.pick.as_ref() != Some(&pick) {
            return;
        }
        self.tx.send_if_modified(|s| {
            let changed = s.spectator.selection_sent.as_ref() != Some(&name);
            s.spectator.selection_sent = Some(name.clone());
            changed
        });
        let fov = self
            .pick_fov(Some(&render))
            .unwrap_or(spectator::NORMAL_FOV);
        let _ = self
            .send_render(spectator::select_pick(&name, &pick, fov))
            .await;
        // The same while this was on its way: it may have come last.
        let now_picked = self.tx.borrow().spectator.pick.clone();
        if now_picked.as_ref() != Some(&pick) {
            let _ = self.set_pick(now_picked).await;
        }
    }

    pub fn set_status_mode(&self, mode: StatusMode) {
        self.tx.send_modify(|s| {
            s.spectator.status_mode = mode;
            s.spectator.target_source = None;
        });
    }

    /// The name that selects the `turn`th champion: blue's in lane order, then
    /// red's. `None` while they aren't to be shown in turn or there is no
    /// such name.
    fn status_name(&self, turn: usize) -> Option<String> {
        {
            let s = self.tx.borrow();
            let in_turn = shows_status(&s) && s.spectator.status_mode == StatusMode::Turns;
            if !in_turn {
                return None;
            }
        }
        let players = self.players.lock().unwrap();
        let mut order = roster::lane_order(&players, "ORDER");
        order.extend(roster::lane_order(&players, "CHAOS"));
        let names: Vec<_> = order
            .iter()
            .filter_map(|p| spectator::selection_name(p))
            .collect();
        (!names.is_empty()).then(|| names[turn % names.len()].to_string())
    }

    async fn select_champion(&self, name: &str) {
        let _ = self.send_render(spectator::select(name)).await;
        // Switched off meanwhile: this may have come after letting go. (A
        // champion picked by hand meanwhile is sent again by `hold_pick`.)
        let off = {
            let s = self.tx.borrow();
            !s.spectator.cycle_status && s.spectator.pick.is_none()
        };
        if off {
            let _ = self.send_render(spectator::select("")).await;
        }
    }

    /// One look at whom the game's camera is on, selecting them if that isn't
    /// whose status shows. The auto camera's cut takes the selection away;
    /// the game may name the new one itself, else it is the closest to the
    /// middle of the picture.
    async fn follow_camera(&self, follow: &mut Follow) {
        let Ok(render) = self.client.render().await else {
            return;
        };
        let players = self.players.lock().unwrap().clone();
        let selection = render
            .get("selectionName")
            .and_then(|n| n.as_str())
            .unwrap_or_default();
        let selected = spectator::player_called(selection, &players);
        let current = follow.target.clone();
        let is_current = |p: &Player| {
            current
                .as_ref()
                .is_some_and(|c| spectator::same_player(c, p))
        };
        if selected.is_some_and(is_current) {
            follow.reported = true;
        } else if let Some(p) = selected {
            self.follow(follow, p, TargetSource::Selection).await;
            return;
        }
        let lost = follow.reported && selected.is_none();
        let now = tokio::time::Instant::now();
        if !lost && follow.look.is_some_and(|look| now < look) {
            return;
        }
        follow.look = Some(now + TARGET_CHECK);
        let found = match self.client.heroes().await {
            Ok(heroes) => {
                let found = spectator::on_camera(&render, &heroes, &players, current.as_ref());
                if found.is_none() {
                    let start: String = heroes.to_string().chars().take(600).collect();
                    follow.log("nobody on camera; objects: ".to_string(), &start);
                }
                found
            }
            Err(e) => {
                follow.log("no positions: ".to_string(), &e.to_string());
                None
            }
        };
        match found {
            Some(p) if is_current(p) && selected.is_some() => {}
            Some(p) => self.follow(follow, p, TargetSource::Position).await,
            // Selected still, only not in the picture (or not known to be).
            None if selected.is_some() => {}
            None => {
                follow.target = None;
                follow.reported = false;
                self.tx.send_if_modified(|s| {
                    s.spectator.selection_sent = None;
                    s.spectator.target_source.take().is_some()
                });
            }
        }
    }

    /// Shows this player's status from now on.
    async fn follow(&self, follow: &mut Follow, p: &Player, source: TargetSource) {
        let Some(name) = spectator::selection_name(p) else {
            return;
        };
        follow.target = Some(p.clone());
        follow.reported = false;
        self.tx.send_modify(|s| {
            s.spectator.selection_sent = Some(name.to_string());
            s.spectator.target_source = Some(source);
        });
        if source == TargetSource::Selection {
            // Selected by the game, which doesn't show the status: let go
            // first, so that selecting it isn't nothing new.
            let _ = self.send_render(spectator::select("")).await;
        }
        self.select_champion(name).await;
    }

    /// Selects the next champion every [`STATUS_INTERVAL`] while that is on,
    /// and again whenever the game selects another one in between (its auto
    /// camera does); or follows the camera ([`Self::follow_camera`]). One picked
    /// by hand comes before both ([`Self::hold_pick`]). Runs for the app's
    /// lifetime.
    pub async fn run_status_cycle(&self) {
        let mut turn = 0;
        // Whether the game reports a selection by the name sent. Until it has,
        // a different name doesn't mean that another champion is selected.
        let mut reported = false;
        let mut follow = Follow::default();
        let mut hold = None;
        let mut changes = self.tx.subscribe();
        loop {
            let pick = {
                let s = self.tx.borrow();
                let playing = s.tracking && s.connected && usual_camera(&s);
                playing.then(|| s.spectator.pick.clone()).flatten()
            };
            if let Some(pick) = pick {
                self.hold_pick(&mut hold, pick).await;
                tokio::time::sleep(STATUS_CHECK).await;
                continue;
            }
            hold = None;
            let on_camera = {
                let s = self.tx.borrow();
                shows_status(&s) && s.spectator.status_mode == StatusMode::Camera
            };
            if on_camera {
                self.follow_camera(&mut follow).await;
                tokio::time::sleep(STATUS_CHECK).await;
                continue;
            }
            follow = Follow::default();
            let Some(name) = self.status_name(turn) else {
                // Nothing to do until something changes: a pick is held from
                // the start, as the auto camera may take it at once.
                changes.mark_unchanged();
                let _ = tokio::time::timeout(Duration::from_millis(500), changes.changed()).await;
                continue;
            };
            turn += 1;
            self.tx
                .send_modify(|s| s.spectator.selection_sent = Some(name.clone()));
            self.select_champion(&name).await;
            let next = tokio::time::Instant::now() + STATUS_INTERVAL;
            while tokio::time::Instant::now() < next {
                tokio::time::sleep(STATUS_CHECK).await;
                let render = self.client.render().await;
                if self.status_name(turn).is_none() {
                    break;
                }
                let Ok(render) = render else { continue };
                let selected = render.get("selectionName").and_then(|n| n.as_str());
                if selected == Some(&name) {
                    reported = true;
                } else if reported {
                    self.select_champion(&name).await;
                }
            }
        }
    }

    /// Watches the spectator screen while tracking is on. Runs for the app's lifetime.
    pub async fn run_spectator(&self) {
        let mut tick = tokio::time::interval(SPECTATOR_INTERVAL);
        tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            if !self.tx.borrow().tracking {
                continue;
            }
            self.keep_spectator_ui().await;
        }
    }

    pub fn set_show_player_stats(&self, show: bool) {
        self.tx.send_if_modified(|s| {
            let changed = s.show_player_stats != show;
            s.show_player_stats = show;
            changed
        });
    }

    /// Ignores anything that isn't `#rrggbb`.
    pub fn set_overlay_background(&self, colour: &str) -> Result<(), String> {
        if !is_hex_colour(colour) {
            return Err(format!("not a #rrggbb colour: {colour}"));
        }
        let colour = colour.to_ascii_lowercase();
        self.tx.send_if_modified(|s| {
            let changed = s.overlay_background != colour;
            s.overlay_background = colour;
            changed
        });
        Ok(())
    }

    /// Loads the timeline saved at `path` (if any) and saves it there from now
    /// on. The first poll keeps it only if it is the same game.
    pub fn load_timeline(&self, path: PathBuf) {
        match std::fs::read_to_string(&path) {
            Ok(json) => match serde_json::from_str::<Timeline>(&json) {
                Ok(saved) => *self.timeline.lock().unwrap() = saved,
                Err(e) => log::warn!("ignoring {}: {e}", path.display()),
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => log::warn!("can't read {}: {e}", path.display()),
        }
        *self.timeline_file.lock().unwrap() = Some(path);
    }

    /// Loads the result saved at `path` (if any) and saves it there from now on.
    pub fn load_result(&self, path: PathBuf) {
        if let Ok(json) = std::fs::read_to_string(&path) {
            match serde_json::from_str::<GameResult>(&json) {
                Ok(saved) => self.tx.send_modify(|s| s.result = Some(saved)),
                Err(e) => log::warn!("ignoring {}: {e}", path.display()),
            }
        }
        *self.result_file.lock().unwrap() = Some(path);
    }

    fn save_result(&self, result: &GameResult) {
        let Some(path) = self.result_file.lock().unwrap().clone() else {
            return;
        };
        let tmp = path.with_extension("json.tmp");
        let saved = serde_json::to_vec(result)
            .map_err(|e| e.to_string())
            .and_then(|json| std::fs::write(&tmp, json).map_err(|e| e.to_string()))
            .and_then(|()| std::fs::rename(&tmp, &path).map_err(|e| e.to_string()));
        if let Err(e) = saved {
            log::warn!("can't save {}: {e}", path.display());
        }
    }

    /// Sets the winner shown on the result scene; `None` goes back to the
    /// League client's.
    pub fn set_result_winner(&self, winner: Option<TeamSide>) -> Result<(), String> {
        let mut saved = None;
        self.tx.send_if_modified(|s| match s.result.as_mut() {
            Some(r) => {
                r.set_winner(winner);
                saved = Some(r.clone());
                true
            }
            None => false,
        });
        let saved = saved.ok_or("まだ試合の記録がありません")?;
        self.save_result(&saved);
        Ok(())
    }

    /// During the game: saves the game's id in the League client (once), to
    /// fetch its match history after it.
    async fn save_game_id(&self) {
        let needed = self
            .tx
            .borrow()
            .result
            .as_ref()
            .is_some_and(|r| r.game_id.is_none());
        if !needed {
            return;
        }
        let Ok(Some(session)) = self
            .lcu
            .get::<serde_json::Value>("/lol-gameflow/v1/session")
            .await
        else {
            return;
        };
        let Some(id) = session
            .pointer("/gameData/gameId")
            .and_then(serde_json::Value::as_u64)
        else {
            return;
        };
        if id == 0 {
            return;
        }
        log::info!("result: game id {id}");
        *self.match_tries.lock().unwrap() = (None, 0);
        let mut saved = None;
        self.tx.send_if_modified(|s| match s.result.as_mut() {
            Some(r) if r.game_id.is_none() => {
                r.set_game_id(id);
                saved = Some(r.clone());
                true
            }
            _ => false,
        });
        if let Some(r) = saved {
            self.save_result(&r);
        }
    }

    /// After the game: fetches its match history and timeline by the saved
    /// game id, every few seconds until they come (a spectator is sent back
    /// to the lobby, and the history takes a moment to be ready), or gives up.
    async fn fetch_match(&self) {
        let id = match self.tx.borrow().result.as_ref() {
            Some(r) if r.match_status == "waiting" => r.game_id,
            _ => None,
        };
        let Some(id) = id else {
            return;
        };
        {
            let mut tries = self.match_tries.lock().unwrap();
            if tries.0.is_some_and(|t| t.elapsed() < MATCH_RETRY) {
                return;
            }
            *tries = (Some(std::time::Instant::now()), tries.1 + 1);
            if tries.1 > MATCH_TRIES {
                log::warn!("result: no match history for game {id}, giving up");
                drop(tries);
                self.tx.send_modify(|s| {
                    if let Some(r) = s.result.as_mut() {
                        r.match_status = "unavailable".to_string();
                    }
                });
                return;
            }
        }
        let game = self
            .lcu
            .get::<serde_json::Value>(&format!("/lol-match-history/v1/games/{id}"))
            .await;
        let Ok(Some(game)) = game else {
            return;
        };
        let timeline = self
            .lcu
            .get::<serde_json::Value>(&format!("/lol-match-history/v1/game-timelines/{id}"))
            .await
            .ok()
            .flatten();
        if timeline.is_none() {
            // The timeline may come a moment after the game: wait for it a
            // while, then do without it.
            if self.match_tries.lock().unwrap().1 < 12 {
                return;
            }
        }
        if let Some(path) = self.result_file.lock().unwrap().clone() {
            for (name, value) in [
                ("last-match.json", Some(&game)),
                ("last-timeline.json", timeline.as_ref()),
            ] {
                if let Some(json) = value.and_then(|v| serde_json::to_vec_pretty(v).ok()) {
                    let _ = std::fs::write(path.with_file_name(name), json);
                }
            }
        }
        let Some(record) = result::parse_match(&game, timeline.as_ref()) else {
            log::warn!("result: match history of game {id} without players");
            return;
        };
        log::info!(
            "result: match history of game {id}, won by {:?}",
            record.winner
        );
        let mut saved = None;
        self.tx.send_modify(|s| {
            if let Some(r) = s.result.as_mut() {
                r.set_eog(record);
                saved = Some(r.clone());
            }
        });
        if let Some(r) = saved {
            self.save_result(&r);
        }
    }

    /// Once the game is over: reads the end-of-game stats into the result
    /// (once a game), and keeps the raw block next to the result file.
    async fn fetch_end_of_game(&self) {
        let pending = self
            .tx
            .borrow()
            .result
            .as_ref()
            .is_some_and(|r| r.eog.is_none());
        if !pending {
            return;
        }
        let block = match self
            .lcu
            .get::<serde_json::Value>("/lol-end-of-game/v1/eog-stats-block")
            .await
        {
            Ok(Some(block)) => block,
            Ok(None) => return,
            Err(e) => {
                log::warn!("end-of-game stats: {e}");
                return;
            }
        };
        if let Some(path) = self.result_file.lock().unwrap().clone() {
            let raw = path.with_file_name("last-eog.json");
            if let Ok(json) = serde_json::to_vec_pretty(&block) {
                let _ = std::fs::write(raw, json);
            }
        }
        let Some(eog) = result::parse_eog(&block) else {
            log::warn!("end-of-game stats without players");
            return;
        };
        log::info!(
            "end-of-game stats: game {} won by {:?}",
            eog.game_id,
            eog.winner
        );
        let mut saved = None;
        self.tx.send_modify(|s| {
            if let Some(r) = s.result.as_mut() {
                r.set_eog(eog);
                saved = Some(r.clone());
            }
        });
        if let Some(r) = saved {
            self.save_result(&r);
        }
    }

    /// Writes the timeline to its file (through a temporary file, so a crash
    /// mid-write leaves the last one whole).
    fn save_timeline(&self, timeline: &Timeline) {
        let Some(path) = self.timeline_file.lock().unwrap().clone() else {
            return;
        };
        let tmp = path.with_extension("json.tmp");
        let result = serde_json::to_vec(timeline)
            .map_err(|e| e.to_string())
            .and_then(|json| std::fs::write(&tmp, json).map_err(|e| e.to_string()))
            .and_then(|()| std::fs::rename(&tmp, &path).map_err(|e| e.to_string()));
        if let Err(e) = result {
            log::warn!("can't save {}: {e}", path.display());
        }
    }

    /// Changes the timeline and saves it if `change` says it changed.
    fn update_timeline(&self, change: impl FnOnce(&mut Timeline) -> bool) -> bool {
        let mut timeline = self.timeline.lock().unwrap();
        let changed = change(&mut timeline);
        if changed {
            self.save_timeline(&timeline);
        }
        changed
    }

    /// Adds a take (not if it is one already recorded: see `Timeline::push`).
    fn record(&self, event: OwnEvent) {
        if !self.update_timeline(|t| t.push(event.clone())) {
            log::info!("own timeline: already recorded {event:?}");
        }
    }

    /// The game time now, or 0 before any game.
    fn now(&self) -> f64 {
        self.current_game_time().unwrap_or(0.0)
    }

    /// Record that `side` took a dragon now (the current game time): of
    /// `element` if given, else as the order of takes implies.
    pub fn add_manual_dragon(&self, side: TeamSide, element: Option<String>) -> Result<(), String> {
        let time = self.current_game_time()?;
        self.record(OwnEvent::Dragon {
            side,
            time,
            element,
        });
        Ok(())
    }

    pub fn set_ocr_enabled(&self, enabled: bool) {
        self.tx.send_if_modified(|s| {
            let changed = s.ocr.enabled != enabled;
            s.ocr.enabled = enabled;
            if !enabled {
                s.ocr.state = "off".to_string();
                s.ocr.error = None;
                s.ocr.scoreboard_rows = None;
                s.ocr.scoreboard_error = None;
            }
            changed
        });
    }

    pub fn set_ocr_language(&self, language: Language) {
        self.tx.send_if_modified(|s| {
            let changed = s.ocr.language != language;
            s.ocr.language = language;
            changed
        });
    }

    /// Progress from the OCR thread: its state, and the text it last read.
    pub fn set_ocr_state(&self, state: &str, error: Option<String>, last_text: Option<String>) {
        self.tx.send_if_modified(|s| {
            let last_text = last_text.or_else(|| s.ocr.last_text.clone());
            let changed =
                s.ocr.state != state || s.ocr.error != error || s.ocr.last_text != last_text;
            s.ocr.state = state.to_string();
            s.ocr.error = error;
            s.ocr.last_text = last_text;
            changed
        });
    }

    /// Records an objective read from the announcement banner at the current
    /// game time, through the same paths as the Control Panel's buttons.
    pub fn record_announcement(&self, announcement: &Announcement) -> Result<(), String> {
        let time = self.current_game_time()?;
        let side = announcement.side;
        let event = match &announcement.objective {
            Objective::Dragon(element) => OwnEvent::Dragon {
                side,
                time,
                element: Some(element.clone()),
            },
            Objective::Elder => OwnEvent::Dragon {
                side,
                time,
                element: Some("Elder".to_string()),
            },
            Objective::Baron => OwnEvent::Baron { side, time },
            Objective::Voidgrubs => OwnEvent::GrubsBanner { side, time },
            Objective::RiftHerald => OwnEvent::Herald { side, time },
        };
        self.record(event.clone());
        *self.last_recorded.lock().unwrap() = Some(event);
        self.tx
            .send_modify(|s| s.ocr.last_announcement = Some(announcement.clone()));
        Ok(())
    }

    /// Takes back the last announcement recorded from the banner (a misread).
    pub fn undo_last_announcement(&self) {
        let Some(event) = self.last_recorded.lock().unwrap().take() else {
            return;
        };
        let now = self.now();
        self.update_timeline(|t| t.remove_last(now, |e| *e == event));
        self.tx.send_modify(|s| s.ocr.last_announcement = None);
    }

    /// Set a team's voidgrubs by hand (both teams add up to at most 3).
    pub fn set_grubs(&self, side: TeamSide, count: u32) {
        let time = self.current_game_time().unwrap_or(0.0);
        self.record(OwnEvent::GrubsSet { side, count, time });
        let counts = self.timeline.lock().unwrap().as_of(time).grubs();
        // Show it right away rather than at the next poll.
        self.tx.send_modify(|s| {
            if let Some(game) = s.game.as_mut() {
                game.scoreboard.blue.grubs = Some(counts.blue);
                game.scoreboard.red.grubs = Some(counts.red);
            }
        });
    }

    /// Remove the most recent manual entry (for a mis-click).
    /// Remove the latest dragon the app recorded, for `side` only if given.
    pub fn undo_manual_dragon(&self, side: Option<TeamSide>) {
        let now = self.now();
        self.update_timeline(|t| {
            t.remove_last(now, |e| matches!(e, OwnEvent::Dragon { side: s, .. } if side.is_none_or(|side| *s == side)))
        });
    }

    fn current_game_time(&self) -> Result<f64, String> {
        self.tx
            .borrow()
            .game
            .as_ref()
            .map(|g| g.game_time)
            .ok_or_else(|| "no game in progress".to_string())
    }

    /// Record that `side` took Baron now (the current game time).
    pub fn add_manual_baron(&self, side: TeamSide) -> Result<(), String> {
        let time = self.current_game_time()?;
        self.record(OwnEvent::Baron { side, time });
        Ok(())
    }

    /// Remove the most recent manual Baron entry (for a mis-click).
    pub fn undo_manual_baron(&self) {
        let now = self.now();
        self.update_timeline(|t| t.remove_last(now, |e| matches!(e, OwnEvent::Baron { .. })));
    }

    /// Take in one read of the spectator scoreboard (total and shutdown gold),
    /// or `None` when the game window isn't open. The gold shows on the
    /// overlay with the next poll; the Control Panel shows how many rows were read.
    pub fn record_scoreboard(&self, reading: Option<&ScoreboardReading>) {
        let rows = reading.map(|reading| {
            // The latest polled game time: tells a misread from a rewind.
            let time = self.current_game_time().ok();
            let players = self.players.lock().unwrap();
            self.gold.lock().unwrap().record(reading, &players, time)
        });
        self.tx.send_if_modified(|s| {
            let changed = s.ocr.scoreboard_rows != rows || s.ocr.scoreboard_error.is_some();
            s.ocr.scoreboard_rows = rows;
            s.ocr.scoreboard_error = None;
            changed
        });
    }

    /// The scoreboard couldn't be read at all: the Control Panel says why.
    pub fn record_scoreboard_error(&self, error: String) {
        self.tx.send_if_modified(|s| {
            if s.ocr.scoreboard_error.as_ref() == Some(&error) {
                return false;
            }
            log::warn!("scoreboard OCR failed: {error}");
            s.ocr.scoreboard_rows = None;
            s.ocr.scoreboard_error = Some(error);
            true
        });
    }

    /// Where to save the scoreboard reads for tuning; `None` stops saving.
    pub fn set_ocr_debug_dir(&self, dir: Option<String>) {
        self.tx.send_if_modified(|s| {
            let changed = s.ocr.debug_dir != dir;
            s.ocr.debug_dir = dir;
            changed
        });
    }

    pub fn set_teams(&self, teams: Teams) {
        self.tx.send_modify(|s| s.teams = teams);
        self.save_match();
    }

    pub fn set_series(&self, series: Series) -> Result<(), String> {
        let series = series.checked()?;
        self.tx.send_modify(|s| s.series = series);
        self.save_match();
        Ok(())
    }

    /// The teams change sides: their names and wins trade places. The result
    /// of a game already over keeps showing them as they were in it.
    pub fn swap_sides(&self) {
        let mut result = None;
        self.tx.send_modify(|s| {
            std::mem::swap(&mut s.teams.blue, &mut s.teams.red);
            std::mem::swap(&mut s.series.blue, &mut s.series.red);
            // During a game it puts right the sides of that game.
            let playing = s.connected
                && s.game
                    .as_ref()
                    .is_some_and(|g| !g.events.iter().any(|e| e.event_name == "GameEnd"));
            if let Some(r) = s.result.as_mut().filter(|_| !playing) {
                r.sides_swapped = !r.sides_swapped;
                result = Some(r.clone());
            }
        });
        if let Some(r) = result {
            self.save_result(&r);
        }
        self.save_match();
    }

    /// The team names and the series from the last run, and where to save them.
    pub fn load_match(&self, path: PathBuf) {
        if let Ok(json) = std::fs::read_to_string(&path) {
            match serde_json::from_str::<SavedMatch>(&json) {
                Ok(saved) => self.tx.send_modify(|s| {
                    s.teams = saved.teams;
                    s.series = saved.series.checked().unwrap_or_default();
                }),
                Err(e) => log::warn!("ignoring {}: {e}", path.display()),
            }
        }
        *self.match_file.lock().unwrap() = Some(path);
    }

    fn save_match(&self) {
        let Some(path) = self.match_file.lock().unwrap().clone() else {
            return;
        };
        let saved = {
            let s = self.tx.borrow();
            SavedMatch {
                teams: s.teams.clone(),
                series: s.series,
            }
        };
        let written = serde_json::to_vec_pretty(&saved)
            .map_err(|e| e.to_string())
            .and_then(|json| std::fs::write(&path, json).map_err(|e| e.to_string()));
        if let Err(e) = written {
            log::warn!("can't save {}: {e}", path.display());
        }
    }

    /// Poll the game client while tracking is on. Runs for the app's lifetime.
    pub async fn run(&self) {
        let mut tick = tokio::time::interval(POLL_INTERVAL);
        tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            if !self.tx.borrow().tracking {
                continue;
            }
            let result = self.poll().await;
            let mut to_save = None;
            self.tx.send_modify(|s| match result {
                Ok((game, starting)) => {
                    // The result scene's record of this game: a new one when
                    // a game starts (its bans from the draft), as for the
                    // app's own takes.
                    let bans = |t: &draft::DraftTeam| -> Vec<i32> {
                        t.bans.iter().filter_map(|b| b.champion_id).collect()
                    };
                    let bans = s
                        .draft
                        .as_ref()
                        .map(|d| (bans(&d.blue), bans(&d.red)))
                        .unwrap_or_default();
                    if starting || s.result.is_none() {
                        s.result = Some(GameResult::new(bans.clone()));
                    }
                    // The draft stays on screen into the game: bans locked
                    // after the record began (or a draft seen late) still count.
                    if let Some(r) = s.result.as_mut() {
                        r.take_bans(bans);
                    }
                    if let Some(r) = s.result.as_mut() {
                        let new_minute = r.record(
                            game.game_time,
                            &game.roster,
                            &game.scoreboard,
                            &game.dragons,
                            &game.barons,
                            &game.events,
                        );
                        if new_minute {
                            to_save = Some(r.clone());
                        }
                    }
                    if !s.connected {
                        log::info!("connected to game client");
                    }
                    s.connected = true;
                    s.last_error = None;
                    s.game = Some(game);
                }
                Err(e) => {
                    if s.connected || s.last_error.is_none() {
                        log::warn!("game client unavailable: {e}");
                    }
                    s.connected = false;
                    s.last_error = Some(e);
                }
            });
            if let Some(r) = to_save {
                self.save_result(&r);
            }
        }
    }

    /// Poll champion select while tracking is on. Runs for the app's lifetime.
    pub async fn run_draft(&self) {
        let mut tick = tokio::time::interval(DRAFT_POLL_INTERVAL);
        tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            if !self.tx.borrow().tracking {
                continue;
            }
            let mut clear = false;
            let (status, draft) = match self.lcu.champ_select().await {
                Ok(Some(session)) => {
                    self.look_up_names(&session).await;
                    let names = self.draft_names.lock().unwrap().clone();
                    let status = LcuStatus {
                        connected: true,
                        in_champ_select: true,
                        error: None,
                    };
                    (status, Some(draft::compute(&session, &names)))
                }
                Ok(None) => {
                    // Back in the lobby (or nowhere): the waiting screen again.
                    // Loading into the game or in it, the last draft stays.
                    if let Ok(Some(phase)) = self.lcu.gameflow_phase().await {
                        if draft::is_idle_phase(&phase) {
                            clear = true;
                        }
                        match phase.as_str() {
                            "InProgress" => self.save_game_id().await,
                            "ChampSelect" | "GameStart" | "Reconnect" => {}
                            _ => self.fetch_match().await,
                        }
                        if matches!(phase.as_str(), "PreEndOfGame" | "EndOfGame") {
                            self.fetch_end_of_game().await;
                        }
                    }
                    (
                        LcuStatus {
                            connected: true,
                            ..LcuStatus::default()
                        },
                        None,
                    )
                }
                Err(e) => (
                    LcuStatus {
                        error: Some(e.to_string()),
                        ..LcuStatus::default()
                    },
                    None,
                ),
            };
            self.tx.send_if_modified(|s| {
                let mut changed = s.lcu != status;
                if changed {
                    log::info!("LCU: {status:?}");
                }
                s.lcu = status;
                // Outside champion select the last draft stays on screen,
                // until the client is back in the lobby.
                if (draft.is_some() || clear) && s.draft != draft {
                    s.draft = draft;
                    changed = true;
                }
                changed
            });
        }
    }

    /// Fetch the names champion select left empty, once per player.
    async fn look_up_names(&self, session: &crate::repository::lcu::ChampSelectSession) {
        let missing: Vec<u64> = {
            let known = self.draft_names.lock().unwrap();
            draft::missing_names(session)
                .into_iter()
                .filter(|id| !known.contains_key(id))
                .collect()
        };
        for id in missing {
            // Remember failures as empty so they aren't asked for every poll.
            let name = self
                .lcu
                .summoner_name(id)
                .await
                .ok()
                .flatten()
                .unwrap_or_default();
            self.draft_names.lock().unwrap().insert(id, name);
        }
    }

    /// The game now, and whether it is just starting (see below): the
    /// result scene's record starts afresh then too.
    async fn poll(&self) -> Result<(GameView, bool), String> {
        let stats = self.client.game_stats().await.map_err(|e| e.to_string())?;
        let mut events = self.client.event_data().await.map_err(|e| e.to_string())?;
        let mut players = self.client.player_list().await.map_err(|e| e.to_string())?;
        for line in self.champion_names.lock().unwrap().fill(&mut players) {
            if self.champions_logged.lock().unwrap().insert(line.clone()) {
                log::warn!("champion without its internal name: {line}");
            }
        }

        // What the app recorded is cleared only when a game starts: the client
        // comes up (it wasn't before) at the beginning of a game, with its
        // `GameStart`. Nothing else drops it: a rewind (or a moment the client
        // reports another time or player list) only changes what shows.
        let (was_connected, previous_time) = {
            let s = self.tx.borrow();
            (s.connected, s.game.as_ref().map(|g| g.game_time))
        };
        let starting = !was_connected
            && stats.game_time < GAME_START_WINDOW_SECS
            && events
                .game_events
                .iter()
                .any(|e| e.event_name == "GameStart");
        // Worked out once for the game, not on every poll: the game time
        // stops while the game is paused, and the folder must stay the same.
        let started_unknown = self.game_started.lock().unwrap().is_none();
        if starting || !was_connected || started_unknown {
            let started = std::time::SystemTime::now()
                .checked_sub(Duration::from_secs_f64(stats.game_time.max(0.0)));
            if let Some(started) = started {
                log::info!(
                    "replays: this game started at {} ({:.0}s ago)",
                    crate::replay::game_folder(started),
                    stats.game_time
                );
            }
            *self.game_started.lock().unwrap() = started;
        }
        if starting {
            if self.update_timeline(Timeline::clear) {
                log::info!(
                    "own timeline: cleared, a game is starting ({:.1}s)",
                    stats.game_time
                );
            }
            *self.last_recorded.lock().unwrap() = None;
            self.gold.lock().unwrap().clear();
            self.tx.send_modify(|s| {
                s.spectator.pick = None;
                s.spectator.taken_back = 0;
            });
        }
        if let Some(previous) = previous_time.filter(|&t| stats.game_time + 3.0 < t) {
            log::info!(
                "game time went back: {previous:.1}s -> {:.1}s (takes after it hidden, kept)",
                stats.game_time
            );
        }
        events
            .game_events
            .retain(|e| e.event_time <= stats.game_time + EVENT_TIME_SLACK_SECS);
        let own = self.timeline.lock().unwrap().as_of(stats.game_time);

        *self.players.lock().unwrap() = players.clone();
        let own_dragons = own.dragons();
        let rift_element = drake::rift_element(&stats.map_terrain, &own_dragons);
        let dragons = dragons::compute(
            &players,
            &events.game_events,
            &own_dragons,
            rift_element.as_deref(),
        );
        let barons = barons::compute(&players, &events.game_events, &own.barons());
        let buffs = buffs::compute(&barons, &dragons, stats.game_time);

        let mut scoreboard = scoreboard::compute(&players, &events.game_events, &dragons);
        let grubs = own.grubs();
        scoreboard.blue.grubs = Some(grubs.blue);
        scoreboard.red.grubs = Some(grubs.red);
        let heralds = camps::heralds(&players, &events.game_events, &own.heralds());
        if let Some((blue, red)) = heralds {
            scoreboard.blue.heralds = Some(blue);
            scoreboard.red.heralds = Some(red);
        }

        let roster = roster::compute(&players, &self.gold.lock().unwrap());
        scoreboard.blue.gold = team_gold(&roster.blue);
        scoreboard.red.gold = team_gold(&roster.red);

        let view = GameView {
            game_time: stats.game_time,
            next_drake: drake::next_status(&dragons, rift_element),
            next_baron: baron::next_status(
                stats.game_time,
                &barons,
                baron::TopSideTaken {
                    grubs: grubs.total() > 0,
                    herald: heralds.is_some(),
                },
            ),
            scoreboard,
            dragons,
            bases: base::compute(&events.game_events, stats.game_time),
            barons,
            buffs,
            roster,
            events: events.game_events,
        };
        Ok((view, starting))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scoreboard_error_shows_until_the_next_read() {
        let t = tracker("http://localhost");
        t.record_scoreboard(Some(&ScoreboardReading::default()));
        assert_eq!(t.snapshot().ocr.scoreboard_rows, Some(0));
        t.record_scoreboard_error("no OCR".to_string());
        assert_eq!(t.snapshot().ocr.scoreboard_rows, None);
        assert_eq!(t.snapshot().ocr.scoreboard_error.as_deref(), Some("no OCR"));
        t.record_scoreboard(Some(&ScoreboardReading::default()));
        assert_eq!(t.snapshot().ocr.scoreboard_error, None);
    }

    fn tracker(base_url: &str) -> Tracker {
        Tracker::new(
            LiveClient::new(base_url.to_string()).unwrap(),
            LcuClient::new().unwrap(),
        )
    }

    #[test]
    fn the_series_is_kept_and_follows_the_teams_across_sides() {
        let file = std::env::temp_dir().join(format!("match-test-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let t = tracker("http://localhost");
        t.load_match(file.clone());
        assert_eq!(t.snapshot().series, Series::default());
        t.set_teams(Teams {
            blue: "A".to_string(),
            red: "B".to_string(),
        });
        let series = |best_of, blue, red| Series { best_of, blue, red };
        assert!(t.set_series(series(4, 0, 0)).is_err());
        t.set_series(series(5, 3, 1)).unwrap();
        // A shorter series can't have been won three times.
        t.set_series(series(3, 3, 1)).unwrap();
        assert_eq!(t.snapshot().series, series(3, 2, 1));

        // Between games: the game that is over keeps its sides.
        t.tx.send_modify(|s| s.result = Some(GameResult::new(Default::default())));
        t.swap_sides();
        let s = t.snapshot();
        assert_eq!((s.teams.blue.as_str(), s.teams.red.as_str()), ("B", "A"));
        assert_eq!(s.series, series(3, 1, 2));
        assert!(s.result.unwrap().sides_swapped);

        let again = tracker("http://localhost");
        again.load_match(file.clone());
        assert_eq!(again.snapshot().teams.blue, "B");
        assert_eq!(again.snapshot().series, series(3, 1, 2));

        t.swap_sides();
        assert!(!t.snapshot().result.unwrap().sides_swapped);
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn team_gold_needs_every_players_total() {
        let players: Vec<Player> = serde_json::from_str(
            r#"[{"team": "ORDER", "championName": "A", "totalGold": 1000},
                {"team": "ORDER", "championName": "B", "totalGold": 2500},
                {"team": "CHAOS", "championName": "C", "totalGold": 3000},
                {"team": "CHAOS", "championName": "D"}]"#,
        )
        .unwrap();
        let roster = roster::compute(&players, &GoldBook::default());
        assert_eq!(team_gold(&roster.blue), Some(3500));
        assert_eq!(team_gold(&roster.red), None);
        assert_eq!(team_gold(&[]), None);
    }

    #[test]
    fn overlay_background_accepts_only_hex_colours() {
        let tracker = tracker("http://127.0.0.1:9/liveclientdata");
        assert_eq!(
            tracker.snapshot().overlay_background,
            DEFAULT_OVERLAY_BACKGROUND
        );
        assert!(tracker.set_overlay_background("#2A2B30").is_ok());
        assert_eq!(tracker.snapshot().overlay_background, "#2a2b30");
        for bad in ["red", "#12345", "#12345g", "url(x)", ""] {
            assert!(tracker.set_overlay_background(bad).is_err(), "{bad}");
        }
        assert_eq!(tracker.snapshot().overlay_background, "#2a2b30");
    }

    #[test]
    fn notifies_subscribers_only_on_real_changes() {
        let tracker = tracker("http://127.0.0.1:9/liveclientdata");
        let mut rx = tracker.subscribe();
        tracker.set_tracking(false);
        assert!(!rx.has_changed().unwrap());
        tracker.set_tracking(true);
        assert!(rx.has_changed().unwrap());
        assert!(rx.borrow_and_update().tracking);
    }

    /// Needs `yarn mock` running; run with `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn polls_mock_server_while_tracking() {
        let tracker = Arc::new(tracker("http://localhost:3999/liveclientdata"));
        tauri::async_runtime::block_on(async {
            let poller = tracker.clone();
            tauri::async_runtime::spawn(async move { poller.run().await });
            let mut rx = tracker.subscribe();
            tracker.set_tracking(true);
            let state = tokio::time::timeout(Duration::from_secs(5), rx.wait_for(|s| s.connected))
                .await
                .expect("did not connect to mock server")
                .unwrap()
                .clone();
            assert!(state.game.is_some_and(|g| !g.events.is_empty()));
        });
    }

    #[test]
    fn the_champions_status_shows_blue_first_and_not_on_the_clean_screen() {
        let t = tracker("http://localhost");
        let player = |team: &str, position: &str, name: &str| Player {
            team: team.to_string(),
            position: position.to_string(),
            riot_id_game_name: name.to_string(),
            ..Player::default()
        };
        *t.players.lock().unwrap() = vec![
            player("CHAOS", "TOP", "r1"),
            player("ORDER", "JUNGLE", "b2"),
            player("ORDER", "TOP", "b1"),
        ];
        assert_eq!(t.status_name(0), None);
        t.tx.send_modify(|s| {
            s.tracking = true;
            s.connected = true;
            s.spectator.cycle_status = true;
        });
        let names: Vec<_> = (0..4).filter_map(|i| t.status_name(i)).collect();
        assert_eq!(names, ["b1", "b2", "r1", "b1"]);
        t.tx.send_modify(|s| s.spectator.clean_wanted = true);
        assert_eq!(t.status_name(0), None);
    }

    #[test]
    fn a_champion_stays_selected_without_the_camera_until_off() {
        use axum::{routing::get, Json, Router};
        tauri::async_runtime::block_on(async {
            let (sent, mut got) = tokio::sync::mpsc::unbounded_channel();
            // The game: b1 is read once, then its auto camera selects r1.
            let selected = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
            let read = selected.clone();
            let router = Router::new().route(
                "/replay/render",
                get(move || async move {
                    let name = std::mem::replace(&mut *read.lock().unwrap(), "r1".to_string());
                    Json(serde_json::json!({ "selectionName": name }))
                })
                .post(move |Json(change): Json<serde_json::Value>| async move {
                    *selected.lock().unwrap() =
                        change["selectionName"].as_str().unwrap().to_string();
                    sent.send(change.clone()).unwrap();
                    Json(change)
                }),
            );
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let url = format!("http://{}/liveclientdata", listener.local_addr().unwrap());
            tauri::async_runtime::spawn(async move { axum::serve(listener, router).await });
            let t = std::sync::Arc::new(tracker(&url));
            *t.players.lock().unwrap() = vec![Player {
                team: "ORDER".to_string(),
                riot_id_game_name: "b1".to_string(),
                ..Player::default()
            }];
            t.tx.send_modify(|s| {
                s.tracking = true;
                s.connected = true;
            });
            let cycle = t.clone();
            tauri::async_runtime::spawn(async move { cycle.run_status_cycle().await });
            t.set_cycle_status(true).await.unwrap();
            let wait = Duration::from_secs(5);
            // Selected, and again after the auto camera took it, well before
            // the next champion's turn.
            for _ in 0..2 {
                let change = tokio::time::timeout(wait, got.recv()).await.unwrap();
                assert_eq!(
                    change.unwrap(),
                    serde_json::json!({ "selectionName": "b1", "cameraAttached": false })
                );
            }
            t.set_cycle_status(false).await.unwrap();
            tokio::time::sleep(STATUS_CHECK * 3).await;
            let mut last = None;
            while let Ok(change) = got.try_recv() {
                last = Some(change);
            }
            assert_eq!(last.unwrap()["selectionName"], "");
        });
    }

    #[test]
    fn a_picked_champion_stays_selected_until_let_go() {
        use axum::{routing::get, Json, Router};
        use serde_json::json;
        tauri::async_runtime::block_on(async {
            let (sent, mut got) = tokio::sync::mpsc::unbounded_channel();
            // The game: a selection is read once, then its auto camera takes it.
            let selected = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
            let read = selected.clone();
            let router = Router::new().route(
                "/replay/render",
                get(move || async move {
                    let name = std::mem::take(&mut *read.lock().unwrap());
                    Json(json!({ "selectionName": name }))
                })
                .post(move |Json(change): Json<serde_json::Value>| async move {
                    *selected.lock().unwrap() =
                        change["selectionName"].as_str().unwrap().to_string();
                    sent.send(change.clone()).unwrap();
                    Json(change)
                }),
            );
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let url = format!("http://{}/liveclientdata", listener.local_addr().unwrap());
            tauri::async_runtime::spawn(async move { axum::serve(listener, router).await });
            let t = std::sync::Arc::new(tracker(&url));
            // The same champion on both teams.
            let player = |team: &str, name: &str| Player {
                team: team.to_string(),
                champion_name: "Ahri".to_string(),
                riot_id_game_name: name.to_string(),
                riot_id: format!("{name}#1"),
                ..Player::default()
            };
            *t.players.lock().unwrap() = vec![player("ORDER", "b1"), player("CHAOS", "r1")];
            t.tx.send_modify(|s| {
                s.tracking = true;
                s.connected = true;
            });
            let cycle = t.clone();
            tauri::async_runtime::spawn(async move { cycle.run_status_cycle().await });
            let pick = |champion: &str, camera: bool| {
                Some(Pick {
                    side: TeamSide::Red,
                    champion: champion.to_string(),
                    camera,
                })
            };
            assert!(t.set_pick(pick("Zac", true)).await.is_err());
            let wait = Duration::from_secs(5);
            for camera in [true, false] {
                t.set_pick(pick("Ahri", camera)).await.unwrap();
                let want = spectator::select_pick(
                    "r1",
                    &pick("Ahri", camera).unwrap(),
                    spectator::NORMAL_FOV,
                );
                // Sent, and again after the auto camera took it.
                let mut times = 0;
                while times < 2 {
                    let change = tokio::time::timeout(wait, got.recv()).await.unwrap();
                    times += usize::from(change.unwrap() == want);
                }
            }
            assert!(t.snapshot().spectator.taken_back > 0);
            t.set_pick(None).await.unwrap();
            assert_eq!(t.snapshot().spectator.taken_back, 0);
            tokio::time::sleep(STATUS_CHECK * 4).await;
            let mut last = None;
            while let Ok(change) = got.try_recv() {
                last = Some(change);
            }
            assert_eq!(last.unwrap(), spectator::release_pick());
            assert_eq!(t.snapshot().spectator.pick, None);
        });
    }

    /// The game of the camera tests: what it shows, its champions' places,
    /// and the names it was told to select.
    #[derive(Default)]
    struct CameraGame {
        selection: String,
        camera_x: f64,
        positions: bool,
        sent: Vec<String>,
    }

    /// Follows the camera from Ahri (x 1000) to Zac (x 9000), where the cut
    /// leaves `after_cut` selected: the names selected, and how each was found.
    fn followed(after_cut: &str, positions: bool) -> (Vec<String>, Option<TargetSource>) {
        use axum::{http::StatusCode, routing::get, Json, Router};
        use serde_json::json;
        type Game = std::sync::Arc<std::sync::Mutex<CameraGame>>;
        tauri::async_runtime::block_on(async {
            let game = Game::default();
            *game.lock().unwrap() = CameraGame {
                camera_x: 1000.0,
                positions,
                ..CameraGame::default()
            };
            let (read, write, heroes) = (game.clone(), game.clone(), game.clone());
            let router = Router::new()
                .route(
                    "/replay/render",
                    get(move || async move {
                        let g = read.lock().unwrap();
                        Json(json!({
                            "selectionName": g.selection,
                            "cameraPosition": { "x": g.camera_x, "y": 1900.0, "z": 0.0 },
                            "cameraRotation": { "x": 0.0, "y": 56.0, "z": 0.0 },
                        }))
                    })
                    .post(move |Json(change): Json<serde_json::Value>| async move {
                        let name = change["selectionName"].as_str().unwrap().to_string();
                        let mut g = write.lock().unwrap();
                        g.selection = name.clone();
                        g.sent.push(name);
                        Json(change)
                    }),
                )
                .route(
                    "/replay/objects",
                    get(move || async move {
                        let hero = |name: &str, x: f64| json!({ "characterName": name, "position": { "x": x, "y": 0.0, "z": 1280.0 } });
                        let found = heroes.lock().unwrap().positions;
                        let status = if found { StatusCode::OK } else { StatusCode::NOT_FOUND };
                        (status, Json(json!({ "objects": [hero("Ahri", 1000.0), hero("Zac", 9000.0)] })))
                    }),
                );
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let url = format!("http://{}/liveclientdata", listener.local_addr().unwrap());
            tauri::async_runtime::spawn(async move { axum::serve(listener, router).await });
            let t = tracker(&url);
            let player = |champion: &str, name: &str| Player {
                team: "ORDER".to_string(),
                champion_name: champion.to_string(),
                raw_champion_name: format!("game_character_displayname_{champion}"),
                riot_id_game_name: name.to_string(),
                ..Player::default()
            };
            *t.players.lock().unwrap() = vec![player("Ahri", "p1"), player("Zac", "p2")];
            t.tx.send_modify(|s| {
                s.tracking = true;
                s.connected = true;
                s.spectator.cycle_status = true;
            });
            t.set_status_mode(StatusMode::Camera);
            let mut follow = Follow::default();
            for _ in 0..3 {
                t.follow_camera(&mut follow).await;
            }
            {
                let mut g = game.lock().unwrap();
                g.selection = after_cut.to_string();
                g.camera_x = 9000.0;
            }
            for _ in 0..3 {
                t.follow_camera(&mut follow).await;
            }
            let sent = game.lock().unwrap().sent.clone();
            let source = t.snapshot().spectator.target_source;
            (sent, source)
        })
    }

    #[test]
    fn the_status_follows_the_camera() {
        // By position: each is selected once, not again and again.
        let (sent, source) = followed("", true);
        assert_eq!(sent, ["p1", "p2"]);
        assert_eq!(source, Some(TargetSource::Position));
        // By the name the game gives after the cut, positions or not.
        let (sent, source) = followed("Zac", false);
        assert_eq!(sent, ["", "p2"]);
        assert_eq!(source, Some(TargetSource::Selection));
        // Neither: nobody is guessed.
        assert_eq!(followed("", false), (vec![], None));
    }

    /// A Japanese client whose player list lacks some internal names, as in
    /// the game whose images were missing.
    #[test]
    fn players_without_an_internal_name_still_get_their_images() {
        use axum::{routing::get, Router};
        const PLAYERS: &str = r#"[
            {"team":"ORDER","championName":"エイトロックス","rawChampionName":"","skinID":7},
            {"team":"CHAOS","championName":"セラフィーン","rawChampionName":"","skinID":75},
            {"team":"CHAOS","championName":"カ・サンテ","rawChampionName":"game_character_displayname_KSante"}]"#;
        tauri::async_runtime::block_on(async {
            let router = Router::new()
                .route(
                    "/gamestats",
                    get(|| async {
                        r#"{"gameMode":"CLASSIC","gameTime":100.0,"mapTerrain":"Default"}"#
                    }),
                )
                .route("/eventdata", get(|| async { r#"{"Events":[]}"# }))
                .route("/playerlist", get(|| async { PLAYERS }));
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let tracker = tracker(&format!("http://{}", listener.local_addr().unwrap()));
            tauri::async_runtime::spawn(async move { axum::serve(listener, router).await });
            tracker
                .add_champion_names(crate::usecase::champions::tests::JA)
                .unwrap();
            let (game, _) = tracker.poll().await.unwrap();
            assert_eq!(game.roster.blue[0].champion_key, "Aatrox");
            let red: Vec<_> = game
                .roster
                .red
                .iter()
                .map(|p| p.champion_key.as_str())
                .collect();
            assert_eq!(red, ["Seraphine", "KSante"]);
        });
    }
}
