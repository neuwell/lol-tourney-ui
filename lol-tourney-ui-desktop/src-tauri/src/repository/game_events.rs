use serde::{Deserialize, Serialize};

// The game client sends PascalCase keys (`EventID`); the frontend receives camelCase (`eventID`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct GameEvent {
    #[serde(rename = "eventID", alias = "EventID")]
    pub event_id: u32,
    #[serde(rename = "eventName", alias = "EventName")]
    pub event_name: String,
    #[serde(rename = "eventTime", alias = "EventTime")]
    pub event_time: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct GameEvents {
    #[serde(rename = "events", alias = "Events")]
    pub game_events: Vec<GameEvent>,
}
