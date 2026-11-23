//! Per-team numbers for the overlay, derived from `playerlist` and `eventdata`.
//!
//! The game client has no team totals, so kills are summed from each player's
//! score and turrets are attributed from the turret's name (falling back to
//! matching the event's `KillerName` against the player list).
//!
//! Gold, voidgrubs, barons and dragons can't be derived from the Game Client
//! API (`BaronKill` / `DragonKill` don't arrive from the real game). They are
//! part of the model so the spectator-screen OCR can fill them in later, and
//! stay `None` until then (the overlay shows placeholders).

use serde::Serialize;

use super::dragons::Dragons;
use super::side::{killer_side, side_of_team, TeamSide};
use crate::repository::{game_events::GameEvent, players::Player};

#[derive(Debug, Clone, Default, PartialEq, Serialize, serde::Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct TeamScore {
    pub kills: u32,
    /// Enemy turrets destroyed.
    pub towers: u32,
    /// Team gold total. Not available yet (OCR).
    pub gold: Option<u32>,
    /// Voidgrubs taken. Not available yet (OCR).
    pub grubs: Option<u32>,
    /// Barons taken. Not available yet (OCR).
    pub barons: Option<u32>,
    /// Rift Heralds taken (from the announcement banner).
    pub heralds: Option<u32>,
    /// Element of each dragon taken, oldest first (`Infernal`, `Ocean`,
    /// `Mountain`, `Cloud`, `Hextech`, `Chemtech`, `Elder`). Not available yet (OCR).
    pub dragons: Option<Vec<String>>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Scoreboard {
    pub blue: TeamScore,
    pub red: TeamScore,
}

impl Scoreboard {
    fn team_mut(&mut self, side: TeamSide) -> &mut TeamScore {
        match side {
            TeamSide::Blue => &mut self.blue,
            TeamSide::Red => &mut self.red,
        }
    }
}

/// The side that gets the point for a destroyed turret: the owner's opponent.
fn turret_side(event: &GameEvent, players: &[Player]) -> Option<TeamSide> {
    match event.turret_killed.as_deref().and_then(super::base::owner) {
        Some(owner) => Some(owner.opponent()),
        None => killer_side(players, event.killer_name.as_deref()?),
    }
}

pub fn compute(players: &[Player], events: &[GameEvent], dragons: &Dragons) -> Scoreboard {
    let mut board = Scoreboard::default();

    for p in players {
        if let Some(side) = side_of_team(&p.team) {
            board.team_mut(side).kills += p.scores.kills;
        }
    }

    for e in events.iter().filter(|e| e.event_name == "TurretKilled") {
        if let Some(side) = turret_side(e, players) {
            board.team_mut(side).towers += 1;
        }
    }

    // Dragons each team took, oldest first ("Unknown" when the element isn't known).
    let mut blue = Vec::new();
    let mut red = Vec::new();
    for take in &dragons.takes {
        let element = take
            .element
            .clone()
            .unwrap_or_else(|| "Unknown".to_string());
        match take.side {
            TeamSide::Blue => blue.push(element),
            TeamSide::Red => red.push(element),
        }
    }
    board.blue.dragons = Some(blue);
    board.red.dragons = Some(red);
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
            scores: Scores {
                kills,
                ..Scores::default()
            },
            ..Player::default()
        }
    }

    fn by(name: &str, time: f64, killer: &str) -> GameEvent {
        GameEvent {
            killer_name: Some(killer.to_string()),
            ..event(name, time)
        }
    }

    fn no_dragons() -> Dragons {
        Dragons {
            takes: vec![],
            soul_owner: None,
            source: crate::usecase::dragons::DragonSource::Events,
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
        let board = compute(&players(), &[], &no_dragons());
        assert_eq!(board.blue.kills, 5);
        assert_eq!(board.red.kills, 4);
        assert_eq!(board.blue.dragons, Some(vec![]));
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
            // The current shape (2026-11 replay), also taken by a minion.
            turret("Turret_TChaos_L1_P2_2237424422_0", "Minion_T100L1S53N0323"),
            turret("Turret_TOrder_L0_P3_3795288474_0", "Minion_T200L0S79N0469"),
            turret("Turret_T2_C_05_A", "Alice"),
            turret("Turret_T1_R_03_A", "Carol"),
        ];
        let board = compute(&players(), &events, &no_dragons());
        assert_eq!(board.blue.towers, 3);
        assert_eq!(board.red.towers, 2);
    }

    #[test]
    fn falls_back_to_killer_name_in_any_form() {
        // An unrecognised turret name: the killer decides, with or without #tag.
        let turret = |killer: &str| GameEvent {
            turret_killed: Some("Turret_Unknown".to_string()),
            ..by("TurretKilled", 600.0, killer)
        };
        let events = [
            turret("Carol#JP1"),
            turret("BobChamp"),
            turret("SRU_Baron"),
            turret(""),
        ];
        let board = compute(&players(), &events, &no_dragons());
        assert_eq!((board.blue.towers, board.red.towers), (1, 1));
    }
}
