//! Which team (blue = ORDER, red = CHAOS) a player or an event belongs to.

use serde::{Deserialize, Serialize};

use crate::repository::players::Player;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub enum TeamSide {
    Blue,
    Red,
}

impl TeamSide {
    pub fn opponent(self) -> Self {
        match self {
            TeamSide::Blue => TeamSide::Red,
            TeamSide::Red => TeamSide::Blue,
        }
    }
}

pub fn side_of_team(team: &str) -> Option<TeamSide> {
    match team {
        "ORDER" => Some(TeamSide::Blue),
        "CHAOS" => Some(TeamSide::Red),
        _ => None,
    }
}

/// `Name#TAG` and `Name` both refer to the same player.
fn base_name(name: &str) -> &str {
    name.split('#').next().unwrap_or(name)
}

/// The side of the player who got the kill; `None` for minions, turrets or unknown names.
pub fn killer_side(players: &[Player], killer: &str) -> Option<TeamSide> {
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
