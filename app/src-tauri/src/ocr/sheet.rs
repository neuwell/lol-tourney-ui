//! Image handling for the scoreboard OCR: cutting fields out of a capture,
//! making them easy to read (dark text on white, enlarged), stacking them
//! into one image so a single OCR call reads many fields, and saving images
//! for tuning (BMP, no extra dependencies).

use std::io::Write;
use std::path::Path;

use super::Frame;

/// A rectangle in pixels within a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
}

/// How much each field is enlarged: the scoreboard text is 12-13px tall,
/// small for OCR, and the shutdown gold smaller still.
pub const SCALE: usize = 3;
/// White space around each field on the sheet, so neighbouring fields never
/// read as one line.
const PAD: usize = 12;

/// A field whose brightest pixels are less than this above its background
/// holds no text (the shutdown band is usually empty): left blank rather than
/// blowing up noise.
const MIN_CONTRAST: i32 = 30;

fn luminance(b: u8, g: u8, r: u8) -> i32 {
    (299 * i32::from(r) + 587 * i32::from(g) + 114 * i32::from(b)) / 1000
}

/// One field as greyscale ink (0 = paper, 255 = text), cut out of `frame`.
/// The scale adapts to the field: its median is the background and its
/// brightest pixel full ink, since the text's brightness varies with the
/// scene (the sample's grey digits peak at about 100 over a background of 10;
/// the gold CS and shutdown amounts differ again).
fn ink(frame: &Frame, rect: Rect) -> Vec<u8> {
    let mut lum = Vec::with_capacity(rect.width * rect.height);
    for y in rect.y..rect.y + rect.height {
        for x in rect.x..rect.x + rect.width {
            lum.push(if x < frame.width && y < frame.height {
                let i = (y * frame.width + x) * 4;
                luminance(frame.bgra[i], frame.bgra[i + 1], frame.bgra[i + 2])
            } else {
                0
            });
        }
    }
    let mut sorted = lum.clone();
    sorted.sort_unstable();
    let background = sorted.get(sorted.len() / 2).copied().unwrap_or(0);
    let peak = sorted.last().copied().unwrap_or(0);
    let range = peak - background;
    if range < MIN_CONTRAST {
        return vec![0; lum.len()];
    }
    // The lowest 15% of the range counts as background, so faint halos stay paper.
    let floor = background + range * 15 / 100;
    let span = (peak - floor).max(1);
    lum.into_iter()
        .map(|l| ((l - floor) * 255 / span).clamp(0, 255) as u8)
        .collect()
}

/// Ink at or above this counts as part of a glyph when measuring shapes.
const SOLID: u8 = 128;

/// One glyph of a field: its columns and how far down it reaches (in rows).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Glyph {
    left: usize,
    right: usize,
    bottom: usize,
}

/// The glyphs of an ink image, left to right (runs of inked columns).
fn glyphs(ink: &[u8], width: usize, height: usize) -> Vec<Glyph> {
    let mut found: Vec<Glyph> = Vec::new();
    let mut current: Option<Glyph> = None;
    for x in 0..width {
        let bottom = (0..height).rev().find(|&y| ink[y * width + x] >= SOLID);
        match (bottom, current.as_mut()) {
            (Some(b), Some(g)) => {
                g.right = x;
                g.bottom = g.bottom.max(b);
            }
            (Some(b), None) => {
                current = Some(Glyph {
                    left: x,
                    right: x,
                    bottom: b,
                })
            }
            (None, Some(_)) => found.extend(current.take()),
            (None, None) => {}
        }
    }
    found.extend(current);
    found
}

