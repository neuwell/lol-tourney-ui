//! Reading the centre-screen announcement banner ("Red team has slain the
//! Hextech Drake!") from the game window, for the objectives the game client
//! API doesn't report (DragonKill / BaronKill don't arrive; voidgrubs and the
//! Herald never did).
//!
//! The loop is platform independent: a [`FrameSource`] grabs the banner area
//! and a [`TextRecognizer`] reads it. On Windows these are the game window's
//! pixels and Windows' built-in OCR (see `windows.rs`); elsewhere OCR is
//! unavailable.

pub mod announcement;
pub mod scoreboard;
mod sheet;
#[cfg(windows)]
mod windows;

/// The game's process id, and the monitor (DXGI output) holding a screen area.
#[cfg(windows)]
pub use windows::{dxgi_output_for, process_id as game_process_id};
/// The game window for the replay recorder: open (and where), minimized or closed.
#[cfg(windows)]
pub use windows::{game_window_state, GameWindowState};

use std::time::{Duration, Instant};

use serde::Serialize;

pub use announcement::{Announcement, Language, Objective};

/// How often the banner area is checked.
pub const TICK: Duration = Duration::from_millis(250);
/// The banner stays up for a few seconds: one announcement counts once.
const SAME_ANNOUNCEMENT_WINDOW: Duration = Duration::from_secs(15);

