use serde::Deserialize;

/// One entry of `playerlist`. Only the fields the scoreboard needs are read.
///
/// Name fields vary by patch and game type (bots have no Riot ID), so they all
/// default to empty and are matched loosely against event `KillerName`s.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Player {
    #[serde(default)]
    pub champion_name: String,
    #[serde(default)]
    pub riot_id: String,
    #[serde(default)]
    pub riot_id_game_name: String,
    #[serde(default)]
    pub summoner_name: String,
    /// `ORDER` (blue side) or `CHAOS` (red side).
    pub team: String,
    #[serde(default)]
    pub scores: Scores,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Scores {
    #[serde(default)]
    pub kills: u32,
}
