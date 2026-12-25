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

/// `rect` narrowed to the columns that hold text, with a pixel of white
/// either side, so fields on one line of the sheet sit at an even distance
/// whatever their length (the CS is centred in a wide column). Left as it is
/// when it holds no text.
pub fn trim_to_text(frame: &Frame, rect: Rect) -> Rect {
    let ink = ink(frame, rect);
    let found = glyphs(&ink, rect.width, rect.height);
    let (Some(first), Some(last)) = (found.first(), found.last()) else {
        return rect;
    };
    let start = first.left.saturating_sub(1);
    let end = (last.right + 2).min(rect.width);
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

/// One field to put on a sheet: where it is in the frame, and how many times
/// to lay it out side by side (1 for most fields).
pub type Field = (Rect, usize);

/// Fields on white paper, dark text, enlarged: one row of fields per slot,
/// slots stacked top to bottom, so one OCR call reads them all.
///
/// Windows OCR first finds lines of text, then reads them, and it often
/// doesn't find a line that is one small character (a CS of 0-9), not even
/// laid out twice ("5   5"). Next to a longer number on the same line
/// ("931   5   5") it does; so short fields share a slot with long ones, and
/// each word read goes to the field under it ([`Sheet::field_at`]).
pub struct Sheet {
    pub frame: Frame,
    /// Height of each slot; slot `i` spans `i * slot_height .. (i + 1) * slot_height`.
    pub slot_height: usize,
    /// Per slot, the left and right edge (sheet pixels) of each field, copies included.
    spans: Vec<Vec<(usize, usize)>>,
}

impl Sheet {
    /// Builds a sheet from `slots` of `frame`, top to bottom, each a row of fields.
    pub fn new(frame: &Frame, slots: &[Vec<Field>]) -> Self {
        // Between fields, and between copies of one: half as wide as the field
        // is tall (about a digit's height), so they read as separate words on
        // one line.
        let gap = |rect: &Rect| rect.height * SCALE / 2;
        let field_width = |(rect, copies): &Field| {
            let copies = (*copies).max(1);
            copies * rect.width * SCALE + (copies - 1) * gap(rect)
        };
        let row_width = |row: &Vec<Field>| {
            row.iter()
                .enumerate()
                .map(|(i, f)| field_width(f) + if i > 0 { gap(&f.0) } else { 0 })
                .sum::<usize>()
        };
        let max_w = slots.iter().map(row_width).max().unwrap_or(0);
        let max_h = slots
            .iter()
            .flatten()
            .map(|(r, _)| r.height)
            .max()
            .unwrap_or(0);
        let width = max_w + 2 * PAD;
        let slot_height = max_h * SCALE + 2 * PAD;
        let height = slot_height * slots.len();
        let mut bgra = vec![255u8; width * height * 4];
        let mut spans = Vec::with_capacity(slots.len());
        for (slot, row) in slots.iter().enumerate() {
            let mut left = PAD;
            let mut row_spans = Vec::with_capacity(row.len());
            for (i, field) in row.iter().enumerate() {
                let (rect, copies) = field;
                if i > 0 {
                    left += gap(rect);
                }
                row_spans.push((left, left + field_width(field)));
                if rect.width > 0 && rect.height > 0 {
                    let ink = ink(frame, *rect);
                    for copy in 0..(*copies).max(1) {
                        let copy_left = left + copy * (rect.width * SCALE + gap(rect));
                        for y in 0..rect.height * SCALE {
                            for x in 0..rect.width * SCALE {
                                let source_x = (x as f64 + 0.5) / SCALE as f64 - 0.5;
                                let source_y = (y as f64 + 0.5) / SCALE as f64 - 0.5;
                                let paper =
                                    255 - sample(&ink, rect.width, rect.height, source_x, source_y);
                                let (px, py) = (copy_left + x, slot * slot_height + PAD + y);
                                let i = (py * width + px) * 4;
                                bgra[i..i + 3].fill(paper);
                            }
                        }
                    }
                }
                left += field_width(field);
            }
            spans.push(row_spans);
        }
        Self {
            frame: Frame {
                width,
                height,
                bgra,
            },
            slot_height,
            spans,
        }
    }

    /// The field (slot, and index in the slot's row) a word with this box
    /// (sheet pixels) belongs to: the slot its middle sits in, and the field
    /// nearest its middle across.
    pub fn field_at(&self, left: f64, top: f64, right: f64, bottom: f64) -> Option<(usize, usize)> {
        let middle_y = (top + bottom) / 2.0;
        let slot = (middle_y >= 0.0)
            .then_some((middle_y / self.slot_height as f64) as usize)
            .filter(|&slot| slot < self.spans.len())?;
        let middle_x = (left + right) / 2.0;
        let distance = |&(start, end): &(usize, usize)| {
            let (start, end) = (start as f64, end as f64);
            if middle_x < start {
                start - middle_x
            } else if middle_x > end {
                middle_x - end
            } else {
                0.0
            }
        };
        let field = self.spans[slot]
            .iter()
            .enumerate()
            .min_by(|a, b| distance(a.1).total_cmp(&distance(b.1)))?
            .0;
        Some((slot, field))
    }

    /// The middle of a field (sheet pixels).
    #[cfg(test)]
    pub fn field_middle(&self, slot: usize, field: usize) -> (f64, f64) {
        let (start, end) = self.spans[slot][field];
        (
            (start + end) as f64 / 2.0,
            (slot as f64 + 0.5) * self.slot_height as f64,
        )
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
        let sheet = Sheet::new(&frame, &rects.map(|r| vec![(r, 1)]));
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
        let sheet = Sheet::new(&frame, &[vec![(rect, 2)]]);
        let gap = 10 * SCALE / 2;
        assert_eq!(sheet.frame.width, 2 * 10 * SCALE + gap + 2 * PAD);
        let pixel = |x: usize, y: usize| sheet.frame.bgra[(y * sheet.frame.width + x) * 4];
        let at = PAD + 5 * SCALE + 1;
        // The bright block, once in each copy; white in the gap between.
        assert_eq!(pixel(at, at), 0);
        assert_eq!(pixel(at + 10 * SCALE + gap, at), 0);
        assert_eq!(pixel(PAD + 10 * SCALE + gap / 2, at), 255);
    }

    #[test]
    fn fields_of_a_slot_go_side_by_side() {
        let frame = frame_with_text(40, 20, 5, 5);
        let wide = Rect {
            x: 0,
            y: 0,
            width: 20,
            height: 10,
        };
        let narrow = Rect { width: 10, ..wide };
        // "931   5   5": a long field, then a short one twice.
        let sheet = Sheet::new(&frame, &[vec![(wide, 1), (narrow, 2)]]);
        let gap = 10 * SCALE / 2;
        assert_eq!(
            sheet.frame.width,
            2 * PAD + 20 * SCALE + gap + 2 * 10 * SCALE + gap
        );
        let pixel = |x: usize, y: usize| sheet.frame.bgra[(y * sheet.frame.width + x) * 4];
        let at = PAD + 5 * SCALE + 1;
        // The bright block in the long field, and in each copy of the short one.
        let short = PAD + 20 * SCALE + gap;
        assert_eq!(pixel(at, at), 0);
        assert_eq!(pixel(short + 5 * SCALE + 1, at), 0);
        assert_eq!(pixel(short + 10 * SCALE + gap + 5 * SCALE + 1, at), 0);
        assert_eq!(pixel(PAD + 20 * SCALE + gap / 2, at), 255);
    }

    #[test]
    fn words_go_to_the_field_under_them() {
        let frame = frame_with_text(40, 20, 5, 5);
        let rect = Rect {
            x: 0,
            y: 0,
            width: 10,
            height: 10,
        };
        let sheet = Sheet::new(&frame, &[vec![(rect, 1), (rect, 2)], vec![(rect, 1)]]);
        let h = sheet.slot_height as f64;
        let w = (10 * SCALE) as f64;
        let gap = w / 2.0;
        let pad = PAD as f64;
        // Slot 0: the first field, then either copy of the second.
        assert_eq!(sheet.field_at(pad, 10.0, pad + w, 30.0), Some((0, 0)));
        let second = pad + w + gap;
        assert_eq!(sheet.field_at(second, 10.0, second + w, 30.0), Some((0, 1)));
        let copy = second + w + gap;
        assert_eq!(sheet.field_at(copy, 10.0, copy + w, 30.0), Some((0, 1)));
        // In the gap: the nearer field.
        let in_gap = pad + w + gap * 0.2;
        assert_eq!(
            sheet.field_at(in_gap, 10.0, in_gap + 1.0, 30.0),
            Some((0, 0))
        );
        // Slot 1 has one field; below the sheet, none.
        assert_eq!(
            sheet.field_at(copy, h + 10.0, copy + w, h + 30.0),
            Some((1, 0))
        );
        assert_eq!(
            sheet.field_at(pad, 2.0 * h + 1.0, pad + w, 2.0 * h + 5.0),
            None
        );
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
    fn trimmed_to_the_text() {
        // "5" (glyph columns 2-3) moved 5px into a wider dark field.
        let (narrow, rect) = gold_field("5");
        let width = rect.width + 10;
        let mut frame = Frame {
            width,
            height: rect.height,
            bgra: vec![10u8; width * rect.height * 4],
        };
        for y in 0..rect.height {
            for x in 0..rect.width {
                let (s, d) = ((y * rect.width + x) * 4, (y * width + x + 5) * 4);
                frame.bgra[d..d + 4].copy_from_slice(&narrow.bgra[s..s + 4]);
            }
        }
        let wide = Rect { width, ..rect };
        let trimmed = trim_to_text(&frame, wide);
        // The glyph is at columns 7-8: one pixel of white either side.
        assert_eq!((trimmed.x, trimmed.x + trimmed.width), (6, 10));
        // Nothing written: the field as it is.
        let blank = Frame {
            width: 10,
            height: 10,
            bgra: vec![10u8; 400],
        };
        let r = Rect {
            x: 0,
            y: 0,
            width: 10,
            height: 10,
        };
        assert_eq!(trim_to_text(&blank, r), r);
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
