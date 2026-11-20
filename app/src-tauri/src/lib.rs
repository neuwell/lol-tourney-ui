mod ocr;
mod repository;
mod server;
mod state;
mod usecase;

use std::sync::Arc;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use repository::{lcu::LcuClient, LiveClient};
use state::{Teams, Tracker, ViewState};

/// Where OBS should load the viewer from, or why the server couldn't start.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct ViewerInfo {
    url: Option<String>,
    /// The champion select scene.
    draft_url: Option<String>,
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
    element: Option<String>,
) -> Result<(), String> {
    tracker.add_manual_dragon(side, element)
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
fn undo_dragon(tracker: State<'_, Arc<Tracker>>, side: Option<usecase::side::TeamSide>) {
    tracker.undo_manual_dragon(side);
}

#[tauri::command]
fn set_grubs(tracker: State<'_, Arc<Tracker>>, side: usecase::side::TeamSide, count: u32) {
    tracker.set_grubs(side, count);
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
#[tauri::command]
fn set_ocr_enabled(tracker: State<'_, Arc<Tracker>>, enabled: bool) {
    tracker.set_ocr_enabled(enabled);
}

#[tauri::command]
fn set_ocr_language(tracker: State<'_, Arc<Tracker>>, language: ocr::Language) {
    tracker.set_ocr_language(language);
}

#[tauri::command]
fn undo_announcement(tracker: State<'_, Arc<Tracker>>) {
    tracker.undo_last_announcement();
}

/// Turns saving the scoreboard reads (captures, sheets, text) on or off. They
/// go to `ocr-debug` in the app's data folder.
#[tauri::command]
fn set_ocr_debug(
    app: AppHandle,
    tracker: State<'_, Arc<Tracker>>,
    enabled: bool,
) -> Result<(), String> {
    let dir = if enabled {
        let dir = app
            .path()
            .app_data_dir()
            .map_err(|e| e.to_string())?
            .join("ocr-debug");
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        Some(dir.display().to_string())
    } else {
        None
    };
    tracker.set_ocr_debug_dir(dir);
    Ok(())
}

/// Reads the spectator scoreboard (total and shutdown gold) once a second
/// while OCR is on, on its own thread with its own OCR engine.
fn run_scoreboard_ocr(tracker: Arc<Tracker>) {
    std::thread::spawn(move || {
        let mut watcher = None;
        loop {
            std::thread::sleep(ocr::scoreboard::TICK);
            let settings = tracker.snapshot().ocr;
            if !settings.enabled {
                continue;
            }
            if watcher.is_none() {
                // Where OCR is unavailable the banner thread reports why.
                let Ok((source, recognizer)) = ocr::platform() else {
                    continue;
                };
                watcher = Some(ocr::scoreboard::ScoreboardWatcher::new(source, recognizer));
            }
            let Some(w) = watcher.as_mut() else { continue };
            let debug = settings.debug_dir.map(std::path::PathBuf::from);
            match w.tick(settings.language, debug.as_deref()) {
                Ok(reading) => tracker.record_scoreboard(reading.as_ref()),
                Err(e) => log::warn!("scoreboard OCR failed: {e}"),
            }
        }
    });
}

/// Reads the announcement banner a few times a second while OCR is on, on its
/// own thread (screen copy and OCR are blocking calls).
fn run_ocr(tracker: Arc<Tracker>) {
    std::thread::spawn(move || {
        let mut watcher = None;
        loop {
            std::thread::sleep(ocr::TICK);
            let settings = tracker.snapshot().ocr;
            if !settings.enabled {
                continue;
            }
            if watcher.is_none() {
                match ocr::platform() {
                    Ok((source, recognizer)) => {
                        watcher = Some(ocr::Watcher::new(source, recognizer))
                    }
                    Err(e) => {
                        tracker.set_ocr_state("unsupported", Some(e), None);
                        continue;
                    }
                }
            }
            let Some(w) = watcher.as_mut() else { continue };
            match w.tick(settings.language, std::time::Instant::now()) {
                Ok(ocr::Tick::NoWindow) => tracker.set_ocr_state("no-window", None, None),
                Ok(ocr::Tick::Idle) => tracker.set_ocr_state("running", None, None),
                Ok(ocr::Tick::Read(text, announcement)) => {
                    tracker.set_ocr_state("running", None, Some(text));
                    if let Some(a) = announcement {
                        log::info!("announcement: {a:?}");
                        if let Err(e) = tracker.record_announcement(&a) {
                            tracker.set_ocr_state("running", Some(e), None);
                        }
                    }
                }
                Err(e) => tracker.set_ocr_state("error", Some(e), None),
            }
        }
    });
}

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
            let tracker = Arc::new(Tracker::new(LiveClient::from_env()?, LcuClient::new()?));
            // The objectives the app recorded itself survive a restart mid-game.
            match app.path().app_data_dir() {
                Ok(dir) => match std::fs::create_dir_all(&dir) {
                    Ok(()) => tracker.load_timeline(dir.join("timeline.json")),
                    Err(e) => log::warn!("{}: {e}", dir.display()),
                },
                Err(e) => log::warn!("no app data folder: {e}"),
            }
            // For working against the mock without clicking Start every launch.
            if std::env::var_os("DEV_AUTO_TRACK").is_some() {
                tracker.set_tracking(true);
            }

            let poller = tracker.clone();
            tauri::async_runtime::spawn(async move { poller.run().await });
            let draft_poller = tracker.clone();
            tauri::async_runtime::spawn(async move { draft_poller.run_draft().await });
            tauri::async_runtime::spawn(emit_state_changes(handle.clone(), tracker.clone()));
            run_ocr(tracker.clone());
            run_scoreboard_ocr(tracker.clone());

            let info = match tauri::async_runtime::block_on(server::bind(&handle)) {
                Ok(viewer) => {
                    log::info!("viewer: {}", viewer.url);
                    let url = viewer.url.clone();
                    let draft_url = viewer.draft_url.clone();
                    tauri::async_runtime::spawn(server::serve(viewer, handle, tracker.clone()));
                    ViewerInfo {
                        url: Some(url),
                        draft_url: Some(draft_url),
                        error: None,
                    }
                }
                Err(e) => {
                    log::error!("failed to start viewer server: {e}");
                    ViewerInfo {
                        url: None,
                        draft_url: None,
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
            set_ocr_enabled,
            set_ocr_language,
            undo_announcement,
            set_ocr_debug,
            set_grubs,
            set_teams,
            viewer_info
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
