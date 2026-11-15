pub mod baron;
pub mod drake;

use crate::repository::game_events::GameEvent;

/// The most recent event with the given name, if any.
fn last_event<'a>(events: &'a [GameEvent], name: &str) -> Option<&'a GameEvent> {
    events
        .iter()
        .filter(|e| e.event_name == name)
        .max_by(|a, b| a.event_time.total_cmp(&b.event_time))
}
