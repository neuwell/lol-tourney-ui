//! The single source of truth for what the Control Panel and the viewer show.
//!
//! One background task polls the game client and publishes a [`ViewState`]
//! snapshot through a `watch` channel; every consumer (Tauri windows, viewer
//! WebSocket clients) subscribes to that channel instead of polling itself.

use std::collections::HashMap;
use std::time::Duration;

#[cfg(test)]
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tokio::sync::watch;
use tokio::time::MissedTickBehavior;

use crate::ocr::{Announcement, Language, Objective, OcrStatus};
use crate::repository::lcu::LcuClient;
use crate::repository::{game_events::GameEvent, players::Player, LiveClient};
use crate::usecase::barons::{self, BaronTake};
use crate::usecase::buffs;
use crate::usecase::camps::{self, CampTake, GrubCounts};
use crate::usecase::draft::{self, Draft};
use crate::usecase::dragons::{self, ManualDragon};
use crate::usecase::gold::{GoldBook, ScoreboardReading};
use crate::usecase::side::TeamSide;
use crate::usecase::{baron, base, drake, roster, scoreboard};

const POLL_INTERVAL: Duration = Duration::from_secs(1);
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

impl Default for Teams {
    fn default() -> Self {
        Self {
            blue: "Blue".to_string(),
            red: "Red".to_string(),
        }
    }
}

pub struct Tracker {
    client: LiveClient,
    lcu: LcuClient,
    /// Riot IDs looked up for players champion select doesn't name, by summoner id.
    draft_names: std::sync::Mutex<HashMap<u64, String>>,
    tx: watch::Sender<ViewState>,
    /// Dragon takes entered in the Control Panel (used when no DragonKill events arrive).
    manual_dragons: std::sync::Mutex<Vec<ManualDragon>>,
    /// Baron takes entered in the Control Panel (used when no BaronKill events arrive).
    manual_barons: std::sync::Mutex<Vec<BaronTake>>,
    /// Voidgrubs per team: from the announcement banner, or set in the Control Panel.
    grubs: std::sync::Mutex<GrubCounts>,
    /// The counts before the last voidgrub banner, to undo it.
    grubs_before_banner: std::sync::Mutex<GrubCounts>,
    /// Rift Herald takes read from the announcement banner.
    heralds: std::sync::Mutex<Vec<CampTake>>,
    /// The last announcement recorded from the banner, so it can be undone.
    last_recorded: std::sync::Mutex<Option<(Objective, f64)>>,
    /// Total and shutdown gold read from the spectator scoreboard.
    gold: std::sync::Mutex<GoldBook>,
    /// The latest player list, to match scoreboard rows to players.
    players: std::sync::Mutex<Vec<Player>>,
}

/// A team's gold: the sum of its players' totals, once every one of them is known.
fn team_gold(team: &[roster::PlayerView]) -> Option<u32> {
    if team.is_empty() {
        return None;
    }
    team.iter().map(|p| p.total_gold).sum()
}

/// A game clock this far behind the last one means a new game has started.
const NEW_GAME_REWIND_SECS: f64 = 30.0;

