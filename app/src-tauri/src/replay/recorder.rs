//! Recording the game window into a rolling buffer with ffmpeg, and cutting
//! clips out of it.
//!
//! ffmpeg writes MPEG-TS to its standard output and the app keeps it in
//! memory ([`RingBuffer`]): one-second chunks, the oldest dropped past
//! [`BUFFER_KEEP`], so nothing is written to disk while recording. MPEG-TS
//! can be joined byte by byte; a clip is the newest chunks joined and the
//! last N seconds of that copied (not re-encoded) into an MP4.
//!
//! On Windows the video is the game window's client area at 60 fps (the
//! game should run borderless or windowed), cropped to the middle of the
//! play field (see [`crop`]) and kept at its size: the replay scene scales
//! it up.
//! With NVENC (an NVIDIA GPU) it is captured on the GPU and never leaves
//! it: the game window alone with Windows Graphics Capture (other windows
//! on top of it don't show), or, if that fails, its area of the screen with
//! Desktop Duplication. Without NVENC, or if both fail, it is copied with
//! GDI as the OCR does. A minimized game window isn't recorded (the
//! Control Panel says so). The sound is the game's only (WASAPI
//! process loopback, see `audio.rs`). Elsewhere recording is unavailable, except for a test
//! pattern with `REPLAY_TEST_SOURCE=1` (for development).
//!
//! ffmpeg is shipped next to the app's executable on Windows (a Tauri
//! sidecar, see `tauri.windows.conf.json`); `FFMPEG_PATH` or the `PATH` are
//! used otherwise.

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use super::{RecordSettings, RecorderStatus, Replays, LENGTHS};

/// The spectator HUD around the recorded part, in px of a 1080p window
/// (measured on a replay at the default HUD scale; it scales with the
/// window's height). The crop stays a few px clear of each:
/// - the scoreboard at the bottom middle, from y≈846;
const HUD_SCOREBOARD_TOP: f64 = 842.0;
/// - the minimap at the bottom right, from x≈1637 (283 px from the right
///   edge), from y≈795, above the crop's bottom: the crop ends left of it;
const HUD_MINIMAP_FROM_RIGHT: f64 = 287.0;
/// - the players' frames down both edges, up to x≈80.
const HUD_SIDE_FRAMES: f64 = 84.0;
/// How much the buffer keeps: the longest clip plus a margin for the cut
/// starting at a key frame.
const BUFFER_KEEP: Duration = Duration::from_secs(33);
/// The buffer's chunks: a clip's start is picked to this precision.
const CHUNK: Duration = Duration::from_secs(1);
/// After ffmpeg stops on its own, wait this long before starting it again.
const RESTART_DELAY: Duration = Duration::from_secs(3);
const TICK: Duration = Duration::from_millis(500);
/// GPU capture that stops within this long is taken as not working here.
const GPU_GRACE: Duration = Duration::from_secs(10);
/// MPEG-TS packets are this many bytes; the buffer holds whole packets only.
const TS_PACKET: usize = 188;

/// Encoders tried in order: the GPU's first, then the CPU.
const ENCODERS: [&str; 4] = ["h264_nvenc", "h264_qsv", "h264_amf", "libx264"];

/// The ffmpeg to run: next to the app, `FFMPEG_PATH`, or the `PATH`.
pub fn ffmpeg_path() -> PathBuf {
    let exe = if cfg!(windows) {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    };
    if let Some(bundled) = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join(exe)))
        .filter(|p| p.is_file())
    {
        return bundled;
    }
    std::env::var_os("FFMPEG_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(exe))
}

