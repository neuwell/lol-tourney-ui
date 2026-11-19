//! Who took Baron, and when. Like dragons: `BaronKill` events (they didn't
//! arrive from the real game client when tested), merged with the takes the
//! app recorded itself (banner or Control Panel); one near an event of the
//! same team is that event.

use serde::Serialize;

use super::dragons::DragonSource as TakeSource;
use super::side::{killer_side, TeamSide};
use super::timeline::reported_by_api;
use crate::repository::{game_events::GameEvent, players::Player};

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct BaronTake {
    pub side: TeamSide,
    /// Game time of the take, in seconds.
    pub time: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Barons {
    /// Oldest first.
    pub takes: Vec<BaronTake>,
    pub source: TakeSource,
}

pub fn compute(players: &[Player], events: &[GameEvent], own: &[BaronTake]) -> Barons {
    let mut takes: Vec<BaronTake> = events
        .iter()
        .filter(|e| e.event_name == "BaronKill")
        .filter_map(|e| {
            Some(BaronTake {
                side: killer_side(players, e.killer_name.as_deref()?)?,
                time: e.event_time,
            })
        })
        .collect();
    let api: Vec<(TeamSide, f64)> = takes.iter().map(|t| (t.side, t.time)).collect();
    let mut source = TakeSource::Events;
    for t in own
        .iter()
        .filter(|t| !reported_by_api(t.side, t.time, &api))
    {
        source = TakeSource::Manual;
        takes.push(*t);
    }
    takes.sort_by(|a, b| a.time.total_cmp(&b.time));
    Barons { takes, source }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::usecase::test_util::event;

    #[test]
    fn events_first_then_manual() {
        let players = [Player {
            riot_id_game_name: "Red1".to_string(),
            team: "CHAOS".to_string(),
            ..Player::default()
        }];
        let kill = GameEvent {
            killer_name: Some("Red1".to_string()),
            ..event("BaronKill", 1500.0)
        };
        let manual = [BaronTake {
            side: TeamSide::Blue,
            time: 1400.0,
        }];
        // The banner read just after the event: the same take.
        let same = [BaronTake {
            side: TeamSide::Red,
            time: 1503.0,
        }];
        let from_events = compute(&players, std::slice::from_ref(&kill), &same);
        assert_eq!(from_events.source, TakeSource::Events);
        assert_eq!(
            from_events.takes,
            [BaronTake {
                side: TeamSide::Red,
                time: 1500.0
            }]
        );

        // An earlier take the API didn't report is kept alongside.
        let merged = compute(&players, &[kill], &manual);
        assert_eq!(merged.source, TakeSource::Manual);
        assert_eq!(merged.takes.len(), 2);
        assert_eq!(merged.takes[0].side, TeamSide::Blue);

        let from_manual = compute(&players, &[], &manual);
        assert_eq!(from_manual.source, TakeSource::Manual);
        assert_eq!(from_manual.takes[0].side, TeamSide::Blue);
    }
}