/// The part of a gold field ("423(168)") between its brackets, so that only
/// the total reaches OCR: the Japanese engine reads "(1" as "い", losing the
/// bracket and the digit. Brackets are the glyphs reaching below the digits'
/// baseline (on the broadcast PC's captures by 2px, at 3x by 5-6). Without
/// an opening bracket the field is left whole; without a closing one the
/// part runs to the field's end.
pub fn inside_parentheses(frame: &Frame, rect: Rect) -> Rect {
    let ink = ink(frame, rect);
    let found = glyphs(&ink, rect.width, rect.height);
    let mut bottoms: Vec<usize> = found.iter().map(|g| g.bottom).collect();
    bottoms.sort_unstable();
    let Some(&baseline) = bottoms.get(bottoms.len() / 2) else {
        return rect;
    };
    let below = |g: &Glyph| g.bottom > baseline;
    let Some(open) = found.iter().position(below) else {
        return rect;
    };
    let close = found[open + 1..].iter().find(|g| below(g));
    // A pixel of white either side, never touching a bracket.
    let start = found[open].right + 2;
    let end = close.map_or(rect.width, |g| g.left.saturating_sub(1));
    if end <= start {
        return rect;
    }
    Rect {
        x: rect.x + start,
        width: end - start,
        ..rect
    }
}

/// Bilinear sample of an ink image.
fn sample(ink: &[u8], width: usize, height: usize, x: f64, y: f64) -> u8 {
    let x = x.clamp(0.0, (width - 1) as f64);
    let y = y.clamp(0.0, (height - 1) as f64);
    let (x0, y0) = (x.floor() as usize, y.floor() as usize);
    let (x1, y1) = ((x0 + 1).min(width - 1), (y0 + 1).min(height - 1));
    let (fx, fy) = (x - x0 as f64, y - y0 as f64);
    let at = |x: usize, y: usize| f64::from(ink[y * width + x]);
    let top = at(x0, y0) * (1.0 - fx) + at(x1, y0) * fx;
    let bottom = at(x0, y1) * (1.0 - fx) + at(x1, y1) * fx;
    (top * (1.0 - fy) + bottom * fy).round() as u8
}

/// Many fields stacked one per slot on white paper, dark text, enlarged.
/// A field can be laid out more than once side by side in its slot: Windows
/// OCR finds text a line at a time and tends to miss a line that is a single
/// small character (a CS of 0-9), but reads "5   5" as two words.
pub struct Sheet {
    pub frame: Frame,
    /// Height of each slot; slot `i` spans `i * slot_height .. (i + 1) * slot_height`.
    pub slot_height: usize,
    pub slots: usize,
}

impl Sheet {
    /// Builds a sheet from `fields` of `frame`, in order: each a rectangle
    /// and how many times to lay it out side by side (1 for most fields).
    pub fn new(frame: &Frame, fields: &[(Rect, usize)]) -> Self {
        // Between copies: as wide as the field is tall, so they read as separate words.
        let gap = |rect: &Rect| rect.height * SCALE;
        let row_width = |(rect, copies): &(Rect, usize)| {
            let copies = (*copies).max(1);
            copies * rect.width * SCALE + (copies - 1) * gap(rect)
        };
        let max_w = fields.iter().map(row_width).max().unwrap_or(0);
        let max_h = fields.iter().map(|(r, _)| r.height).max().unwrap_or(0);
        let width = max_w + 2 * PAD;
        let slot_height = max_h * SCALE + 2 * PAD;
        let height = slot_height * fields.len();
        let mut bgra = vec![255u8; width * height * 4];
        for (slot, (rect, copies)) in fields.iter().enumerate() {
            if rect.width == 0 || rect.height == 0 {
                continue;
            }
            let ink = ink(frame, *rect);
            for copy in 0..(*copies).max(1) {
                let left = PAD + copy * (rect.width * SCALE + gap(rect));
                for y in 0..rect.height * SCALE {
                    for x in 0..rect.width * SCALE {
                        let source_x = (x as f64 + 0.5) / SCALE as f64 - 0.5;
                        let source_y = (y as f64 + 0.5) / SCALE as f64 - 0.5;
                        let paper = 255 - sample(&ink, rect.width, rect.height, source_x, source_y);
                        let (px, py) = (left + x, slot * slot_height + PAD + y);
                        let i = (py * width + px) * 4;
                        bgra[i..i + 3].fill(paper);
                    }
                }
            }
        }
        Self {
            frame: Frame {
                width,
                height,
                bgra,
            },
            slot_height,
            slots: fields.len(),
        }
    }

