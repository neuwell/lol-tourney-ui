//! Each player's total gold and shutdown gold, as read from the spectator
//! scoreboard (see `ocr::scoreboard`). The game client API has neither.
//!
//! A read is only trusted once it holds still: a value is taken when two reads
//! in a row agree, a total never goes down, and it can't jump further than a
//! player could earn in the time. OCR of an unchanged screen repeats its
//! mistakes, so a value that keeps being read for several ticks is taken even
//! when it breaks those rules (it corrects an earlier misread).
//!
//! Rows are matched to players by their K/D/A and CS (both in the game client
//! API), not by the order of the rows.

use std::collections::HashMap;

use crate::repository::players::Player;

/// What the shutdown band above a row's K/D/A said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shutdown {
    /// Nothing there: no bounty.
    None,
    Bounty(u32),
    /// Text that isn't a bounty: ignored.
    Unreadable,
}

/// One scoreboard row, read. `None` where a field couldn't be read.
#[derive(Debug, Clone, PartialEq)]
pub struct RowReading {
    pub kda: Option<(u32, u32, u32)>,
    pub cs: Option<u32>,
    /// (current, total).
    pub gold: Option<(u32, u32)>,
    pub shutdown: Shutdown,
}

/// Both halves of the scoreboard, rows top to bottom.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ScoreboardReading {
    pub blue: Vec<RowReading>,
    pub red: Vec<RowReading>,
}

/// The scoreboard lags the game client by up to a second or so.
const CS_SLACK: u32 = 5;

fn fits(row: &RowReading, p: &Player) -> bool {
    let s = &p.scores;
    row.kda
        .is_none_or(|kda| kda == (s.kills, s.deaths, s.assists))
        && row
            .cs
            .is_none_or(|cs| cs.abs_diff(s.creep_score) <= CS_SLACK)
}

/// The player each row belongs to (`team` in lane order, as the rows are).
/// A row's K/D/A and CS pick the player; when nothing in a row could be read,
/// or several players fit, the row's place in the order decides. A player
/// claimed by two rows is given to neither.
fn match_rows<'a>(rows: &[RowReading], team: &[&'a Player]) -> Vec<Option<&'a Player>> {
    let mut matched: Vec<Option<&Player>> = rows
        .iter()
        .enumerate()
        .map(|(i, row)| {
            let by_order = team.get(i).copied();
            if row.kda.is_none() && row.cs.is_none() {
                return by_order;
            }
            let fitting: Vec<&Player> = team.iter().copied().filter(|p| fits(row, p)).collect();
            match fitting.as_slice() {
                [only] => Some(*only),
                [] => None,
                _ => by_order.filter(|p| fitting.iter().any(|f| std::ptr::eq(*f, *p))),
            }
        })
        .collect();
    for i in 0..matched.len() {
        let Some(p) = matched[i] else { continue };
        let claimed = matched
            .iter()
            .filter(|m| m.is_some_and(|q| std::ptr::eq(p, q)))
            .count();
        if claimed > 1 {
            for m in matched
                .iter_mut()
                .filter(|m| m.is_some_and(|q| std::ptr::eq(p, q)))
            {
                *m = None;
            }
        }
    }
    matched
}

/// Two agreeing reads in a row make a value.
const AGREEING_READS: u32 = 2;
/// A value that breaks the rules is taken after this many reads in a row.
const STUBBORN_READS: u32 = 5;

/// The most gold a player could plausibly gain in `secs` seconds (kills,
/// bounties and objectives included).
fn max_gain(secs: f64) -> u32 {
    (3000.0 + 200.0 * secs.max(0.0)) as u32
}

/// A value that has to be read the same a few times in a row before it counts.
#[derive(Debug, Clone, Default)]
struct Streak<T> {
    value: Option<T>,
    count: u32,
}

impl<T: PartialEq + Copy> Streak<T> {
    /// How many times in a row `value` has now been read.
    fn push(&mut self, value: T) -> u32 {
        if self.value == Some(value) {
            self.count += 1;
        } else {
            *self = Self {
                value: Some(value),
                count: 1,
            };
        }
        self.count
    }
}