/// The banner's area as fractions of the game window's client area
/// (centre, a fifth of the way down; from 1920x1080-ish samples).
pub const BANNER: Region = Region {
    left: 0.30,
    top: 0.18,
    right: 0.70,
    bottom: 0.27,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Region {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

/// A BGRA image of the banner area.
pub struct Frame {
    pub width: usize,
    pub height: usize,
    pub bgra: Vec<u8>,
}

pub trait FrameSource: Send {
    /// The banner area of the game window; `Ok(None)` when the game window
    /// isn't open.
    fn grab(&mut self, region: Region) -> Result<Option<Frame>, String>;
}

/// One recognised word and its box (pixels).
#[derive(Debug, Clone, PartialEq)]
pub struct Word {
    pub text: String,
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

pub trait TextRecognizer: Send {
    fn recognize(&mut self, frame: &Frame, language: Language) -> Result<String, String>;

    /// The text word by word, with where each word is.
    fn recognize_words(&mut self, frame: &Frame, language: Language) -> Result<Vec<Word>, String> {
        let _ = (frame, language);
        Err("word positions aren't available here".to_string())
    }
}

/// What the Control Panel shows about OCR.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct OcrStatus {
    pub enabled: bool,
    pub language: Language,
    /// `off`, `running`, `no-window` (game window not found), `unsupported`
    /// (not Windows) or `error`.
    pub state: String,
    pub error: Option<String>,
    /// The last text read from the banner, and what it was taken to mean.
    pub last_text: Option<String>,
    pub last_announcement: Option<Announcement>,
    /// Scoreboard rows (of 10) matched to a player with their gold read, in
    /// the last read; `null` while the scoreboard isn't being read.
    pub scoreboard_rows: Option<u32>,
    /// Why the last read of the scoreboard failed (e.g. no OCR for the
    /// language); `null` when it didn't.
    pub scoreboard_error: Option<String>,
    /// Where the scoreboard reads are saved for tuning; `null` when off.
    pub debug_dir: Option<String>,
}

/// The banner's letters are a light, warm beige (about RGB 220, 210, 180).
fn is_banner_ink(r: u8, g: u8, b: u8) -> bool {
    let (r, g, b) = (i32::from(r), i32::from(g), i32::from(b));
    let luminance = (299 * r + 587 * g + 114 * b) / 1000;
    luminance > 170 && r >= g - 6 && g >= b && (15..=80).contains(&(r - b))
}

/// OCR only runs when enough of the area's middle band is banner-coloured,
/// which keeps the load down between banners. On the sample screenshots the
/// banners cover 6.4-8.0% and banner-free scenes at most 3.0% (bright spell
/// effects), so the line is drawn at 4%.
fn looks_like_text(frame: &Frame) -> bool {
    if frame.width == 0 || frame.height == 0 {
        return false;
    }
    let (top, bottom) = (frame.height / 4, frame.height * 3 / 4);
    let mut bright = 0usize;
    let mut total = 0usize;
    for y in top..bottom {
        for x in 0..frame.width {
            let i = (y * frame.width + x) * 4;
            let (b, g, r) = (frame.bgra[i], frame.bgra[i + 1], frame.bgra[i + 2]);
            total += 1;
            if is_banner_ink(r, g, b) {
                bright += 1;
            }
        }
    }
    total > 0 && bright * 100 >= total * 4
}

/// Reads banners and reports each announcement once.
pub struct Watcher<S: FrameSource, R: TextRecognizer> {
    source: S,
    recognizer: R,
    last: Option<(Announcement, Instant)>,
}

/// The outcome of one check.
#[derive(Debug, PartialEq)]
pub enum Tick {
    NoWindow,
    /// Nothing that looks like a banner.
    Idle,
    /// Text was read; `Some` when it is a new announcement.
    Read(String, Option<Announcement>),
}

impl<S: FrameSource, R: TextRecognizer> Watcher<S, R> {
    pub fn new(source: S, recognizer: R) -> Self {
        Self {
            source,
            recognizer,
            last: None,
        }
    }

    pub fn tick(&mut self, language: Language, now: Instant) -> Result<Tick, String> {
        let Some(frame) = self.source.grab(BANNER)? else {
            return Ok(Tick::NoWindow);
        };
        if !looks_like_text(&frame) {
            return Ok(Tick::Idle);
        }
        let text = self.recognizer.recognize(&frame, language)?;
        let parsed = announcement::parse(&text, language);
        let new = match parsed {
            Some(a) => {
                let repeat = self.last.as_ref().is_some_and(|(prev, at)| {
                    *prev == a && now.duration_since(*at) < SAME_ANNOUNCEMENT_WINDOW
                });
                if repeat {
                    None
                } else {
                    self.last = Some((a.clone(), now));
                    Some(a)
                }
            }
            None => None,
        };
        Ok(Tick::Read(text, new))
    }
}

/// The platform's frame source and recognizer, if OCR is available here.
#[cfg(windows)]
pub fn platform() -> Result<(impl FrameSource, impl TextRecognizer), String> {
    Ok((windows::GameWindow::new(), windows::WindowsOcr::new()))
}

#[cfg(not(windows))]
pub fn platform() -> Result<(Unavailable, Unavailable), String> {
    Err("OCR is only available on Windows".to_string())
}

/// Names the source/recognizer types of `platform()` where OCR is unavailable;
/// never constructed, since `platform()` returns an error there.
#[cfg(not(windows))]
#[allow(dead_code)]
pub struct Unavailable;

#[cfg(not(windows))]
impl FrameSource for Unavailable {
    fn grab(&mut self, _: Region) -> Result<Option<Frame>, String> {
        Ok(None)
    }
}

#[cfg(not(windows))]
impl TextRecognizer for Unavailable {
    fn recognize(&mut self, _: &Frame, _: Language) -> Result<String, String> {
        Err("OCR is only available on Windows".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::usecase::side::TeamSide;

    fn frame(bright: bool) -> Frame {
        let (width, height) = (100, 20);
        let mut bgra = vec![20u8; width * height * 4];
        if bright {
            // A row of "text" across the middle band.
            for x in 10..90 {
                for y in 9..11 {
                    let i = (y * width + x) * 4;
                    // Banner beige (B, G, R).
                    bgra[i..i + 3].copy_from_slice(&[180, 210, 222]);
                }
            }
        }
        Frame {
            width,
            height,
            bgra,
        }
    }

    struct Frames(Vec<Option<bool>>);
    impl FrameSource for Frames {
        fn grab(&mut self, _: Region) -> Result<Option<Frame>, String> {
            Ok(self.0.remove(0).map(frame))
        }
    }

    struct Texts(Vec<&'static str>, usize);
    impl TextRecognizer for Texts {
        fn recognize(&mut self, _: &Frame, _: Language) -> Result<String, String> {
            self.1 += 1;
            Ok(self.0.remove(0).to_string())
        }
    }

    #[test]
    fn banner_ink_is_light_warm_beige() {
        assert!(is_banner_ink(222, 210, 180)); // banner letters
        assert!(!is_banner_ink(200, 225, 250)); // bluish-white spell flash
        assert!(!is_banner_ink(120, 110, 90)); // dim terrain
        assert!(!is_banner_ink(255, 255, 255)); // pure white
        assert!(!is_banner_ink(230, 60, 60)); // red health bar
    }

    #[test]
    fn reads_only_bright_frames_and_counts_a_banner_once() {
        let frames = Frames(vec![None, Some(false), Some(true), Some(true), Some(true)]);
        let texts = Texts(
            vec![
                "Red team has slain Baron Nashor!",
                "Red team has slain Baron Nashor!",
                "Blue team has slain the Voidgrubs!",
            ],
            0,
        );
        let mut w = Watcher::new(frames, texts);
        let t0 = Instant::now();
        assert_eq!(w.tick(Language::English, t0), Ok(Tick::NoWindow));
        assert_eq!(w.tick(Language::English, t0), Ok(Tick::Idle));
        let baron = Announcement {
            side: TeamSide::Red,
            objective: Objective::Baron,
        };
        assert_eq!(
            w.tick(Language::English, t0),
            Ok(Tick::Read(
                "Red team has slain Baron Nashor!".into(),
                Some(baron)
            ))
        );
        // Same banner still up a second later: read, but not counted again.
        assert_eq!(
            w.tick(Language::English, t0 + Duration::from_secs(1)),
            Ok(Tick::Read("Red team has slain Baron Nashor!".into(), None))
        );
        let grubs = w
            .tick(Language::English, t0 + Duration::from_secs(2))
            .unwrap();
        assert!(matches!(
            grubs,
            Tick::Read(
                _,
                Some(Announcement {
                    side: TeamSide::Blue,
                    objective: Objective::Voidgrubs
                })
            )
        ));
        assert_eq!(w.recognizer.1, 3, "OCR runs only for bright frames");
    }

    #[test]
    fn the_same_objective_counts_again_after_the_banner() {
        let frames = Frames(vec![Some(true), Some(true)]);
        let texts = Texts(
            vec![
                "Red team has slain Baron Nashor!",
                "Red team has slain Baron Nashor!",
            ],
            0,
        );
        let mut w = Watcher::new(frames, texts);
        let t0 = Instant::now();
        assert!(matches!(
            w.tick(Language::English, t0),
            Ok(Tick::Read(_, Some(_)))
        ));
        let later = t0 + SAME_ANNOUNCEMENT_WINDOW + Duration::from_secs(1);
        assert!(matches!(
            w.tick(Language::English, later),
            Ok(Tick::Read(_, Some(_)))
        ));
    }
}
