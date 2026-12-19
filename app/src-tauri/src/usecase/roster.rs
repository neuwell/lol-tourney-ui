//! Each team's players for the overlay's player stats panel, from `playerlist`.

use serde::Serialize;

use super::champions::RAW_PREFIX;
use super::gold::GoldBook;
use crate::repository::players::{Cooldown, Player};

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
    /// Vision score so far.
    pub ward_score: f64,
    /// The six inventory slots (0-5); `null` for an empty slot.
    pub items: Vec<Option<ItemView>>,
    /// Trinket (slot 6): ward, lens, etc. Only one can be held.
    pub trinket: Option<ItemView>,
    /// Role Quest slot (2026 role quests): Bot's boots, Support's Control Wards.
    pub quest_item: Option<ItemView>,
    /// Skin number for Data Dragon art (`<champion_key>_<skin_id>.jpg`).
    pub skin_id: u32,
    pub spells: Vec<SpellView>,
    /// Keystone rune ID (Data Dragon runesReforged), e.g. 8112.
    pub keystone: Option<u32>,
    /// Keystone name as the client shows it (localised).
    pub keystone_name: String,
    /// Secondary rune tree ID, e.g. 8200.
    pub secondary_tree: Option<u32>,
    /// Shutdown gold (bounty) on this player; `null` when there is none.
    pub shutdown_gold: Option<u32>,
    /// Total gold earned so far, read from the spectator scoreboard (or the
    /// mock's demo data); `null` when unknown (the overlay then estimates it
    /// from the items held).
    pub total_gold: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct ItemView {
    pub id: u32,
    pub count: u32,
    /// Used up when used (potions, Control Wards): the overlay shows how many.
    pub consumable: bool,
    /// Active item cooldown; `null` when ready or unknown (the game client
    /// doesn't expose cooldowns).
    pub cooldown: Option<Cooldown>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct SpellView {
    /// Data Dragon summoner spell key, e.g. `SummonerFlash`.
    pub key: String,
    /// `null` when ready or unknown (the game client doesn't expose cooldowns).
    pub cooldown: Option<Cooldown>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Roster {
    pub blue: Vec<PlayerView>,
    pub red: Vec<PlayerView>,
}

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

/// Spells that change name as they are upgraded in game (Smite with the
/// jungle item, Teleport at 10:00). Data Dragon has the first form's icon only.
const UPGRADED_SPELLS: [&str; 2] = ["SummonerSmite", "SummonerTeleport"];

/// `GeneratedTip_SummonerSpell_SummonerFlash_DisplayName` -> `SummonerFlash`,
/// `..._S12_SummonerTeleportUpgrade_DisplayName` -> `SummonerTeleport`.
fn spell_key(raw: &str) -> Option<String> {
    let key = raw
        .strip_prefix("GeneratedTip_SummonerSpell_")?
        .strip_suffix("_DisplayName")?;
    // `_Jade` spells (another game mode) do have icons of their own.
    let first_form = UPGRADED_SPELLS
        .into_iter()
        .find(|spell| key.contains(spell) && !key.ends_with("_Jade"));
    (!key.is_empty()).then(|| first_form.unwrap_or(key).to_string())
}

/// A cooldown only while it is still running and well-formed.
fn running(cooldown: Option<Cooldown>) -> Option<Cooldown> {
    cooldown.filter(|c| c.total > 0.0 && c.remaining > 0.0)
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
            consumable: item.consumable,
            cooldown: running(item.cooldown),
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

fn view(p: &Player, gold: &GoldBook) -> PlayerView {
    let inv = inventory(p);
    // The scoreboard, once read, wins over what the player list says (the mock's demo data).
    let shutdown = gold
        .shutdown(p)
        .unwrap_or((p.shutdown_gold > 0).then_some(p.shutdown_gold));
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
        // The screen's CS once read (exact); the API's until then.
        creep_score: gold.cs(p).unwrap_or(p.scores.creep_score),
        ward_score: p.scores.ward_score,
        items: inv.items,
        trinket: inv.trinket,
        quest_item: inv.quest_item,
        skin_id: p.skin_id,
        spells: [
            &p.summoner_spells.summoner_spell_one,
            &p.summoner_spells.summoner_spell_two,
        ]
        .into_iter()
        .filter_map(|s| {
            Some(SpellView {
                key: spell_key(&s.raw_display_name)?,
                cooldown: running(s.cooldown),
            })
        })
        .collect(),
        keystone: p.runes.keystone.id,
        keystone_name: p.runes.keystone.display_name.clone(),
        secondary_tree: p.runes.secondary_rune_tree.id,
        shutdown_gold: shutdown,
        total_gold: gold.total(p).or(p.total_gold),
    }
}

/// One team's players (`ORDER` or `CHAOS`) in lane order, as the overlay and
/// the spectator scoreboard list them.
pub fn lane_order<'a>(players: &'a [Player], team: &str) -> Vec<&'a Player> {
    let mut list: Vec<&Player> = players.iter().filter(|p| p.team == team).collect();
    // Stable sort keeps the original order among equal ranks.
    list.sort_by_key(|p| position_rank(&p.position));
    list
}

