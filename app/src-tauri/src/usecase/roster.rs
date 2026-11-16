//! Each team's players for the overlay's player stats panel, from `playerlist`.

use serde::Serialize;

use crate::repository::players::Player;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct PlayerView {
    /// Riot ID without the `#tag`.
    pub name: String,
    /// Display name, as the client shows it.
    pub champion: String,
    /// Data Dragon key for images (`cdn/<ver>/img/champion/<key>.png`).
    pub champion_key: String,
    pub position: String,
    pub level: u32,
    pub is_dead: bool,
    /// Seconds until respawn; 0 while alive.
    pub respawn_timer: f64,
    pub kills: u32,
    pub deaths: u32,
    pub assists: u32,
    pub creep_score: u32,
    /// Item ID per slot: 0-5 inventory, 6 trinket; `null` for an empty slot.
    pub items: Vec<Option<u32>>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Roster {
    pub blue: Vec<PlayerView>,
    pub red: Vec<PlayerView>,
}

const RAW_PREFIX: &str = "game_character_displayname_";

/// Internal names that differ from Data Dragon's keys.
const KEY_ALIASES: &[(&str, &str)] = &[("FiddleSticks", "Fiddlesticks")];

fn champion_key(p: &Player) -> String {
    let key = match p.raw_champion_name.strip_prefix(RAW_PREFIX) {
        Some(key) if !key.is_empty() => key.to_string(),
        // Older clients / mocks: derive it from the (English) display name.
        _ => p
            .champion_name
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect(),
    };
    KEY_ALIASES
        .iter()
        .find(|(from, _)| *from == key)
        .map_or(key, |(_, to)| to.to_string())
}

fn display_name(p: &Player) -> String {
    let name = [&p.riot_id_game_name, &p.riot_id, &p.summoner_name]
        .into_iter()
        .find(|n| !n.is_empty())
        .unwrap_or(&p.champion_name);
    name.split('#').next().unwrap_or(name).to_string()
}

/// Lane order; players without a position keep their playerlist order after these.
fn position_rank(position: &str) -> usize {
    ["TOP", "JUNGLE", "MIDDLE", "BOTTOM", "UTILITY"]
        .iter()
        .position(|p| *p == position)
        .unwrap_or(usize::MAX)
}

const ITEM_SLOTS: usize = 7;

fn items_by_slot(p: &Player) -> Vec<Option<u32>> {
    let mut slots = vec![None; ITEM_SLOTS];
    for item in &p.items {
        if let Some(slot) = slots.get_mut(item.slot as usize) {
            *slot = Some(item.item_id);
        }
    }
    slots
}

fn view(p: &Player) -> PlayerView {
    PlayerView {
        name: display_name(p),
        champion: p.champion_name.clone(),
        champion_key: champion_key(p),
        position: p.position.clone(),
        level: p.level,
        is_dead: p.is_dead,
        respawn_timer: if p.is_dead {
            p.respawn_timer.max(0.0)
        } else {
            0.0
        },
        kills: p.scores.kills,
        deaths: p.scores.deaths,
        assists: p.scores.assists,
        creep_score: p.scores.creep_score,
        items: items_by_slot(p),
    }
}

pub fn compute(players: &[Player]) -> Roster {
    let team = |name: &str| {
        let mut list: Vec<&Player> = players.iter().filter(|p| p.team == name).collect();
        // Stable sort keeps the original order among equal ranks.
        list.sort_by_key(|p| position_rank(&p.position));
        list.into_iter().map(view).collect()
    };
    Roster {
        blue: team("ORDER"),
        red: team("CHAOS"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player(name: &str, team: &str, position: &str, raw: &str) -> Player {
        Player {
            champion_name: "表示名".to_string(),
            raw_champion_name: raw.to_string(),
            riot_id: format!("{name}#JP1"),
            riot_id_game_name: name.to_string(),
            team: team.to_string(),
            position: position.to_string(),
            level: 6,
            ..Player::default()
        }
    }

    #[test]
    fn splits_teams_in_lane_order() {
        let players = [
            player("Sup", "ORDER", "UTILITY", ""),
            player("Red", "CHAOS", "", ""),
            player("Top", "ORDER", "TOP", ""),
            player("Mid", "ORDER", "MIDDLE", ""),
        ];
        let roster = compute(&players);
        let names: Vec<_> = roster.blue.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["Top", "Mid", "Sup"]);
        assert_eq!(roster.red.len(), 1);
    }

    #[test]
    fn champion_key_comes_from_the_raw_name_in_any_locale() {
        let p = player("A", "ORDER", "", "game_character_displayname_MonkeyKing");
        assert_eq!(champion_key(&p), "MonkeyKing");
        let p = player("A", "ORDER", "", "game_character_displayname_FiddleSticks");
        assert_eq!(champion_key(&p), "Fiddlesticks");
        let p = Player {
            champion_name: "Lee Sin".to_string(),
            ..Player::default()
        };
        assert_eq!(champion_key(&p), "LeeSin");
    }

    #[test]
    fn respawn_timer_only_while_dead() {
        let mut p = player("A", "ORDER", "", "");
        p.respawn_timer = 12.0;
        assert_eq!(view(&p).respawn_timer, 0.0);
        p.is_dead = true;
        assert_eq!(view(&p).respawn_timer, 12.0);
    }

    #[test]
    fn items_are_placed_by_slot() {
        use crate::repository::players::Item;
        let mut p = player("A", "ORDER", "", "");
        p.items = vec![
            Item {
                item_id: 3340,
                slot: 6,
            },
            Item {
                item_id: 1055,
                slot: 0,
            },
            Item {
                item_id: 9999,
                slot: 42,
            },
        ];
        let items = view(&p).items;
        assert_eq!(items.len(), 7);
        assert_eq!(items[0], Some(1055));
        assert_eq!(items[1], None);
        assert_eq!(items[6], Some(3340));
    }
}
