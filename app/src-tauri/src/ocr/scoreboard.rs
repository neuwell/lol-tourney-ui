//! Reading the spectator HUD's bottom scoreboard: each player's total gold
//! (the number in parentheses in "1193(16242)"; only the part between the
//! brackets is read) and the shutdown gold
//! shown above their K/D/A ("200G" by a coin), which the game client API
//! doesn't report, and each player's CS, which the screen shows exactly
//! while the API's may lag. The rows are the players in lane order; K/D/A
//! isn't read (the API has it).
//!
//! Once a second the whole scoreboard is captured; each team's 15 fields (5
//! rows of gold, CS and the shutdown band) are cut out, enlarged and laid out
//! on one sheet, so one OCR call reads a team. Each recognised word goes to
//! the field it sits on.
//!
//! This file is platform independent; the frame source and the recognizer
//! are the platform's (Windows only).

use std::path::Path;

use super::sheet::{self, Rect, Sheet};
use super::{Frame, FrameSource, Language, Region, TextRecognizer};
use crate::usecase::gold::{RowReading, ScoreboardReading, Shutdown};

/// How often the scoreboard is read.
pub const TICK: std::time::Duration = std::time::Duration::from_secs(1);

/// The client area the layout below was measured on.
const WIDTH: f64 = 1920.0;
const HEIGHT: f64 = 1080.0;

/// Rows per team, top to bottom (Top, Jungle, Mid, Bot, Support in a normal game).
pub const ROWS: usize = 5;
/// Top of the first row's text, and the distance from one row to the next (px).
const FIRST_ROW_TOP: f64 = 866.0;
const ROW_STEP: f64 = 44.0;
const ROW_TEXT_HEIGHT: f64 = 22.0;
/// The shutdown gold sits just above the row's K/D/A.
const SHUTDOWN_ABOVE: f64 = 11.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// Left half of the scoreboard.
    Blue,
    /// Right half.
    Red,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Gold,
    Cs,
    Shutdown,
}

/// Left and right edge (px) of a field's column. The columns are centred
/// text of varying length, so the boxes reach halfway to their neighbours.
fn columns(side: Side, field: Field) -> (f64, f64) {
    match (side, field) {
        (Side::Blue, Field::Gold) => (640.0, 790.0),
        (Side::Blue, Field::Cs) => (875.0, 920.0),
        (Side::Blue, Field::Shutdown) => (785.0, 880.0),
        (Side::Red, Field::Cs) => (1014.0, 1058.0),
        (Side::Red, Field::Gold) => (1150.0, 1290.0),
        (Side::Red, Field::Shutdown) => (1050.0, 1150.0),
    }
}

/// Where one field of one row is, as fractions of the client area.
pub fn field_region(side: Side, row: usize, field: Field) -> Region {
    let (left, right) = columns(side, field);
    let row_top = FIRST_ROW_TOP + ROW_STEP * row as f64;
    let (top, bottom) = match field {
        Field::Shutdown => (row_top - SHUTDOWN_ABOVE, row_top + 1.0),
        _ => (row_top, row_top + ROW_TEXT_HEIGHT),
    };
    Region {
        left: left / WIDTH,
        top: top / HEIGHT,
        right: right / WIDTH,
        bottom: bottom / HEIGHT,
    }
}

/// How many times a field is laid out side by side on the sheet: the CS
/// twice, a second chance for a short number (the first one read counts).
fn copies(field: Field) -> usize {
    if field == Field::Cs {
        2
    } else {
        1
    }
}

/// The fields of a row.
const FIELDS: [Field; 3] = [Field::Gold, Field::Cs, Field::Shutdown];

/// How a row's fields go on the sheet: each inner list is one slot, its
/// fields side by side. The CS (1-4 digits) shares a slot with the total
/// gold (always 3 or more), as OCR often misses a line of one small digit
/// but reads it next to a longer number ("931   5   5"). The shutdown band
/// is smaller text, mostly empty, on a slot of its own.
const LAYOUT: [&[Field]; 2] = [&[Field::Gold, Field::Cs], &[Field::Shutdown]];

