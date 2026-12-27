mod images;
mod keys;
mod obs;
mod obs_files;
mod ocr;
mod replay;
mod repository;
mod server;
mod state;
mod usecase;

use std::path::PathBuf;
use std::sync::Arc;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use images::ImageCache;
use obs::Obs;
use replay::Replays;
use repository::{lcu::LcuClient, LiveClient};
use state::{Series, Teams, Tracker, ViewState};

/// Where OBS should load the viewer from, or why the server couldn't start.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct ViewerInfo {
    url: Option<String>,
    /// The champion select scene.
    draft_url: Option<String>,
    /// The replay scene.
    replay_url: Option<String>,
    /// The result scene.
    result_url: Option<String>,
    error: Option<String>,
}

/// The winner shown on the result scene; `None` goes back to the client's.
#[tauri::command]
fn set_result_winner(
    tracker: State<'_, Arc<Tracker>>,
    winner: Option<usecase::side::TeamSide>,
) -> Result<(), String> {
    tracker.set_result_winner(winner)
}

#[tauri::command]
fn get_state(tracker: State<'_, Arc<Tracker>>) -> ViewState {
    tracker.snapshot()
}

#[tauri::command]
fn set_tracking(tracker: State<'_, Arc<Tracker>>, tracking: bool) {
    tracker.set_tracking(tracking);
}

/// Keep the spectator screen's interface set for broadcasting.
#[tauri::command]
async fn set_auto_ui(tracker: State<'_, Arc<Tracker>>, on: bool) -> Result<(), String> {
    tracker.set_auto_ui(on).await;
    Ok(())
}

#[tauri::command]
async fn set_clean_screen(tracker: State<'_, Arc<Tracker>>, on: bool) -> Result<(), String> {
    tracker.set_clean_screen(on).await
}

/// The usual camera's zoom: "tele", "normal" or "wide", or "free".
#[tauri::command]
async fn set_zoom(tracker: State<'_, Arc<Tracker>>, zoom: String) -> Result<(), String> {
    tracker.set_zoom(&zoom).await
}

/// Show the champions' status (the game's own) in turn.
#[tauri::command]
async fn set_cycle_status(tracker: State<'_, Arc<Tracker>>, on: bool) -> Result<(), String> {
    tracker.set_cycle_status(on).await
}

/// Show a champion picked by hand (status, and the camera if wanted); `null`
/// leaves the camera to the game again.
#[tauri::command]
async fn set_pick(
    tracker: State<'_, Arc<Tracker>>,
    pick: Option<usecase::spectator::Pick>,
) -> Result<(), String> {
    tracker.set_pick(pick).await
}

/// Press the game's camera keys around a pick (S manual, D auto).
#[tauri::command]
fn set_camera_keys(tracker: State<'_, Arc<Tracker>>, on: bool) {
    tracker.set_camera_keys(on);
}

/// Whose status shows: all in turn, or whoever the camera is on.
#[tauri::command]
fn set_status_mode(tracker: State<'_, Arc<Tracker>>, mode: usecase::spectator::StatusMode) {
    tracker.set_status_mode(mode);
}

