//! Replays: the last few seconds of the game window, saved on demand and
//! played back on the replay page (an OBS browser source).
//!
//! - The [`recorder`] keeps the game window (and the PC's sound) recording
//!   into a rolling buffer of one-second segments while it is on.
//! - "Save" cuts the last 15, 20 or 30 seconds of that buffer into an MP4 in
//!   the app's data folder (`replays`), in a folder for the game named after
//!   when it started, to the minute (`replays/2026-12-27_1432/`): the newest
//!   folder, or a new one for a later game. Only the newest folder's clips
//!   are listed and played.
//! - The replay page asks for its playlist when it loads: the queue, in
//!   order, if the Control Panel has queued clips, otherwise the newest saved
//!   clip. It reports what it is playing, so the Control Panel can show the
//!   clip and the seconds left. A queued clip leaves the queue once it has
//!   played to the end.

#[cfg(windows)]
mod audio;
pub mod recorder;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tokio::sync::watch;

/// The lengths a clip can be saved at (seconds).
pub const LENGTHS: [u32; 3] = [15, 20, 30];

/// Without a report from the replay page for this long, nothing is playing
/// (the page was closed or hidden).
const PLAYING_STALE: Duration = Duration::from_secs(3);

/// What the Control Panel shows about replays.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct ReplayState {
    pub recorder: RecorderStatus,
    /// Whether a clip is being saved right now.
    pub saving: bool,
    /// Why the last save failed, until the next one succeeds.
    pub save_error: Option<String>,
    /// The saved clips, oldest first.
    pub clips: Vec<Clip>,
    /// File names of the queued clips, in playing order.
    pub queue: Vec<String>,
    /// What the replay page is playing, as it last reported.
    pub playing: Option<Playing>,
    /// The folder the clips are saved in.
    pub folder: String,
    /// How the recorder records (saved; changing it restarts the recording).
    pub settings: RecordSettings,
}

/// The recording's quality, chosen in the Control Panel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(default)]
pub struct RecordSettings {
    /// Frames per second: 60 or 30.
    pub fps: u32,
    /// "high", "standard" or "light": the bit rate and quality target.
    pub quality: String,
    /// "quality" or "fast": how hard the encoder works per frame (fast leaves
    /// more of the GPU / CPU to the game and OBS).
    pub speed: String,
}

impl Default for RecordSettings {
    fn default() -> Self {
        Self {
            fps: 60,
            quality: "standard".to_string(),
            speed: "quality".to_string(),
        }
    }
}

