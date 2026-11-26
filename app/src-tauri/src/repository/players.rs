use serde::{Deserialize, Serialize};

/// One entry of `playerlist`. Only the fields the overlay needs are read.
///
/// Name fields vary by patch and game type (bots have no Riot ID), so they all
/// default to empty and are matched loosely against event `KillerName`s.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Player {
    /// Localised display name (Japanese on a Japanese client).
    #[serde(default)]
    pub champion_name: String,
    /// `game_character_displayname_<Key>`; the key is the same in every locale.
    #[serde(default)]
    pub raw_champion_name: String,
    #[serde(default)]
    pub riot_id: String,
    #[serde(default)]
    pub riot_id_game_name: String,
    #[serde(default)]
    pub summoner_name: String,
    /// `ORDER` (blue side) or `CHAOS` (red side).
    pub team: String,
    /// `TOP`, `JUNGLE`, `MIDDLE`, `BOTTOM`, `UTILITY`, or empty (custom games, bots).
    #[serde(default)]
    pub position: String,
    #[serde(default)]
    pub level: u32,
    #[serde(default)]
    pub is_dead: bool,
    /// Seconds until respawn while dead.
    #[serde(default)]
    pub respawn_timer: f64,
    #[serde(default)]
    pub scores: Scores,
    #[serde(default)]
    pub items: Vec<Item>,
    /// Skin number; matches Data Dragon's `<Champion>_<skin>.jpg` art.
    #[serde(rename = "skinID", default)]
    pub skin_id: u32,
    #[serde(default)]
    pub summoner_spells: SummonerSpells,
    #[serde(default)]
    pub runes: Runes,
    /// Shutdown gold (bounty) on this player. Not part of the game client API:
    /// read from the spectator scoreboard (`usecase::gold`), or given by the
    /// mock as demo data.
    #[serde(default)]
    pub shutdown_gold: u32,
    /// Total gold earned so far. Not part of the game client API either: read
    /// from the scoreboard, or given by the mock as demo data.
    #[serde(default)]
    pub total_gold: Option<u32>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SummonerSpells {
    #[serde(default)]
    pub summoner_spell_one: Named,
    #[serde(default)]
    pub summoner_spell_two: Named,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Runes {
    #[serde(default)]
    pub keystone: Named,
    #[serde(default)]
    pub secondary_rune_tree: Named,
}

/// The `{ displayName, id?, rawDisplayName, ... }` objects used for spells and runes.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Named {
    #[serde(default)]
    pub id: Option<u32>,
    /// Not part of the game client API (it has no cooldowns); filled by the
    /// mock, and later by reading the spectator screen.
    #[serde(default)]
    pub cooldown: Option<Cooldown>,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub raw_display_name: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Scores {
    #[serde(default)]
    pub kills: u32,
    #[serde(default)]
    pub deaths: u32,
    #[serde(default)]
    pub assists: u32,
    #[serde(default)]
    pub creep_score: u32,
    /// Vision score so far.
    #[serde(default)]
    pub ward_score: f64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    #[serde(rename = "itemID")]
    pub item_id: u32,
    /// 0-5 are the inventory, 6 is the trinket; see `usecase::roster` for the
    /// Role Quest slot.
    pub slot: u32,
    /// How many are in the slot (e.g. up to 2 Control Wards). Not a
    /// trinket's charges: a Stealth Ward is 1 all game (2026-11 replay).
    #[serde(default = "one")]
    pub count: u32,
    /// Used up when used (potions, Control Wards).
    #[serde(default)]
    pub consumable: bool,
    // `price` isn't read: it is only the last recipe step's cost (Black Cleaver
    // 225, not 3000; Data Dragon's `gold.base`). The overlay takes item values
    // from Data Dragon's `gold.total` instead.
    /// Active item cooldown. Not part of the game client API; see `Named::cooldown`.
    #[serde(default)]
    pub cooldown: Option<Cooldown>,
}

fn one() -> u32 {
    1
}

/// A running cooldown, in seconds.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Cooldown {
    pub remaining: f64,
    pub total: f64,
}
