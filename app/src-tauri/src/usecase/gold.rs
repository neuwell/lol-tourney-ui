//! Each player's total gold and shutdown gold, as read from the spectator
//! scoreboard (see `ocr::scoreboard`). The game client API has neither.
//!
//! What can be read is used straight away: a total that goes up by an amount
//! the player could have earned is taken from a single read, and a row that
//! couldn't be read keeps its last value. Only a total that goes down, or
//! leaps further than could be earned, waits until it is read the same three
//! times in a row (OCR of an unchanged screen repeats its mistakes, so that
//! corrects an earlier misread). The shutdown gold shows only while a player
//! has a bounty, so a band with nothing readable in it means none.
//!
//! Rows are taken in lane order, as the scoreboard lists them; a row's CS
//! (also in the game client API) moves it to another player only when it
//! clearly belongs to them. K/D/A isn't read: the API has it.

use std::collections::HashMap;

use crate::repository::players::Player;

/// What the shutdown band (just above a row's K/D/A) said.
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
    pub cs: Option<u32>,
    /// Total gold earned so far.
    pub total: Option<u32>,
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

fn fits(cs: u32, p: &Player) -> bool {
    cs.abs_diff(p.scores.creep_score) <= CS_SLACK
}

/// The player each row belongs to (`team` in lane order, as the rows are).
/// The row's place in the order decides, unless its CS clearly belongs to
/// one other player (the rows were shuffled); a CS that fits no one, or
/// several, changes nothing. Should two rows end up with the same player,
/// both go back to their place in the order.
fn match_rows<'a>(rows: &[RowReading], team: &[&'a Player]) -> Vec<Option<&'a Player>> {
    let by_order = |i: usize| team.get(i).copied();
    let mut matched: Vec<Option<&Player>> = rows
        .iter()
        .enumerate()
        .map(|(i, row)| {
            let Some(cs) = row.cs else {
                return by_order(i);
            };
            if by_order(i).is_some_and(|p| fits(cs, p)) {
                return by_order(i);
            }
            match team
                .iter()
                .copied()
                .filter(|p| fits(cs, p))
                .collect::<Vec<_>>()
                .as_slice()
            {
                [only] => Some(*only),
                _ => by_order(i),
            }
        })
        .collect();
    let same = |a: Option<&Player>, b: Option<&Player>| matches!((a, b), (Some(a), Some(b)) if std::ptr::eq(a, b));
    for i in 0..matched.len() {
        if matched.iter().filter(|m| same(**m, matched[i])).count() > 1 {
            let taken = matched[i];
            for (j, m) in matched.iter_mut().enumerate() {
                if same(*m, taken) {
                    *m = by_order(j);
                }
            }
        }
    }
    matched
}

/// A total that breaks the rules (lower than the last, or more than could be
/// earned since) is taken once read the same this many times in a row: OCR
/// of an unchanged screen repeats its mistakes, so it corrects an earlier misread.
const STUBBORN_READS: u32 = 3;

/// The most gold a player could plausibly gain in `secs` seconds (kills,
/// bounties and objectives included).
fn max_gain(secs: f64) -> u32 {
    (3000.0 + 200.0 * secs.max(0.0)) as u32
}

/// How many times in a row the same value has been read.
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
    /// Reads that broke the rules, until one is taken.
    doubtful: Streak<u32>,
    /// `None` until the band has been read: then whether there's a bounty.
    shutdown: Option<Option<u32>>,
}

impl Entry {
    /// A plausible total (the first, or a gain the player could have made)
    /// is taken at once; anything else waits until it keeps being read.
    fn read_total(&mut self, total: u32, now: f64) {
        let plausible = match self.total {
            None => true,
            Some(last) => total >= last && total - last <= max_gain(now - self.total_at),
        };
        if plausible || self.doubtful.push(total) >= STUBBORN_READS {
            self.total = Some(total);
            self.total_at = now;
            self.doubtful = Streak::default();
        }
    }

