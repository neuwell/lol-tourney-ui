mod repository;
mod server;
mod state;
mod usecase;

use std::sync::Arc;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use repository::LiveClient;
use state::{Teams, Tracker, ViewState};

/// Where OBS should load the viewer from, or why the server couldn't start.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct ViewerInfo {
    url: Option<String>,
    error: Option<String>,
}

#[tauri::command]
fn get_state(tracker: State<'_, Arc<Tracker>>) -> ViewState {
    tracker.snapshot()
}

#[tauri::command]
fn set_tracking(tracker: State<'_, Arc<Tracker>>, tracking: bool) {
    tracker.set_tracking(tracking);
}

#[tauri::command]
fn set_show_player_stats(tracker: State<'_, Arc<Tracker>>, show: bool) {
    tracker.set_show_player_stats(show);
}

#[tauri::command]
fn set_overlay_background(tracker: State<'_, Arc<Tracker>>, colour: String) -> Result<(), String> {
    tracker.set_overlay_background(&colour)
}

#[tauri::command]
fn add_dragon(
    tracker: State<'_, Arc<Tracker>>,
    side: usecase::side::TeamSide,
) -> Result<(), String> {
    tracker.add_manual_dragon(side)
}

#[tauri::command]
fn add_baron(
    tracker: State<'_, Arc<Tracker>>,
    side: usecase::side::TeamSide,
) -> Result<(), String> {
    tracker.add_manual_baron(side)
}

#[tauri::command]
fn undo_baron(tracker: State<'_, Arc<Tracker>>) {
    tracker.undo_manual_baron();
}

#[tauri::command]
fn undo_dragon(tracker: State<'_, Arc<Tracker>>) {
    tracker.undo_manual_dragon();
}

#[tauri::command]
fn set_teams(tracker: State<'_, Arc<Tracker>>, teams: Teams) {
    tracker.set_teams(teams);
}

#[tauri::command]
fn viewer_info(info: State<'_, ViewerInfo>) -> ViewerInfo {
    info.inner().clone()
}

/// Forward every state change to the app's windows as a `state` event.
async fn emit_state_changes(app: AppHandle, tracker: Arc<Tracker>) {
    let mut rx = tracker.subscribe();
    while rx.changed().await.is_ok() {
        let state = rx.borrow_and_update().clone();
        if let Err(e) = app.emit("state", state) {
            log::warn!("failed to emit state: {e}");
        }
    }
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
            let handle = app.handle().clone();
            let tracker = Arc::new(Tracker::new(LiveClient::from_env()?));

            let poller = tracker.clone();
            tauri::async_runtime::spawn(async move { poller.run().await });
            tauri::async_runtime::spawn(emit_state_changes(handle.clone(), tracker.clone()));

            let info = match tauri::async_runtime::block_on(server::bind(&handle)) {
                Ok(viewer) => {
                    log::info!("viewer: {}", viewer.url);
                    let url = viewer.url.clone();
                    tauri::async_runtime::spawn(server::serve(viewer, handle, tracker.clone()));
                    ViewerInfo {
                        url: Some(url),
                        error: None,
                    }
                }
                Err(e) => {
                    log::error!("failed to start viewer server: {e}");
                    ViewerInfo {
                        url: None,
                        error: Some(e.to_string()),
                    }
                }
            };

            app.manage(tracker);
            app.manage(info);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_state,
            set_tracking,
            set_show_player_stats,
            set_overlay_background,
            add_dragon,
            undo_dragon,
            add_baron,
            undo_baron,
            set_teams,
            viewer_info
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
