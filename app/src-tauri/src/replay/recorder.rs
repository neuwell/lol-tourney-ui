//! Recording the game window into a rolling buffer with ffmpeg, and cutting
//! clips out of it.
//!
//! ffmpeg writes one-second MPEG-TS segments, reusing [`SEGMENTS`] file
//! names in turn, so the buffer always holds the last ~45 seconds. MPEG-TS
//! files can be joined byte by byte; a clip is the newest segments joined
//! and the last N seconds of that copied (not re-encoded) into an MP4.
//!
//! On Windows the video is the game window's client area at 60 fps (the
//! game should run borderless or windowed), cropped to the middle of the
//! play field (see [`crop`]) and kept at its size: the replay scene scales
//! it up.
//! With NVENC (an NVIDIA GPU) it is captured on the GPU (Desktop
//! Duplication) and never leaves it; otherwise, or if that fails, it is
//! copied with GDI as the OCR does. The sound is the game's only (WASAPI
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
use std::time::{Duration, Instant, SystemTime};

use super::{RecordSettings, RecorderStatus, Replays, LENGTHS};

/// How far down the crop reaches, as a fraction of the window's height:
/// just above the spectator's scoreboard and replay timeline (from y≈785 at
/// 1080p; 774 is the nearest 16:9 height in steps of 18 px).
const CROP_BOTTOM: f64 = 774.0 / 1080.0;
/// Segment file names reused in turn: more than the longest clip plus margin.
const SEGMENTS: u32 = 45;
/// After ffmpeg stops on its own, wait this long before starting it again.
const RESTART_DELAY: Duration = Duration::from_secs(3);
const TICK: Duration = Duration::from_millis(500);
/// GPU capture that stops within this long is taken as not working here.
const GPU_GRACE: Duration = Duration::from_secs(10);
/// MPEG-TS packets are this many bytes; a segment still being written is cut
/// to whole packets.
const TS_PACKET: u64 = 188;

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
    /// The game window's client area on screen.
    #[cfg_attr(not(windows), allow(dead_code))]
    Window {
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    },
    /// A test pattern and tone, for development.
    Test,
}

/// How the game window is captured.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Capture {
    /// GDI screen copy (CPU): works everywhere.
    Gdi,
    /// Desktop Duplication on the GPU (ffmpeg's ddagrab), straight into
    /// NVENC: the monitor (DXGI output) and the window's offset in it.
    #[cfg_attr(not(windows), allow(dead_code))]
    Dda { output: u32, x: i32, y: i32 },
}

impl Capture {
    fn label(self) -> &'static str {
        match self {
            Capture::Gdi => "GDI",
            Capture::Dda { .. } => "GPU（ddagrab）",
        }
    }
}

/// GPU capture for `source` when NVENC encodes and the window sits on one
/// monitor of the first GPU; GDI otherwise.
fn capture_for(source: Source, encoder: &str) -> Capture {
    #[cfg(windows)]
    if let (
        Source::Window {
            x,
            y,
            width,
            height,
        },
        "h264_nvenc",
    ) = (source, encoder)
    {
        if let Some((output, x, y)) = crate::ocr::dxgi_output_for((x, y, width, height)) {
            return Capture::Dda { output, x, y };
        }
    }
    let _ = (source, encoder);
    Capture::Gdi
}

/// The source to record, `Ok(None)` while the game window isn't open, or why
/// recording is unavailable here.
fn source() -> Result<Option<Source>, String> {
    if std::env::var_os("REPLAY_TEST_SOURCE").is_some() {
        return Ok(Some(Source::Test));
    }
    #[cfg(windows)]
    {
        Ok(crate::ocr::game_window_rect().map(|rect| {
            let (x, y, width, height) = crop(rect);
            Source::Window {
                x,
                y,
                width,
                height,
            }
        }))
    }
    #[cfg(not(windows))]
    Err("録画は Windows でのみ使えます".to_string())
}

