//! Reading the spectator HUD's bottom scoreboard: each player's gold
//! ("1193(16242)": current and, in parentheses, total) and the shutdown gold
//! shown above their K/D/A ("200G" by a coin), which the game client API
//! doesn't report. K/D/A and CS are read too, to tell which player a row is.
//!
//! This file is platform independent: where the text is (for a 1920x1080
//! client area) and how OCR text turns into numbers. Capturing the areas and
//! running OCR over them is the platform's job (Windows only).

// The capture loop that uses this comes with the Windows side; until then
// only the tests do.
#![allow(dead_code)]

use super::Region;
use crate::usecase::gold::{RowReading, Shutdown};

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
const SHUTDOWN_ABOVE: f64 = 15.0;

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
    Kda,
    Cs,
    Shutdown,
}

/// Left and right edge (px) of a field's column. The columns are centred
/// text of varying length, so the boxes reach halfway to their neighbours.
fn columns(side: Side, field: Field) -> (f64, f64) {
    match (side, field) {
        (Side::Blue, Field::Gold) => (640.0, 790.0),
        (Side::Blue, Field::Kda) => (790.0, 875.0),
        (Side::Blue, Field::Cs) => (875.0, 920.0),
        (Side::Blue, Field::Shutdown) => (785.0, 880.0),
        (Side::Red, Field::Cs) => (1014.0, 1058.0),
        (Side::Red, Field::Kda) => (1058.0, 1145.0),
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

/// What OCR returned for one row's fields.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RowText {
    pub gold: String,
    pub kda: String,
    pub cs: String,
    pub shutdown: String,
}

impl RowText {
    pub fn read(&self) -> RowReading {
        RowReading {
            kda: parse_kda(&self.kda),
            cs: parse_number(&self.cs),
            gold: parse_gold(&self.gold),
            shutdown: parse_shutdown(&self.shutdown),
        }
    }
}

/// The scoreboard font's digits as OCR tends to misread them, and the
/// bracket and slash look-alikes; spaces dropped.
fn normalise(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_whitespace())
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

pub fn parse_number(text: &str) -> Option<u32> {
    digits(&normalise(text), 4)
}

/// "8/9/9" -> (8, 9, 9).
pub fn parse_kda(text: &str) -> Option<(u32, u32, u32)> {
    let text = normalise(text);
    let mut parts = text.split('/').map(|p| digits(p, 3));
    let kda = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(kda)
}

/// "1193(16242)" -> (current 1193, total 16242). The current gold can't be
/// more than the total.
pub fn parse_gold(text: &str) -> Option<(u32, u32)> {
    let text = normalise(text);
    let (current, rest) = text.split_once('(')?;
    let total = rest.strip_suffix(')').unwrap_or(rest);
    let (current, total) = (digits(current, 5)?, digits(total, 6)?);
    (current <= total).then_some((current, total))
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

    #[test]
    fn gold_with_total_in_parentheses() {
        assert_eq!(parse_gold("1193(16242)"), Some((1193, 16242)));
        assert_eq!(parse_gold("645(16415)"), Some((645, 16415)));
        assert_eq!(parse_gold(" 1193 ( 16242 ) "), Some((1193, 16242)));
        // Common misreads.
        assert_eq!(parse_gold("1l93(l6242)"), Some((1193, 16242)));
        assert_eq!(parse_gold("1193{16242}"), Some((1193, 16242)));
        // The closing bracket lost.
        assert_eq!(parse_gold("1193(16242"), Some((1193, 16242)));
    }

    #[test]
    fn gold_that_cannot_be_right_is_rejected() {
        assert_eq!(parse_gold(""), None);
        assert_eq!(parse_gold("1193"), None);
        assert_eq!(parse_gold("16242(1193)"), None);
        assert_eq!(parse_gold("11a3(16242)"), None);
        assert_eq!(parse_gold("1193(1624200)"), None);
    }

    #[test]
    fn kda_and_cs() {
        assert_eq!(parse_kda("8/9/9"), Some((8, 9, 9)));
        assert_eq!(parse_kda("10/9/24"), Some((10, 9, 24)));
        assert_eq!(parse_kda("1/13/l8"), Some((1, 13, 18)));
        assert_eq!(parse_kda("8/9"), None);
        assert_eq!(parse_kda("8/9/9/1"), None);
        assert_eq!(parse_number("259"), Some(259));
        assert_eq!(parse_number("2S9"), Some(259));
        assert_eq!(parse_number(""), None);
    }

    #[test]
    fn shutdown_amount_or_nothing() {
        assert_eq!(parse_shutdown("200G"), Shutdown::Bounty(200));
        assert_eq!(parse_shutdown("& 200G"), Shutdown::Bounty(200));
        // The coin read as a non-ASCII character.
        assert_eq!(parse_shutdown("💰200G"), Shutdown::Bounty(200));
        assert_eq!(parse_shutdown("1,000G"), Shutdown::Bounty(1000));
        assert_eq!(parse_shutdown("450"), Shutdown::Bounty(450));
        assert_eq!(parse_shutdown("  "), Shutdown::None);
        assert_eq!(parse_shutdown("G"), Shutdown::Unreadable);
        assert_eq!(parse_shutdown("5G"), Shutdown::Unreadable);
    }

    #[test]
    fn regions_follow_the_rows() {
        let first = field_region(Side::Blue, 0, Field::Gold);
        let second = field_region(Side::Blue, 1, Field::Gold);
        assert!((second.top - first.top - ROW_STEP / HEIGHT).abs() < 1e-9);
        // The last row stays on screen.
        assert!(field_region(Side::Red, ROWS - 1, Field::Gold).bottom < 1.0);
        // The shutdown band sits right above the K/D/A.
        let kda = field_region(Side::Red, 0, Field::Kda);
        let shutdown = field_region(Side::Red, 0, Field::Shutdown);
        assert!(shutdown.top < kda.top && shutdown.bottom > kda.top - 0.01);
    }
}
