mod repository;
mod usecase;
mod view;
use log::error;
use serde::Serialize;
use usecase::baron;
use usecase::drake;

// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/
#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}

#[tauri::command]
fn events() -> repository::game_events::GameEvents {
    let res = repository::game_events::get_all();
    match res {
        Ok(o) => {
            return o;
        }
        Err(e) => {
            error!("event not found: {}", e);
            return repository::game_events::GameEvents::new();
        }
    };
}

#[derive(Serialize)]
pub struct GameStatus {
    game_stats: Option<repository::stats::Stats>,
    next_drake_status: Option<drake::NextDrakeStatus>,
    next_baron_status: Option<baron::NextBaronStatus>,
}

#[tauri::command]
fn game_status() -> Result<GameStatus, String> {
    let game_stats = repository::stats::get()?;
    let next_drake_status = drake::DrakeUsecase::get_next_status()?;
    let next_baron_status = baron::BaronUsecase::get_next_status()?;
    Ok(GameStatus {
        game_stats: Some(game_stats),
        next_drake_status: Some(next_drake_status),
        next_baron_status: Some(next_baron_status),
    })
}

#[tauri::command]
fn is_game_started() -> bool {
    match usecase::start::is_game_started() {
        Ok(o) => o,
        Err(_) => false,
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            greet,
            events,
            game_status,
            is_game_started
        ])
        .plugin(tauri_plugin_opener::init())
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
