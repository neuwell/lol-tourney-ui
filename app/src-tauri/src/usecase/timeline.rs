//! What the app itself saw happen in a game, as opposed to what the game
//! client's API reports: objectives read from the announcement banner (OCR)
//! and entered in the Control Panel, each at the game time it was recorded.
//!
//! - Nothing in it is ever dropped by itself: it is cleared only when a game
//!   starts (the caller sees the client come up with a `GameStart` at the
//!   beginning of a game), or taken back one by one from the Control Panel.
//! - A spectator or replay can be rewound: what was recorded after the time
//!   on screen is kept but not shown ([`Timeline::as_of`]) until the game
//!   gets there again. Seen again then (the banner read a second time), the
//!   same take is not added twice ([`Timeline::push`]).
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

/// Two takes of the same kind by the same team this close in game time
/// (seconds) are one take: a banner read twice, or an API event and the
/// banner after it. The same objective never comes back this soon.
pub const SAME_TAKE_WINDOW_SECS: f64 = 30.0;

/// What was recorded up to this far (seconds) past the game time on screen
/// still shows: the time is polled once a second, and a take is recorded at
/// the last polled time.
pub const SHOWN_AHEAD_SECS: f64 = 3.0;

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
    /// Oldest first.
    pub events: Vec<OwnEvent>,
}

impl OwnEvent {
    /// Whether `self` and `other` are the same take seen twice: the same kind
    /// of objective, by the same team, close in time. Hand counts of grubs are
    /// never the same take.
    fn same_take(&self, other: &OwnEvent) -> bool {
        use OwnEvent::*;
        let same_kind = matches!(
            (self, other),
            (Dragon { side: a, .. }, Dragon { side: b, .. })
                | (Baron { side: a, .. }, Baron { side: b, .. })
                | (Herald { side: a, .. }, Herald { side: b, .. })
                | (GrubsBanner { side: a, .. }, GrubsBanner { side: b, .. })
                if a == b
        );
        same_kind && (self.time() - other.time()).abs() <= SAME_TAKE_WINDOW_SECS
    }
}

impl Timeline {
    /// Adds an event, keeping the timeline in time order, unless it is a take
    /// already recorded (seen again after a rewind, or entered by hand after
    /// the banner): then only a dragon's element is filled in if it was
    /// missing. Returns whether the timeline changed.
    pub fn push(&mut self, event: OwnEvent) -> bool {
        if let Some(known) = self.events.iter_mut().find(|e| e.same_take(&event)) {
            if let (
                OwnEvent::Dragon { element: known, .. },
                OwnEvent::Dragon {
                    element: Some(new), ..
                },
            ) = (known, &event)
            {
                if known.is_none() {
                    *known = Some(new.clone());
                    return true;
                }
            }
            return false;
        }
        let at = self.events.partition_point(|e| e.time() <= event.time());
        self.events.insert(at, event);
        true
    }

    /// Clears everything (a game is starting). Returns whether there was anything.
    pub fn clear(&mut self) -> bool {
        let had = !self.events.is_empty();
        self.events.clear();
        had
    }

    /// What shows at game time `time`: what was recorded up to then. After a
    /// rewind, the takes still ahead are left out until the game gets there.
    pub fn as_of(&self, time: f64) -> Timeline {
        Timeline {
            events: self
                .events
                .iter()
                .filter(|e| e.time() <= time + SHOWN_AHEAD_SECS)
                .cloned()
                .collect(),
        }
    }

