//! Who took which dragon, and who holds the dragon soul.
//!
//! `DragonKill` events carry the killer and the dragon type, but they didn't
//! arrive from the real game client when tested. So the takes come from the
//! events when there are any, and otherwise from the operator pressing
//! "blue took it" / "red took it" in the Control Panel. The two are never
//! mixed, so a dragon can't be counted twice.

use serde::{Deserialize, Serialize};

use super::side::{killer_side, TeamSide};
use crate::repository::{game_events::GameEvent, players::Player};

/// The fourth elemental dragon gives a team the soul.
const SOUL_DRAGONS: usize = 4;
/// Dragons before the rift transforms (on the second dragon) can't be told
/// apart without events.
pub(crate) const DRAGONS_BEFORE_TRANSFORM: usize = 2;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct DragonTake {
    pub side: TeamSide,
    /// `Infernal`, `Ocean`, `Mountain`, `Cloud`, `Hextech`, `Chemtech`,
    /// `Elder`, or `null` when unknown (manual entry before the rift transforms).
    pub element: Option<String>,
    /// Game time of the take, in seconds.
    pub time: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub enum DragonSource {
    /// From `DragonKill` events.
    Events,
    /// Entered in the Control Panel.
    Manual,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Dragons {
    /// Oldest first.
    pub takes: Vec<DragonTake>,
    /// The team that took four elemental dragons first.
    pub soul_owner: Option<TeamSide>,
    pub source: DragonSource,
}

/// A take entered in the Control Panel, or read from the announcement banner.
#[derive(Debug, Clone, PartialEq)]
pub struct ManualDragon {
    pub side: TeamSide,
    pub time: f64,
    /// Known when read from the banner ("... the Hextech Drake!").
    pub element: Option<String>,
}

/// `DragonKill.DragonType` -> the element names used everywhere else
/// (the same as `gamestats.mapTerrain`).
fn element_of(dragon_type: &str) -> String {
    match dragon_type {
        "Fire" => "Infernal",
        "Water" => "Ocean",
        "Earth" => "Mountain",
        "Air" => "Cloud",
        other => other, // Hextech, Chemtech, Elder
    }
    .to_string()
}

fn soul_owner(takes: &[DragonTake]) -> Option<TeamSide> {
    let (mut blue, mut red) = (0, 0);
    for take in takes
        .iter()
        .filter(|t| t.element.as_deref() != Some("Elder"))
    {
        let count = match take.side {
            TeamSide::Blue => &mut blue,
            TeamSide::Red => &mut red,
        };
        *count += 1;
        if *count == SOUL_DRAGONS {
            return Some(take.side);
        }
    }
    None
}

fn from_events(players: &[Player], events: &[GameEvent]) -> Vec<DragonTake> {
    let mut takes: Vec<DragonTake> = events
        .iter()
        .filter(|e| e.event_name == "DragonKill")
        .filter_map(|e| {
            Some(DragonTake {
                side: killer_side(players, e.killer_name.as_deref()?)?,
                element: e.dragon_type.as_deref().map(element_of),
                time: e.event_time,
            })
        })
        .collect();
    takes.sort_by(|a, b| a.time.total_cmp(&b.time));
    takes
}

/// A manual take doesn't say which dragon it was (unless the banner did): the
/// first two are unknown, later ones the rift's element, and once a soul is
/// taken they're Elder.
fn from_manual(manual: &[ManualDragon], rift_element: Option<&str>) -> Vec<DragonTake> {
    let mut manual = manual.to_vec();
    manual.sort_by(|a, b| a.time.total_cmp(&b.time));
    let mut takes: Vec<DragonTake> = Vec::with_capacity(manual.len());
    for (n, m) in manual.iter().enumerate() {
        let element = if let Some(element) = &m.element {
            Some(element.clone())
        } else if soul_owner(&takes).is_some() {
            Some("Elder".to_string())
        } else if n < DRAGONS_BEFORE_TRANSFORM {
            None
        } else {
            rift_element.map(str::to_string)
        };
        takes.push(DragonTake {
            side: m.side,
            element,
            time: m.time,
        });
    }
    takes
}

pub fn compute(
    players: &[Player],
    events: &[GameEvent],
    manual: &[ManualDragon],
    rift_element: Option<&str>,
) -> Dragons {
    let from_events = from_events(players, events);
    let (takes, source) = if from_events.is_empty() && !manual.is_empty() {
        (from_manual(manual, rift_element), DragonSource::Manual)
    } else {
        (from_events, DragonSource::Events)
    };
    Dragons {
        soul_owner: soul_owner(&takes),
        takes,
        source,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::usecase::test_util::event;

    fn player(name: &str, team: &str) -> Player {
        Player {
            riot_id_game_name: name.to_string(),
            team: team.to_string(),
            ..Player::default()
        }
    }

    fn dragon(time: f64, killer: &str, kind: &str) -> GameEvent {
        GameEvent {
            killer_name: Some(killer.to_string()),
            dragon_type: Some(kind.to_string()),
            ..event("DragonKill", time)
        }
    }

    fn manual(side: TeamSide, time: f64) -> ManualDragon {
        ManualDragon {
            side,
            time,
            element: None,
        }
    }

    #[test]
    fn events_give_side_element_and_soul() {
        let players = [player("Blue1", "ORDER"), player("Red1", "CHAOS")];
        let events = [
            dragon(1610.0, "Blue1", "Earth"),
            dragon(330.0, "Red1", "Fire"),
            dragon(650.0, "Blue1", "Earth"),
            dragon(960.0, "Blue1", "Earth"),
            dragon(1290.0, "Blue1", "Earth"),
            dragon(2000.0, "Red1", "Elder"),
        ];
        let d = compute(&players, &events, &[manual(TeamSide::Red, 1.0)], None);
        assert_eq!(d.source, DragonSource::Events);
        assert_eq!(d.takes.len(), 6);
        assert_eq!(d.takes[0].side, TeamSide::Red);
        assert_eq!(d.takes[0].element.as_deref(), Some("Infernal"));
        assert_eq!(d.takes[1].element.as_deref(), Some("Mountain"));
        assert_eq!(d.takes[5].element.as_deref(), Some("Elder"));
        assert_eq!(d.soul_owner, Some(TeamSide::Blue));
    }

    #[test]
    fn manual_takes_are_used_only_without_events() {
        use TeamSide::*;
        let takes = [
            manual(Red, 330.0),
            manual(Blue, 650.0),
            manual(Blue, 960.0),
            manual(Blue, 1290.0),
            manual(Blue, 1610.0),
            manual(Red, 2000.0),
        ];
        let d = compute(&[], &[], &takes, Some("Mountain"));
        assert_eq!(d.source, DragonSource::Manual);
        let elements: Vec<_> = d.takes.iter().map(|t| t.element.as_deref()).collect();
        assert_eq!(
            elements,
            [
                None,
                None,
                Some("Mountain"),
                Some("Mountain"),
                Some("Mountain"),
                Some("Elder")
            ]
        );
        assert_eq!(d.soul_owner, Some(Blue));
    }

    #[test]
    fn no_soul_until_a_team_has_four() {
        use TeamSide::*;
        let takes = [
            manual(Blue, 1.0),
            manual(Red, 2.0),
            manual(Blue, 3.0),
            manual(Red, 4.0),
        ];
        let d = compute(&[], &[], &takes, Some("Ocean"));
        assert_eq!(d.soul_owner, None);
        assert!(compute(&[], &[], &[], None).takes.is_empty());
    }

    #[test]
    fn elements_read_from_the_banner_are_kept() {
        let takes = [ManualDragon {
            side: TeamSide::Red,
            time: 330.0,
            element: Some("Hextech".to_string()),
        }];
        let d = compute(&[], &[], &takes, None);
        assert_eq!(d.takes[0].element.as_deref(), Some("Hextech"));
    }
}
