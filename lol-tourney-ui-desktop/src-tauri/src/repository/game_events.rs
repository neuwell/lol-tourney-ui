use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameEvent {
    #[serde(rename(serialize = "eventID", deserialize = "EventID"))]
    pub event_id: u32,
    #[serde(rename(serialize = "eventName", deserialize = "EventName"))]
    pub event_name: String,
    #[serde(rename(serialize = "eventTime", deserialize = "EventTime"))]
    pub event_time: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GameEvents {
    #[serde(rename(serialize = "events", deserialize = "Events"))]
    pub game_events: Vec<GameEvent>,
}