fn ffmpeg() -> Command {
    let mut cmd = Command::new(ffmpeg_path());
    cmd.args(["-hide_banner", "-nostats"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // No console window for each ffmpeg run.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// What is recorded.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Source {
    /// The recorded part of the game window ([`crop`]): its window handle,
    /// the part's place on screen and size, and the client area's left edge
    /// on screen and size.
    #[cfg_attr(not(windows), allow(dead_code))]
    Window {
        hwnd: isize,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        client_x: i32,
        client_width: i32,
        client_height: i32,
    },
    /// A test pattern and tone, for development.
    Test,
}

/// How the game window is captured.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Capture {
    /// GDI screen copy (CPU): works everywhere.
    Gdi,
    /// Windows Graphics Capture of the game window alone (ffmpeg's
    /// gfxcapture), straight into NVENC.
    #[cfg_attr(not(windows), allow(dead_code))]
    Wgc,
    /// Desktop Duplication on the GPU (ffmpeg's ddagrab), straight into
    /// NVENC: the monitor (DXGI output) and the window's offset in it.
    #[cfg_attr(not(windows), allow(dead_code))]
    Dda { output: u32, x: i32, y: i32 },
}

impl Capture {
    fn label(self) -> &'static str {
        match self {
            Capture::Gdi => "GDI",
            Capture::Wgc => "GPU・ウィンドウ単位（WGC）",
            Capture::Dda { .. } => "GPU・画面単位（ddagrab）",
        }
    }
}

/// How to capture `source`, after `failed` ways have failed here: with
/// NVENC, Windows Graphics Capture, then Desktop Duplication (when the window
/// sits on one monitor of the first GPU); GDI otherwise.
fn capture_for(source: Source, encoder: &str, failed: u8) -> Capture {
    #[cfg(windows)]
    if let (
        Source::Window {
            x,
            y,
            width,
            height,
            ..
        },
        "h264_nvenc",
    ) = (source, encoder)
    {
        if failed == 0 {
            return Capture::Wgc;
        }
        if failed == 1 {
            if let Some((output, x, y)) = crate::ocr::dxgi_output_for((x, y, width, height)) {
                return Capture::Dda { output, x, y };
            }
        }
    }
    let _ = (source, encoder, failed);
    Capture::Gdi
}

/// Whether the game window is there to record.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(not(windows), allow(dead_code))]
enum Found {
    Closed,
    Minimized,
    Open(Source),
}

/// The source to record, whether the game window is closed or minimized,
/// or why recording is unavailable here.
fn source() -> Result<Found, String> {
    if std::env::var_os("REPLAY_TEST_SOURCE").is_some() {
        return Ok(Found::Open(Source::Test));
    }
    #[cfg(windows)]
    {
        use crate::ocr::GameWindowState;
        Ok(match crate::ocr::game_window_state() {
            GameWindowState::Closed => Found::Closed,
            GameWindowState::Minimized => Found::Minimized,
            GameWindowState::Open { hwnd, rect } => {
                let (x, y, width, height) = crop(rect);
                Found::Open(Source::Window {
                    hwnd,
                    x,
                    y,
                    width,
                    height,
                    client_x: rect.0,
                    client_width: rect.2,
                    client_height: rect.3,
                })
            }
        })
    }
    #[cfg(not(windows))]
    Err("リプレイ録画は Windows でのみ使えます".to_string())
}

