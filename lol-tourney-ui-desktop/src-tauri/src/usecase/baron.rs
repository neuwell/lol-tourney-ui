use serde::Serialize;

use super::last_event;
use crate::repository::game_events::GameEvent;

const FIRST_BARON_SPAWN_TIME: f64 = 1500.0;
const BARON_RESPAWN_TIME: f64 = 300.0;

#[derive(Debug, Serialize)]
pub struct NextBaronStatus {
    pub name: String,
    pub respawn_time: f64,
}

impl NextBaronStatus {
    fn new(name: &str, respawn_time: f64) -> Self {
        Self {
            name: name.to_string(),
            respawn_time,
        }
    }
}

/// The next top-side objective (Grub / Herald / Atakhan / Baron) for the given game time.
pub fn next_status(game_time: f64, events: &[GameEvent]) -> NextBaronStatus {
    match game_time {
        t if (0.0..360.0).contains(&t) => NextBaronStatus::new("Grub", 330.0),
        t if (360.0..900.0).contains(&t) => NextBaronStatus::new("Herald", 900.0),
        t if (900.0..1200.0).contains(&t) => NextBaronStatus::new("Atakhan", 1200.0),
        _ => {
            let respawn_time = match last_event(events, "BaronKill") {
                Some(event) => event.event_time + BARON_RESPAWN_TIME,
                None => FIRST_BARON_SPAWN_TIME,
            };
            NextBaronStatus::new("Baron", respawn_time)
        }
    }
}