/// One team's fields, cut out of a capture of `area`, as sheet slots (see [`LAYOUT`]).
fn team_slots(frame: &Frame, area: Region, side: Side) -> Vec<Vec<sheet::Field>> {
    (0..ROWS)
        .flat_map(|row| {
            LAYOUT.map(|slot| {
                slot.iter()
                    .map(|&f| {
                        let rect = rect_in(frame, area, field_region(side, row, f));
                        // Gold: only the total, between the brackets. CS: just
                        // the digits, so it sits a digit's width from the gold.
                        let rect = match f {
                            Field::Gold => sheet::inside_parentheses(frame, rect),
                            Field::Cs => sheet::trim_to_text(frame, rect),
                            Field::Shutdown => rect,
                        };
                        (rect, copies(f))
                    })
                    .collect()
            })
        })
        .collect()
}

/// The area captured each read: every field of both teams, with a margin.
pub fn area() -> Region {
    let fields = [Side::Blue, Side::Red]
        .into_iter()
        .flat_map(|side| (0..ROWS).flat_map(move |row| FIELDS.map(|f| field_region(side, row, f))));
    let margin_x = 4.0 / WIDTH;
    let margin_y = 4.0 / HEIGHT;
    fields.fold(
        Region {
            left: 1.0,
            top: 1.0,
            right: 0.0,
            bottom: 0.0,
        },
        |a, f| Region {
            left: a.left.min(f.left - margin_x),
            top: a.top.min(f.top - margin_y),
            right: a.right.max(f.right + margin_x),
            bottom: a.bottom.max(f.bottom + margin_y),
        },
    )
}

/// Where `field` (fractions of the client area) is in a capture of `area`.
fn rect_in(frame: &Frame, area: Region, field: Region) -> Rect {
    let to_x = |f: f64| {
        ((f - area.left) / (area.right - area.left) * frame.width as f64)
            .round()
            .clamp(0.0, frame.width as f64) as usize
    };
    let to_y = |f: f64| {
        ((f - area.top) / (area.bottom - area.top) * frame.height as f64)
            .round()
            .clamp(0.0, frame.height as f64) as usize
    };
    let (x, y) = (to_x(field.left), to_y(field.top));
    Rect {
        x,
        y,
        width: to_x(field.right).saturating_sub(x),
        height: to_y(field.bottom).saturating_sub(y),
    }
}

/// Reads the scoreboard: one capture, one OCR call per team.
pub struct ScoreboardWatcher<S: FrameSource, R: TextRecognizer> {
    source: S,
    recognizer: R,
    reads: u64,
}

/// With debugging on, every this many reads is also kept, up to `KEPT_SNAPSHOTS`.
const SNAPSHOT_EVERY: u64 = 30;
const KEPT_SNAPSHOTS: u64 = 120;

impl<S: FrameSource, R: TextRecognizer> ScoreboardWatcher<S, R> {
    pub fn new(source: S, recognizer: R) -> Self {
        Self {
            source,
            recognizer,
            reads: 0,
        }
    }

