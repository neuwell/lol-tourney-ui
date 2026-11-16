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
    /// The six inventory slots (0-5); `null` for an empty slot.
    pub items: Vec<Option<ItemView>>,
    /// Trinket (slot 6): ward, lens, etc. Only one can be held.
    pub trinket: Option<ItemView>,
    /// Role Quest slot (2026 role quests): Bot's boots, Support's Control Wards.
    pub quest_item: Option<ItemView>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct ItemView {
    pub id: u32,
    pub count: u32,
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

const INVENTORY_SLOTS: usize = 6;
const TRINKET_SLOT: u32 = 6;
/// Where the game client reports the Role Quest slot. Not documented by Riot;
/// assumed to be the slot after the trinket until a real game confirms it.
const QUEST_SLOT: u32 = 7;

struct Inventory {
    items: Vec<Option<ItemView>>,
    trinket: Option<ItemView>,
    quest_item: Option<ItemView>,
}

fn inventory(p: &Player) -> Inventory {
    let mut inv = Inventory {
        items: vec![None; INVENTORY_SLOTS],
        trinket: None,
        quest_item: None,
    };
    for item in &p.items {
        let view = Some(ItemView {
            id: item.item_id,
            count: item.count,
        });
        match item.slot {
            TRINKET_SLOT => inv.trinket = view,
            QUEST_SLOT => inv.quest_item = view,
            slot => {
                if let Some(s) = inv.items.get_mut(slot as usize) {
                    *s = view;
                }
            }
        }
    }
    inv
}

fn view(p: &Player) -> PlayerView {
    let inv = inventory(p);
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
        items: inv.items,
        trinket: inv.trinket,
        quest_item: inv.quest_item,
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
    fn items_are_split_into_inventory_trinket_and_quest_slot() {
        use crate::repository::players::Item;
        let item = |item_id, slot, count| Item {
            item_id,
            slot,
            count,
        };
        let mut p = player("A", "ORDER", "BOTTOM", "");
        p.items = vec![
            item(3340, 6, 1),
            item(6672, 0, 1),
            item(3006, 7, 1),
            item(9999, 42, 1),
        ];
        let v = view(&p);
        assert_eq!(v.items.len(), 6);
        assert_eq!(v.items[0], Some(ItemView { id: 6672, count: 1 }));
        assert_eq!(v.items[1], None);
        assert_eq!(v.trinket, Some(ItemView { id: 3340, count: 1 }));
        assert_eq!(v.quest_item, Some(ItemView { id: 3006, count: 1 }));
    }

    #[test]
    fn item_count_defaults_to_one() {
        let item: crate::repository::players::Item =
            serde_json::from_str(r#"{"itemID":2055,"slot":5}"#).unwrap();
        assert_eq!(item.count, 1);
    }
}
