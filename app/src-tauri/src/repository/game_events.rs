use serde::{Deserialize, Serialize};

// The game client sends PascalCase keys (`EventID`); the frontend receives camelCase (`eventID`).
// Fields after `eventTime` only exist on some event types.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct GameEvent {
    #[serde(rename = "eventID", alias = "EventID")]
    pub event_id: u32,
    #[serde(rename = "eventName", alias = "EventName")]
    pub event_name: String,
    #[serde(rename = "eventTime", alias = "EventTime")]
    pub event_time: f64,
    #[serde(rename = "killerName", alias = "KillerName", default)]
    pub killer_name: Option<String>,
    /// e.g. `Turret_TChaos_L2_P3_2521511112_0` (`TOrder` blue, `TChaos` red;
    /// older shape `Turret_T2_L_03_A`). See `usecase/base.rs`.
    #[serde(rename = "turretKilled", alias = "TurretKilled", default)]
    pub turret_killed: Option<String>,
    /// `Fire`, `Water`, `Earth`, `Air`, `Hextech`, `Chemtech` or `Elder`.
    #[serde(rename = "dragonType", alias = "DragonType", default)]
    pub dragon_type: Option<String>,
    /// e.g. `Inhib_TOrder_L1_P1_2786523670_0` (older shape `Barracks_T1_L1`).
    /// See `usecase/base.rs`.
    #[serde(rename = "inhibKilled", alias = "InhibKilled", default)]
    pub inhib_killed: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GameEvents {
    #[serde(rename = "events", alias = "Events")]
    pub game_events: Vec<GameEvent>,
}