    /// One read of the scoreboard; `None` when the game window isn't open.
    /// OCR runs in `language` (the Control Panel's), as that is the OCR
    /// language the PC has installed; the text is digits either way.
    /// With `debug`, the capture, the sheets and the text read are saved there
    /// (the latest overwritten, and every 30th read kept).
    pub fn tick(
        &mut self,
        language: Language,
        debug: Option<&Path>,
    ) -> Result<Option<ScoreboardReading>, String> {
        let area = area();
        let Some(frame) = self.source.grab(area)? else {
            return Ok(None);
        };
        self.reads += 1;
        let mut reading = ScoreboardReading::default();
        let mut sheets = Vec::new();
        let mut log = String::new();
        for (side, name) in [(Side::Blue, "blue"), (Side::Red, "red")] {
            let slots = team_slots(&frame, area, side);
            let sheet = Sheet::new(&frame, &slots);
            let words = self.recognizer.recognize_words(&sheet.frame, language)?;
            // Each field's words, left to right.
            let mut found: Vec<Vec<Vec<(f64, &str)>>> =
                slots.iter().map(|s| vec![Vec::new(); s.len()]).collect();
            for w in &words {
                if let Some((slot, field)) = sheet.field_at(w.left, w.top, w.right, w.bottom) {
                    found[slot][field].push((w.left, &w.text));
                }
            }
            let text = |slot: usize, field: usize| {
                let mut words = found[slot][field].clone();
                words.sort_by(|a, b| a.0.total_cmp(&b.0));
                words.iter().map(|w| w.1).collect::<Vec<_>>().join(" ")
            };
            let rows: Vec<RowReading> = (0..ROWS)
                .map(|row| {
                    let mut t = RowText::default();
                    for (i, slot) in LAYOUT.iter().enumerate() {
                        for (j, field) in slot.iter().enumerate() {
                            let read = text(row * LAYOUT.len() + i, j);
                            match field {
                                Field::Gold => t.gold = read,
                                Field::Cs => t.cs = read,
                                Field::Shutdown => t.shutdown = read,
                            }
                        }
                    }
                    let read = t.read();
                    log.push_str(&format!("{name} {}: {t:?}\n    -> {read:?}\n", row + 1));
                    read
                })
                .collect();
            match side {
                Side::Blue => reading.blue = rows,
                Side::Red => reading.red = rows,
            }
            sheets.push((name, sheet));
        }
        if let Some(dir) = debug {
            if let Err(e) = self.save(dir, &frame, &sheets, &log) {
                log::warn!("scoreboard debug files not saved in {}: {e}", dir.display());
            }
        }
        Ok(Some(reading))
    }

    fn save(
        &self,
        dir: &Path,
        frame: &Frame,
        sheets: &[(&str, Sheet)],
        log: &str,
    ) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        let mut prefixes = vec![String::new()];
        if self.reads % SNAPSHOT_EVERY == 1 && self.reads / SNAPSHOT_EVERY < KEPT_SNAPSHOTS {
            prefixes.push(format!("{:03}-", self.reads / SNAPSHOT_EVERY));
        }
        for prefix in prefixes {
            sheet::save_bmp(&dir.join(format!("{prefix}scoreboard.bmp")), frame)?;
            for (name, sheet) in sheets {
                sheet::save_bmp(&dir.join(format!("{prefix}sheet-{name}.bmp")), &sheet.frame)?;
            }
            std::fs::write(dir.join(format!("{prefix}scoreboard.txt")), log)?;
        }
        Ok(())
    }
}

/// What OCR returned for one row's fields.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RowText {
    pub gold: String,
    pub cs: String,
    pub shutdown: String,
}

impl RowText {
    pub fn read(&self) -> RowReading {
        RowReading {
            total: parse_total(&self.gold),
            cs: parse_cs(&self.cs),
            shutdown: parse_shutdown(&self.shutdown),
        }
    }
}

/// The scoreboard font's digits as OCR tends to misread them, and the
/// bracket and slash look-alikes; spaces dropped.
fn normalise(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_whitespace())
        // Full-width forms (the Japanese engine may read "１１９３（１６２４２）") to ASCII.
        .map(|c| match c {
            '\u{FF01}'..='\u{FF5E}' => char::from_u32(c as u32 - 0xFEE0).unwrap_or(c),
            c => c,
        })
        .map(|c| match c {
            'O' | 'o' | 'D' | 'Q' => '0',
            'l' | 'I' | 'i' | '|' | '!' | ']' => '1',
            'Z' | 'z' => '2',
            'S' | 's' => '5',
            'B' => '8',
            '{' | '[' => '(',
            '}' => ')',
            '\\' => '/',
            c => c,
        })
        .collect()
}

