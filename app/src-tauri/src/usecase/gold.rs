//! Each player's total gold and shutdown gold, as read from the spectator
//! scoreboard (see `ocr::scoreboard`), which the game client API doesn't
//! have; and their CS, which the screen shows exactly (the API's may lag).
//!
//! Total gold and CS only ever go up, so a read lower than the last (a
//! misread) is ignored and the last value kept, unless the game time went
//! back since (a replay rewound), when the read is taken as it is. A row
//! whose total or CS couldn't be read keeps its last value. Rows are the
//! players in lane order, as the scoreboard lists them. The shutdown gold shows only while a player has a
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

/// A count that only goes up as the game goes on (total gold, CS).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Count {
    value: u32,
    /// The game time of the latest read, whether or not it was taken.
    time: Option<f64>,
}

impl Count {
    /// Take in a read made at game time `time` (`None` if unknown): a lower
    /// value counts only once the game time has gone back since the last read.
    fn update(last: Option<Count>, value: u32, time: Option<f64>) -> Count {
        let Some(last) = last else {
            return Count { value, time };
        };
        let rewound = matches!((last.time, time), (Some(before), Some(now)) if now < before);
        Count {
            value: if rewound {
                value
            } else {
                value.max(last.value)
            },
            time: time.or(last.time),
        }
    }
}

#[derive(Debug, Clone, Default)]
struct Entry {
    total: Option<Count>,
    cs: Option<Count>,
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
    /// Take in one read of the scoreboard, made at game time `time` (`None`
    /// if unknown); `players` is the latest player list. Returns how many rows
    /// had their total read.
    pub fn record(
        &mut self,
        reading: &ScoreboardReading,
        players: &[Player],
        time: Option<f64>,
    ) -> u32 {
        let mut read = 0;
        for (rows, team) in [(&reading.blue, "ORDER"), (&reading.red, "CHAOS")] {
            let team = super::roster::lane_order(players, team);
            for (row, player) in rows.iter().zip(team) {
                let entry = self.players.entry(key(player)).or_default();
                if let Some(total) = row.total {
                    entry.total = Some(Count::update(entry.total, total, time));
                    read += 1;
                }
                if let Some(cs) = row.cs {
                    entry.cs = Some(Count::update(entry.cs, cs, time));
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
        Some(self.players.get(&key(p))?.total?.value)
    }

    /// The player's CS as the screen shows it, once read.
    pub fn cs(&self, p: &Player) -> Option<u32> {
        Some(self.players.get(&key(p))?.cs?.value)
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
    fn rows_are_the_players_in_lane_order() {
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
        assert_eq!(book.record(&reading, &ps, Some(1500.0)), 3);
        assert_eq!(book.total(ornn), Some(16242));
        assert_eq!(book.total(vi), Some(16415));
        assert_eq!(book.shutdown(vi), Some(Some(200)));
        assert_eq!(book.total(darius), Some(16983));
    }

    /// One read of Ornn's row (blue top) at game time `time`.
    fn read_ornn(book: &mut GoldBook, total: Option<u32>, cs: Option<u32>, time: Option<f64>) {
        let reading = ScoreboardReading {
            blue: vec![RowReading {
                total,
                cs,
                shutdown: Shutdown::None,
            }],
            red: vec![],
        };
        book.record(&reading, &players(), time);
    }

    #[test]
    fn a_lower_read_is_a_misread_while_the_game_time_goes_on() {
        let ps = players();
        let ornn = &ps[1];
        let mut book = GoldBook::default();
        read_ornn(&mut book, Some(16242), Some(259), Some(1500.0));
        // Lower at a later (or the same: paused) time: the last stays.
        read_ornn(&mut book, Some(10242), Some(209), Some(1501.0));
        read_ornn(&mut book, Some(16000), Some(250), Some(1501.0));
        assert_eq!((book.total(ornn), book.cs(ornn)), (Some(16242), Some(259)));
        // Higher: taken.
        read_ornn(&mut book, Some(16300), Some(260), Some(1502.0));
        assert_eq!((book.total(ornn), book.cs(ornn)), (Some(16300), Some(260)));
        // Without a game time, lower reads are still ignored.
        read_ornn(&mut book, Some(100), Some(1), None);
        assert_eq!((book.total(ornn), book.cs(ornn)), (Some(16300), Some(260)));
    }

    #[test]
    fn a_lower_read_is_taken_once_the_game_time_went_back() {
        let ps = players();
        let ornn = &ps[1];
        let mut book = GoldBook::default();
        read_ornn(&mut book, Some(16242), Some(259), Some(1500.0));
        // A misread later on, ignored: but the time it was read at counts.
        read_ornn(&mut book, Some(9000), Some(100), Some(1510.0));
        assert_eq!(book.total(ornn), Some(16242));
        // Rewound to 1505 (before the last read): taken as it is.
        read_ornn(&mut book, Some(16100), Some(255), Some(1505.0));
        assert_eq!((book.total(ornn), book.cs(ornn)), (Some(16100), Some(255)));
        // Going on from there, lower reads are misreads again.
        read_ornn(&mut book, Some(16000), Some(250), Some(1506.0));
        assert_eq!((book.total(ornn), book.cs(ornn)), (Some(16100), Some(255)));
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
            book.record(&reading, &ps, Some(600.0));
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
        read_ornn(&mut book, None, Some(259), Some(1500.0));
        assert_eq!(book.cs(ornn), Some(259));
        read_ornn(&mut book, None, None, Some(1501.0));
        assert_eq!(book.cs(ornn), Some(259));
    }
}