    /// The slot a line of text at `top..bottom` (sheet pixels) belongs to.
    pub fn slot_of(&self, top: f64, bottom: f64) -> Option<usize> {
        let middle = (top + bottom) / 2.0;
        (middle >= 0.0)
            .then(|| (middle / self.slot_height as f64) as usize)
            .filter(|&slot| slot < self.slots)
    }
}

/// Saves a frame as a 24-bit BMP (opens anywhere, needs no image library).
pub fn save_bmp(path: &Path, frame: &Frame) -> std::io::Result<()> {
    let row = (frame.width * 3).div_ceil(4) * 4;
    let size = 54 + row * frame.height;
    let mut out = Vec::with_capacity(size);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&(size as u32).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&54u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(frame.width as i32).to_le_bytes());
    out.extend_from_slice(&(frame.height as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(&[0u8; 24]);
    // BMP rows run bottom to top, each padded to 4 bytes.
    for y in (0..frame.height).rev() {
        let start = out.len();
        for x in 0..frame.width {
            let i = (y * frame.width + x) * 4;
            out.extend_from_slice(&frame.bgra[i..i + 3]);
        }
        out.resize(start + row, 0);
    }
    std::fs::File::create(path)?.write_all(&out)
}

/// Loads an uncompressed 24- or 32-bit BMP (e.g. a screenshot saved from
/// Paint), for checking the layout against real screens in tests.
#[cfg(test)]
pub fn load_bmp(path: &Path) -> std::io::Result<Frame> {
    let bytes = std::fs::read(path)?;
    let bad = |what: &str| std::io::Error::new(std::io::ErrorKind::InvalidData, what.to_string());
    let u32_at = |i: usize| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap());
    if bytes.get(0..2) != Some(b"BM") {
        return Err(bad("not a BMP"));
    }
    let offset = u32_at(10) as usize;
    let width = u32_at(18) as i32;
    let height = u32_at(22) as i32;
    let bits = u16::from_le_bytes([bytes[28], bytes[29]]) as usize;
    if width <= 0 || height == 0 || !(bits == 24 || bits == 32) || u32_at(30) != 0 {
        return Err(bad("only uncompressed 24/32-bit BMPs"));
    }
    let (width, bottom_up) = (width as usize, height > 0);
    let height = height.unsigned_abs() as usize;
    let row = (width * bits / 8).div_ceil(4) * 4;
    let mut bgra = vec![255u8; width * height * 4];
    for y in 0..height {
        let source_y = if bottom_up { height - 1 - y } else { y };
        for x in 0..width {
            let s = offset + source_y * row + x * bits / 8;
            let d = (y * width + x) * 4;
            bgra[d..d + 3].copy_from_slice(&bytes[s..s + 3]);
        }
    }
    Ok(Frame {
        width,
        height,
        bgra,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A dark frame with a bright pixel block at (x, y).
    fn frame_with_text(width: usize, height: usize, x: usize, y: usize) -> Frame {
        let mut bgra = vec![20u8; width * height * 4];
        for dy in 0..2 {
            for dx in 0..2 {
                let i = ((y + dy) * width + x + dx) * 4;
                bgra[i..i + 3].fill(200);
            }
        }
        Frame {
            width,
            height,
            bgra,
        }
    }

    #[test]
    fn fields_become_dark_text_on_white_one_per_slot() {
        let frame = frame_with_text(40, 20, 5, 5);
        let rects = [
            Rect {
                x: 0,
                y: 0,
                width: 10,
                height: 10,
            },
            Rect {
                x: 20,
                y: 0,
                width: 10,
                height: 10,
            },
        ];
        let sheet = Sheet::new(&frame, &rects.map(|r| (r, 1)));
        assert_eq!(sheet.slot_height, 10 * SCALE + 2 * PAD);
        assert_eq!(sheet.frame.height, sheet.slot_height * 2);
        let pixel = |x: usize, y: usize| sheet.frame.bgra[(y * sheet.frame.width + x) * 4];
        // The bright block in the first field: dark on the sheet, enlarged.
        assert_eq!(pixel(PAD + 5 * SCALE + 1, PAD + 5 * SCALE + 1), 0);
        // The dark background: white paper. The second field is empty.
        assert_eq!(pixel(PAD + 1, PAD + 1), 255);
        assert_eq!(
            pixel(PAD + 5 * SCALE + 1, sheet.slot_height + PAD + 5 * SCALE + 1),
            255
        );
    }

    #[test]
    fn a_field_can_be_laid_out_twice_with_a_gap() {
        let frame = frame_with_text(40, 20, 5, 5);
        let rect = Rect {
            x: 0,
            y: 0,
            width: 10,
            height: 10,
        };
        let sheet = Sheet::new(&frame, &[(rect, 2)]);
        let gap = 10 * SCALE;
        assert_eq!(sheet.frame.width, 2 * 10 * SCALE + gap + 2 * PAD);
        let pixel = |x: usize, y: usize| sheet.frame.bgra[(y * sheet.frame.width + x) * 4];
        let at = PAD + 5 * SCALE + 1;
        // The bright block, once in each copy; white in the gap between.
        assert_eq!(pixel(at, at), 0);
        assert_eq!(pixel(at + 10 * SCALE + gap, at), 0);
        assert_eq!(pixel(PAD + 10 * SCALE + gap / 2, at), 255);
    }

    #[test]
    fn lines_go_to_the_slot_they_sit_in() {
        let frame = frame_with_text(40, 20, 5, 5);
        let rect = Rect {
            x: 0,
            y: 0,
            width: 10,
            height: 10,
        };
        let sheet = Sheet::new(&frame, &[(rect, 1), (rect, 1), (rect, 1)]);
        let h = sheet.slot_height as f64;
        assert_eq!(sheet.slot_of(10.0, 30.0), Some(0));
        assert_eq!(sheet.slot_of(h + 10.0, h + 30.0), Some(1));
        assert_eq!(sheet.slot_of(3.0 * h + 1.0, 3.0 * h + 5.0), None);
    }

    /// A field like "42(168)": bright glyphs on dark, each 2px wide with a
    /// gap; digits sit on one baseline, brackets reach 2px below it.
    fn gold_field(glyphs: &str) -> (Frame, Rect) {
        let (width, height) = (glyphs.len() * 4 + 4, 16);
        let mut bgra = vec![10u8; width * height * 4];
        for (i, c) in glyphs.chars().enumerate() {
            let bottom = if c == '(' || c == ')' { 14 } else { 12 };
            for y in 3..=bottom {
                for x in 2 + i * 4..4 + i * 4 {
                    let p = (y * width + x) * 4;
                    bgra[p..p + 3].fill(220);
                }
            }
        }
        let rect = Rect {
            x: 0,
            y: 0,
            width,
            height,
        };
        (
            Frame {
                width,
                height,
                bgra,
            },
            rect,
        )
    }

    #[test]
    fn only_the_part_between_the_brackets() {
        let (frame, rect) = gold_field("42(168)");
        let inside = inside_parentheses(&frame, rect);
        // "(" is glyph 2 (columns 10-11), ")" glyph 6 (columns 26-27): the digits are 14-23.
        assert_eq!((inside.x, inside.x + inside.width), (13, 25));
        // Without a closing bracket: to the end of the field.
        let (frame, rect) = gold_field("42(168");
        let inside = inside_parentheses(&frame, rect);
        assert_eq!((inside.x, inside.x + inside.width), (13, rect.width));
        // No brackets at all: the field as it is.
        let (frame, rect) = gold_field("168");
        assert_eq!(inside_parentheses(&frame, rect), rect);
    }

    #[test]
    fn bmp_has_the_right_size() {
        let frame = frame_with_text(5, 3, 0, 0);
        let path = std::env::temp_dir().join("lol-tourney-ui-sheet-test.bmp");
        save_bmp(&path, &frame).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        // 54-byte header, rows of 5*3=15 bytes padded to 16.
        assert_eq!(bytes.len(), 54 + 16 * 3);
        assert_eq!(&bytes[0..2], b"BM");
        let _ = std::fs::remove_file(path);
    }
}