/// A plain number of at most `max_digits` digits.
fn digits(s: &str, max_digits: usize) -> Option<u32> {
    if s.is_empty() || s.len() > max_digits || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

/// The total gold: normally just the digits from between the brackets
/// ("16242"). Should the whole field come through ("1193(16242)"), the part
/// after the opening bracket counts; the Japanese engine's "い" for "(1" is
/// undone first ("423い68" -> 168).
/// The CS (0 up to a few hundred): the first number in the text, as the
/// field is laid out twice ("5 5", "259 259"); one copy alone also works.
pub fn parse_cs(text: &str) -> Option<u32> {
    text.split_whitespace()
        .find_map(|word| digits(&normalise(word), 4))
}

pub fn parse_total(text: &str) -> Option<u32> {
    let text = normalise(text).replace('い', "(1");
    let inside = text
        .rsplit_once('(')
        .map_or(text.as_str(), |(_, after)| after);
    let inside = inside.split(')').next().unwrap_or(inside);
    digits(inside, 6)
}

/// Shutdown gold is a few hundred, rarely over a thousand.
const SHUTDOWN_RANGE: std::ops::RangeInclusive<u32> = 50..=3000;

/// "200G" (the coin before it may come through as stray characters) ->
/// `Bounty(200)`; an empty band -> `None`; anything else -> `Unreadable`.
pub fn parse_shutdown(text: &str) -> Shutdown {
    // Thousands separators, if the game ever shows them, are dropped.
    let text: String = normalise(text)
        .chars()
        .filter(|c| !matches!(c, ',' | '.'))
        .collect();
    if text.is_empty() {
        return Shutdown::None;
    }
    // The amount is the run of digits right before the "G" (or at the end, if the G was lost).
    let body = text.strip_suffix(['G', 'g']).unwrap_or(&text);
    let start = body
        .char_indices()
        .rev()
        .find(|(_, c)| !c.is_ascii_digit())
        .map_or(0, |(i, c)| i + c.len_utf8());
    let amount = &body[start..];
    match digits(amount, 4) {
        Some(gold) if SHUTDOWN_RANGE.contains(&gold) => Shutdown::Bounty(gold),
        _ => Shutdown::Unreadable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ocr::Word;

    #[test]
    fn total_gold_from_between_the_brackets() {
        // What normally comes back: the digits between the brackets.
        assert_eq!(parse_total("16242"), Some(16242));
        assert_eq!(parse_total(" 168 "), Some(168));
        assert_eq!(parse_total("l6242"), Some(16242));
        assert_eq!(parse_total("１６２４２"), Some(16242));
        // A bracket left on either side.
        assert_eq!(parse_total("(168)"), Some(168));
        assert_eq!(parse_total("168)"), Some(168));
        // The whole field, should the brackets not be found in the image.
        assert_eq!(parse_total("1193(16242)"), Some(16242));
        assert_eq!(parse_total("1193{16242}"), Some(16242));
        assert_eq!(parse_total("１１９３（１６２４２）"), Some(16242));
        // The Japanese engine's "い" for "(1" (seen on the broadcast PC).
        assert_eq!(parse_total("423い68"), Some(168));
        assert_eq!(parse_total("423い68)"), Some(168));
    }

    #[test]
    fn total_gold_that_cannot_be_right_is_rejected() {
        assert_eq!(parse_total(""), None);
        assert_eq!(parse_total("1193("), None);
        assert_eq!(parse_total("11a3"), None);
        assert_eq!(parse_total("1624200"), None);
    }

    #[test]
    fn cs() {
        assert_eq!(parse_cs("259"), Some(259));
        // Laid out twice: the first number counts, one digit or three.
        assert_eq!(parse_cs("5 5"), Some(5));
        assert_eq!(parse_cs("0  0"), Some(0));
        assert_eq!(parse_cs("O O"), Some(0));
        assert_eq!(parse_cs("483 483"), Some(483));
        // One copy missed or garbled: the other is enough.
        assert_eq!(parse_cs("7"), Some(7));
        assert_eq!(parse_cs("? 7"), Some(7));
        assert_eq!(parse_cs("2S9"), Some(259));
        assert_eq!(parse_cs("２５９"), Some(259));
        assert_eq!(parse_cs(""), None);
    }

    #[test]
    fn shutdown_amount_or_nothing() {
        assert_eq!(parse_shutdown("200G"), Shutdown::Bounty(200));
        assert_eq!(parse_shutdown("２００Ｇ"), Shutdown::Bounty(200));
        assert_eq!(parse_shutdown("& 200G"), Shutdown::Bounty(200));
        // The coin read as a non-ASCII character.
        assert_eq!(parse_shutdown("💰200G"), Shutdown::Bounty(200));
        assert_eq!(parse_shutdown("1,000G"), Shutdown::Bounty(1000));
        assert_eq!(parse_shutdown("450"), Shutdown::Bounty(450));
        assert_eq!(parse_shutdown("  "), Shutdown::None);
        assert_eq!(parse_shutdown("G"), Shutdown::Unreadable);
        assert_eq!(parse_shutdown("5G"), Shutdown::Unreadable);
    }

    /// A capture of the scoreboard area at 1920x1080 (all dark).
    struct Screen;
    impl FrameSource for Screen {
        fn grab(&mut self, region: Region) -> Result<Option<Frame>, String> {
            let width = ((region.right - region.left) * WIDTH).round() as usize;
            let height = ((region.bottom - region.top) * HEIGHT).round() as usize;
            Ok(Some(Frame {
                width,
                height,
                bgra: vec![20; width * height * 4],
            }))
        }
    }

    /// Answers each team's sheet with the words given for it.
    struct Words(Vec<Vec<Word>>);
    impl TextRecognizer for Words {
        fn recognize(&mut self, _: &Frame, _: Language) -> Result<String, String> {
            unreachable!()
        }
        fn recognize_words(&mut self, _: &Frame, _: Language) -> Result<Vec<Word>, String> {
            Ok(self.0.remove(0))
        }
    }

    /// Words OCR might return for `side`'s sheet from the [`Screen`]: each
    /// `(row, field, text)` sits on that field, `dx` px from its middle.
    fn words_on(side: Side, read: &[(usize, Field, &str, f64)]) -> Vec<Word> {
        let a = area();
        let frame = Screen.grab(a).unwrap().unwrap();
        let sheet = Sheet::new(&frame, &team_slots(&frame, a, side));
        read.iter()
            .map(|&(row, field, text, dx)| {
                let (i, j) = LAYOUT
                    .iter()
                    .enumerate()
                    .find_map(|(i, slot)| slot.iter().position(|f| *f == field).map(|j| (i, j)))
                    .unwrap();
                let (x, y) = sheet.field_middle(row * LAYOUT.len() + i, j);
                Word {
                    text: text.to_string(),
                    left: x + dx - 10.0,
                    top: y - 15.0,
                    right: x + dx + 10.0,
                    bottom: y + 15.0,
                }
            })
            .collect()
    }

    #[test]
    fn one_read_turns_each_teams_sheet_into_rows() {
        let blue = words_on(
            Side::Blue,
            &[
                (0, Field::Gold, "16242", 0.0),
                (0, Field::Cs, "259", -40.0),
                (0, Field::Cs, "259", 40.0),
                // A one-digit CS read only in its second copy.
                (4, Field::Cs, "5", 40.0),
                (4, Field::Gold, "931", 0.0),
            ],
        );
        let red = words_on(
            Side::Red,
            &[
                (0, Field::Gold, "16983", 0.0),
                (0, Field::Cs, "238", 0.0),
                (0, Field::Shutdown, "200G", 0.0),
                (1, Field::Gold, "22839", 0.0),
                // Copies come back out of order: the leftmost counts.
                (1, Field::Cs, "8", 40.0),
                (1, Field::Cs, "252", -40.0),
            ],
        );
        let mut watcher = ScoreboardWatcher::new(Screen, Words(vec![blue, red]));
        let reading = watcher.tick(Language::Japanese, None).unwrap().unwrap();
        assert_eq!(reading.blue.len(), ROWS);
        assert_eq!(reading.blue[0].total, Some(16242));
        assert_eq!(reading.blue[0].cs, Some(259));
        assert_eq!(reading.blue[0].shutdown, Shutdown::None);
        assert_eq!(reading.blue[1].total, None);
        assert_eq!(reading.blue[4].total, Some(931));
        assert_eq!(reading.blue[4].cs, Some(5));
        assert_eq!(reading.red[0].shutdown, Shutdown::Bounty(200));
        assert_eq!(reading.red[0].cs, Some(238));
        assert_eq!(reading.red[1].total, Some(22839));
        assert_eq!(reading.red[1].cs, Some(252));
    }

    #[test]
    fn debug_files_are_written() {
        let dir = std::env::temp_dir().join("lol-tourney-ui-scoreboard-debug-test");
        let _ = std::fs::remove_dir_all(&dir);
        let mut watcher = ScoreboardWatcher::new(Screen, Words(vec![vec![], vec![]]));
        watcher.tick(Language::Japanese, Some(&dir)).unwrap();
        for name in [
            "scoreboard.bmp",
            "sheet-blue.bmp",
            "sheet-red.bmp",
            "scoreboard.txt",
            "000-scoreboard.txt",
        ] {
            assert!(dir.join(name).exists(), "{name}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_capture_covers_every_field_and_sheets_fit_ocr() {
        let a = area();
        for side in [Side::Blue, Side::Red] {
            for row in 0..ROWS {
                for f in FIELDS {
                    let r = field_region(side, row, f);
                    assert!(
                        r.left >= a.left
                            && r.right <= a.right
                            && r.top >= a.top
                            && r.bottom <= a.bottom
                    );
                }
            }
        }
        // Windows OCR reads images up to 2600px on a side (OcrEngine.MaxImageDimension).
        let frame = Screen.grab(a).unwrap().unwrap();
        let sheet = Sheet::new(&frame, &team_slots(&frame, a, Side::Red));
        assert!(
            sheet.frame.height <= 2600 && sheet.frame.width <= 2600,
            "{}x{}",
            sheet.frame.width,
            sheet.frame.height
        );
    }

    /// Writes the capture and the sheets for a real 1920x1080 screenshot, to
    /// check the layout by eye (no OCR here):
    /// `SCOREBOARD_SAMPLE=shot.bmp SCOREBOARD_OUT=dir cargo test sample_sheets -- --ignored`
    #[test]
    #[ignore]
    fn sample_sheets() {
        struct Shot(Frame);
        impl FrameSource for Shot {
            fn grab(&mut self, r: Region) -> Result<Option<Frame>, String> {
                let (w, h) = (self.0.width as f64, self.0.height as f64);
                let (x0, y0) = ((r.left * w) as usize, (r.top * h) as usize);
                let (x1, y1) = ((r.right * w) as usize, (r.bottom * h) as usize);
                let mut bgra = Vec::new();
                for y in y0..y1 {
                    let start = (y * self.0.width + x0) * 4;
                    bgra.extend_from_slice(&self.0.bgra[start..start + (x1 - x0) * 4]);
                }
                Ok(Some(Frame {
                    width: x1 - x0,
                    height: y1 - y0,
                    bgra,
                }))
            }
        }
        let shot = sheet::load_bmp(Path::new(
            &std::env::var("SCOREBOARD_SAMPLE").expect("SCOREBOARD_SAMPLE"),
        ))
        .unwrap();
        let out = std::env::var("SCOREBOARD_OUT").expect("SCOREBOARD_OUT");
        let mut watcher = ScoreboardWatcher::new(Shot(shot), Words(vec![vec![], vec![]]));
        watcher
            .tick(Language::Japanese, Some(Path::new(&out)))
            .unwrap();
    }

    #[test]
    fn regions_follow_the_rows() {
        let first = field_region(Side::Blue, 0, Field::Gold);
        let second = field_region(Side::Blue, 1, Field::Gold);
        assert!((second.top - first.top - ROW_STEP / HEIGHT).abs() < 1e-9);
        // The last row stays on screen.
        assert!(field_region(Side::Red, ROWS - 1, Field::Gold).bottom < 1.0);
        // The shutdown band sits right above the row (over its K/D/A).
        let gold = field_region(Side::Red, 0, Field::Gold);
        let shutdown = field_region(Side::Red, 0, Field::Shutdown);
        assert!(shutdown.top < gold.top && shutdown.bottom > gold.top - 0.01);
    }
}
