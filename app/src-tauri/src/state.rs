//! The single source of truth for what the Control Panel and the viewer show.
//!
//! One background task polls the game client and publishes a [`ViewState`]
//! snapshot through a `watch` channel; every consumer (Tauri windows, viewer
//! WebSocket clients) subscribes to that channel instead of polling itself.

use std::time::Duration;

#[cfg(test)]
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tokio::sync::watch;
use tokio::time::MissedTickBehavior;

use crate::repository::{game_events::GameEvent, LiveClient};
use crate::usecase::{baron, drake, roster, scoreboard};

const POLL_INTERVAL: Duration = Duration::from_secs(1);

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
    tx: watch::Sender<ViewState>,
}

impl Tracker {
    pub fn new(client: LiveClient) -> Self {
        Self {
            client,
            tx: watch::Sender::new(ViewState {
                show_player_stats: true,
                overlay_background: DEFAULT_OVERLAY_BACKGROUND.to_string(),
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

    async fn poll(&self) -> Result<GameView, String> {
        let stats = self.client.game_stats().await.map_err(|e| e.to_string())?;
        let events = self.client.event_data().await.map_err(|e| e.to_string())?;
        let players = self.client.player_list().await.map_err(|e| e.to_string())?;
        Ok(GameView {
            game_time: stats.game_time,
            next_drake: drake::next_status(&events.game_events, &stats.map_terrain),
            next_baron: baron::next_status(stats.game_time, &events.game_events),
            scoreboard: scoreboard::compute(&players, &events.game_events),
            roster: roster::compute(&players),
            events: events.game_events,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tracker(base_url: &str) -> Tracker {
        Tracker::new(LiveClient::new(base_url.to_string()).unwrap())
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