impl Tracker {
    pub fn new(client: LiveClient, lcu: LcuClient) -> Self {
        Self {
            client,
            lcu,
            draft_names: Default::default(),
            manual_dragons: Default::default(),
            manual_barons: Default::default(),
            grubs: Default::default(),
            grubs_before_banner: Default::default(),
            heralds: Default::default(),
            last_recorded: Default::default(),
            gold: Default::default(),
            players: Default::default(),
            tx: watch::Sender::new(ViewState {
                show_player_stats: true,
                overlay_background: DEFAULT_OVERLAY_BACKGROUND.to_string(),
                ocr: OcrStatus {
                    state: "off".to_string(),
                    ..OcrStatus::default()
                },
                ..ViewState::default()
            }),
        }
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

    /// Record that `side` took a dragon now (the current game time).
    pub fn add_manual_dragon(&self, side: TeamSide) -> Result<(), String> {
        let time = self
            .tx
            .borrow()
            .game
            .as_ref()
            .map(|g| g.game_time)
            .ok_or("no game in progress")?;
        self.manual_dragons.lock().unwrap().push(ManualDragon {
            side,
            time,
            element: None,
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
        match &announcement.objective {
            Objective::Dragon(element) => self.manual_dragons.lock().unwrap().push(ManualDragon {
                side,
                time,
                element: Some(element.clone()),
            }),
            Objective::Elder => self.manual_dragons.lock().unwrap().push(ManualDragon {
                side,
                time,
                element: Some("Elder".to_string()),
            }),
            Objective::Baron => self
                .manual_barons
                .lock()
                .unwrap()
                .push(BaronTake { side, time }),
            Objective::Voidgrubs => {
                let mut grubs = self.grubs.lock().unwrap();
                *self.grubs_before_banner.lock().unwrap() = *grubs;
                *grubs = grubs.after_banner(side);
            }
            Objective::RiftHerald => self.heralds.lock().unwrap().push(CampTake { side, time }),
        }
        *self.last_recorded.lock().unwrap() = Some((announcement.objective.clone(), time));
        self.tx
            .send_modify(|s| s.ocr.last_announcement = Some(announcement.clone()));
        Ok(())
    }

    /// Takes back the last announcement recorded from the banner (a misread).
    pub fn undo_last_announcement(&self) {
        let Some((objective, time)) = self.last_recorded.lock().unwrap().take() else {
            return;
        };
        let remove_at = |times: Vec<f64>| times.iter().rposition(|t| *t == time);
        match objective {
            Objective::Dragon(_) | Objective::Elder => {
                let mut list = self.manual_dragons.lock().unwrap();
                if let Some(i) = remove_at(list.iter().map(|d| d.time).collect()) {
                    list.remove(i);
                }
            }
            Objective::Baron => {
                let mut list = self.manual_barons.lock().unwrap();
                if let Some(i) = remove_at(list.iter().map(|b| b.time).collect()) {
                    list.remove(i);
                }
            }
            Objective::Voidgrubs => {
                *self.grubs.lock().unwrap() = *self.grubs_before_banner.lock().unwrap();
            }
            Objective::RiftHerald => {
                let mut list = self.heralds.lock().unwrap();
                if let Some(i) = remove_at(list.iter().map(|c| c.time).collect()) {
                    list.remove(i);
                }
            }
        }
        self.tx.send_modify(|s| s.ocr.last_announcement = None);
    }

    /// Set a team's voidgrubs by hand (both teams add up to at most 3).
    pub fn set_grubs(&self, side: TeamSide, count: u32) {
        let mut grubs = self.grubs.lock().unwrap();
        *grubs = grubs.with(side, count);
        let counts = *grubs;
        drop(grubs);
        // Show it right away rather than at the next poll.
        self.tx.send_modify(|s| {
            if let Some(game) = s.game.as_mut() {
                game.scoreboard.blue.grubs = Some(counts.blue);
                game.scoreboard.red.grubs = Some(counts.red);
            }
        });
    }

    /// Remove the most recent manual entry (for a mis-click).
    pub fn undo_manual_dragon(&self) {
        let mut manual = self.manual_dragons.lock().unwrap();
        if let Some(i) = manual
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.time.total_cmp(&b.1.time))
            .map(|(i, _)| i)
        {
            manual.remove(i);
        }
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
        self.manual_barons
            .lock()
            .unwrap()
            .push(BaronTake { side, time });
        Ok(())
    }

    /// Remove the most recent manual Baron entry (for a mis-click).
    pub fn undo_manual_baron(&self) {
        let mut manual = self.manual_barons.lock().unwrap();
        if let Some(i) = manual
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.time.total_cmp(&b.1.time))
            .map(|(i, _)| i)
        {
            manual.remove(i);
        }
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
            let changed = s.ocr.scoreboard_rows != rows;
            s.ocr.scoreboard_rows = rows;
            changed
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
            self.tx.send_modify(|s| match result {
                Ok(game) => {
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
                Ok(None) => (
                    LcuStatus {
                        connected: true,
                        ..LcuStatus::default()
                    },
                    None,
                ),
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
                // Outside champion select the last draft stays on screen.
                if draft.is_some() && s.draft != draft {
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

    async fn poll(&self) -> Result<GameView, String> {
        let stats = self.client.game_stats().await.map_err(|e| e.to_string())?;
        let events = self.client.event_data().await.map_err(|e| e.to_string())?;
        let players = self.client.player_list().await.map_err(|e| e.to_string())?;

        // Manual dragon entries belong to one game: drop them when a new one starts.
        let previous_time = self.tx.borrow().game.as_ref().map(|g| g.game_time);
        if previous_time.is_some_and(|t| stats.game_time + NEW_GAME_REWIND_SECS < t) {
            self.manual_dragons.lock().unwrap().clear();
            self.manual_barons.lock().unwrap().clear();
            *self.grubs.lock().unwrap() = GrubCounts::default();
            *self.grubs_before_banner.lock().unwrap() = GrubCounts::default();
            self.heralds.lock().unwrap().clear();
            *self.last_recorded.lock().unwrap() = None;
            self.gold.lock().unwrap().clear();
        }
        *self.players.lock().unwrap() = players.clone();
        let manual = self.manual_dragons.lock().unwrap().clone();
        let rift_element = drake::rift_element(&stats.map_terrain, &manual);
        let dragons = dragons::compute(
            &players,
            &events.game_events,
            &manual,
            rift_element.as_deref(),
        );
        let manual_barons = self.manual_barons.lock().unwrap().clone();
        let barons = barons::compute(&players, &events.game_events, &manual_barons);
        let buffs = buffs::compute(&barons, &dragons, stats.game_time);

        let mut scoreboard = scoreboard::compute(&players, &events.game_events, &dragons);
        let grubs = *self.grubs.lock().unwrap();
        scoreboard.blue.grubs = Some(grubs.blue);
        scoreboard.red.grubs = Some(grubs.red);
        if let Some((blue, red)) = camps::heralds(&self.heralds.lock().unwrap()) {
            scoreboard.blue.heralds = Some(blue);
            scoreboard.red.heralds = Some(red);
        }

        let roster = roster::compute(&players, &self.gold.lock().unwrap());
        scoreboard.blue.gold = team_gold(&roster.blue);
        scoreboard.red.gold = team_gold(&roster.red);

        Ok(GameView {
            game_time: stats.game_time,
            next_drake: drake::next_status(&dragons, rift_element),
            next_baron: baron::next_status(
                stats.game_time,
                &barons,
                baron::TopSideTaken {
                    grubs: grubs.total() > 0,
                    herald: !self.heralds.lock().unwrap().is_empty(),
                },
            ),
            scoreboard,
            dragons,
            bases: base::compute(&events.game_events, stats.game_time),
            barons,
            buffs,
            roster,
            events: events.game_events,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tracker(base_url: &str) -> Tracker {
        Tracker::new(
            LiveClient::new(base_url.to_string()).unwrap(),
            LcuClient::new().unwrap(),
        )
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
}
