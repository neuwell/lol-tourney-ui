// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod view;
mod usecase;
use tauri_plugin_log::LogTarget;
use log::{info, error, warn};

// Learn more about Tauri commands at https://tauri.app/v1/guides/features/command
#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}

#[tauri::command]
fn status() -> usecase::game_status::Events {
    let res = usecase::game_status::get_all();
    match res {
        Ok(o) =>  {
            return o;
        },
        Err(e) => {
            error!("event not found: {}", e);
            return usecase::game_status::Events::new()
        }
    };
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![greet, status])
        .plugin(
            tauri_plugin_log::Builder::new()
                .targets([
                    LogTarget::Stdout, 
                    LogTarget::Webview,
                    LogTarget::LogDir
                ]).build(),
        )
        .setup(|app| {
            // 起動時に以下のログを取る
           info!("This is info message!");
           warn!("This is warning message!");
           error!("this is error message!");
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
