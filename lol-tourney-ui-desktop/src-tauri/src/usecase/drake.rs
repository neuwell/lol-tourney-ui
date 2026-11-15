use serde::Serialize;

use super::last_event;
use crate::repository::game_events::GameEvent;

const FIRST_DRAGON_SPAWN_TIME: f64 = 300.0;
const DRAGON_RESPAWN_TIME: f64 = 300.0;

#[derive(Debug, Serialize)]
pub struct NextDrakeStatus {
    pub name: String,
    pub respawn_time: f64,
}

pub fn next_status(events: &[GameEvent]) -> NextDrakeStatus {
    let respawn_time = match last_event(events, "DragonKill") {
        Some(event) => event.event_time + DRAGON_RESPAWN_TIME,
        None => FIRST_DRAGON_SPAWN_TIME,
    };

    NextDrakeStatus {
        name: "UNKNOWN".to_string(),
        respawn_time,
    }
}
