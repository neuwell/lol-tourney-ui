//! Each player's total gold and shutdown gold, as read from the spectator
//! scoreboard (see `ocr::scoreboard`), which the game client API doesn't
//! have; and their CS, which the screen shows exactly (the API's may lag).
//!
//! Whatever is read is used as it is; a row whose total or CS couldn't be
//! read keeps its last value. Rows are the players in lane order, as the
//! scoreboard lists them. The shutdown gold shows only while a player has a
//! bounty, so a band with nothing readable in it means none.

use std::collections::HashMap;

use crate::repository::players::Player;

/// What the shutdown band (just above a row's K/D/A) said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shutdown {
    /// Nothing there: no bounty.
    None,
    Bounty(u32),
    /// Text that isn't a bounty: also taken as none.
    Unreadable,
}

/// One scoreboard row, read. `None` where a number couldn't be read.
#[derive(Debug, Clone, PartialEq)]
pub struct RowReading {
    /// Total gold earned so far.
    pub total: Option<u32>,
    pub cs: Option<u32>,
    pub shutdown: Shutdown,
}

/// Both halves of the scoreboard, rows top to bottom.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ScoreboardReading {
    pub blue: Vec<RowReading>,
    pub red: Vec<RowReading>,
}

#[derive(Debug, Clone, Default)]
struct Entry {
    total: Option<u32>,
    cs: Option<u32>,
    /// `None` until the band has been read: then whether there's a bounty.
    shutdown: Option<Option<u32>>,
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
    /// Take in one read of the scoreboard; `players` is the latest player
    /// list. Returns how many rows had their total read.
    pub fn record(&mut self, reading: &ScoreboardReading, players: &[Player]) -> u32 {
        let mut read = 0;
        for (rows, team) in [(&reading.blue, "ORDER"), (&reading.red, "CHAOS")] {
            let team = super::roster::lane_order(players, team);
            for (row, player) in rows.iter().zip(team) {
                let entry = self.players.entry(key(player)).or_default();
                if let Some(total) = row.total {
                    entry.total = Some(total);
                    read += 1;
                }
                if let Some(cs) = row.cs {
                    entry.cs = Some(cs);
                }
                entry.shutdown = Some(match row.shutdown {
                    Shutdown::Bounty(gold) => Some(gold),
                    Shutdown::None | Shutdown::Unreadable => None,
                });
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

    /// The player's CS as the screen shows it, once read.
    pub fn cs(&self, p: &Player) -> Option<u32> {
        self.players.get(&key(p))?.cs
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

    fn player(champion: &str, team: &str, position: &str) -> Player {
        Player {
            champion_name: champion.to_string(),
            team: team.to_string(),
            position: position.to_string(),
            ..Player::default()
        }
    }

    fn row(total: Option<u32>, shutdown: Shutdown) -> RowReading {
        RowReading {
            total,
            cs: None,
            shutdown,
        }
    }

    fn players() -> Vec<Player> {
        vec![
            // Listed out of lane order: rows still go Top, Jungle.
            player("Vi", "ORDER", "JUNGLE"),
            player("Ornn", "ORDER", "TOP"),
            player("Darius", "CHAOS", "TOP"),
        ]
    }

    #[test]
    fn rows_are_the_players_in_lane_order_and_reads_are_used_as_they_are() {
        let ps = players();
        let (vi, ornn, darius) = (&ps[0], &ps[1], &ps[2]);
        let mut book = GoldBook::default();
        let reading = ScoreboardReading {
            blue: vec![
                row(Some(16242), Shutdown::None),
                row(Some(16415), Shutdown::Bounty(200)),
            ],
            red: vec![row(Some(16983), Shutdown::None)],
        };
        assert_eq!(book.record(&reading, &ps), 3);
        assert_eq!(book.total(ornn), Some(16242));
        assert_eq!(book.total(vi), Some(16415));
        assert_eq!(book.shutdown(vi), Some(Some(200)));
        assert_eq!(book.total(darius), Some(16983));
        // Any read replaces the last, lower or not.
        let lower = ScoreboardReading {
            blue: vec![row(Some(9000), Shutdown::None)],
            red: vec![],
        };
        book.record(&lower, &ps);
        assert_eq!(book.total(ornn), Some(9000));
    }

    #[test]
    fn an_unread_total_keeps_the_last_and_no_bounty_means_none() {
        let ps = players();
        let ornn = &ps[1];
        let mut book = GoldBook::default();
        let read = |book: &mut GoldBook, total, shutdown| {
            let reading = ScoreboardReading {
                blue: vec![row(total, shutdown)],
                red: vec![],
            };
            book.record(&reading, &ps);
        };
        read(&mut book, Some(16242), Shutdown::Bounty(450));
        read(&mut book, None, Shutdown::Unreadable);
        assert_eq!(book.total(ornn), Some(16242));
        assert_eq!(book.shutdown(ornn), Some(None));
        book.clear();
        assert_eq!(book.total(ornn), None);
        assert_eq!(book.shutdown(ornn), None);
    }

    #[test]
    fn cs_is_used_once_read_and_kept_when_unread() {
        let ps = players();
        let ornn = &ps[1];
        let mut book = GoldBook::default();
        assert_eq!(book.cs(ornn), None);
        let read = |book: &mut GoldBook, cs| {
            let reading = ScoreboardReading {
                blue: vec![RowReading {
                    total: None,
                    cs,
                    shutdown: Shutdown::None,
                }],
                red: vec![],
            };
            book.record(&reading, &ps);
        };
        read(&mut book, Some(259));
        assert_eq!(book.cs(ornn), Some(259));
        read(&mut book, None);
        assert_eq!(book.cs(ornn), Some(259));
    }
}