    /// The bounty shows only while a player has one: an empty band, or one
    /// that can't be read, means none.
    fn read_shutdown(&mut self, shutdown: Shutdown) {
        self.shutdown = Some(match shutdown {
            Shutdown::Bounty(gold) => Some(gold),
            Shutdown::None | Shutdown::Unreadable => None,
        });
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
    /// list, `now` the game time. Returns how many rows were matched to a
    /// player with their gold read.
    pub fn record(&mut self, reading: &ScoreboardReading, players: &[Player], now: f64) -> u32 {
        let mut read = 0;
        for (rows, team) in [(&reading.blue, "ORDER"), (&reading.red, "CHAOS")] {
            let team = super::roster::lane_order(players, team);
            for (row, player) in rows.iter().zip(match_rows(rows, &team)) {
                let Some(player) = player else { continue };
                let entry = self.players.entry(key(player)).or_default();
                if let Some(total) = row.total {
                    entry.read_total(total, now);
                    read += 1;
                }
                entry.read_shutdown(row.shutdown);
            }
        }
        read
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

    fn row(cs: u32, total: u32, shutdown: Shutdown) -> RowReading {
        RowReading {
            cs: Some(cs),
            total: Some(total),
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
    fn rows_go_to_players_by_cs_not_order() {
        let ps = players();
        let team = super::super::roster::lane_order(&ps, "ORDER");
        // The rows in the "wrong" order: still matched by their numbers.
        let rows = [
            row(160, 16415, Shutdown::None),
            row(259, 16242, Shutdown::None),
        ];
        let matched: Vec<_> = match_rows(&rows, &team)
            .iter()
            .map(|p| p.map(|p| p.champion_name.as_str()))
            .collect();
        assert_eq!(matched, [Some("Vi"), Some("Ornn")]);
    }

    #[test]
    fn rows_without_a_clear_cs_go_by_their_place() {
        let ps = players();
        let team = super::super::roster::lane_order(&ps, "ORDER");
        let blank = RowReading {
            cs: None,
            total: Some(500),
            shutdown: Shutdown::None,
        };
        // A CS that fits no one (a misread) no longer loses the row.
        let stranger = row(999, 1, Shutdown::None);
        let matched: Vec<_> = match_rows(&[blank, stranger], &team)
            .iter()
            .map(|p| p.map(|p| p.champion_name.as_str()))
            .collect();
        assert_eq!(matched, [Some("Ornn"), Some("Vi")]);
        // Two rows pointing at one player both go back to their place.
        let both_ornn = [row(259, 1, Shutdown::None), row(258, 1, Shutdown::None)];
        let matched: Vec<_> = match_rows(&both_ornn, &team)
            .iter()
            .map(|p| p.map(|p| p.champion_name.as_str()))
            .collect();
        assert_eq!(matched, [Some("Ornn"), Some("Vi")]);
    }

    #[test]
    fn a_plausible_total_counts_from_one_read() {
        let ps = players();
        let mut book = GoldBook::default();
        let read = |book: &mut GoldBook, total, now| {
            book.record(&blue_only(vec![row(259, total, Shutdown::None)]), &ps, now);
            book.total(&ps[0])
        };
        assert_eq!(read(&mut book, 16242, 100.0), Some(16242));
        assert_eq!(read(&mut book, 16250, 101.0), Some(16250));
        // A row that can't be read keeps the last value.
        let unread = RowReading {
            cs: Some(259),
            total: None,
            shutdown: Shutdown::None,
        };
        book.record(&blue_only(vec![unread]), &ps, 102.0);
        assert_eq!(book.total(&ps[0]), Some(16250));
        // A kill and a bounty in a few seconds: still plausible.
        assert_eq!(read(&mut book, 17400, 104.0), Some(17400));
    }

    #[test]
    fn totals_dont_go_down_or_leap_unless_read_over_and_over() {
        let ps = players();
        let mut book = GoldBook::default();
        let mut read = |total, now| {
            book.record(&blue_only(vec![row(259, total, Shutdown::None)]), &ps, now);
            book.total(&ps[0])
        };
        assert_eq!(read(16242, 100.0), Some(16242));
        // Lower: held back twice, taken the third time (an earlier misread corrected).
        assert_eq!(read(15242, 101.0), Some(16242));
        assert_eq!(read(15242, 102.0), Some(16242));
        assert_eq!(read(15242, 103.0), Some(15242));
        // A leap no one could earn in a second is held back the same way.
        assert_eq!(read(45242, 104.0), Some(15242));
        assert_eq!(read(45242, 105.0), Some(15242));
        // A plausible read in between starts the count again.
        assert_eq!(read(15300, 106.0), Some(15300));
        assert_eq!(read(45242, 107.0), Some(15300));
    }

    #[test]
    fn shutdown_shows_when_read_and_none_otherwise() {
        let ps = players();
        let mut book = GoldBook::default();
        let mut read = |shutdown| {
            book.record(&blue_only(vec![row(259, 16242, shutdown)]), &ps, 100.0);
            book.shutdown(&ps[0])
        };
        assert_eq!(read(Shutdown::Bounty(200)), Some(Some(200)));
        assert_eq!(read(Shutdown::Bounty(450)), Some(Some(450)));
        // Nothing there, or nothing readable: no bounty.
        assert_eq!(read(Shutdown::Unreadable), Some(None));
        assert_eq!(read(Shutdown::Bounty(300)), Some(Some(300)));
        assert_eq!(read(Shutdown::None), Some(None));
    }

    #[test]
    fn both_halves_and_a_new_game() {
        let ps = players();
        let mut book = GoldBook::default();
        let reading = ScoreboardReading {
            blue: vec![row(259, 16242, Shutdown::None)],
            red: vec![row(238, 16983, Shutdown::Bounty(200))],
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