impl RecordSettings {
    fn valid(&self) -> bool {
        matches!(self.fps, 30 | 60)
            && matches!(self.quality.as_str(), "high" | "standard" | "light")
            && matches!(self.speed.as_str(), "quality" | "fast")
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct RecorderStatus {
    /// Turned on from the Control Panel.
    pub enabled: bool,
    /// "off", "starting", "recording", "no-window", "minimized", "unsupported"
    /// or "error".
    pub state: String,
    pub error: Option<String>,
    /// The video encoder in use (e.g. h264_nvenc).
    pub encoder: Option<String>,
    /// How the game window is captured ("GPU（ddagrab）" or "GDI").
    pub capture: Option<String>,
    /// Whether the game's sound is being recorded too.
    pub audio: bool,
    /// Seconds of buffer recorded so far (up to the longest clip).
    pub buffered: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Clip {
    /// Its path in the clips folder, with `/`: `<game folder>/<file name>`.
    pub file: String,
    /// When it was saved (ms since the Unix epoch).
    pub saved_at: f64,
    /// The length asked for when it was saved.
    pub seconds: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Playing {
    pub file: String,
    pub position: f64,
    pub duration: f64,
    /// Played from the queue (otherwise it is the newest clip).
    pub from_queue: bool,
}

/// What the replay page plays when it loads.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Playlist {
    pub items: Vec<PlaylistItem>,
    pub from_queue: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PlaylistItem {
    pub file: String,
    pub url: String,
}

pub struct Replays {
    /// Where the clips are saved.
    dir: PathBuf,
    /// The recording's last seconds, in memory.
    buffer: Arc<recorder::RingBuffer>,
    /// Where a clip is put together while saving.
    buffer_dir: PathBuf,
    /// Where the settings are saved.
    settings_file: PathBuf,
    tx: watch::Sender<ReplayState>,
    last_report: Mutex<Option<Instant>>,
    /// The clip the replay page plays next, before the queue and the newest.
    next: Mutex<Option<String>>,
}

impl Replays {
    /// `data_dir` is the app's data folder; clips go to `replays` in it.
    pub fn new(data_dir: &Path) -> Self {
        let dir = data_dir.join("replays");
        let buffer_dir = data_dir.join("replay-buffer");
        for d in [&dir, &buffer_dir] {
            if let Err(e) = std::fs::create_dir_all(d) {
                log::warn!("{}: {e}", d.display());
            }
        }
        // Segments left by versions that buffered on disk.
        if let Ok(entries) = std::fs::read_dir(&buffer_dir) {
            for e in entries.flatten() {
                if e.path().extension().is_some_and(|x| x == "ts") {
                    let _ = std::fs::remove_file(e.path());
                }
            }
        }
        let settings_file = data_dir.join("replay-settings.json");
        let settings = std::fs::read_to_string(&settings_file)
            .ok()
            .and_then(|json| serde_json::from_str::<RecordSettings>(&json).ok())
            .filter(RecordSettings::valid)
            .unwrap_or_default();
        let replays = Self {
            settings_file,
            tx: watch::Sender::new(ReplayState {
                settings,
                recorder: RecorderStatus {
                    state: "off".to_string(),
                    ..RecorderStatus::default()
                },
                folder: dir.display().to_string(),
                ..ReplayState::default()
            }),
            dir,
            buffer: Default::default(),
            buffer_dir,
            last_report: Mutex::new(None),
            next: Mutex::new(None),
        };
        replays.refresh_clips();
        replays
    }

    pub fn snapshot(&self) -> ReplayState {
        self.tx.borrow().clone()
    }

    pub fn subscribe(&self) -> watch::Receiver<ReplayState> {
        self.tx.subscribe()
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn buffer(&self) -> &Arc<recorder::RingBuffer> {
        &self.buffer
    }

    fn update(&self, change: impl FnOnce(&mut ReplayState)) {
        self.tx.send_if_modified(|s| {
            let before = s.clone();
            change(s);
            *s != before
        });
    }

    pub fn set_recording(&self, enabled: bool) {
        self.update(|s| s.recorder.enabled = enabled);
    }

    pub fn set_settings(&self, settings: RecordSettings) -> Result<(), String> {
        if !settings.valid() {
            return Err(format!(
                "リプレイ録画の設定が正しくありません: {settings:?}"
            ));
        }
        if let Ok(json) = serde_json::to_string_pretty(&settings) {
            if let Err(e) = std::fs::write(&self.settings_file, json) {
                log::warn!("{}: {e}", self.settings_file.display());
            }
        }
        self.update(|s| s.settings = settings);
        Ok(())
    }

    /// Deletes a saved clip (and takes it out of the queue).
    pub fn delete(&self, file: &str) -> Result<(), String> {
        if !self.has_clip(file) {
            return Err(format!("{file} はありません"));
        }
        let result = std::fs::remove_file(self.dir.join(file)).map_err(|e| {
            format!("削除できませんでした（リプレイ画面で再生中かもしれません）: {e}")
        });
        self.refresh_clips();
        result
    }

    pub fn set_recorder_status(&self, status: RecorderStatus) {
        self.update(|s| s.recorder = status);
    }

    /// Re-reads the clips from the folder.
    pub fn refresh_clips(&self) {
        let clips = list_clips(&self.dir);
        self.update(|s| {
            // Queued clips that were deleted from the folder can't be played.
            s.queue.retain(|f| clips.iter().any(|c| &c.file == f));
            s.clips = clips;
        });
    }

    /// Saves the last `seconds` of the recording as a new clip, in the folder
    /// of the game that started at `game_started` (blocking: it runs ffmpeg).
    pub fn save(&self, seconds: u32, game_started: Option<SystemTime>) -> Result<Clip, String> {
        if !LENGTHS.contains(&seconds) {
            return Err(format!("{seconds} 秒の保存には対応していません"));
        }
        let mut busy = false;
        self.update(|s| {
            busy = s.saving;
            s.saving = true;
        });
        if busy {
            return Err("保存中です".to_string());
        }
        let saved_at = now_ms();
        let name = clip_name(saved_at, seconds);
        let folder = folder_for(&self.dir, game_started);
        let file = format!("{folder}/{name}");
        let result = std::fs::create_dir_all(self.dir.join(&folder))
            .map_err(|e| format!("{folder} を作れません: {e}"));
        let result = result.and_then(|()| {
            recorder::save_clip(
                &self.buffer,
                &self.buffer_dir,
                &self.dir.join(&file),
                seconds,
            )
        });
        self.update(|s| {
            s.saving = false;
            s.save_error = result.as_ref().err().cloned();
        });
        self.refresh_clips();
        result.map(|()| Clip {
            file,
            saved_at: saved_at as f64,
            seconds,
        })
    }

    pub fn enqueue(&self, file: &str) -> Result<(), String> {
        if !self.has_clip(file) {
            return Err(format!("{file} はありません"));
        }
        self.update(|s| s.queue.push(file.to_string()));
        Ok(())
    }

    pub fn remove_from_queue(&self, index: usize) {
        self.update(|s| {
            if index < s.queue.len() {
                s.queue.remove(index);
            }
        });
    }

    pub fn clear_queue(&self) {
        self.update(|s| s.queue.clear());
    }

    fn has_clip(&self, file: &str) -> bool {
        self.tx.borrow().clips.iter().any(|c| c.file == file)
    }

    /// Has the replay page play this clip alone the next time it loads; the
    /// queue waits. Over once the clip has started.
    pub fn play_next(&self, file: Option<String>) {
        *self.next.lock().unwrap() = file;
    }

    /// The clip to play next if there is one, then the queue if anything is
    /// queued, otherwise the newest clip.
    pub fn playlist(&self) -> Playlist {
        let next = self.next.lock().unwrap().clone();
        let s = self.tx.borrow();
        let item = |file: &String| PlaylistItem {
            file: file.clone(),
            url: format!("/replays/{file}"),
        };
        if let Some(file) = next.filter(|f| s.clips.iter().any(|c| c.file == *f)) {
            Playlist {
                items: vec![item(&file)],
                from_queue: false,
            }
        } else if s.queue.is_empty() {
            Playlist {
                items: s.clips.last().map(|c| item(&c.file)).into_iter().collect(),
                from_queue: false,
            }
        } else {
            Playlist {
                items: s.queue.iter().map(item).collect(),
                from_queue: true,
            }
        }
    }

    /// The replay page's report of what it is playing.
    pub fn report_playing(&self, playing: Playing) {
        *self.last_report.lock().unwrap() = Some(Instant::now());
        self.next.lock().unwrap().take_if(|f| *f == playing.file);
        self.update(|s| s.playing = Some(playing));
    }

    /// A clip played to the end. A queued one leaves the queue: it is the
    /// first one, unless the queue changed meanwhile.
    pub fn finished(&self, file: &str, from_queue: bool) {
        self.update(|s| {
            if from_queue && s.queue.first().map(String::as_str) == Some(file) {
                s.queue.remove(0);
            }
        });
    }

    /// The replay page stopped playing (the end of its playlist).
    pub fn stopped(&self) {
        *self.last_report.lock().unwrap() = None;
        self.update(|s| s.playing = None);
    }

    /// Forgets what was playing once the page has stopped reporting.
    pub fn expire_playing(&self) {
        let stale = self
            .last_report
            .lock()
            .unwrap()
            .is_some_and(|t| t.elapsed() > PLAYING_STALE);
        if stale {
            self.stopped();
        }
    }

    /// Checks every second whether the replay page went away.
    pub async fn run(&self) {
        let mut tick = tokio::time::interval(Duration::from_secs(1));
        loop {
            tick.tick().await;
            self.expire_playing();
        }
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// A game folder's name: the game's local start date and time, to the minute.
const GAME_FOLDER: &str = "%Y-%m-%d_%H%M";
/// A game starting this many minutes after the newest folder's is another.
const NEW_GAME_AFTER_MIN: i64 = 10;

/// The folder of the game that started at `started`: `2026-12-27_1432`.
pub fn game_folder(started: SystemTime) -> String {
    chrono::DateTime::<chrono::Local>::from(started)
        .format(GAME_FOLDER)
        .to_string()
}

/// `replay-<saved at, ms>-<seconds>s.mp4`
fn clip_name(saved_at: u64, seconds: u32) -> String {
    format!("replay-{saved_at}-{seconds}s.mp4")
}

fn parse_clip_name(file: &str) -> Option<Clip> {
    let rest = file.strip_prefix("replay-")?.strip_suffix("s.mp4")?;
    let (saved_at, seconds) = rest.split_once('-')?;
    Some(Clip {
        file: file.to_string(),
        saved_at: saved_at.parse::<u64>().ok()? as f64,
        seconds: seconds.parse().ok()?,
    })
}

/// A game folder's name back to its start (local time); `None` for
/// anything else.
fn folder_start(name: &str) -> Option<chrono::NaiveDateTime> {
    chrono::NaiveDateTime::parse_from_str(name, GAME_FOLDER).ok()
}

/// The newest game folder in `dir` (the names sort by when the games started).
fn newest_folder(dir: &Path) -> Option<String> {
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| e.file_name().to_str().map(str::to_string))
        .filter(|name| folder_start(name).is_some())
        .max()
}

/// The folder a clip is saved in: the newest game folder, unless the game
/// that started at `started` is a later one (a start 10 minutes or more
/// after the folder's; a pause or a restart of the app shifts the start a
/// little, never that much). Then a folder for it, as for the very first.
fn folder_for(dir: &Path, started: Option<SystemTime>) -> String {
    let newest = newest_folder(dir);
    let Some(started) = started else {
        return newest.unwrap_or_else(|| game_folder(SystemTime::now()));
    };
    let start = chrono::DateTime::<chrono::Local>::from(started).naive_local();
    match newest {
        Some(folder)
            if folder_start(&folder)
                .is_some_and(|at| start < at + chrono::TimeDelta::minutes(NEW_GAME_AFTER_MIN)) =>
        {
            folder
        }
        _ => game_folder(started),
    }
}

/// The clips of the newest game, oldest first.
fn list_clips(dir: &Path) -> Vec<Clip> {
    let Some(folder) = newest_folder(dir) else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(dir.join(&folder)) else {
        return Vec::new();
    };
    let mut clips: Vec<Clip> = entries
        .flatten()
        .filter_map(|e| {
            let mut clip = parse_clip_name(e.file_name().to_str()?)?;
            clip.file = format!("{folder}/{}", clip.file);
            Some(clip)
        })
        .collect();
    clips.sort_by(|a, b| a.saved_at.total_cmp(&b.saved_at).then(a.file.cmp(&b.file)));
    clips
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("replay-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A clip of the game in `FOLDER`.
    fn add_clip(replays: &Replays, saved_at: u64, seconds: u32) -> String {
        add_clip_in(replays, FOLDER, saved_at, seconds)
    }

    const FOLDER: &str = "2026-12-27_1432";

    fn add_clip_in(replays: &Replays, folder: &str, saved_at: u64, seconds: u32) -> String {
        std::fs::create_dir_all(replays.dir().join(folder)).unwrap();
        let file = format!("{folder}/{}", clip_name(saved_at, seconds));
        std::fs::write(replays.dir().join(&file), b"").unwrap();
        replays.refresh_clips();
        file
    }

    fn local(y: i32, mo: u32, d: u32, h: u32, mi: u32) -> SystemTime {
        use chrono::TimeZone;
        chrono::Local
            .with_ymd_and_hms(y, mo, d, h, mi, 0)
            .unwrap()
            .into()
    }

    #[test]
    fn clip_names_round_trip() {
        let clip = parse_clip_name(&clip_name(1_700_000_000_123, 20)).unwrap();
        assert_eq!(clip.saved_at, 1_700_000_000_123.0);
        assert_eq!(clip.seconds, 20);
        assert_eq!(parse_clip_name("notes.txt"), None);
        assert_eq!(parse_clip_name("replay-x-20s.mp4"), None);
    }

    #[test]
    fn plays_the_newest_clip_without_a_queue() {
        let replays = Replays::new(&temp_dir("newest"));
        assert!(replays.playlist().items.is_empty());
        add_clip(&replays, 2_000, 15);
        let newest = add_clip(&replays, 3_000, 30);
        add_clip(&replays, 1_000, 20);
        let playlist = replays.playlist();
        assert!(!playlist.from_queue);
        assert_eq!(playlist.items.len(), 1);
        assert_eq!(playlist.items[0].file, newest);
        assert_eq!(playlist.items[0].url, format!("/replays/{newest}"));
    }

    #[test]
    fn clips_go_in_a_folder_named_after_the_games_start() {
        use chrono::TimeZone;
        let started = chrono::Local
            .with_ymd_and_hms(2026, 12, 27, 14, 32, 59)
            .unwrap();
        assert_eq!(game_folder(started.into()), "2026-12-27_1432");
        assert!(folder_start("2026-12-27_1432").is_some());
        assert!(folder_start("replay-buffer").is_none());
    }

    #[test]
    fn saves_in_the_newest_folder_until_a_later_game() {
        let dir = temp_dir("folder-for");
        // The very first: a folder for the game.
        assert_eq!(
            folder_for(&dir, Some(local(2026, 12, 27, 14, 32))),
            "2026-12-27_1432"
        );
        std::fs::create_dir_all(dir.join("2026-12-27_1432")).unwrap();
        std::fs::create_dir_all(dir.join("2026-12-26_2010")).unwrap();
        // Not a game folder.
        std::fs::create_dir_all(dir.join("misc")).unwrap();
        // The same game, its start shifted by a pause or a restart: the newest folder.
        assert_eq!(
            folder_for(&dir, Some(local(2026, 12, 27, 14, 35))),
            "2026-12-27_1432"
        );
        assert_eq!(
            folder_for(&dir, Some(local(2026, 12, 27, 14, 30))),
            "2026-12-27_1432"
        );
        assert_eq!(folder_for(&dir, None), "2026-12-27_1432");
        // A later game.
        assert_eq!(
            folder_for(&dir, Some(local(2026, 12, 27, 15, 20))),
            "2026-12-27_1520"
        );
    }

    #[test]
    fn lists_and_plays_the_newest_games_clips() {
        let replays = Replays::new(&temp_dir("folders"));
        add_clip_in(&replays, "2026-12-26_2010", 9_000, 20);
        let first = add_clip(&replays, 2_000, 15);
        let newest = add_clip(&replays, 3_000, 30);
        // Not clips.
        std::fs::write(replays.dir().join(FOLDER).join("notes.txt"), b"").unwrap();
        std::fs::write(replays.dir().join(clip_name(5_000, 20)), b"").unwrap();
        replays.refresh_clips();
        let files: Vec<_> = replays
            .snapshot()
            .clips
            .into_iter()
            .map(|c| c.file)
            .collect();
        assert_eq!(files, [first, newest.clone()]);
        let playlist = replays.playlist();
        assert_eq!(playlist.items[0].file, newest);
        assert_eq!(playlist.items[0].url, format!("/replays/{newest}"));
        replays.enqueue(&newest).unwrap();
        replays.delete(&newest).unwrap();
        assert!(!replays.dir().join(&newest).exists());
        assert!(replays.snapshot().queue.is_empty());
    }

    #[test]
    fn plays_the_queue_in_order_and_empties_it() {
        let replays = Replays::new(&temp_dir("queue"));
        let a = add_clip(&replays, 1_000, 15);
        let b = add_clip(&replays, 2_000, 20);
        replays.enqueue(&b).unwrap();
        replays.enqueue(&a).unwrap();
        assert!(replays.enqueue("replay-9-15s.mp4").is_err());

        let playlist = replays.playlist();
        assert!(playlist.from_queue);
        let files: Vec<_> = playlist.items.iter().map(|i| i.file.clone()).collect();
        assert_eq!(files, vec![b.clone(), a.clone()]);

        // The newest clip finishing doesn't touch the queue.
        replays.finished(&b, false);
        assert_eq!(replays.snapshot().queue.len(), 2);
        // Out of order: not the first queued.
        replays.finished(&a, true);
        assert_eq!(replays.snapshot().queue.len(), 2);

        replays.finished(&b, true);
        replays.finished(&a, true);
        assert!(replays.snapshot().queue.is_empty());
        // Back to the newest clip.
        assert_eq!(replays.playlist().items[0].file, b);
    }

    #[test]
    fn a_clip_put_on_air_goes_before_the_queue_once() {
        let replays = Replays::new(&temp_dir("next"));
        let queued = add_clip(&replays, 1_000, 15);
        let new = add_clip(&replays, 2_000, 20);
        replays.enqueue(&queued).unwrap();
        replays.play_next(Some(new.clone()));
        // The page may ask more than once while it loads.
        for _ in 0..2 {
            let playlist = replays.playlist();
            assert!(!playlist.from_queue);
            assert_eq!(playlist.items.len(), 1);
            assert_eq!(playlist.items[0].file, new);
        }
        replays.report_playing(Playing {
            file: new,
            position: 0.1,
            duration: 20.0,
            from_queue: false,
        });
        let playlist = replays.playlist();
        assert!(playlist.from_queue);
        assert_eq!(playlist.items[0].file, queued);
    }

    #[test]
    fn queue_can_be_edited() {
        let replays = Replays::new(&temp_dir("edit"));
        let a = add_clip(&replays, 1_000, 15);
        replays.enqueue(&a).unwrap();
        replays.enqueue(&a).unwrap();
        replays.remove_from_queue(5);
        replays.remove_from_queue(0);
        assert_eq!(replays.snapshot().queue, vec![a.clone()]);
        replays.clear_queue();
        assert!(replays.snapshot().queue.is_empty());
        // A deleted clip leaves the queue.
        replays.enqueue(&a).unwrap();
        std::fs::remove_file(replays.dir().join(&a)).unwrap();
        replays.refresh_clips();
        assert!(replays.snapshot().queue.is_empty());
    }

    #[test]
    fn playing_expires_without_reports() {
        let replays = Replays::new(&temp_dir("playing"));
        replays.report_playing(Playing {
            file: "a".to_string(),
            position: 1.0,
            duration: 15.0,
            from_queue: false,
        });
        replays.expire_playing();
        assert!(replays.snapshot().playing.is_some());
        *replays.last_report.lock().unwrap() = Some(Instant::now() - PLAYING_STALE * 2);
        replays.expire_playing();
        assert!(replays.snapshot().playing.is_none());
    }
}