#[tauri::command]
async fn set_camera(tracker: State<'_, Arc<Tracker>>, shot: String) -> Result<(), String> {
    tracker.set_camera(&shot).await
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

/// The series' length and the games won so far.
#[tauri::command]
fn set_series(tracker: State<'_, Arc<Tracker>>, series: Series) -> Result<(), String> {
    tracker.set_series(series)
}

#[tauri::command]
fn swap_sides(tracker: State<'_, Arc<Tracker>>) {
    tracker.swap_sides();
}

#[tauri::command]
fn viewer_info(info: State<'_, ViewerInfo>) -> ViewerInfo {
    info.inner().clone()
}

#[tauri::command]
fn get_replay_state(replays: State<'_, Arc<Replays>>) -> replay::ReplayState {
    replays.snapshot()
}

#[tauri::command]
fn set_replay_recording(replays: State<'_, Arc<Replays>>, enabled: bool) {
    replays.set_recording(enabled);
}

/// Saves the last `seconds` (15, 20 or 30) of the recording as a clip.
#[tauri::command]
async fn save_replay(
    replays: State<'_, Arc<Replays>>,
    tracker: State<'_, Arc<Tracker>>,
    seconds: u32,
) -> Result<replay::Clip, String> {
    let replays = replays.inner().clone();
    // In the folder of the game being watched.
    let started = tracker.game_started();
    tauri::async_runtime::spawn_blocking(move || replays.save(seconds, started))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn get_obs_state(obs: State<'_, Arc<Obs>>) -> obs::ObsState {
    obs.snapshot()
}

#[tauri::command]
fn set_obs_enabled(obs: State<'_, Arc<Obs>>, on: bool) {
    obs.set_enabled(on);
}

/// Without a `password` the saved one is kept.
#[tauri::command]
fn set_obs_connection(obs: State<'_, Arc<Obs>>, port: u16, password: Option<String>) {
    obs.set_connection(port, password);
}

/// Which OBS scene is that screen's.
#[tauri::command]
fn set_obs_role(obs: State<'_, Arc<Obs>>, role: obs::Role, scene: String) {
    obs.set_role(role, scene);
}

#[tauri::command]
fn set_obs_auto_return(obs: State<'_, Arc<Obs>>, on: bool) {
    obs.set_auto_return(on);
}

#[tauri::command]
fn set_obs_auto_scenes(obs: State<'_, Arc<Obs>>, on: bool) {
    obs.set_auto_scenes(on);
}

/// Where the files to set up OBS go: where they went last time, else a folder
/// in the documents.
#[tauri::command]
fn obs_files_folder(app: AppHandle, obs: State<'_, Arc<Obs>>) -> Result<PathBuf, String> {
    if let Some(folder) = obs.files_folder() {
        return Ok(folder);
    }
    let documents = app.path().document_dir().or_else(|_| app.path().home_dir());
    let folder = documents.map_err(|e| e.to_string())?;
    Ok(folder.join("LOL TOURNEY UI").join("OBS"))
}

/// Asks for a folder, starting from `folder`; `None` when cancelled.
#[tauri::command]
async fn pick_obs_files_folder(
    app: AppHandle,
    window: tauri::WebviewWindow,
    folder: PathBuf,
) -> Result<Option<PathBuf>, String> {
    use tauri_plugin_dialog::DialogExt;
    // The suggested folder may not exist yet: from the closest one that does.
    let start = folder.ancestors().find(|f| f.is_dir());
    let mut dialog = app.dialog().file().set_parent(&window);
    if let Some(start) = start {
        dialog = dialog.set_directory(start);
    }
    let picked = tauri::async_runtime::spawn_blocking(move || dialog.blocking_pick_folder())
        .await
        .map_err(|e| e.to_string())?;
    picked
        .map(|f| f.into_path().map_err(|e| e.to_string()))
        .transpose()
}

/// Writes the files that set up OBS; gives the path of the one to import.
#[tauri::command]
fn write_obs_files(
    obs: State<'_, Arc<Obs>>,
    info: State<'_, ViewerInfo>,
    folder: PathBuf,
) -> Result<PathBuf, String> {
    if !folder.is_absolute() {
        return Err("保存先を選んでください".to_string());
    }
    let pages = match info.inner().clone() {
        ViewerInfo {
            url: Some(overlay),
            draft_url: Some(draft),
            replay_url: Some(replay),
            result_url: Some(result),
            ..
        } => obs_files::Pages {
            overlay,
            draft,
            replay,
            result,
        },
        _ => return Err("OBS 用の画面のサーバーが起動していません".to_string()),
    };
    let path = obs_files::write(&folder, &obs.snapshot().roles, &pages)?;
    obs.set_files_folder(folder);
    Ok(path)
}

/// Opens the folder the files were saved in.
#[tauri::command]
fn open_obs_files_folder(app: AppHandle, obs: State<'_, Arc<Obs>>) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let folder = obs.files_folder().ok_or("まだ保存していません")?;
    app.opener()
        .open_path(folder.display().to_string(), None::<&str>)
        .map_err(|e| e.to_string())
}

/// Puts that screen's scene on air.
#[tauri::command]
async fn show_obs_scene(obs: State<'_, Arc<Obs>>, role: obs::Role) -> Result<(), String> {
    obs.show(role).await
}

/// Saves the last `seconds` and puts that clip on air at once.
#[tauri::command]
async fn air_replay(
    replays: State<'_, Arc<Replays>>,
    tracker: State<'_, Arc<Tracker>>,
    obs: State<'_, Arc<Obs>>,
    seconds: u32,
) -> Result<(), String> {
    obs.check_can_air_replay()?;
    let clip = save_replay(replays.clone(), tracker, seconds).await?;
    replays.play_next(Some(clip.file));
    let shown = obs.show(obs::Role::Replay).await;
    if shown.is_err() {
        replays.play_next(None);
    }
    shown.map_err(|e| format!("保存しましたが、流せませんでした。{e}"))
}

#[tauri::command]
fn set_replay_settings(
    replays: State<'_, Arc<Replays>>,
    settings: replay::RecordSettings,
) -> Result<(), String> {
    replays.set_settings(settings)
}

#[tauri::command]
fn delete_replay(replays: State<'_, Arc<Replays>>, file: String) -> Result<(), String> {
    replays.delete(&file)
}

#[tauri::command]
fn enqueue_replay(replays: State<'_, Arc<Replays>>, file: String) -> Result<(), String> {
    replays.enqueue(&file)
}

#[tauri::command]
fn remove_replay_from_queue(replays: State<'_, Arc<Replays>>, index: usize) {
    replays.remove_from_queue(index);
}

#[tauri::command]
fn clear_replay_queue(replays: State<'_, Arc<Replays>>) {
    replays.clear_queue();
}

/// Opens the folder the clips are saved in (and re-reads it).
#[tauri::command]
fn open_replay_folder(app: AppHandle, replays: State<'_, Arc<Replays>>) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    replays.refresh_clips();
    app.opener()
        .open_path(replays.dir().display().to_string(), None::<&str>)
        .map_err(|e| e.to_string())
}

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
                Err(e) => tracker.record_scoreboard_error(e),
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

async fn emit_replay_changes(app: AppHandle, replays: Arc<Replays>) {
    let mut rx = replays.subscribe();
    while rx.changed().await.is_ok() {
        let state = rx.borrow_and_update().clone();
        if let Err(e) = app.emit("replay", state) {
            log::warn!("failed to emit replay state: {e}");
        }
    }
}

async fn emit_obs_changes(app: AppHandle, obs: Arc<Obs>) {
    let mut rx = obs.subscribe();
    while rx.changed().await.is_ok() {
        let state = rx.borrow_and_update().clone();
        if let Err(e) = app.emit("obs", state) {
            log::warn!("failed to emit OBS state: {e}");
        }
    }
}

/// Forward every state change to the app's windows as a `state` event.
/// Gives the tracker the champions' names: those kept from last time right
/// away (they work offline), then the latest, tried again until they come.
async fn load_champion_names(images: Arc<ImageCache>, tracker: Arc<Tracker>, dir: PathBuf) {
    for locale in usecase::champions::LOCALES {
        let file = dir.join(format!("champions-{locale}.json"));
        if let Ok(json) = tokio::fs::read_to_string(&file).await {
            if let Err(e) = tracker.add_champion_names(&json) {
                log::warn!("{}: {e}", file.display());
            }
        }
    }
    for locale in usecase::champions::LOCALES {
        loop {
            let error = match images.champion_list(locale).await {
                Ok(json) => match tracker.add_champion_names(&json) {
                    Ok(()) => {
                        let file = dir.join(format!("champions-{locale}.json"));
                        if let Err(e) = tokio::fs::write(&file, json).await {
                            log::warn!("{} not saved: {e}", file.display());
                        }
                        break;
                    }
                    Err(e) => e,
                },
                Err(e) => e.to_string(),
            };
            log::warn!("champion names ({locale}): {error}");
            tokio::time::sleep(std::time::Duration::from_secs(60)).await;
        }
    }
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
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let handle = app.handle().clone();
            let tracker = Arc::new(Tracker::new(LiveClient::from_env()?, LcuClient::new()?));
            // The objectives the app recorded itself survive a restart mid-game.
            let data_dir = match app.path().app_data_dir() {
                Ok(dir) => {
                    match std::fs::create_dir_all(&dir) {
                        Ok(()) => {
                            tracker.load_timeline(dir.join("timeline.json"));
                            tracker.load_result(dir.join("result.json"));
                            tracker.load_match(dir.join("match.json"));
                        }
                        Err(e) => log::warn!("{}: {e}", dir.display()),
                    }
                    dir
                }
                Err(e) => {
                    log::warn!("no app data folder: {e}");
                    std::env::temp_dir().join("lol-tourney-ui")
                }
            };
            // Data Dragon's images: the cache folder, as they can be fetched again.
            let cache_dir = app.path().app_cache_dir().unwrap_or(data_dir.clone());
            let images = Arc::new(ImageCache::new(cache_dir.join("ddragon"))?);
            tauri::async_runtime::spawn(images.clone().prefetch());
            tauri::async_runtime::spawn(load_champion_names(
                images.clone(),
                tracker.clone(),
                cache_dir,
            ));
            let replays = Arc::new(Replays::new(&data_dir));
            replay::recorder::run(replays.clone());
            let expiry = replays.clone();
            tauri::async_runtime::spawn(async move { expiry.run().await });
            tauri::async_runtime::spawn(emit_replay_changes(handle.clone(), replays.clone()));
            let obs = Arc::new(Obs::new(data_dir.join("obs-settings.json")));
            tauri::async_runtime::spawn(emit_obs_changes(handle.clone(), obs.clone()));
            let connection = obs.clone();
            tauri::async_runtime::spawn(async move { connection.run().await });
            tauri::async_runtime::spawn(obs::run_auto_scenes(obs.clone(), tracker.clone()));
            // For working against the mock without clicking Start every launch.
            if std::env::var_os("DEV_AUTO_TRACK").is_some() {
                tracker.set_tracking(true);
            }

            let poller = tracker.clone();
            tauri::async_runtime::spawn(async move { poller.run().await });
            let draft_poller = tracker.clone();
            tauri::async_runtime::spawn(async move { draft_poller.run_draft().await });
            let spectator = tracker.clone();
            tauri::async_runtime::spawn(async move { spectator.run_spectator().await });
            let status = tracker.clone();
            tauri::async_runtime::spawn(async move { status.run_status_cycle().await });
            tauri::async_runtime::spawn(emit_state_changes(handle.clone(), tracker.clone()));
            run_ocr(tracker.clone());
            run_scoreboard_ocr(tracker.clone());

            let info = match tauri::async_runtime::block_on(server::bind(&handle)) {
                Ok(viewer) => {
                    log::info!("viewer: {}", viewer.url);
                    let url = viewer.url.clone();
                    let draft_url = viewer.draft_url.clone();
                    let replay_url = viewer.replay_url.clone();
                    let result_url = viewer.result_url.clone();
                    tauri::async_runtime::spawn(server::serve(
                        viewer,
                        handle,
                        tracker.clone(),
                        replays.clone(),
                        obs.clone(),
                        images,
                    ));
                    ViewerInfo {
                        url: Some(url),
                        draft_url: Some(draft_url),
                        replay_url: Some(replay_url),
                        result_url: Some(result_url),
                        error: None,
                    }
                }
                Err(e) => {
                    log::error!("failed to start viewer server: {e}");
                    ViewerInfo {
                        url: None,
                        draft_url: None,
                        replay_url: None,
                        result_url: None,
                        error: Some(e.to_string()),
                    }
                }
            };

            app.manage(tracker);
            app.manage(replays);
            app.manage(obs);
            app.manage(info);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_state,
            set_result_winner,
            set_tracking,
            set_show_player_stats,
            set_auto_ui,
            set_clean_screen,
            set_camera,
            set_zoom,
            set_cycle_status,
            set_pick,
            set_camera_keys,
            set_status_mode,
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
            set_series,
            swap_sides,
            viewer_info,
            get_replay_state,
            set_replay_recording,
            save_replay,
            air_replay,
            get_obs_state,
            set_obs_enabled,
            set_obs_connection,
            set_obs_role,
            set_obs_auto_return,
            set_obs_auto_scenes,
            show_obs_scene,
            obs_files_folder,
            pick_obs_files_folder,
            write_obs_files,
            open_obs_files_folder,
            enqueue_replay,
            set_replay_settings,
            delete_replay,
            remove_replay_from_queue,
            clear_replay_queue,
            open_replay_folder
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            // Don't leave ffmpeg recording after the app quits: the recorder
            // stops it within its next tick once recording is off.
            if let tauri::RunEvent::Exit = event {
                // Don't leave the game playing a camera shot's keyframes.
                if let Some(tracker) = app.try_state::<Arc<Tracker>>() {
                    let tracker = tracker.inner().clone();
                    tauri::async_runtime::block_on(tracker.stop_shot());
                }
                if let Some(replays) = app.try_state::<Arc<Replays>>() {
                    if replays.snapshot().recorder.enabled {
                        replays.set_recording(false);
                        replay::recorder::wait_stopped(&replays);
                    }
                }
            }
        });
}
