//! Per-team numbers for the overlay, derived from `playerlist` and `eventdata`.
//!
//! The game client has no team totals, so kills are summed from each player's
//! score and objectives are attributed to a team by matching the event's
//! `KillerName` against the player list.

use serde::Serialize;

use crate::repository::{game_events::GameEvent, players::Player};

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct TeamScore {
    pub kills: u32,
    /// Enemy turrets destroyed.
    pub towers: u32,
    pub barons: u32,
    /// `DragonType` of each dragon taken, oldest first.
    pub dragons: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Scoreboard {
    pub blue: TeamScore,
    pub red: TeamScore,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Side {
    Blue,
    Red,
}

impl Scoreboard {
    fn team_mut(&mut self, side: Side) -> &mut TeamScore {
        match side {
            Side::Blue => &mut self.blue,
            Side::Red => &mut self.red,
        }
    }
}

fn side_of_team(team: &str) -> Option<Side> {
    match team {
        "ORDER" => Some(Side::Blue),
        "CHAOS" => Some(Side::Red),
        _ => None,
    }
}

/// `Name#TAG` and `Name` both refer to the same player.
fn base_name(name: &str) -> &str {
    name.split('#').next().unwrap_or(name)
}

/// The side of the player who got the kill; `None` for minions, turrets or unknown names.
fn killer_side(players: &[Player], killer: &str) -> Option<Side> {
    let killer = base_name(killer);
    if killer.is_empty() {
        return None;
    }
    players
        .iter()
        .find(|p| {
            [
                &p.riot_id_game_name,
                &p.riot_id,
                &p.summoner_name,
                &p.champion_name,
            ]
            .iter()
            .any(|n| !n.is_empty() && base_name(n) == killer)
        })
        .and_then(|p| side_of_team(&p.team))
}

/// The side that gets the point for a destroyed turret: the owner's opponent.
fn turret_side(event: &GameEvent, players: &[Player]) -> Option<Side> {
    match event.turret_killed.as_deref() {
        Some(t) if t.contains("_T1_") => Some(Side::Red),
        Some(t) if t.contains("_T2_") => Some(Side::Blue),
        _ => killer_side(players, event.killer_name.as_deref()?),
    }
}

pub fn compute(players: &[Player], events: &[GameEvent]) -> Scoreboard {
    let mut board = Scoreboard::default();

    for p in players {
        if let Some(side) = side_of_team(&p.team) {
            board.team_mut(side).kills += p.scores.kills;
        }
    }

    let mut events: Vec<&GameEvent> = events.iter().collect();
    events.sort_by(|a, b| a.event_time.total_cmp(&b.event_time));

    for e in events {
        let by_killer = || killer_side(players, e.killer_name.as_deref()?);
        match e.event_name.as_str() {
            "TurretKilled" => {
                if let Some(side) = turret_side(e, players) {
                    board.team_mut(side).towers += 1;
                }
            }
            "BaronKill" => {
                if let Some(side) = by_killer() {
                    board.team_mut(side).barons += 1;
                }
            }
            "DragonKill" => {
                if let (Some(side), Some(kind)) = (by_killer(), &e.dragon_type) {
                    board.team_mut(side).dragons.push(kind.clone());
                }
            }
            _ => {}
        }
    }

    board
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repository::players::Scores;
    use crate::usecase::test_util::event;

    fn player(game_name: &str, team: &str, kills: u32) -> Player {
        Player {
            champion_name: format!("{game_name}Champ"),
            riot_id: format!("{game_name}#JP1"),
            riot_id_game_name: game_name.to_string(),
            summoner_name: format!("{game_name}#JP1"),
            team: team.to_string(),
            scores: Scores { kills },
        }
    }

    fn by(name: &str, time: f64, killer: &str) -> GameEvent {
        GameEvent {
            killer_name: Some(killer.to_string()),
            ..event(name, time)
        }
    }

    fn players() -> Vec<Player> {
        vec![
            player("Alice", "ORDER", 3),
            player("Bob", "ORDER", 2),
            player("Carol", "CHAOS", 4),
        ]
    }

    #[test]
    fn sums_kills_per_team() {
        let board = compute(&players(), &[]);
        assert_eq!(board.blue.kills, 5);
        assert_eq!(board.red.kills, 4);
    }

    #[test]
    fn towers_go_to_the_side_that_does_not_own_the_turret() {
        let turret = |name: &str, killer: &str| GameEvent {
            turret_killed: Some(name.to_string()),
            ..by("TurretKilled", 600.0, killer)
        };
        let events = [
            // Killed by a minion: still counted from the turret's name.
            turret("Turret_T2_L_03_A", "Minion_T100L1S14N0187"),
            turret("Turret_T2_C_05_A", "Alice"),
            turret("Turret_T1_R_03_A", "Carol"),
        ];
        let board = compute(&players(), &events);
        assert_eq!(board.blue.towers, 2);
        assert_eq!(board.red.towers, 1);
    }

    #[test]
    fn attributes_objectives_by_killer_name_in_any_form() {
        let dragon = |time: f64, killer: &str, kind: &str| GameEvent {
            dragon_type: Some(kind.to_string()),
            ..by("DragonKill", time, killer)
        };
        let events = [
            dragon(900.0, "Carol#JP1", "Water"),
            dragon(300.0, "Alice", "Fire"),
            dragon(1500.0, "BobChamp", "Hextech"),
            by("BaronKill", 1300.0, "Carol"),
        ];
        let board = compute(&players(), &events);
        assert_eq!(board.blue.dragons, ["Fire", "Hextech"]);
        assert_eq!(board.red.dragons, ["Water"]);
        assert_eq!(board.red.barons, 1);
        assert_eq!(board.blue.barons, 0);
    }

    #[test]
    fn ignores_kills_by_unknown_names() {
        let events = [
            by("BaronKill", 1300.0, "SRU_Baron"),
            by("BaronKill", 1600.0, ""),
        ];
        let board = compute(&players(), &events);
        assert_eq!((board.blue.barons, board.red.barons), (0, 0));
    }
}
