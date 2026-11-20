//! What the app itself saw happen in a game, as opposed to what the game
//! client's API reports: objectives read from the announcement banner (OCR)
//! and entered in the Control Panel, each at the game time it was recorded.
//!
//! - It belongs to one game, told apart by its players and champions
//!   ([`game_key`]), and is cleared only when a different game starts.
//! - A spectator or replay can be rewound: then whatever was recorded after
//!   the time rewound to is dropped. Played forward again, those objectives
//!   are read again as they happen.
//! - It is saved to a file (by the caller) so it survives restarting the app
//!   mid-game.
//!
//! The API's own events are merged in by the usecases (`dragons`, `barons`,
//! `camps`): a take recorded here that is near an API event of the same kind
//! and team is the same take, and the API's wins.

use serde::{Deserialize, Serialize};

use super::{
    barons::BaronTake,
    camps::{CampTake, GrubCounts},
    dragons::ManualDragon,
    side::TeamSide,
};
use crate::repository::players::Player;

/// A take recorded here and an API event of the same kind and team this close
/// in game time (seconds) are the same take. The banner shows a few seconds
/// after the kill; the same objective never comes back this soon.
pub const SAME_TAKE_WINDOW_SECS: f64 = 30.0;

/// The game time the client reports can step back a little without a rewind
/// (a spectator or replay catching up): only a step back further than this
/// drops what was recorded after it.
pub const REWIND_SLACK_SECS: f64 = 3.0;

