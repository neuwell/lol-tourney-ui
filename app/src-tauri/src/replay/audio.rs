//! Windows: the game's own sound only (WASAPI process loopback of the
//! game's process, Windows 10 2004 or later), sent to ffmpeg as raw 32-bit
//! float stereo at 48 kHz over a local TCP connection that ffmpeg listens on.
//! Voice chat, music and the casters' tools on the same PC are left out.
//!
//! Nothing may arrive while the game is silent, and the capture's clock is
//! not ffmpeg's: the samples are paced by the wall clock here, with silence
//! filling the gaps and any excess dropped, so the sound stays in step with
//! the video however long the recording runs.

use std::collections::VecDeque;
use std::io::Write;
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use wasapi::{AudioClient, Direction, SampleType, StreamMode, WaveFormat};

const RATE: u32 = 48_000;
const CHANNELS: u16 = 2;

/// How long to keep trying to reach ffmpeg's listening socket.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const PUMP_TICK: Duration = Duration::from_millis(10);
/// Late samples this far behind the clock still go out; beyond it, silence.
const SLACK: Duration = Duration::from_millis(60);
/// Samples queued beyond this ahead of the clock are dropped.
const MAX_AHEAD: Duration = Duration::from_millis(250);

/// The game process to record and a free port for ffmpeg to listen on.
pub struct Loopback {
    pub rate: u32,
    pub channels: u16,
    port: u16,
    pid: u32,
}

impl Loopback {
    pub fn prepare() -> Result<Self, String> {
        let pid = crate::ocr::game_process_id().ok_or("ゲームのプロセスが見つかりません")?;
        let port = TcpListener::bind(("127.0.0.1", 0))
            .and_then(|l| l.local_addr())
            .map_err(|e| e.to_string())?
            .port();
        Ok(Self {
            rate: RATE,
            channels: CHANNELS,
            port,
            pid,
        })
    }

    /// The input ffmpeg reads the sound from.
    pub fn url(&self) -> String {
        format!("tcp://127.0.0.1:{}?listen=1", self.port)
    }

    /// Starts sending the sound once ffmpeg (started with [`Self::url`]) listens.
    pub fn connect(self) -> Pump {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        thread::spawn(move || {
            if let Err(e) = pump(&self, &flag) {
                log::warn!("replay sound: {e}");
            }
        });
        Pump { stop }
    }
}

/// Sends the sound until dropped.
pub struct Pump {
    stop: Arc<AtomicBool>,
}

impl Drop for Pump {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn pump(loopback: &Loopback, stop: &AtomicBool) -> Result<(), String> {
    let deadline = Instant::now() + CONNECT_TIMEOUT;
    let mut socket = loop {
        match TcpStream::connect(("127.0.0.1", loopback.port)) {
            Ok(s) => break s,
            Err(_) if Instant::now() < deadline && !stop.load(Ordering::Relaxed) => {
                thread::sleep(Duration::from_millis(50))
            }
            Err(e) => return Err(format!("ffmpeg に接続できません: {e}")),
        }
    };
    let _ = socket.set_nodelay(true);

    let (tx, rx) = mpsc::channel::<Vec<f32>>();
    let pid = loopback.pid;
    let capturing = Arc::new(AtomicBool::new(true));
    let capture_flag = capturing.clone();
    let capture = thread::spawn(move || {
        if let Err(e) = capture(pid, &tx, &capture_flag) {
            log::warn!("replay sound: {e}");
        }
    });

    let per_second = loopback.rate as f64 * loopback.channels as f64;
    let samples = |d: Duration| (d.as_secs_f64() * per_second) as u64;
    let channels = loopback.channels as u64;
    let start = Instant::now();
    let mut sent: u64 = 0;
    let mut pending: Vec<f32> = Vec::new();
    let mut bytes: Vec<u8> = Vec::new();
    while !stop.load(Ordering::Relaxed) {
        thread::sleep(PUMP_TICK);
        while let Ok(chunk) = rx.try_recv() {
            pending.extend(chunk);
        }
        let due = samples(start.elapsed());
        // Too much queued (a burst after a stall): keep only the newest.
        let keep = samples(MAX_AHEAD) as usize + due.saturating_sub(sent) as usize;
        if pending.len() > keep {
            let excess = pending.len() - keep;
            pending.drain(..excess - excess % channels as usize);
        }
        let mut out = (due.saturating_sub(sent) as usize).min(pending.len());
        out -= out % channels as usize;
        bytes.clear();
        for s in pending.drain(..out) {
            bytes.extend_from_slice(&s.to_le_bytes());
        }
        sent += out as u64;
        // Nothing playing (or late): silence up to the clock, less the slack.
        let behind = due.saturating_sub(sent).saturating_sub(samples(SLACK));
        let silence = behind - behind % channels;
        bytes.resize(bytes.len() + silence as usize * 4, 0);
        sent += silence;
        if !bytes.is_empty() && socket.write_all(&bytes).is_err() {
            break; // ffmpeg stopped
        }
    }
    capturing.store(false, Ordering::Relaxed);
    let _ = capture.join();
    Ok(())
}

/// Captures the game process's sound (and its child processes') until
/// `running` turns false, sending it as f32 samples.
fn capture(pid: u32, tx: &mpsc::Sender<Vec<f32>>, running: &AtomicBool) -> Result<(), String> {
    let _ = wasapi::initialize_mta();
    let format = WaveFormat::new(
        32,
        32,
        &SampleType::Float,
        RATE as usize,
        CHANNELS as usize,
        None,
    );
    let mut client = AudioClient::new_application_loopback_client(pid, true).map_err(|e| {
        format!("ゲームの音を取り込めません（Windows 10 2004 以降が必要です）: {e}")
    })?;
    let mode = StreamMode::EventsShared {
        autoconvert: true,
        buffer_duration_hns: 0,
    };
    client
        .initialize_client(&format, &Direction::Capture, &mode)
        .map_err(|e| e.to_string())?;
    let event = client.set_get_eventhandle().map_err(|e| e.to_string())?;
    let capture = client.get_audiocaptureclient().map_err(|e| e.to_string())?;
    client.start_stream().map_err(|e| e.to_string())?;
    let mut bytes: VecDeque<u8> = VecDeque::new();
    while running.load(Ordering::Relaxed) {
        // Times out while the game is silent: just look again.
        if event.wait_for_event(100).is_err() {
            continue;
        }
        if capture.read_from_device_to_deque(&mut bytes).is_err() {
            break;
        }
        let whole = bytes.len() - bytes.len() % 4;
        let samples: Vec<f32> = bytes
            .drain(..whole)
            .collect::<Vec<u8>>()
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect();
        if !samples.is_empty() && tx.send(samples).is_err() {
            break;
        }
    }
    let _ = client.stop_stream();
    Ok(())
}