/// The part of the game window recorded, as large as the HUD allows: 16:9
/// from the top down to just above the scoreboard, between the players'
/// frames and left of the minimap; centred if that fits, else as far right
/// as the minimap lets it. Sizes are even for the encoder, so 16:9 to within
/// a pixel (the replay scene scales it to the screen). At 1080p: 1496x842
/// from x=137 (it was 1376x774, centred).
#[cfg_attr(not(windows), allow(dead_code))]
fn crop((x, y, width, height): (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
    let scale = height as f64 / 1080.0;
    let even = |n: f64| (n as i32) & !1;
    let left_limit = (HUD_SIDE_FRAMES * scale).ceil() as i32;
    let right_limit = width - (HUD_MINIMAP_FROM_RIGHT * scale).ceil() as i32;
    let mut h = even(HUD_SCOREBOARD_TOP * scale).max(18);
    let mut w = even((h as f64 * 16.0 / 9.0).round());
    if w > right_limit - left_limit {
        w = even((right_limit - left_limit) as f64).max(32);
        h = even(w as f64 * 9.0 / 16.0);
    }
    let left = ((width - w) / 2).min(right_limit - w).max(0);
    (x + left, y, w, h)
}

/// The first encoder that works on this PC (a GPU's may be listed but fail
/// without the GPU), found once. `REPLAY_ENCODER` picks one by name.
fn encoder() -> Result<&'static str, String> {
    static FOUND: OnceLock<Option<&'static str>> = OnceLock::new();
    if let Ok(name) = std::env::var("REPLAY_ENCODER") {
        return Ok(Box::leak(name.into_boxed_str()));
    }
    let found = FOUND.get_or_init(|| {
        ENCODERS.into_iter().find(|enc| {
            ffmpeg()
                .args([
                    "-loglevel",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "color=black:s=640x360:r=30",
                ])
                .args([
                    "-frames:v",
                    "5",
                    "-pix_fmt",
                    "yuv420p",
                    "-c:v",
                    enc,
                    "-f",
                    "null",
                    "-",
                ])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .output()
                .is_ok_and(|out| {
                    if !out.status.success() {
                        // Why a GPU's encoder can't be used (often its driver's age).
                        let err = String::from_utf8_lossy(&out.stderr);
                        log::warn!("replay recorder: {enc} unusable: {}", err.trim());
                    }
                    out.status.success()
                })
        })
    });
    match found {
        Some(enc) => Ok(enc),
        None => match ffmpeg()
            .arg("-version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
        {
            Ok(_) => Err("使える H.264 エンコーダーが見つかりません".to_string()),
            Err(e) => Err(format!(
                "ffmpeg を起動できません（{}）: {e}",
                ffmpeg_path().display()
            )),
        },
    }
}

/// The encoder's options for `settings`: a quality target (lower is
/// better) with a bit rate cap, and how much work it does per frame.
fn encoder_args(encoder: &str, settings: &RecordSettings) -> Vec<String> {
    let (q, max_rate) = match settings.quality.as_str() {
        "high" => (18, "24M"),
        "light" => (26, "6M"),
        _ => (22, "12M"),
    };
    let fast = settings.speed == "fast";
    let q = q.to_string();
    let args: Vec<&str> = match encoder {
        "h264_nvenc" => vec![
            "-preset",
            if fast { "p1" } else { "p4" },
            "-tune",
            if fast { "ll" } else { "hq" },
            "-rc",
            "vbr",
            "-cq",
            &q,
            "-b:v",
            "0",
            "-maxrate",
            max_rate,
            "-bufsize",
            max_rate,
            "-forced-idr",
            "1",
        ],
        "h264_qsv" => vec![
            "-preset",
            if fast { "veryfast" } else { "faster" },
            "-global_quality",
            &q,
            "-maxrate",
            max_rate,
        ],
        "h264_amf" => vec![
            "-quality",
            if fast { "speed" } else { "balanced" },
            "-rc",
            "cqp",
            "-qp_i",
            &q,
            "-qp_p",
            &q,
        ],
        "libx264" => vec![
            "-preset",
            if fast { "ultrafast" } else { "veryfast" },
            "-crf",
            &q,
            "-maxrate",
            max_rate,
            "-bufsize",
            max_rate,
            "-sc_threshold",
            "0",
        ],
        _ => vec![],
    };
    args.into_iter().map(str::to_string).collect()
}

/// The ffmpeg arguments for recording `source` as MPEG-TS on its standard
/// output.
/// `audio` is the raw sound input (`tcp://…`, its rate and channels) when the
/// PC's sound is recorded.
fn record_args(
    source: Source,
    capture: Capture,
    encoder: &str,
    audio: Option<(&str, u32, u16)>,
    settings: &RecordSettings,
) -> Vec<String> {
    let fps_wanted = settings.fps;
    let mut a: Vec<String> = Vec::new();
    let mut push = |args: &[&str]| a.extend(args.iter().map(|s| s.to_string()));
    push(&["-loglevel", "warning"]);
    // Windows Graphics Capture sends a frame only when the window changes.
    let mut constant_rate = false;
    let (fps, filter) = match (source, capture) {
        (
            Source::Window {
                hwnd,
                x,
                width,
                height,
                client_x,
                client_width,
                client_height,
                ..
            },
            Capture::Wgc,
        ) => {
            // The crop is in the client area, not on the screen.
            let left = x - client_x;
            let right = client_width - width - left;
            let bottom = client_height - height;
            let wgc = format!(
                "gfxcapture=hwnd={hwnd}:capture_cursor=0:capture_border=0:display_border=0:max_framerate={fps_wanted}:crop_left={left}:crop_top=0:crop_right={right}:crop_bottom={bottom}"
            );
            push(&["-f", "lavfi", "-i", &wgc]);
            constant_rate = true;
            (fps_wanted, None)
        }
        (Source::Window { width, height, .. }, Capture::Dda { output, x, y }) => {
            let dda = format!(
                "ddagrab=output_idx={output}:framerate={fps_wanted}:draw_mouse=0:offset_x={x}:offset_y={y}:video_size={width}x{height}"
            );
            push(&["-f", "lavfi", "-i", &dda]);
            // GPU frames go to NVENC as they are.
            (fps_wanted, None)
        }
        (
            Source::Window {
                x,
                y,
                width,
                height,
                ..
            },
            Capture::Gdi,
        ) => {
            push(&["-f", "gdigrab", "-framerate", &fps_wanted.to_string()]);
            push(&[
                "-draw_mouse",
                "0",
                "-offset_x",
                &x.to_string(),
                "-offset_y",
                &y.to_string(),
            ]);
            push(&["-video_size", &format!("{width}x{height}"), "-i", "desktop"]);
            (fps_wanted, Some("format=yuv420p".to_string()))
        }
        // Small and slow, so it runs anywhere.
        (Source::Test, _) => {
            push(&["-re", "-f", "lavfi", "-i", "testsrc2=size=640x360:rate=30"]);
            (30, Some("format=yuv420p".to_string()))
        }
    };
    let has_audio = match (source, audio) {
        (Source::Test, _) => {
            push(&[
                "-re",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:sample_rate=48000",
            ]);
            true
        }
        (_, Some((url, rate, channels))) => {
            push(&["-f", "f32le", "-ar", &rate.to_string()]);
            push(&["-ac", &channels.to_string(), "-i", url]);
            true
        }
        (_, None) => false,
    };
    push(&["-map", "0:v"]);
    if has_audio {
        push(&["-map", "1:a"]);
    }
    if let Some(filter) = &filter {
        push(&["-vf", filter]);
    }
    push(&["-r", &fps.to_string()]);
    if constant_rate {
        push(&["-fps_mode", "cfr"]);
    }
    push(&["-c:v", encoder]);
    a.extend(encoder_args(encoder, settings));
    let mut push = |args: &[&str]| a.extend(args.iter().map(|s| s.to_string()));
    // A key frame every half second: clips are cut at key frames.
    push(&[
        "-g",
        &(fps / 2).to_string(),
        "-force_key_frames",
        "expr:gte(t,n_forced*0.5)",
    ]);
    if has_audio {
        push(&["-c:a", "aac", "-b:a", "160k"]);
    }
    push(&["-f", "mpegts", "pipe:1"]);
    a
}

/// A running ffmpeg recording.
struct Recording {
    child: Child,
    source: Source,
    capture: Capture,
    settings: RecordSettings,
    started: Instant,
    encoder: &'static str,
    /// The last lines ffmpeg wrote to stderr, for the error shown.
    log: Arc<Mutex<VecDeque<String>>>,
    #[cfg(windows)]
    audio: Option<super::audio::Pump>,
}

impl Recording {
    /// `failed`: how many ways to capture failed here (see [`capture_for`]).
    /// What ffmpeg writes goes into `buffer`, emptied first.
    fn start(
        source: Source,
        failed: u8,
        settings: RecordSettings,
        buffer: Arc<RingBuffer>,
    ) -> Result<Self, String> {
        let encoder = encoder()?;
        let capture = capture_for(source, encoder, failed);
        buffer.clear();

        #[cfg(windows)]
        let loopback = match super::audio::Loopback::prepare() {
            Ok(l) => Some(l),
            Err(e) => {
                log::warn!("recording without sound: {e}");
                None
            }
        };
        #[cfg(windows)]
        let audio = loopback.as_ref().map(|l| (l.url(), l.rate, l.channels));
        #[cfg(not(windows))]
        let audio: Option<(String, u32, u16)> = None;

        let args = record_args(
            source,
            capture,
            encoder,
            audio.as_ref().map(|(u, r, c)| (u.as_str(), *r, *c)),
            &settings,
        );
        log::info!("replay recorder: ffmpeg {}", args.join(" "));
        let mut child = ffmpeg()
            .args(&args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| {
                format!(
                    "ffmpeg を起動できません（{}）: {e}",
                    ffmpeg_path().display()
                )
            })?;

        if let Some(mut stdout) = child.stdout.take() {
            thread::spawn(move || {
                let mut read = vec![0u8; 64 * 1024];
                // A packet split between two reads waits here for its rest.
                let mut carry: Vec<u8> = Vec::new();
                while let Ok(n) = stdout.read(&mut read) {
                    if n == 0 {
                        break; // ffmpeg stopped
                    }
                    carry.extend_from_slice(&read[..n]);
                    let whole = carry.len() - carry.len() % TS_PACKET;
                    buffer.push(&carry[..whole]);
                    carry.drain(..whole);
                }
            });
        }

        let log = Arc::new(Mutex::new(VecDeque::new()));
        if let Some(stderr) = child.stderr.take() {
            let log = log.clone();
            thread::spawn(move || {
                for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                    log::warn!("ffmpeg: {line}");
                    let mut l = log.lock().unwrap();
                    l.push_back(line);
                    if l.len() > 4 {
                        l.pop_front();
                    }
                }
            });
        }

        Ok(Self {
            child,
            source,
            capture,
            settings,
            started: Instant::now(),
            encoder,
            log,
            #[cfg(windows)]
            audio: loopback.map(|l| l.connect()),
        })
    }

    fn has_audio(&self) -> bool {
        #[cfg(windows)]
        let sound = self.audio.is_some();
        #[cfg(not(windows))]
        let sound = false;
        sound || matches!(self.source, Source::Test)
    }

    /// Why ffmpeg stopped, if it has.
    fn exited(&mut self) -> Option<String> {
        let status = self.child.try_wait().ok()??;
        let log = self.log.lock().unwrap();
        // The generic last line ("Error opening input files: …") says little:
        // the lines before it name what failed.
        let lines: Vec<&str> = log.iter().map(String::as_str).collect();
        Some(format!(
            "ffmpeg が止まりました（{}、{status}）{}{}",
            self.capture.label(),
            if lines.is_empty() { "" } else { ": " },
            lines.join(" / ")
        ))
    }

    /// Asks ffmpeg to finish ("q"), then kills it if it doesn't.
    fn stop(mut self) {
        #[cfg(windows)]
        drop(self.audio.take());
        if let Some(mut stdin) = self.child.stdin.take() {
            let _ = stdin.write_all(b"q\n");
        }
        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline {
            if let Ok(Some(_)) = self.child.try_wait() {
                return;
            }
            thread::sleep(Duration::from_millis(50));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The recording's last [`BUFFER_KEEP`] in memory: MPEG-TS in chunks of
/// about [`CHUNK`], whole packets only.
#[derive(Default)]
pub struct RingBuffer {
    chunks: Mutex<VecDeque<(Instant, Vec<u8>)>>,
}

impl RingBuffer {
    fn clear(&self) {
        self.chunks.lock().unwrap().clear();
    }

    fn push(&self, packets: &[u8]) {
        if packets.is_empty() {
            return;
        }
        let now = Instant::now();
        let mut chunks = self.chunks.lock().unwrap();
        match chunks.back_mut() {
            Some((started, bytes)) if now.duration_since(*started) < CHUNK => {
                bytes.extend_from_slice(packets)
            }
            _ => chunks.push_back((now, packets.to_vec())),
        }
        while chunks
            .front()
            .is_some_and(|(started, _)| now.duration_since(*started) > BUFFER_KEEP)
        {
            chunks.pop_front();
        }
    }

    /// The chunks begun in the last `within`, joined.
    fn recent(&self, within: Duration) -> Vec<u8> {
        let now = Instant::now();
        let chunks = self.chunks.lock().unwrap();
        chunks
            .iter()
            .filter(|(started, _)| now.duration_since(*started) <= within)
            .flat_map(|(_, bytes)| bytes.iter().copied())
            .collect()
    }

    /// Seconds recorded so far (up to the longest clip).
    pub fn seconds(&self) -> u32 {
        let chunks = self.chunks.lock().unwrap();
        let held = chunks
            .front()
            .map_or(0, |(started, _)| started.elapsed().as_secs() as u32);
        held.min(LENGTHS[LENGTHS.len() - 1])
    }

    /// Bytes held, for the tests.
    #[cfg(test)]
    fn len(&self) -> usize {
        self.chunks
            .lock()
            .unwrap()
            .iter()
            .map(|(_, b)| b.len())
            .sum()
    }
}

/// Keeps ffmpeg recording while recording is turned on: starts it when the
/// game window opens, restarts it when the window moves or ffmpeg stops.
pub fn run(replays: Arc<Replays>) {
    thread::spawn(move || {
        let mut recording: Option<Recording> = None;
        let mut retry_at = Instant::now();
        let mut last_error: Option<String> = None;
        // Ways to capture that failed here (see `capture_for`).
        let mut failed: u8 = 0;
        loop {
            thread::sleep(TICK);
            let snapshot = replays.snapshot();
            let enabled = snapshot.recorder.enabled;
            let settings = snapshot.settings;
            let status =
                |state: &str, error: Option<String>, rec: Option<&Recording>| RecorderStatus {
                    enabled,
                    state: state.to_string(),
                    error,
                    encoder: rec.map(|r| r.encoder.to_string()),
                    capture: rec.map(|r| r.capture.label().to_string()),
                    audio: rec.is_some_and(Recording::has_audio),
                    buffered: rec.map_or(0, |_| replays.buffer().seconds()),
                };
            if !enabled {
                if let Some(r) = recording.take() {
                    r.stop();
                }
                last_error = None;
                replays.set_recorder_status(status("off", None, None));
                continue;
            }

            if let Some(r) = recording.as_mut() {
                if let Some(e) = r.exited() {
                    log::warn!("{e}");
                    // GPU capture that fails right away (another GPU, an old
                    // driver): use GDI from now on.
                    if r.capture != Capture::Gdi && r.started.elapsed() < GPU_GRACE {
                        log::warn!(
                            "replay recorder: {} failed, trying the next way",
                            r.capture.label()
                        );
                        failed += 1;
                    }
                    recording = None;
                    last_error = Some(e.clone());
                    retry_at = Instant::now() + RESTART_DELAY;
                    replays.set_recorder_status(status("error", Some(e), None));
                    continue;
                }
                // The window moved or was resized (or closed), or the
                // settings changed: start over.
                let current = source().ok();
                if current != Some(Found::Open(r.source)) || r.settings != settings {
                    if let Some(r) = recording.take() {
                        r.stop();
                    }
                    continue;
                }
                replays.set_recorder_status(status("recording", None, recording.as_ref()));
                continue;
            }

            if Instant::now() < retry_at {
                continue;
            }
            match source() {
                Err(e) => replays.set_recorder_status(status("unsupported", Some(e), None)),
                Ok(Found::Closed) => replays.set_recorder_status(status("no-window", None, None)),
                Ok(Found::Minimized) => {
                    replays.set_recorder_status(status("minimized", None, None))
                }
                Ok(Found::Open(src)) => {
                    replays.set_recorder_status(status("starting", last_error.clone(), None));
                    match Recording::start(src, failed, settings.clone(), replays.buffer().clone())
                    {
                        Ok(r) => recording = Some(r),
                        Err(e) => {
                            last_error = Some(e.clone());
                            retry_at = Instant::now() + RESTART_DELAY;
                            replays.set_recorder_status(status("error", Some(e), None));
                        }
                    }
                }
            }
        }
    });
}

/// Waits (up to a few seconds) for the recorder to stop ffmpeg after
/// recording was turned off.
pub fn wait_stopped(replays: &Replays) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline && replays.snapshot().recorder.state != "off" {
        thread::sleep(Duration::from_millis(50));
    }
}

/// Cuts the last `seconds` of the buffer into an MP4 at `out`.
pub fn save_clip(
    buffer: &RingBuffer,
    tmp_dir: &Path,
    out: &Path,
    seconds: u32,
) -> Result<(), String> {
    // A few seconds more than needed: the cut starts at a key frame.
    let recent = buffer.recent(Duration::from_secs(seconds as u64 + 3));
    if recent.is_empty() {
        return Err("録画されていません（「リプレイ録画」を ON にしてください）".to_string());
    }
    // ffmpeg cuts from the end of a file it can seek in: the snapshot goes
    // to a temporary file while saving only.
    let joined = tmp_dir.join("clip.tmp.ts");
    std::fs::write(&joined, &recent).map_err(|e| format!("{}: {e}", joined.display()))?;
    let tmp_out = out.with_extension("tmp.mp4");
    let output = ffmpeg()
        .args([
            "-y",
            "-loglevel",
            "error",
            "-sseof",
            &format!("-{seconds}"),
            "-i",
        ])
        .arg(&joined)
        .args([
            "-map",
            "0",
            "-c",
            "copy",
            "-avoid_negative_ts",
            "make_zero",
            "-movflags",
            "+faststart",
        ])
        .arg(&tmp_out)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| {
            format!(
                "ffmpeg を起動できません（{}）: {e}",
                ffmpeg_path().display()
            )
        });
    let _ = std::fs::remove_file(&joined);
    let output = output?;
    if !output.status.success() {
        let _ = std::fs::remove_file(&tmp_out);
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "保存できませんでした: {}",
            err.lines().last().unwrap_or("ffmpeg のエラー")
        ));
    }
    // Only finished files get the clip's name: the folder never lists a half-written clip.
    std::fs::rename(&tmp_out, out).map_err(|e| format!("{}: {e}", out.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crops_the_middle_above_the_scoreboard() {
        // Clear of the scoreboard (y 846), the minimap (x 1637) and the
        // players' frames (x 80) at 1080p.
        assert_eq!(crop((0, 0, 1920, 1080)), (137, 0, 1496, 842));
        assert_eq!(crop((100, 50, 2560, 1440)), (100 + 183, 50, 1994, 1122));
        for rect in [
            (0, 0, 1920, 1080),
            (0, 0, 2560, 1440),
            (0, 0, 1280, 720),
            (0, 0, 3840, 2160),
        ] {
            let (x, _, w, h) = crop(rect);
            let scale = rect.3 as f64 / 1080.0;
            // 16:9 to within a pixel; even; inside the window and the HUD.
            assert!((w as f64 * 9.0 - h as f64 * 16.0).abs() <= 16.0, "{rect:?}");
            assert!(w % 2 == 0 && h % 2 == 0, "{rect:?}");
            assert!(h as f64 <= 846.0 * scale, "{rect:?}");
            assert!(x as f64 >= 80.0 * scale, "{rect:?}");
            assert!((x + w) as f64 <= rect.2 as f64 - 283.0 * scale, "{rect:?}");
        }
    }

    #[test]
    fn window_args_capture_the_area_at_its_size() {
        let src = Source::Window {
            hwnd: 0x1234,
            x: 10,
            y: 20,
            width: 2560,
            height: 1440,
            client_x: 10,
            client_width: 2560,
            client_height: 1440,
        };
        let args = record_args(
            src,
            Capture::Gdi,
            "libx264",
            Some(("tcp://127.0.0.1:5000?listen=1", 48000, 2)),
            &RecordSettings::default(),
        );
        let joined = args.join(" ");
        assert!(joined.contains("-f gdigrab -framerate 60 -draw_mouse 0 -offset_x 10 -offset_y 20 -video_size 2560x1440 -i desktop"));
        assert!(joined.contains("-f f32le -ar 48000 -ac 2 -i tcp://127.0.0.1:5000?listen=1"));
        assert!(joined.contains("-map 0:v -map 1:a"));
        assert!(!joined.contains("scale="));
        assert!(joined.contains("-c:v libx264 -preset veryfast"));
        assert!(joined.contains("-g 30"));
        assert!(joined.ends_with("-f mpegts pipe:1"));
    }

    #[test]
    fn window_args_without_sound_map_video_only() {
        let src = Source::Window {
            hwnd: 0x1234,
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
            client_x: 0,
            client_width: 1920,
            client_height: 1080,
        };
        let joined = record_args(
            src,
            Capture::Gdi,
            "h264_nvenc",
            None,
            &RecordSettings::default(),
        )
        .join(" ");
        assert!(!joined.contains("1:a"));
        assert!(!joined.contains("-c:a"));
        assert!(joined.contains("-c:v h264_nvenc -preset p4"));
    }

    #[test]
    fn gpu_capture_goes_straight_to_nvenc() {
        let src = Source::Window {
            hwnd: 0x1234,
            x: 1920,
            y: 0,
            width: 1920,
            height: 1080,
            client_x: 1920,
            client_width: 1920,
            client_height: 1080,
        };
        let dda = Capture::Dda {
            output: 1,
            x: 0,
            y: 0,
        };
        let light = RecordSettings {
            fps: 30,
            quality: "light".to_string(),
            speed: "fast".to_string(),
        };
        let joined = record_args(src, dda, "h264_nvenc", None, &light).join(" ");
        assert!(joined.contains(
            "-f lavfi -i ddagrab=output_idx=1:framerate=30:draw_mouse=0:offset_x=0:offset_y=0:video_size=1920x1080"
        ));
        assert!(!joined.contains("-vf"), "{joined}");
        assert!(joined.contains("-c:v h264_nvenc -preset p1 -tune ll -rc vbr -cq 26"));
        assert!(joined.contains("-maxrate 6M"));
        assert!(joined.contains("-r 30"));
        assert!(joined.contains("-g 15"));
    }

    #[test]
    fn wgc_captures_the_window_cropped_in_its_client_area() {
        let src = Source::Window {
            hwnd: 4660,
            x: 137,
            y: 0,
            width: 1496,
            height: 842,
            client_x: 0,
            client_width: 1920,
            client_height: 1080,
        };
        let joined = record_args(
            src,
            Capture::Wgc,
            "h264_nvenc",
            None,
            &RecordSettings::default(),
        )
        .join(" ");
        assert!(joined.contains(
            "gfxcapture=hwnd=4660:capture_cursor=0:capture_border=0:display_border=0:max_framerate=60:crop_left=137:crop_top=0:crop_right=287:crop_bottom=238"
        ), "{joined}");
        assert!(joined.contains("-fps_mode cfr"));
        assert!(!joined.contains("-vf"));
    }

    #[test]
    fn ring_buffer_keeps_whole_chunks_and_forgets_on_clear() {
        let buffer = RingBuffer::default();
        buffer.push(&[1u8; TS_PACKET * 2]);
        buffer.push(&[2u8; TS_PACKET]);
        assert_eq!(buffer.len(), TS_PACKET * 3);
        assert_eq!(buffer.recent(Duration::from_secs(5)).len(), TS_PACKET * 3);
        // Chunks begun too long ago are dropped at the next push.
        buffer.chunks.lock().unwrap().front_mut().unwrap().0 -= BUFFER_KEEP + CHUNK;
        buffer.push(&[3u8; TS_PACKET]);
        assert_eq!(buffer.recent(Duration::from_secs(5)), vec![3u8; TS_PACKET]);
        buffer.clear();
        assert_eq!(buffer.len(), 0);
        assert_eq!(buffer.seconds(), 0);
    }

    /// Records the test pattern for a few seconds and saves a clip: needs
    /// ffmpeg (`cargo test -- --ignored`).
    #[test]
    #[ignore]
    fn records_and_saves_with_ffmpeg() {
        let dir = std::env::temp_dir().join(format!("replay-rec-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("REPLAY_ENCODER", "libx264");
        let buffer = Arc::new(RingBuffer::default());
        let rec =
            Recording::start(Source::Test, 0, RecordSettings::default(), buffer.clone()).unwrap();
        thread::sleep(Duration::from_secs(18));
        let out = dir.join("clip.mp4");
        let saved = save_clip(&buffer, &dir, &out, 15);
        rec.stop();
        saved.unwrap();
        let probe = Command::new("ffprobe")
            .args([
                "-v",
                "error",
                "-show_entries",
                "format=duration:stream=codec_type",
                "-of",
                "csv=p=0",
            ])
            .arg(&out)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&probe.stdout).to_string();
        println!("{text}");
        assert!(text.contains("video") && text.contains("audio"), "{text}");
        let duration: f64 = text
            .lines()
            .filter_map(|l| l.trim().parse().ok())
            .next()
            .unwrap();
        assert!((14.0..=16.5).contains(&duration), "duration {duration}");
    }
}
