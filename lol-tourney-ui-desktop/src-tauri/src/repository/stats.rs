use std::{ env, time::Duration};

use reqwest;

use serde::{Deserialize, Serialize};
use log::error;

#[derive(Debug, Serialize, Deserialize)]
pub struct Stats {
    #[serde(rename(serialize = "gameMode", deserialize = "gameMode"))]
    game_mode: String,
    #[serde(rename(serialize = "gameTime", deserialize = "gameTime"))]
    pub game_time: f64,
    #[serde(rename(serialize = "mapTerrain", deserialize = "mapTerrain"))]
    map_terrain: String,
}

impl Stats {
    pub fn new() -> Self {
        Self {
            game_mode: "default".to_string(), 
            game_time: 0.0, 
            map_terrain: "Default".to_string(),
        }
    }
}

pub fn get() -> Result<Stats, String> {
    let url = env::var("DEV_LOL_API_URL");
    let url = match url {
        Ok(o) => format!("{}/gamestats", o),
        Err(_) => "https://127.0.0.1:2999/liveclientdata/gamestats".to_string(),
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