pub fn compute(players: &[Player], gold: &GoldBook) -> Roster {
    let team = |name: &str| {
        lane_order(players, name)
            .into_iter()
            .map(|p| view(p, gold))
            .collect()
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
        let roster = compute(&players, &GoldBook::default());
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
    fn upgraded_spells_use_the_first_forms_icon() {
        let key = |name: &str| {
            spell_key(&format!("GeneratedTip_SummonerSpell_{name}_DisplayName")).unwrap()
        };
        // As seen in a 2026-12 game.
        for smite in [
            "SummonerSmite",
            "S5_SummonerSmitePlayerGanker",
            "SummonerSmiteAvatarOffensive",
            "SummonerSmiteAvatarUtility",
        ] {
            assert_eq!(key(smite), "SummonerSmite");
        }
        assert_eq!(key("S12_SummonerTeleportUpgrade"), "SummonerTeleport");
        assert_eq!(key("SummonerFlash"), "SummonerFlash");
        assert_eq!(key("SummonerSmite_Jade"), "SummonerSmite_Jade");
    }

    #[test]
    fn respawn_timer_only_while_dead() {
        let mut p = player("A", "ORDER", "", "");
        p.respawn_timer = 12.0;
        assert_eq!(view(&p, &GoldBook::default()).respawn_timer, 0.0);
        p.is_dead = true;
        assert_eq!(view(&p, &GoldBook::default()).respawn_timer, 12.0);
    }

    #[test]
    fn items_are_split_into_inventory_trinket_and_quest_slot() {
        use crate::repository::players::Item;
        let item = |item_id, slot, count| Item {
            item_id,
            slot,
            count,
            consumable: false,
            cooldown: None,
        };
        let mut p = player("A", "ORDER", "BOTTOM", "");
        p.items = vec![
            item(3340, 6, 1),
            item(6672, 0, 1),
            item(3006, 7, 1),
            item(9999, 42, 1),
        ];
        let v = view(&p, &GoldBook::default());
        assert_eq!(v.items.len(), 6);
        assert_eq!(
            v.items[0],
            Some(ItemView {
                id: 6672,
                count: 1,
                consumable: false,
                cooldown: None
            })
        );
        assert_eq!(v.items[1], None);
        assert_eq!(
            v.trinket,
            Some(ItemView {
                id: 3340,
                count: 1,
                consumable: false,
                cooldown: None
            })
        );
        assert_eq!(
            v.quest_item,
            Some(ItemView {
                id: 3006,
                count: 1,
                consumable: false,
                cooldown: None
            })
        );
    }

    #[test]
    fn shutdown_gold_only_when_there_is_one() {
        let p: Player = serde_json::from_str(r#"{"team": "CHAOS", "shutdownGold": 200}"#).unwrap();
        assert_eq!(view(&p, &GoldBook::default()).shutdown_gold, Some(200));
        let p: Player = serde_json::from_str(r#"{"team": "CHAOS", "shutdownGold": 0}"#).unwrap();
        assert_eq!(view(&p, &GoldBook::default()).shutdown_gold, None);
        let p: Player = serde_json::from_str(r#"{"team": "CHAOS"}"#).unwrap();
        assert_eq!(view(&p, &GoldBook::default()).shutdown_gold, None);
    }

    #[test]
    fn the_scoreboard_wins_over_demo_data() {
        use crate::usecase::gold::{RowReading, ScoreboardReading, Shutdown};
        let p: Player = serde_json::from_str(
            r#"{"team": "CHAOS", "championName": "Darius", "position": "TOP", "shutdownGold": 200, "totalGold": 9000,
                "scores": {"kills": 1, "deaths": 2, "assists": 3, "creepScore": 40}}"#,
        )
        .unwrap();
        // Without a scoreboard read, the player list's (demo) values.
        let v = view(&p, &GoldBook::default());
        assert_eq!((v.total_gold, v.shutdown_gold), (Some(9000), Some(200)));
        // Once read, the scoreboard's: here no bounty.
        let row = RowReading {
            total: Some(9500),
            cs: Some(44),
            shutdown: Shutdown::None,
        };
        let reading = ScoreboardReading {
            blue: vec![],
            red: vec![row],
        };
        let mut book = GoldBook::default();
        let players = [p.clone()];
        book.record(&reading, &players, Some(600.0));
        let v = view(&p, &book);
        assert_eq!((v.total_gold, v.shutdown_gold), (Some(9500), None));
        // The screen's CS over the API's (40).
        assert_eq!(v.creep_score, 44);
    }

    #[test]
    fn consumables_are_marked_as_such() {
        let p: Player = serde_json::from_str(
            r#"{"team": "ORDER", "items": [
                {"itemID": 2055, "slot": 1, "count": 1, "consumable": true},
                {"itemID": 3340, "slot": 6, "count": 1, "consumable": false},
                {"itemID": 3089, "slot": 0}
            ]}"#,
        )
        .unwrap();
        let v = view(&p, &GoldBook::default());
        assert!(v.items[1].unwrap().consumable);
        assert!(!v.trinket.unwrap().consumable);
        assert!(!v.items[0].unwrap().consumable);
    }

    #[test]
    fn item_count_defaults_to_one() {
        let item: crate::repository::players::Item =
            serde_json::from_str(r#"{"itemID":2055,"slot":5}"#).unwrap();
        assert_eq!(item.count, 1);
    }

    #[test]
    fn spells_and_runes_from_the_official_shape() {
        let p: Player = serde_json::from_str(
            r#"{
                "team": "ORDER",
                "skinID": 7,
                "items": [
                    {"itemID": 3089, "slot": 0, "count": 1, "price": 3500},
                    {"itemID": 2055, "slot": 7, "count": 2, "price": 75},
                    {"itemID": 3340, "slot": 6, "count": 1, "price": 0}
                ],
                "summonerSpells": {
                    "summonerSpellOne": {"displayName": "Flash", "rawDisplayName": "GeneratedTip_SummonerSpell_SummonerFlash_DisplayName"},
                    "summonerSpellTwo": {"displayName": "Ignite", "rawDisplayName": "GeneratedTip_SummonerSpell_SummonerDot_DisplayName"}
                },
                "runes": {
                    "keystone": {"displayName": "Electrocute", "id": 8112},
                    "primaryRuneTree": {"displayName": "Domination", "id": 8100},
                    "secondaryRuneTree": {"displayName": "Sorcery", "id": 8200}
                }
            }"#,
        )
        .unwrap();
        let v = view(&p, &GoldBook::default());
        assert_eq!(v.skin_id, 7);
        let keys: Vec<_> = v.spells.iter().map(|s| s.key.as_str()).collect();
        assert_eq!(keys, ["SummonerFlash", "SummonerDot"]);
        assert_eq!(v.spells[0].cooldown, None);
        assert_eq!(v.keystone, Some(8112));
        assert_eq!(v.keystone_name, "Electrocute");
        assert_eq!(v.secondary_tree, Some(8200));
    }

    #[test]
    fn cooldowns_pass_through_only_while_running() {
        let p: Player = serde_json::from_str(
            r#"{
                "team": "ORDER",
                "items": [{"itemID": 3157, "slot": 0, "cooldown": {"remaining": 0, "total": 120}}],
                "summonerSpells": {
                    "summonerSpellOne": {"rawDisplayName": "GeneratedTip_SummonerSpell_SummonerFlash_DisplayName", "cooldown": {"remaining": 75.5, "total": 300}},
                    "summonerSpellTwo": {"rawDisplayName": "GeneratedTip_SummonerSpell_SummonerTeleport_DisplayName"}
                }
            }"#,
        )
        .unwrap();
        let v = view(&p, &GoldBook::default());
        assert_eq!(
            v.spells[0].cooldown,
            Some(Cooldown {
                remaining: 75.5,
                total: 300.0
            })
        );
        assert_eq!(v.spells[1].cooldown, None);
        assert_eq!(v.items[0].unwrap().cooldown, None);
    }
}
