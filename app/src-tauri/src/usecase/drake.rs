use serde::Serialize;

use super::dragons::{DragonTake, Dragons, ManualDragon, DRAGONS_BEFORE_TRANSFORM};
use super::side::TeamSide;

const FIRST_DRAGON_SPAWN_TIME: f64 = 300.0;
/// An elemental dragon comes back 5 minutes after the last one was taken.
const DRAGON_RESPAWN_TIME: f64 = 300.0;
/// Once a team has the soul the next dragon is the Elder, 6 minutes after
/// the soul dragon or the last Elder was taken.
const ELDER_RESPAWN_TIME: f64 = 360.0;

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct NextDrakeStatus {
    /// The soul element once the rift has transformed (`Infernal`, `Ocean`,
    /// `Mountain`, `Cloud`, `Hextech` or `Chemtech`); every dragon until the soul
    /// is taken is of this element. `None` before that.
    pub soul: Option<String>,
    /// The team that secured the soul (four elemental dragons).
    pub soul_owner: Option<TeamSide>,
    /// The most recent take, for "<team> took it" right after a kill.
    pub last_taken: Option<DragonTake>,
    pub respawn_time: f64,
}

/// The rift transforms after the second dragon, and `gamestats.mapTerrain`
/// should switch from `Default` to the soul element. It didn't in a 2026-11
/// replay (still `Default` at 40:00 on a Hextech rift), so the dragons read
/// from the announcement banner come next (see [`rift_element`]).
pub fn soul_from_terrain(map_terrain: &str) -> Option<String> {
    match map_terrain {
        "" | "Default" => None,
        terrain => Some(terrain.to_string()),
    }
}

/// The rift's element: `mapTerrain` when it says, else the element of the
/// third or a later elemental dragon taken (every dragon after the second is
/// the rift's element), when the banner gave it.
pub fn rift_element(map_terrain: &str, manual: &[ManualDragon]) -> Option<String> {
    if let Some(element) = soul_from_terrain(map_terrain) {
        return Some(element);
    }
    let mut manual: Vec<&ManualDragon> = manual.iter().collect();
    manual.sort_by(|a, b| a.time.total_cmp(&b.time));
    manual
        .iter()
        .skip(DRAGONS_BEFORE_TRANSFORM)
        .find_map(|m| m.element.clone().filter(|e| e != "Elder"))
}

pub fn next_status(dragons: &Dragons, rift_element: Option<String>) -> NextDrakeStatus {
    let last_taken = dragons.takes.last().cloned();
    let respawn_time = match &last_taken {
        Some(take) if dragons.soul_owner.is_some() => take.time + ELDER_RESPAWN_TIME,
        Some(take) => take.time + DRAGON_RESPAWN_TIME,
        None => FIRST_DRAGON_SPAWN_TIME,
    };

    NextDrakeStatus {
        soul: rift_element,
        soul_owner: dragons.soul_owner,
        last_taken,
        respawn_time,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::usecase::dragons::DragonSource;

    fn dragons(times: &[f64]) -> Dragons {
        Dragons {
            takes: times
                .iter()
                .map(|&time| DragonTake {
                    side: TeamSide::Blue,
                    element: None,
                    time,
                    own: true,
                })
                .collect(),
            soul_owner: None,
            source: DragonSource::Manual,
        }
    }

    #[test]
    fn first_dragon_spawns_at_5_minutes() {
        assert_eq!(next_status(&dragons(&[]), None).respawn_time, 300.0);
    }

    #[test]
    fn respawns_5_minutes_after_last_take() {
        let status = next_status(&dragons(&[350.0, 900.0]), None);
        assert_eq!(status.respawn_time, 1200.0);
        assert_eq!(status.last_taken.map(|t| t.time), Some(900.0));
    }

    #[test]
    fn the_elder_comes_6_minutes_after_the_soul_or_the_last_elder() {
        let mut d = dragons(&[300.0, 900.0, 1500.0, 2100.0]);
        d.soul_owner = Some(TeamSide::Blue);
        assert_eq!(next_status(&d, None).respawn_time, 2460.0);
        // And again after an Elder.
        d.takes.push(DragonTake {
            side: TeamSide::Red,
            element: Some("Elder".to_string()),
            time: 2500.0,
            own: true,
        });
        assert_eq!(next_status(&d, None).respawn_time, 2860.0);
    }

    #[test]
    fn rift_element_from_the_terrain_or_the_banners() {
        let take = |time: f64, element: Option<&str>| ManualDragon {
            side: TeamSide::Blue,
            time,
            element: element.map(str::to_string),
        };
        // The terrain wins when it says.
        assert_eq!(rift_element("Infernal", &[]).as_deref(), Some("Infernal"));
        assert_eq!(rift_element("Default", &[]), None);
        // Two dragons: the rift's element isn't known from them.
        let two = [take(300.0, Some("Ocean")), take(900.0, Some("Cloud"))];
        assert_eq!(rift_element("Default", &two), None);
        // The third (taken first in the list, sorted by time) is the rift's.
        let three = [
            take(1500.0, Some("Hextech")),
            take(300.0, Some("Ocean")),
            take(900.0, Some("Cloud")),
        ];
        assert_eq!(rift_element("Default", &three).as_deref(), Some("Hextech"));
        // A third entered by hand (no element) doesn't tell; a later banner does.
        let later = [
            take(300.0, None),
            take(900.0, None),
            take(1500.0, None),
            take(1900.0, Some("Hextech")),
        ];
        assert_eq!(rift_element("Default", &later).as_deref(), Some("Hextech"));
        assert_eq!(
            next_status(&dragons(&[]), Some("Hextech".into()))
                .soul
                .as_deref(),
            Some("Hextech")
        );
    }
}
