//! Who took Baron, and when. Like dragons: from `BaronKill` events when any
//! arrive (they didn't from the real game client when tested), otherwise from
//! the Control Panel. The two are never mixed.

use serde::Serialize;

use super::dragons::DragonSource as TakeSource;
use super::side::{killer_side, TeamSide};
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

pub fn compute(players: &[Player], events: &[GameEvent], manual: &[BaronTake]) -> Barons {
    let mut from_events: Vec<BaronTake> = events
        .iter()
        .filter(|e| e.event_name == "BaronKill")
        .filter_map(|e| {
            Some(BaronTake {
                side: killer_side(players, e.killer_name.as_deref()?)?,
                time: e.event_time,
            })
        })
        .collect();
    let (mut takes, source) = if from_events.is_empty() && !manual.is_empty() {
        (manual.to_vec(), TakeSource::Manual)
    } else {
        (std::mem::take(&mut from_events), TakeSource::Events)
    };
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
        let from_events = compute(&players, &[kill], &manual);
        assert_eq!(from_events.source, TakeSource::Events);
        assert_eq!(
            from_events.takes,
            [BaronTake {
                side: TeamSide::Red,
                time: 1500.0
            }]
        );

        let from_manual = compute(&players, &[], &manual);
        assert_eq!(from_manual.source, TakeSource::Manual);
        assert_eq!(from_manual.takes[0].side, TeamSide::Blue);
    }
}
