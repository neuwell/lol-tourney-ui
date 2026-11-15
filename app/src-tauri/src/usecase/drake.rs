use serde::Serialize;

use super::last_event;
use crate::repository::game_events::GameEvent;

const FIRST_DRAGON_SPAWN_TIME: f64 = 300.0;
const DRAGON_RESPAWN_TIME: f64 = 300.0;

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct NextDrakeStatus {
    /// The soul element once the rift has transformed (`Infernal`, `Ocean`,
    /// `Mountain`, `Cloud`, `Hextech` or `Chemtech`); every dragon until the soul
    /// is taken is of this element. `None` before that.
    pub soul: Option<String>,
    pub respawn_time: f64,
}

/// The rift transforms after the second dragon, and `gamestats.mapTerrain`
/// switches from `Default` to the soul element.
fn soul_from_terrain(map_terrain: &str) -> Option<String> {
    match map_terrain {
        "" | "Default" => None,
        terrain => Some(terrain.to_string()),
    }
}

pub fn next_status(events: &[GameEvent], map_terrain: &str) -> NextDrakeStatus {
    let respawn_time = match last_event(events, "DragonKill") {
        Some(event) => event.event_time + DRAGON_RESPAWN_TIME,
        None => FIRST_DRAGON_SPAWN_TIME,
    };

    NextDrakeStatus {
        soul: soul_from_terrain(map_terrain),
        respawn_time,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::usecase::test_util::event;

    #[test]
    fn first_dragon_spawns_at_5_minutes() {
        assert_eq!(next_status(&[], "Default").respawn_time, 300.0);
    }

    #[test]
    fn respawns_5_minutes_after_last_kill() {
        let events = [event("DragonKill", 350.0)];
        assert_eq!(next_status(&events, "Default").respawn_time, 650.0);
    }

    #[test]
    fn uses_latest_kill_regardless_of_order() {
        let events = [
            event("DragonKill", 900.0),
            event("DragonKill", 350.0),
            event("BaronKill", 1600.0),
        ];
        assert_eq!(next_status(&events, "Default").respawn_time, 1200.0);
    }

    #[test]
    fn soul_comes_from_the_map_terrain() {
        assert_eq!(next_status(&[], "Default").soul, None);
        assert_eq!(
            next_status(&[], "Infernal").soul.as_deref(),
            Some("Infernal")
        );
    }
}