    /// Removes the latest event `matches` accepts among those showing at game
    /// time `time` (see [`Timeline::as_of`]). Returns whether one was.
    pub fn remove_last(&mut self, time: f64, matches: impl Fn(&OwnEvent) -> bool) -> bool {
        match self
            .events
            .iter()
            .rposition(|e| e.time() <= time + SHOWN_AHEAD_SECS && matches(e))
        {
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

    fn baron(side: TeamSide, time: f64) -> OwnEvent {
        OwnEvent::Baron { side, time }
    }

    #[test]
    fn keeps_time_order() {
        let mut t = Timeline::default();
        t.push(dragon(Blue, 600.0));
        t.push(baron(Red, 1500.0));
        t.push(dragon(Red, 300.0));
        assert_eq!(
            t.events.iter().map(OwnEvent::time).collect::<Vec<_>>(),
            [300.0, 600.0, 1500.0]
        );
    }

    #[test]
    fn a_rewind_hides_what_is_ahead_and_drops_nothing() {
        let mut t = Timeline::default();
        t.push(dragon(Blue, 300.0));
        t.push(OwnEvent::Herald {
            side: Red,
            time: 840.0,
        });
        t.push(baron(Red, 1500.0));
        // Back to 10:00 (or a moment at 0:00, or a seek landing on an earlier
        // keyframe first): only what came before shows, nothing is lost.
        assert_eq!(t.as_of(600.0).events.len(), 1);
        assert!(t.as_of(0.0).events.is_empty());
        assert_eq!(t.events.len(), 3);
        // Played on, they show again.
        assert_eq!(t.as_of(1500.0).events.len(), 3);
        // Recorded at the last polled time, a take shows a moment early too.
        assert_eq!(t.as_of(1498.0).barons().len(), 1);
    }

    #[test]
    fn a_take_seen_again_is_not_added_twice() {
        let mut t = Timeline::default();
        assert!(t.push(dragon(Blue, 600.0)));
        // The banner read again after a rewind, a little off in time.
        assert!(!t.push(dragon(Blue, 604.0)));
        // Read with its element: the element is filled in.
        assert!(t.push(OwnEvent::Dragon {
            side: Blue,
            time: 601.0,
            element: Some("Hextech".to_string())
        }));
        assert_eq!(t.dragons().len(), 1);
        assert_eq!(t.dragons()[0].element.as_deref(), Some("Hextech"));
        // The other team's, or the next dragon, is another take.
        assert!(t.push(dragon(Red, 604.0)));
        assert!(t.push(dragon(Blue, 900.0)));
        assert_eq!(t.dragons().len(), 3);
    }

    #[test]
    fn heralds_and_barons_leave_the_dragons_alone() {
        let mut t = Timeline::default();
        t.push(dragon(Blue, 300.0));
        t.push(dragon(Red, 610.0));
        t.push(OwnEvent::Herald {
            side: Blue,
            time: 615.0,
        });
        t.push(baron(Red, 620.0));
        assert_eq!(t.dragons().len(), 2);
        assert_eq!(t.heralds().len(), 1);
        assert_eq!(t.barons().len(), 1);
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
        assert_eq!(t.as_of(340.0).grubs(), GrubCounts { blue: 1, red: 0 });
    }

    #[test]
    fn clears_only_when_asked() {
        let mut t = Timeline::default();
        t.push(dragon(Blue, 600.0));
        assert!(t.clear());
        assert!(!t.clear());
    }

    #[test]
    fn removes_the_latest_match_showing() {
        let mut t = Timeline::default();
        t.push(dragon(Blue, 300.0));
        t.push(dragon(Red, 600.0));
        t.push(dragon(Red, 1300.0));
        // Rewound to 11:00: the dragon at 21:40 isn't showing, so not "the latest".
        assert!(t.remove_last(660.0, |e| matches!(e, OwnEvent::Dragon { .. })));
        assert_eq!(
            t.events.iter().map(OwnEvent::time).collect::<Vec<_>>(),
            [300.0, 1300.0]
        );
    }

    #[test]
    fn saves_and_loads_and_reads_old_files() {
        let mut t = Timeline::default();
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
        // Files saved before had the game's key too.
        let old = r#"{"game":"ORDER|Ahri","events":[{"kind":"baron","side":"red","time":1500.0}]}"#;
        assert_eq!(
            serde_json::from_str::<Timeline>(old)
                .unwrap()
                .barons()
                .len(),
            1
        );
    }

    #[test]
    fn a_take_near_an_api_event_of_the_same_team_is_that_event() {
        let api = [(Blue, 600.0)];
        assert!(reported_by_api(Blue, 604.0, &api));
        assert!(!reported_by_api(Red, 604.0, &api));
        assert!(!reported_by_api(Blue, 900.0, &api));
    }
}