/// The part of the game window recorded: from the top down to just above
/// the scoreboard, 16:9, centred (the side panels and the minimap fall
/// outside). Sizes are multiples of 18 px high (32 px wide), so they stay
/// exactly 16:9 and even for the encoder. At 1080p: 1376x774 from x=272.
#[cfg_attr(not(windows), allow(dead_code))]
fn crop((x, y, width, height): (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
    let h = ((height as f64 * CROP_BOTTOM) as i32 / 18 * 18).max(18);
    let w = (h / 9 * 16).min(width / 32 * 32);
    let h = w / 16 * 9;
    (x + (width - w) / 2, y, w, h)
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
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|s| s.success())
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

/// The ffmpeg arguments for recording `source` into `buffer_dir`.
/// `audio` is the raw sound input (`tcp://…`, its rate and channels) when the
/// PC's sound is recorded.
fn record_args(
    source: Source,
    capture: Capture,
    encoder: &str,
    audio: Option<(&str, u32, u16)>,
    settings: &RecordSettings,
    buffer_dir: &Path,
) -> Vec<String> {
    let fps_wanted = settings.fps;
    let mut a: Vec<String> = Vec::new();
    let mut push = |args: &[&str]| a.extend(args.iter().map(|s| s.to_string()));
    push(&["-loglevel", "warning"]);
    let (fps, filter) = match (source, capture) {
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
            },
            Capture::Gdi,
        ) => {
            push(&[
                "-thread_queue_size",
                "512",
                "-f",
                "gdigrab",
                "-framerate",
                &fps_wanted.to_string(),
            ]);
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
            push(&[
                "-thread_queue_size",
                "1024",
                "-f",
                "f32le",
                "-ar",
                &rate.to_string(),
            ]);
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
    push(&[
        "-f",
        "segment",
        "-segment_time",
        "1",
        "-segment_format",
        "mpegts",
    ]);
    push(&[
        "-segment_wrap",
        &SEGMENTS.to_string(),
        "-reset_timestamps",
        "0",
    ]);
    a.push(buffer_dir.join("seg%02d.ts").display().to_string());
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
    /// `gpu`: whether GPU capture may be used (it is given up on after it fails).
    fn start(
        source: Source,
        gpu: bool,
        settings: RecordSettings,
        buffer_dir: &Path,
    ) -> Result<Self, String> {
        let encoder = encoder()?;
        let capture = if gpu {
            capture_for(source, encoder)
        } else {
            Capture::Gdi
        };
        clear_buffer(buffer_dir);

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
            buffer_dir,
        );
        log::info!("replay recorder: ffmpeg {}", args.join(" "));
        let mut child = ffmpeg()
            .args(&args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| {
                format!(
                    "ffmpeg を起動できません（{}）: {e}",
                    ffmpeg_path().display()
                )
            })?;

        let log = Arc::new(Mutex::new(VecDeque::new()));
        if let Some(stderr) = child.stderr.take() {
            let log = log.clone();
            thread::spawn(move || {
                for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                    log::warn!("ffmpeg: {line}");
                    let mut l = log.lock().unwrap();
                    l.push_back(line);
                    if l.len() > 5 {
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
        Some(match log.back() {
            Some(line) => format!("ffmpeg が止まりました（{status}）: {line}"),
            None => format!("ffmpeg が止まりました（{status}）"),
        })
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

fn clear_buffer(buffer_dir: &Path) {
    if let Ok(entries) = std::fs::read_dir(buffer_dir) {
        for e in entries.flatten() {
            if e.path().extension().is_some_and(|x| x == "ts") {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

/// Keeps ffmpeg recording while recording is turned on: starts it when the
/// game window opens, restarts it when the window moves or ffmpeg stops.
pub fn run(replays: Arc<Replays>) {
    thread::spawn(move || {
        let mut recording: Option<Recording> = None;
        let mut retry_at = Instant::now();
        let mut last_error: Option<String> = None;
        let mut gpu = true;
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
                    buffered: rec.map_or(0, |r| {
                        (r.started.elapsed().as_secs() as u32).min(LENGTHS[LENGTHS.len() - 1])
                    }),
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
                    if matches!(r.capture, Capture::Dda { .. }) && r.started.elapsed() < GPU_GRACE {
                        log::warn!("replay recorder: GPU capture failed, using GDI");
                        gpu = false;
                    }
                    recording = None;
                    last_error = Some(e.clone());
                    retry_at = Instant::now() + RESTART_DELAY;
                    replays.set_recorder_status(status("error", Some(e), None));
                    continue;
                }
                // The window moved or was resized (or closed), or the
                // settings changed: start over.
                let current = source().ok().flatten();
                if current != Some(r.source) || r.settings != settings {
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
                Ok(None) => replays.set_recorder_status(status("no-window", None, None)),
                Ok(Some(src)) => {
                    replays.set_recorder_status(status("starting", last_error.clone(), None));
                    match Recording::start(src, gpu, settings.clone(), replays.buffer_dir()) {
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

/// The buffer's segments written in the last `within`, oldest first.
fn recent_segments(buffer_dir: &Path, within: Duration) -> Vec<PathBuf> {
    let now = SystemTime::now();
    let Ok(entries) = std::fs::read_dir(buffer_dir) else {
        return Vec::new();
    };
    let mut segments: Vec<(SystemTime, PathBuf)> = entries
        .flatten()
        .filter(|e| {
            let name = e.file_name();
            let name = name.to_string_lossy();
            name.starts_with("seg") && name.ends_with(".ts")
        })
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .filter(|(t, _)| now.duration_since(*t).map_or(true, |age| age <= within))
        .collect();
    segments.sort();
    segments.into_iter().map(|(_, p)| p).collect()
}

/// Cuts the last `seconds` of the buffer into an MP4 at `out`.
pub fn save_clip(buffer_dir: &Path, out: &Path, seconds: u32) -> Result<(), String> {
    // A few segments more than needed: the cut starts at a key frame.
    let segments = recent_segments(buffer_dir, Duration::from_secs(seconds as u64 + 4));
    if segments.is_empty() {
        return Err("録画されていません（録画を ON にしてください）".to_string());
    }
    let joined = buffer_dir.join("clip.tmp.ts");
    {
        let mut w = std::io::BufWriter::new(
            std::fs::File::create(&joined).map_err(|e| format!("{}: {e}", joined.display()))?,
        );
        for seg in &segments {
            let Ok(f) = std::fs::File::open(seg) else {
                continue;
            };
            // The newest is still being written: whole packets only.
            let len = f.metadata().map(|m| m.len()).unwrap_or(0);
            let whole = len - len % TS_PACKET;
            std::io::copy(&mut f.take(whole), &mut w).map_err(|e| e.to_string())?;
        }
        w.flush().map_err(|e| e.to_string())?;
    }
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
        assert_eq!(crop((0, 0, 1920, 1080)), (272, 0, 1376, 774));
        assert_eq!(crop((100, 50, 2560, 1440)), (100 + 368, 50, 1824, 1026));
        for rect in [
            (0, 0, 1920, 1080),
            (0, 0, 2560, 1440),
            (0, 0, 1280, 720),
            (0, 0, 3840, 2160),
        ] {
            let (_, _, w, h) = crop(rect);
            assert_eq!(w * 9, h * 16, "{rect:?}");
            assert!(
                w % 2 == 0 && h % 2 == 0 && w <= rect.2 && h <= rect.3,
                "{rect:?}"
            );
        }
    }

    #[test]
    fn window_args_capture_the_area_at_its_size() {
        let src = Source::Window {
            x: 10,
            y: 20,
            width: 2560,
            height: 1440,
        };
        let args = record_args(
            src,
            Capture::Gdi,
            "libx264",
            Some(("tcp://127.0.0.1:5000?listen=1", 48000, 2)),
            &RecordSettings::default(),
            Path::new("buf"),
        );
        let joined = args.join(" ");
        assert!(joined.contains("-f gdigrab -framerate 60 -draw_mouse 0 -offset_x 10 -offset_y 20 -video_size 2560x1440 -i desktop"));
        assert!(joined.contains("-f f32le -ar 48000 -ac 2 -i tcp://127.0.0.1:5000?listen=1"));
        assert!(joined.contains("-map 0:v -map 1:a"));
        assert!(!joined.contains("scale="));
        assert!(joined.contains("-c:v libx264 -preset veryfast"));
        assert!(joined.contains("-g 30"));
        assert!(joined.contains("-segment_wrap 45"));
        assert!(args.last().unwrap().ends_with("seg%02d.ts"));
    }

    #[test]
    fn window_args_without_sound_map_video_only() {
        let src = Source::Window {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        };
        let joined = record_args(
            src,
            Capture::Gdi,
            "h264_nvenc",
            None,
            &RecordSettings::default(),
            Path::new("buf"),
        )
        .join(" ");
        assert!(!joined.contains("1:a"));
        assert!(!joined.contains("-c:a"));
        assert!(joined.contains("-c:v h264_nvenc -preset p4"));
    }

    #[test]
    fn gpu_capture_goes_straight_to_nvenc() {
        let src = Source::Window {
            x: 1920,
            y: 0,
            width: 1920,
            height: 1080,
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
        let joined = record_args(src, dda, "h264_nvenc", None, &light, Path::new("buf")).join(" ");
        assert!(joined.contains(
            "-f lavfi -i ddagrab=output_idx=1:framerate=30:draw_mouse=0:offset_x=0:offset_y=0:video_size=1920x1080"
        ));
        assert!(!joined.contains("-vf"), "{joined}");
        assert!(joined.contains("-c:v h264_nvenc -preset p1 -tune ll -rc vbr -cq 26"));
        assert!(joined.contains("-maxrate 6M"));
        assert!(joined.contains("-r 30"));
        assert!(joined.contains("-g 15"));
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
        let rec = Recording::start(Source::Test, true, RecordSettings::default(), &dir).unwrap();
        thread::sleep(Duration::from_secs(18));
        let out = dir.join("clip.mp4");
        let saved = save_clip(&dir, &out, 15);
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