#[derive(Debug, Clone, Default)]
struct Entry {
    total: Option<u32>,
    /// Game time the total was last taken.
    total_at: f64,
    total_reads: Streak<u32>,
    /// `None` until the band has been read: then whether there's a bounty.
    shutdown: Option<Option<u32>>,
    shutdown_reads: Streak<Option<u32>>,
}

impl Entry {
    fn read_total(&mut self, total: u32, now: f64) {
        let count = self.total_reads.push(total);
        let plausible = match self.total {
            None => true,
            Some(current) => total >= current && total - current <= max_gain(now - self.total_at),
        };
        if (plausible && count >= AGREEING_READS) || count >= STUBBORN_READS {
            self.total = Some(total);
            self.total_at = now;
        }
    }

    fn read_shutdown(&mut self, shutdown: Shutdown) {
        let value = match shutdown {
            Shutdown::None => None,
            Shutdown::Bounty(gold) => Some(gold),
            Shutdown::Unreadable => return,
        };
        if self.shutdown_reads.push(value) >= AGREEING_READS {
            self.shutdown = Some(value);
        }
    }
}

/// Players by team and champion (each champion is in a game once).
fn key(p: &Player) -> String {
    format!(
        "{}/{}",
        p.team,
        if p.raw_champion_name.is_empty() {
            &p.champion_name
        } else {
            &p.raw_champion_name
        }
    )
}

/// What the scoreboard has said about each player so far in this game.
#[derive(Debug, Clone, Default)]
pub struct GoldBook {
    players: HashMap<String, Entry>,
}

impl GoldBook {
    /// Take in one read of the scoreboard. `players` is the latest player
    /// list, `now` the game time.
    pub fn record(&mut self, reading: &ScoreboardReading, players: &[Player], now: f64) {
        for (rows, team) in [(&reading.blue, "ORDER"), (&reading.red, "CHAOS")] {
            let team = super::roster::lane_order(players, team);
            for (row, player) in rows.iter().zip(match_rows(rows, &team)) {
                let Some(player) = player else { continue };
                let entry = self.players.entry(key(player)).or_default();
                if let Some((_, total)) = row.gold {
                    entry.read_total(total, now);
                }
                entry.read_shutdown(row.shutdown);
            }
        }
    }

    /// Forget everything (a new game).
    pub fn clear(&mut self) {
        self.players.clear();
    }

    /// The player's total gold, once read.
    pub fn total(&self, p: &Player) -> Option<u32> {
        self.players.get(&key(p))?.total
    }

