use serde::Deserialize;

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
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    #[serde(rename = "itemID")]
    pub item_id: u32,
    /// 0-5 are the inventory, 6 is the trinket; see `usecase::roster` for the
    /// Role Quest slot.
    pub slot: u32,
    /// Stack size (e.g. up to 2 Control Wards).
    #[serde(default = "one")]
    pub count: u32,
}

fn one() -> u32 {
    1
}
