pub mod baron;
pub mod base;
pub mod dragons;
pub mod drake;
pub mod roster;
pub mod scoreboard;
pub mod side;

use crate::repository::game_events::GameEvent;

/// The most recent event with the given name, if any.
fn last_event<'a>(events: &'a [GameEvent], name: &str) -> Option<&'a GameEvent> {
    events
        .iter()
        .filter(|e| e.event_name == name)
        .max_by(|a, b| a.event_time.total_cmp(&b.event_time))
}

#[cfg(test)]
pub(crate) mod test_util {
    use crate::repository::game_events::GameEvent;

    pub fn event(name: &str, time: f64) -> GameEvent {
        GameEvent {
            event_id: 0,
            event_name: name.to_string(),
            event_time: time,
            killer_name: None,
            turret_killed: None,
            dragon_type: None,
            inhib_killed: None,
        }
    }
}
