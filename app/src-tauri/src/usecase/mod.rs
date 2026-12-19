pub mod baron;
pub mod barons;
pub mod base;
pub mod buffs;
pub mod camps;
pub mod champions;
pub mod draft;
pub mod dragons;
pub mod drake;
pub mod gold;
pub mod result;
pub mod roster;
pub mod scoreboard;
pub mod side;
pub mod spectator;
pub mod timeline;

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
