use std::{fs::File, io::BufReader, path::Path};

use reqwest;

use serde::{Deserialize, Serialize};
use serde_json::from_reader;

#[derive(Debug, Serialize, Deserialize)]
struct Event {
    #[serde(rename(serialize = "eventID", deserialize = "EventID"))]
    event_id: u32,
    #[serde(rename(serialize = "eventName", deserialize = "EventName"))]
    event_name: String,
    #[serde(rename(serialize = "eventTime", deserialize = "EventTime"))]
    event_time: f64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Events {
    #[serde(rename(serialize = "events", deserialize = "Events"))]
    events: Vec<Event>,
}

impl Events {
    pub fn new() -> Self {
        Events {events: Vec::new()}
    }
}

pub fn get_all() -> Result<Events, String> {
    // let path = Path::new("data/liveclientdata_events.json");
    // let file: File = match File::open(&path) {
    //     Ok(o) => o,
    //     Err(e) => {
    //         return Err(e.to_string());
    //     } 
    // };
    // let reader: BufReader<File> = BufReader::new(file);
    
    // let json: Events = match from_reader::<BufReader<File>, Events>(reader) {
    //     Ok(o) => o,
    //     Err(e) => {
    //         return Err(e.to_string());
    //     }
    // };
    
    const RIOT_API: &str = "https://127.0.0.1:2999/liveclientdata/eventdata";
    let res: reqwest::blocking::Response = reqwest::blocking::Client::builder().danger_accept_invalid_certs(true).build().unwrap().get(RIOT_API).send().unwrap();
    let json: Events = res.json().unwrap();

    return Ok(json);
}