use std::time::Duration;

use reqwest;

use serde::{Deserialize, Serialize};
use log::error;
use std::env;

#[derive(Debug, Serialize, Deserialize)]
pub struct GameEvent {
    #[serde(rename(serialize = "eventID", deserialize = "EventID"))]
    pub event_id: u32,
    #[serde(rename(serialize = "eventName", deserialize = "EventName"))]
    pub event_name: String,
    #[serde(rename(serialize = "eventTime", deserialize = "EventTime"))]
    pub event_time: f64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct GameEvents {
    #[serde(rename(serialize = "events", deserialize = "Events"))]
    pub game_events: Vec<GameEvent>,
}

impl GameEvents {
    pub fn new() -> Self {
        GameEvents {game_events: Vec::new()}
    }
}

pub fn get_all() -> Result<GameEvents, String> {
    let url = env::var("DEV_LOL_API_URL");
    let url = match url {
        Ok(o) => format!("{}/eventdata", o),
        Err(_) => "https://127.0.0.1:2999/liveclientdata/eventdata".to_string(),
    };

    let client = reqwest::blocking::Client::builder()
    .danger_accept_invalid_certs(true)
    .timeout(Duration::from_secs(3))
    .build();
    let client = match client {
        Ok(o) => o,
        Err(e) => return Err(e.to_string()),
    };

    let res = client.get(url).send();
    
    match res {
        Ok(o) => Ok(o.json().unwrap()),
        Err(e) => {
            error!("couldn't get request. return test file json insted of the api response: {}", e);
            Err(e.to_string())
        },
    }
}