    /// The player's shutdown gold: `None` until the scoreboard has been read,
    /// then `Some(None)` for no bounty.
    pub fn shutdown(&self, p: &Player) -> Option<Option<u32>> {
        self.players.get(&key(p))?.shutdown
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repository::players::Scores;

    fn player(champion: &str, team: &str, position: &str, kda: (u32, u32, u32), cs: u32) -> Player {
        Player {
            champion_name: champion.to_string(),
            team: team.to_string(),
            position: position.to_string(),
            scores: Scores {
                kills: kda.0,
                deaths: kda.1,
                assists: kda.2,
                creep_score: cs,
            },
            ..Player::default()
        }
    }

    fn row(kda: (u32, u32, u32), cs: u32, total: u32, shutdown: Shutdown) -> RowReading {
        RowReading {
            kda: Some(kda),
            cs: Some(cs),
            gold: Some((1000, total)),
            shutdown,
        }
    }

    fn blue_only(rows: Vec<RowReading>) -> ScoreboardReading {
        ScoreboardReading {
            blue: rows,
            red: vec![],
        }
    }

    fn players() -> Vec<Player> {
        vec![
            player("Ornn", "ORDER", "TOP", (8, 9, 9), 259),
            player("Vi", "ORDER", "JUNGLE", (10, 9, 24), 159),
            player("Darius", "CHAOS", "TOP", (11, 6, 14), 238),
        ]
    }

    #[test]
    fn rows_go_to_players_by_kda_and_cs_not_order() {
        let ps = players();
        let team = super::super::roster::lane_order(&ps, "ORDER");
        // The rows in the "wrong" order: still matched by their numbers.
        let rows = [
            row((10, 9, 24), 160, 16415, Shutdown::None),
            row((8, 9, 9), 259, 16242, Shutdown::None),
        ];
        let matched: Vec<_> = match_rows(&rows, &team)
            .iter()
            .map(|p| p.map(|p| p.champion_name.as_str()))
            .collect();
        assert_eq!(matched, [Some("Vi"), Some("Ornn")]);
    }

    #[test]
    fn unreadable_rows_fall_back_to_order_and_strangers_are_left_out() {
        let ps = players();
        let team = super::super::roster::lane_order(&ps, "ORDER");
        let blank = RowReading {
            kda: None,
            cs: None,
            gold: Some((0, 500)),
            shutdown: Shutdown::None,
        };
        let stranger = row((0, 0, 0), 999, 1, Shutdown::None);
        let matched: Vec<_> = match_rows(&[blank, stranger], &team)
            .iter()
            .map(|p| p.map(|p| p.champion_name.as_str()))
            .collect();
        assert_eq!(matched, [Some("Ornn"), None]);
    }

    #[test]
    fn a_total_counts_after_two_agreeing_reads() {
        let ps = players();
        let mut book = GoldBook::default();
        let read = |book: &mut GoldBook, total, now| {
            book.record(
                &blue_only(vec![row((8, 9, 9), 259, total, Shutdown::None)]),
                &ps,
                now,
            )
        };
        read(&mut book, 16242, 100.0);
        assert_eq!(book.total(&ps[0]), None);
        read(&mut book, 16242, 101.0);
        assert_eq!(book.total(&ps[0]), Some(16242));
        // A one-off misread doesn't stick.
        read(&mut book, 18242, 102.0);
        read(&mut book, 16250, 103.0);
        assert_eq!(book.total(&ps[0]), Some(16242));
        read(&mut book, 16250, 104.0);
        assert_eq!(book.total(&ps[0]), Some(16250));
    }

    #[test]
    fn totals_dont_go_down_or_leap_unless_read_over_and_over() {
        let ps = players();
        let mut book = GoldBook::default();
        let mut read = |total, now| {
            book.record(
                &blue_only(vec![row((8, 9, 9), 259, total, Shutdown::None)]),
                &ps,
                now,
            );
            book.total(&ps[0])
        };
        read(16242, 100.0);
        assert_eq!(read(16242, 101.0), Some(16242));
        // Lower: ignored at first...
        assert_eq!(read(15242, 102.0), Some(16242));
        assert_eq!(read(15242, 103.0), Some(16242));
        // ...but taken when it keeps coming (an earlier misread being corrected).
        read(15242, 104.0);
        read(15242, 105.0);
        assert_eq!(read(15242, 106.0), Some(15242));
        // A leap no one could earn in two seconds is held back the same way.
        assert_eq!(read(45242, 107.0), Some(15242));
        assert_eq!(read(45242, 108.0), Some(15242));
    }

    #[test]
    fn shutdown_appears_and_clears_after_two_reads() {
        let ps = players();
        let mut book = GoldBook::default();
        let mut read = |shutdown| {
            book.record(
                &blue_only(vec![row((8, 9, 9), 259, 16242, shutdown)]),
                &ps,
                100.0,
            );
            book.shutdown(&ps[0])
        };
        assert_eq!(read(Shutdown::Bounty(200)), None);
        assert_eq!(read(Shutdown::Bounty(200)), Some(Some(200)));
        // Garbage in the band changes nothing.
        assert_eq!(read(Shutdown::Unreadable), Some(Some(200)));
        assert_eq!(read(Shutdown::None), Some(Some(200)));
        assert_eq!(read(Shutdown::None), Some(None));
    }

    #[test]
    fn both_halves_and_a_new_game() {
        let ps = players();
        let mut book = GoldBook::default();
        let reading = ScoreboardReading {
            blue: vec![row((8, 9, 9), 259, 16242, Shutdown::None)],
            red: vec![row((11, 6, 14), 238, 16983, Shutdown::Bounty(200))],
        };
        book.record(&reading, &ps, 100.0);
        book.record(&reading, &ps, 101.0);
        assert_eq!(book.total(&ps[2]), Some(16983));
        assert_eq!(book.shutdown(&ps[2]), Some(Some(200)));
        assert_eq!(book.total(&ps[1]), None);
        book.clear();
        assert_eq!(book.total(&ps[0]), None);
    }
}
