//! Windows: what the PC plays (the default output device, WASAPI loopback
//! through cpal), sent to ffmpeg as raw 32-bit float samples over a local
//! TCP connection that ffmpeg listens on.
//!
//! WASAPI loopback delivers nothing while nothing plays, and its clock is
//! not ffmpeg's: the samples are paced by the wall clock here, with silence
//! filling the gaps and any excess dropped, so the sound stays in step with
//! the video however long the recording runs.

use std::io::Write;
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

/// How long to keep trying to reach ffmpeg's listening socket.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const PUMP_TICK: Duration = Duration::from_millis(10);
/// Late samples this far behind the clock still go out; beyond it, silence.
const SLACK: Duration = Duration::from_millis(60);
/// Samples queued beyond this ahead of the clock are dropped.
const MAX_AHEAD: Duration = Duration::from_millis(250);

/// The output device's format and a free port for ffmpeg to listen on.
pub struct Loopback {
    pub rate: u32,
    pub channels: u16,
    port: u16,
}

impl Loopback {
    pub fn prepare() -> Result<Self, String> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or("再生デバイスが見つかりません")?;
        let config = device.default_output_config().map_err(|e| e.to_string())?;
        let port = TcpListener::bind(("127.0.0.1", 0))
            .and_then(|l| l.local_addr())
            .map_err(|e| e.to_string())?
            .port();
        Ok(Self {
            rate: config.sample_rate().0,
            channels: config.channels(),
            port,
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

    let device = cpal::default_host()
        .default_output_device()
        .ok_or("再生デバイスが見つかりません")?;
    let supported = device.default_output_config().map_err(|e| e.to_string())?;
    let format = supported.sample_format();
    let config: cpal::StreamConfig = supported.into();
    let (tx, rx) = mpsc::channel::<Vec<f32>>();
    let err = |e| log::warn!("replay sound: {e}");
    // Building an input stream on an output device records what it plays.
    let stream = match format {
        cpal::SampleFormat::F32 => device.build_input_stream(
            &config,
            move |data: &[f32], _| {
                let _ = tx.send(data.to_vec());
            },
            err,
            None,
        ),
        cpal::SampleFormat::I16 => device.build_input_stream(
            &config,
            move |data: &[i16], _| {
                let _ = tx.send(data.iter().map(|&s| s as f32 / 32768.0).collect());
            },
            err,
            None,
        ),
        cpal::SampleFormat::I32 => device.build_input_stream(
            &config,
            move |data: &[i32], _| {
                let _ = tx.send(data.iter().map(|&s| s as f32 / 2_147_483_648.0).collect());
            },
            err,
            None,
        ),
        other => return Err(format!("{other:?} の音声には対応していません")),
    }
    .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;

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
    drop(stream);
    Ok(())
}
