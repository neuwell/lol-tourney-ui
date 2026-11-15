mod repository;
mod usecase;

use serde::Serialize;
use tauri::{Manager, State};

use repository::{game_events::GameEvents, stats::Stats, LiveClient, LiveClientError};
use usecase::{baron, drake};

#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct GameStatus {
    game_stats: Stats,
    next_drake_status: drake::NextDrakeStatus,
    next_baron_status: baron::NextBaronStatus,
}

// Commands are async so the HTTP requests to the game client don't block the main thread.

#[tauri::command]
async fn events(client: State<'_, LiveClient>) -> Result<GameEvents, LiveClientError> {
    client
        .event_data()
        .await
        .inspect_err(|e| log::warn!("events: {e}"))
}

#[tauri::command]
async fn game_status(client: State<'_, LiveClient>) -> Result<GameStatus, LiveClientError> {
    let result = async {
        let game_stats = client.game_stats().await?;
        let events = client.event_data().await?;
        Ok(GameStatus {
            next_drake_status: drake::next_status(&events.game_events),
            next_baron_status: baron::next_status(game_stats.game_time, &events.game_events),
            game_stats,
        })
    }
    .await;
    result.inspect_err(|e| log::warn!("game_status: {e}"))
}

#[tauri::command]
async fn is_game_started(client: State<'_, LiveClient>) -> Result<bool, ()> {
    Ok(client.game_stats().await.is_ok())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Logs go to stdout and the OS log directory.
        .plugin(
            tauri_plugin_log::Builder::new()
                .level(log::LevelFilter::Info)
                .build(),
        )
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            app.manage(LiveClient::from_env()?);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            events,
            game_status,
            is_game_started
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
