use std::time::Duration;

pub fn is_game_started() -> Result<bool, String>  {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(3)) // 3秒タイムアウト
        .build()
        .map_err(|e| format!("Failed to create HTTP client: {}", e))?;

    match client.get("https://127.0.0.1:2999").send() {
        Ok(response) if response.status().is_success() => Ok(true),
        Ok(response) => Err(format!("Server responded with status: {}", response.status())),
        Err(e) => Err(format!("Cannot connect to game server: {}", e)),
    }
}