/// Whether a take at `time` by `side` is one of the API's `takes`.
pub fn reported_by_api(side: TeamSide, time: f64, api: &[(TeamSide, f64)]) -> bool {
    api.iter()
        .any(|&(s, t)| s == side && (time - t).abs() <= SAME_TAKE_WINDOW_SECS)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum OwnEvent {
    /// `element`: from the banner (`Elder` included); `None` from the Control Panel.
    Dragon {
        side: TeamSide,
        time: f64,
        element: Option<String>,
    },
    Baron {
        side: TeamSide,
        time: f64,
    },
    Herald {
        side: TeamSide,
        time: f64,
    },
    /// The voidgrubs banner: the team gets every grub not counted for the other.
    GrubsBanner {
        side: TeamSide,
        time: f64,
    },
    /// A team's voidgrubs set by hand.
    GrubsSet {
        side: TeamSide,
        count: u32,
        time: f64,
    },
}

impl OwnEvent {
    pub fn time(&self) -> f64 {
        match self {
            OwnEvent::Dragon { time, .. }
            | OwnEvent::Baron { time, .. }
            | OwnEvent::Herald { time, .. }
            | OwnEvent::GrubsBanner { time, .. }
            | OwnEvent::GrubsSet { time, .. } => *time,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Timeline {
    /// The game these belong to ([`game_key`]); empty before any.
    pub game: String,
    /// Oldest first.
    pub events: Vec<OwnEvent>,
}

impl Timeline {
    /// Switches to `game`, clearing everything if it is a different one.
    /// Returns whether it was cleared.
    /// A player list that lacks some of the current game's players (still
    /// loading, or someone reconnecting) is the same game, not a new one.
    pub fn enter_game(&mut self, game: &str) -> bool {
        if game.is_empty() || self.game == game {
            return false;
        }
        let current: Vec<&str> = self.game.split(';').collect();
        if game.split(';').all(|entry| current.contains(&entry)) {
            return false;
        }
        self.game = game.to_string();
        self.events.clear();
        true
    }

    /// Adds an event, keeping the timeline in time order.
    pub fn push(&mut self, event: OwnEvent) {
        let at = self.events.partition_point(|e| e.time() <= event.time());
        self.events.insert(at, event);
    }

    /// The game was rewound to `time`: drops what was recorded after it.
    /// Returns whether anything was dropped.
    pub fn rewind_to(&mut self, time: f64) -> bool {
        let before = self.events.len();
        self.events.retain(|e| e.time() <= time + REWIND_SLACK_SECS);
        self.events.len() != before
    }

    /// Removes the latest event `matches` accepts. Returns whether one was.
    pub fn remove_last(&mut self, matches: impl Fn(&OwnEvent) -> bool) -> bool {
        match self.events.iter().rposition(matches) {
            Some(i) => {
                self.events.remove(i);
                true
            }
            None => false,
        }
    }

    pub fn dragons(&self) -> Vec<ManualDragon> {
        self.events
            .iter()
            .filter_map(|e| match e {
                OwnEvent::Dragon {
                    side,
                    time,
                    element,
                } => Some(ManualDragon {
                    side: *side,
                    time: *time,
                    element: element.clone(),
                }),
                _ => None,
            })
            .collect()
    }

    pub fn barons(&self) -> Vec<BaronTake> {
        self.events
            .iter()
            .filter_map(|e| match *e {
                OwnEvent::Baron { side, time } => Some(BaronTake { side, time }),
                _ => None,
            })
            .collect()
    }

    pub fn heralds(&self) -> Vec<CampTake> {
        self.events
            .iter()
            .filter_map(|e| match *e {
                OwnEvent::Herald { side, time } => Some(CampTake { side, time }),
                _ => None,
            })
            .collect()
    }

    /// Voidgrubs per team: every banner and hand count, in order.
    pub fn grubs(&self) -> GrubCounts {
        self.events
            .iter()
            .fold(GrubCounts::default(), |grubs, e| match *e {
                OwnEvent::GrubsBanner { side, .. } => grubs.after_banner(side),
                OwnEvent::GrubsSet { side, count, .. } => grubs.with(side, count),
                _ => grubs,
            })
    }
}

/// Tells one game from another: the champions on each team. Player names
/// are left out: a spectator or replay may fill them in (or hide them) partway
/// through. Empty while the player list is.
pub fn game_key(players: &[Player]) -> String {
    let mut entries: Vec<String> = players
        .iter()
        .map(|p| {
            let champion = if p.raw_champion_name.is_empty() {
                &p.champion_name
            } else {
                &p.raw_champion_name
            };
            format!("{}|{champion}", p.team)
        })
        .collect();
    entries.sort();
    entries.join(";")
}

#[cfg(test)]
mod tests {
    use super::*;
    use TeamSide::{Blue, Red};

    fn dragon(side: TeamSide, time: f64) -> OwnEvent {
        OwnEvent::Dragon {
            side,
            time,
            element: None,
        }
    }

    #[test]
    fn keeps_time_order_and_drops_what_came_after_a_rewind() {
        let mut t = Timeline::default();
        t.push(dragon(Blue, 600.0));
        t.push(OwnEvent::Baron {
            side: Red,
            time: 1500.0,
        });
        t.push(dragon(Red, 300.0));
        assert_eq!(
            t.events.iter().map(OwnEvent::time).collect::<Vec<_>>(),
            [300.0, 600.0, 1500.0]
        );
        // Rewound to 10:00: the take at 10:00 stays, the Baron at 25:00 goes.
        assert!(t.rewind_to(600.0));
        assert_eq!(t.dragons().len(), 2);
        assert!(t.barons().is_empty());
        assert!(!t.rewind_to(900.0));
    }

    #[test]
    fn grubs_replay_banners_and_hand_counts_in_order() {
        let mut t = Timeline::default();
        t.push(OwnEvent::GrubsSet {
            side: Blue,
            count: 1,
            time: 330.0,
        });
        t.push(OwnEvent::GrubsBanner {
            side: Red,
            time: 360.0,
        });
        assert_eq!(t.grubs(), GrubCounts { blue: 1, red: 2 });
        t.rewind_to(340.0);
        assert_eq!(t.grubs(), GrubCounts { blue: 1, red: 0 });
    }

    #[test]
    fn clears_only_for_a_different_game() {
        let mut t = Timeline::default();
        assert!(t.enter_game("a"));
        t.push(dragon(Blue, 600.0));
        assert!(!t.enter_game("a"));
        assert!(!t.enter_game(""), "an empty player list is no game");
        assert_eq!(t.events.len(), 1);
        assert!(t.enter_game("b"));
        assert!(t.events.is_empty());
    }

    #[test]
    fn a_partial_player_list_is_the_same_game() {
        let mut t = Timeline::default();
        t.enter_game("CHAOS|Zed;ORDER|Ahri");
        t.push(dragon(Blue, 600.0));
        assert!(!t.enter_game("ORDER|Ahri"));
        assert!(!t.enter_game("CHAOS|Zed;ORDER|Ahri"));
        assert_eq!(t.events.len(), 1);
        assert!(t.enter_game("CHAOS|Zed;ORDER|Lux"));
    }

    #[test]
    fn a_small_step_back_in_game_time_is_no_rewind() {
        let mut t = Timeline::default();
        t.push(dragon(Blue, 600.0));
        assert!(!t.rewind_to(598.5));
        assert!(t.rewind_to(590.0));
    }

    #[test]
    fn removes_the_latest_match() {
        let mut t = Timeline::default();
        t.push(dragon(Blue, 300.0));
        t.push(dragon(Red, 600.0));
        t.push(OwnEvent::Baron {
            side: Blue,
            time: 1300.0,
        });
        assert!(t.remove_last(|e| matches!(e, OwnEvent::Dragon { .. })));
        assert_eq!(t.dragons()[0].side, Blue);
        assert_eq!(t.events.len(), 2);
    }

    #[test]
    fn saves_and_loads() {
        let mut t = Timeline::default();
        t.enter_game("a");
        t.push(OwnEvent::Dragon {
            side: Red,
            time: 312.5,
            element: Some("Hextech".to_string()),
        });
        t.push(OwnEvent::GrubsSet {
            side: Blue,
            count: 2,
            time: 400.0,
        });
        let json = serde_json::to_string(&t).unwrap();
        assert_eq!(serde_json::from_str::<Timeline>(&json).unwrap(), t);
    }

    #[test]
    fn game_key_ignores_order_and_names_and_tells_champions_apart() {
        let p = |team: &str, name: &str, champion: &str| Player {
            team: team.to_string(),
            riot_id: name.to_string(),
            raw_champion_name: champion.to_string(),
            ..Player::default()
        };
        let a = [p("ORDER", "x#1", "Ahri"), p("CHAOS", "y#1", "Zed")];
        let renamed = [p("ORDER", "", "Ahri"), p("CHAOS", "y#1", "Zed")];
        let b = [p("CHAOS", "y#1", "Zed"), p("ORDER", "x#1", "Ahri")];
        let c = [p("ORDER", "x#1", "Lux"), p("CHAOS", "y#1", "Zed")];
        assert_eq!(game_key(&a), game_key(&b));
        assert_ne!(game_key(&a), game_key(&c));
        assert_eq!(game_key(&a), game_key(&renamed));
        assert_eq!(game_key(&[]), "");
    }

    #[test]
    fn a_take_near_an_api_event_of_the_same_team_is_that_event() {
        let api = [(Blue, 600.0)];
        assert!(reported_by_api(Blue, 604.0, &api));
        assert!(!reported_by_api(Red, 604.0, &api));
        assert!(!reported_by_api(Blue, 900.0, &api));
    }
}
