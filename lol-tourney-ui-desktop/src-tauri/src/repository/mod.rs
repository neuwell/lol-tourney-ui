pub mod game_events;
pub mod stats;

use std::{env, time::Duration};

use serde::{de::DeserializeOwned, Serialize, Serializer};

use game_events::GameEvents;
use stats::Stats;

const DEFAULT_BASE_URL: &str = "https://127.0.0.1:2999/liveclientdata";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Debug, thiserror::Error)]
pub enum LiveClientError {
    #[error("failed to reach the game client: {0}")]
    Request(#[from] reqwest::Error),
    #[error("game client responded with status {0}")]
    Status(reqwest::StatusCode),
}

// Tauri commands send errors to the frontend as strings.
impl Serialize for LiveClientError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

/// Client for the Game Client API (Live Client Data) served by the running game.
///
/// The base URL defaults to `https://127.0.0.1:2999/liveclientdata` and can be
/// overridden with `DEV_LOL_API_URL` (e.g. to point at the mock server).
pub struct LiveClient {
    http: reqwest::Client,
    base_url: String,
}

impl LiveClient {
    pub fn from_env() -> Result<Self, reqwest::Error> {
        let base_url = env::var("DEV_LOL_API_URL").unwrap_or_else(|_| DEFAULT_BASE_URL.to_string());
        // The game serves HTTPS with a Riot self-signed certificate.
        let http = reqwest::Client::builder()
            .danger_accept_invalid_certs(true)
            .timeout(REQUEST_TIMEOUT)
            .build()?;
        log::info!("live client base url: {base_url}");
        Ok(Self { http, base_url })
    }

    async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T, LiveClientError> {
        let url = format!("{}/{}", self.base_url.trim_end_matches('/'), path);
        let res = self.http.get(&url).send().await?;
        let status = res.status();
        if !status.is_success() {
            return Err(LiveClientError::Status(status));
        }
        Ok(res.json().await?)
    }

    pub async fn game_stats(&self) -> Result<Stats, LiveClientError> {
        self.get("gamestats").await
    }

    pub async fn event_data(&self) -> Result<GameEvents, LiveClientError> {
        self.get("eventdata").await
    }
}
