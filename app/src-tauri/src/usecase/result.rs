//! The result scene's data: what the app saw of the last game, kept after it
//! ends so the scene can show it once everyone is back in the lobby.
//!
//! - While the game runs, every poll updates the players (KDA, CS, items,
//!   vision), the teams' objectives and the notable events, and once a game
//!   minute each player's CS, gold and items are kept as a frame (for the gold
//!   graph and CS at 15:00).
//! - After it, the League client's own record of the game ([`Eog`]) adds who
//!   won, the damage dealt to champions and the final numbers: its match
//!   history (`/lol-match-history/v1/games/<id>` and `game-timelines/<id>`,
//!   by the game id saved during the game), which a spectator can fetch too
//!   and which also gives the bans, the objectives, a frame a minute and the
//!   objectives' times; or else its end-of-game stats block, which only the
//!   players get. Without either, the winner is the team whose nexus turrets
//!   still stand when the game ends while the other's are both down, or else
//!   it can be set in the Control Panel (which always wins).
//! - The bans are taken from the draft when the game starts.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::barons::Barons;
use super::base::{self, inhibitor};
use super::dragons::Dragons;
use super::roster::{PlayerView, Roster};
use super::scoreboard::{Scoreboard, TeamScore};
use super::side::TeamSide;
use crate::repository::game_events::GameEvent;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct GameResult {
    /// The last game time seen, seconds.
    pub game_time: f64,
    /// Who won: set in the Control Panel, else from the client's record of
    /// the game, else by the nexus turrets at the end ([`winner_by_nexus_turrets`]).
    pub winner: Option<TeamSide>,
    /// The winner set in the Control Panel.
    pub winner_manual: Option<TeamSide>,
    /// The winner by the nexus turrets when the game ended, if that tells.
    #[serde(default)]
    pub winner_nexus: Option<TeamSide>,
    pub blue: ResultTeam,
    pub red: ResultTeam,
    /// One a game minute, from 0:00.
    pub frames: Vec<ResultFrame>,
    /// Barons, dragons, soul and inhibitors, oldest first.
    pub events: Vec<ResultEvent>,
    /// The League client's record of the game, once the game is over.
    pub eog: Option<Eog>,
    /// The game's id in the League client, saved during the game, to fetch
    /// its match history after it.
    #[cfg_attr(test, ts(type = "number | null"))]
    pub game_id: Option<u64>,
    /// The match history: "" (no game id), "waiting" (being fetched),
    /// "ready" or "unavailable" (given up on).
    pub match_status: String,
    /// The teams have changed sides since the game (for the next one), so the
    /// names of its blue and red are now the other way round.
    #[serde(default)]
    pub sides_swapped: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct ResultTeam {
    pub score: TeamScore,
    /// Champion ids banned, in draft order.
    pub bans: Vec<i32>,
    /// In role order (as the overlay lists them).
    pub players: Vec<ResultPlayer>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct ResultPlayer {
    pub name: String,
    pub champion: String,
    pub champion_key: String,
    pub position: String,
    pub level: u32,
    pub kills: u32,
    pub deaths: u32,
    pub assists: u32,
    pub creep_score: u32,
    pub ward_score: f64,
    /// Inventory (slots 0-5, 0 for empty) then the trinket.
    pub items: Vec<u32>,
    /// Total gold earned, when known (scoreboard OCR).
    pub total_gold: Option<u32>,
}

/// Every player at one game minute, blue then red in role order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct ResultFrame {
    pub minute: u32,
    pub blue: Vec<FramePlayer>,
    pub red: Vec<FramePlayer>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct FramePlayer {
    pub creep_score: u32,
    /// Total gold earned, when known; otherwise the scene counts the items.
    pub total_gold: Option<u32>,
    /// Inventory item ids (no trinket).
    pub items: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct ResultEvent {
    pub time: f64,
    /// The team that took it.
    pub side: TeamSide,
    /// `baron`, `elder`, `dragon`, `soul` or `inhibitor`.
    pub kind: String,
    /// The how-manyth of its kind for the team (1 for the first).
    pub nth: u32,
    /// A dragon's or soul's element.
    pub element: Option<String>,
}

/// The League client's record of the game: its match history (`source`
/// "match", everything filled in) or its end-of-game stats block ("eog":
/// no bans, objectives, frames or events).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Eog {
    pub source: String,
    #[cfg_attr(test, ts(type = "number"))]
    pub game_id: u64,
    /// Seconds.
    pub game_length: f64,
    pub winner: Option<TeamSide>,
    pub players: Vec<EogPlayer>,
    #[serde(default)]
    pub blue_bans: Vec<i32>,
    #[serde(default)]
    pub red_bans: Vec<i32>,
    #[serde(default)]
    pub blue_objectives: Option<Objectives>,
    #[serde(default)]
    pub red_objectives: Option<Objectives>,
    /// One a minute, from 0:00.
    #[serde(default)]
    pub frames: Vec<MatchFrame>,
    /// Barons, dragons, soul, heralds and inhibitors, oldest first.
    #[serde(default)]
    pub events: Vec<ResultEvent>,
}

/// A team's objectives over the game.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Objectives {
    pub towers: u32,
    pub inhibitors: u32,
    pub dragons: u32,
    pub barons: u32,
    pub heralds: u32,
    pub grubs: u32,
}

/// Every player at one minute of the match history's timeline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct MatchFrame {
    pub minute: u32,
    pub players: Vec<MatchFramePlayer>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct MatchFramePlayer {
    pub side: TeamSide,
    pub champion_id: i32,
    pub total_gold: u32,
    pub creep_score: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct EogPlayer {
    pub side: TeamSide,
    pub champion_id: i32,
    pub name: String,
    pub kills: u32,
    pub deaths: u32,
    pub assists: u32,
    pub creep_score: u32,
    pub gold: u32,
    #[cfg_attr(test, ts(type = "number"))]
    pub damage_to_champions: u64,
    pub vision_score: f64,
    /// Inventory then trinket, 0 for empty.
    pub items: Vec<u32>,
}

impl GameResult {
    pub fn new(bans: (Vec<i32>, Vec<i32>)) -> Self {
        Self {
            game_time: 0.0,
            winner: None,
            winner_manual: None,
            winner_nexus: None,
            blue: ResultTeam {
                bans: bans.0,
                ..ResultTeam::default()
            },
            red: ResultTeam {
                bans: bans.1,
                ..ResultTeam::default()
            },
            frames: Vec::new(),
            events: Vec::new(),
            eog: None,
            game_id: None,
            match_status: String::new(),
            sides_swapped: false,
        }
    }

    /// Takes in one poll of the game. Returns whether a minute's frame was
    /// added or dropped (worth saving).
    pub fn record(
        &mut self,
        game_time: f64,
        roster: &Roster,
        scoreboard: &Scoreboard,
        dragons: &Dragons,
        barons: &Barons,
        events: &[GameEvent],
    ) -> bool {
        // Rewound (a replay): the minutes after it are seen again.
        let minute = (game_time / 60.0).floor().max(0.0) as u32;
        let before = self.frames.len();
        self.frames.retain(|f| f.minute <= minute);
        let mut changed = self.frames.len() != before;
        let frame = |players: &[PlayerView]| -> Vec<FramePlayer> {
            players
                .iter()
                .map(|p| FramePlayer {
                    creep_score: p.creep_score,
                    total_gold: p.total_gold,
                    items: p.items.iter().flatten().map(|i| i.id).collect(),
                })
                .collect()
        };
        // Every minute boundary passed gets a frame (the latest numbers, if
        // polls were missed).
        let next = self.frames.last().map_or(0, |f| f.minute + 1);
        for m in next..=minute {
            self.frames.push(ResultFrame {
                minute: m,
                blue: frame(&roster.blue),
                red: frame(&roster.red),
            });
            changed = true;
        }
        self.game_time = game_time;
        self.blue.score = scoreboard.blue.clone();
        self.red.score = scoreboard.red.clone();
        self.blue.players = roster.blue.iter().map(player).collect();
        self.red.players = roster.red.iter().map(player).collect();
        self.events = notable_events(dragons, barons, events);
        let nexus = winner_by_nexus_turrets(events);
        if nexus != self.winner_nexus {
            self.winner_nexus = nexus;
            self.decide_winner();
            changed = true;
        }
        changed
    }

    /// The winner from what is known: the Control Panel's, the client's
    /// record, the nexus turrets at the end, in that order.
    fn decide_winner(&mut self) {
        self.winner = self
            .winner_manual
            .or(self.eog.as_ref().and_then(|e| e.winner))
            .or(self.winner_nexus);
    }

    /// The draft's bans, if it has more of them than recorded so far.
    pub fn take_bans(&mut self, (blue, red): (Vec<i32>, Vec<i32>)) {
        if blue.len() > self.blue.bans.len() {
            self.blue.bans = blue;
        }
        if red.len() > self.red.bans.len() {
            self.red.bans = red;
        }
    }

    /// The client's record arrived. The match history wins over the
    /// end-of-game stats (it has more).
    pub fn set_eog(&mut self, eog: Eog) {
        if eog.source != "match" && self.eog.as_ref().is_some_and(|e| e.source == "match") {
            return;
        }
        if eog.source == "match" {
            self.match_status = "ready".to_string();
        }
        self.eog = Some(eog);
        self.decide_winner();
    }

    /// The game's id, once (from the client during the game).
    pub fn set_game_id(&mut self, id: u64) {
        if self.game_id.is_none() {
            self.game_id = Some(id);
            self.match_status = "waiting".to_string();
        }
    }

    pub fn set_winner(&mut self, winner: Option<TeamSide>) {
        self.winner_manual = winner;
        self.decide_winner();
    }
}

/// Who won, told by the nexus turrets when the game ended (`GameEnd`): if
/// one team has lost both and the other hasn't, the other won (the nexus
/// can't fall with a turret in front of it). `None` before the end, or when
/// the turrets don't tell.
pub fn winner_by_nexus_turrets(events: &[GameEvent]) -> Option<TeamSide> {
    let end = events
        .iter()
        .find(|e| e.event_name == "GameEnd")?
        .event_time;
    let bases = base::compute(events, end);
    let down = |b: &base::TeamBase| b.nexus_turrets.iter().all(|t| t.destroyed);
    match (down(&bases.blue), down(&bases.red)) {
        (true, false) => Some(TeamSide::Red),
        (false, true) => Some(TeamSide::Blue),
        _ => None,
    }
}

fn player(p: &PlayerView) -> ResultPlayer {
    let mut items: Vec<u32> = p
        .items
        .iter()
        .map(|i| i.as_ref().map_or(0, |i| i.id))
        .collect();
    items.push(p.trinket.as_ref().map_or(0, |i| i.id));
    ResultPlayer {
        name: p.name.clone(),
        champion: p.champion.clone(),
        champion_key: p.champion_key.clone(),
        position: p.position.clone(),
        level: p.level,
        kills: p.kills,
        deaths: p.deaths,
        assists: p.assists,
        creep_score: p.creep_score,
        ward_score: p.ward_score,
        items,
        total_gold: p.total_gold,
    }
}

/// One objective taken: (time, side, kind, element). Dragons are "dragon"
/// (elemental) or "elder"; [`number`] marks the soul.
type Take = (f64, TeamSide, &'static str, Option<String>);

/// Barons, elder dragons, the other dragons (the soul marked) and inhibitors.
fn notable_events(dragons: &Dragons, barons: &Barons, events: &[GameEvent]) -> Vec<ResultEvent> {
    let mut takes: Vec<Take> = Vec::new();
    for d in &dragons.takes {
        let elder = d.element.as_deref() == Some("Elder");
        let element = (!elder).then(|| d.element.clone()).flatten();
        takes.push((
            d.time,
            d.side,
            if elder { "elder" } else { "dragon" },
            element,
        ));
    }
    for b in &barons.takes {
        takes.push((b.time, b.side, "baron", None));
    }
    for e in events.iter().filter(|e| e.event_name == "InhibKilled") {
        // The side whose inhibitor it was lost it: the other took it.
        if let Some((owner, _)) = e.inhib_killed.as_deref().and_then(inhibitor) {
            takes.push((e.event_time, owner.opponent(), "inhibitor", None));
        }
    }
    number(takes)
}

/// In time order, each take numbered for its team and kind; the first team's
/// fourth elemental dragon is its soul.
fn number(mut takes: Vec<Take>) -> Vec<ResultEvent> {
    takes.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<ResultEvent> = Vec::new();
    let mut elemental = [0u32; 2];
    let mut soul_taken = false;
    for (time, side, kind, element) in takes {
        let kind = if kind == "dragon" {
            let n = &mut elemental[side as usize];
            *n += 1;
            if *n == 4 && !soul_taken {
                soul_taken = true;
                "soul"
            } else {
                "dragon"
            }
        } else {
            kind
        };
        let nth = out
            .iter()
            .filter(|e| e.side == side && e.kind == kind)
            .count() as u32
            + 1;
        out.push(ResultEvent {
            time,
            side,
            kind: kind.to_string(),
            nth,
            element,
        });
    }
    out
}

/// Reads the end-of-game stats block. Fields are read loosely (they vary by
/// patch); `None` when it isn't one.
pub fn parse_eog(block: &Value) -> Option<Eog> {
    let teams = block.get("teams")?.as_array()?;
    let mut winner = None;
    let mut players = Vec::new();
    for team in teams {
        let side = match team.get("teamId").and_then(Value::as_i64) {
            Some(100) => TeamSide::Blue,
            Some(200) => TeamSide::Red,
            _ => continue,
        };
        if team.get("isWinningTeam").and_then(Value::as_bool) == Some(true) {
            winner = Some(side);
        }
        for p in team
            .get("players")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let stats = p.get("stats");
            let stat = |name: &str| {
                stats
                    .and_then(|s| s.get(name))
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0)
            };
            let name = ["riotIdGameName", "gameName", "summonerName"]
                .iter()
                .filter_map(|k| p.get(*k).and_then(Value::as_str))
                .find(|n| !n.is_empty())
                .unwrap_or("")
                .to_string();
            players.push(EogPlayer {
                side,
                champion_id: p.get("championId").and_then(Value::as_i64).unwrap_or(0) as i32,
                name,
                kills: stat("CHAMPIONS_KILLED") as u32,
                deaths: stat("NUM_DEATHS") as u32,
                assists: stat("ASSISTS") as u32,
                creep_score: (stat("MINIONS_KILLED") + stat("NEUTRAL_MINIONS_KILLED")) as u32,
                gold: stat("GOLD_EARNED") as u32,
                damage_to_champions: stat("TOTAL_DAMAGE_DEALT_TO_CHAMPIONS") as u64,
                vision_score: stat("VISION_SCORE"),
                items: p
                    .get("items")
                    .and_then(Value::as_array)
                    .map(|items| {
                        items
                            .iter()
                            .map(|i| i.as_i64().unwrap_or(0).max(0) as u32)
                            .collect()
                    })
                    .unwrap_or_default(),
            });
        }
    }
    if players.is_empty() {
        return None;
    }
    Some(Eog {
        source: "eog".to_string(),
        game_id: block.get("gameId").and_then(Value::as_u64).unwrap_or(0),
        game_length: block
            .get("gameLength")
            .and_then(Value::as_f64)
            .unwrap_or(0.0),
        winner,
        players,
        blue_bans: Vec::new(),
        red_bans: Vec::new(),
        blue_objectives: None,
        red_objectives: None,
        frames: Vec::new(),
        events: Vec::new(),
    })
}

fn side_of_team_id(id: Option<i64>) -> Option<TeamSide> {
    match id {
        Some(100) => Some(TeamSide::Blue),
        Some(200) => Some(TeamSide::Red),
        _ => None,
    }
}

/// The match history's dragon sub-types, as the element names used elsewhere.
fn dragon_element(sub_type: &str) -> Option<&'static str> {
    Some(match sub_type {
        "FIRE_DRAGON" => "Infernal",
        "WATER_DRAGON" => "Ocean",
        "EARTH_DRAGON" => "Mountain",
        "AIR_DRAGON" => "Cloud",
        "HEXTECH_DRAGON" => "Hextech",
        "CHEMTECH_DRAGON" => "Chemtech",
        "ELDER_DRAGON" => "Elder",
        _ => return None,
    })
}

/// Reads the client's match history of a game (`/lol-match-history/v1/games/<id>`)
/// and its timeline (`game-timelines/<id>`, if it came). `None` when it isn't one.
pub fn parse_match(game: &Value, timeline: Option<&Value>) -> Option<Eog> {
    let participants = game.get("participants")?.as_array()?;
    let int = |v: &Value, k: &str| v.get(k).and_then(Value::as_i64).unwrap_or(0);
    // Participant id -> (side, champion id).
    let mut who: std::collections::HashMap<i64, (TeamSide, i32)> = Default::default();
    let names: std::collections::HashMap<i64, String> = game
        .get("participantIdentities")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|i| {
            let player = i.get("player")?;
            let name = ["gameName", "summonerName"]
                .iter()
                .filter_map(|k| player.get(*k).and_then(Value::as_str))
                .find(|n| !n.is_empty())?;
            Some((int(i, "participantId"), name.to_string()))
        })
        .collect();
    let mut players = Vec::new();
    for p in participants {
        let Some(side) = side_of_team_id(p.get("teamId").and_then(Value::as_i64)) else {
            continue;
        };
        let id = int(p, "participantId");
        let champion_id = int(p, "championId") as i32;
        who.insert(id, (side, champion_id));
        let stats = p.get("stats").unwrap_or(&Value::Null);
        let stat = |k: &str| stats.get(k).and_then(Value::as_f64).unwrap_or(0.0);
        players.push(EogPlayer {
            side,
            champion_id,
            name: names.get(&id).cloned().unwrap_or_default(),
            kills: stat("kills") as u32,
            deaths: stat("deaths") as u32,
            assists: stat("assists") as u32,
            creep_score: (stat("totalMinionsKilled") + stat("neutralMinionsKilled")) as u32,
            gold: stat("goldEarned") as u32,
            damage_to_champions: stat("totalDamageDealtToChampions") as u64,
            vision_score: stat("visionScore"),
            items: (0..=6)
                .map(|i| stat(&format!("item{i}")).max(0.0) as u32)
                .collect(),
        });
    }
    if players.is_empty() {
        return None;
    }
    let mut winner = None;
    let (mut blue_bans, mut red_bans) = (Vec::new(), Vec::new());
    let (mut blue_objectives, mut red_objectives) = (None, None);
    for team in game
        .get("teams")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let Some(side) = side_of_team_id(team.get("teamId").and_then(Value::as_i64)) else {
            continue;
        };
        if team.get("win").and_then(Value::as_str) == Some("Win") {
            winner = Some(side);
        }
        let mut bans: Vec<(i64, i32)> = team
            .get("bans")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|b| (int(b, "pickTurn"), int(b, "championId") as i32))
            .collect();
        bans.sort();
        // -1: a ban that was skipped.
        let bans: Vec<i32> = bans
            .into_iter()
            .map(|(_, c)| c)
            .filter(|c| *c > 0)
            .collect();
        let objectives = Objectives {
            towers: int(team, "towerKills") as u32,
            inhibitors: int(team, "inhibitorKills") as u32,
            dragons: int(team, "dragonKills") as u32,
            barons: int(team, "baronKills") as u32,
            heralds: int(team, "riftHeraldKills") as u32,
            grubs: int(team, "hordeKills") as u32,
        };
        match side {
            TeamSide::Blue => (blue_bans, blue_objectives) = (bans, Some(objectives)),
            TeamSide::Red => (red_bans, red_objectives) = (bans, Some(objectives)),
        }
    }

    let mut frames = Vec::new();
    let mut takes: Vec<Take> = Vec::new();
    let timeline_frames = timeline
        .and_then(|t| t.get("frames"))
        .and_then(Value::as_array);
    for frame in timeline_frames.into_iter().flatten() {
        let minute = (int(frame, "timestamp") as f64 / 60_000.0).round() as u32;
        let mut at: Vec<MatchFramePlayer> = frame
            .get("participantFrames")
            .and_then(Value::as_object)
            .into_iter()
            .flat_map(|m| m.values())
            .filter_map(|f| {
                let (side, champion_id) = *who.get(&int(f, "participantId"))?;
                Some(MatchFramePlayer {
                    side,
                    champion_id,
                    total_gold: int(f, "totalGold") as u32,
                    creep_score: (int(f, "minionsKilled") + int(f, "jungleMinionsKilled")) as u32,
                })
            })
            .collect();
        at.sort_by_key(|p| (p.side as u8, p.champion_id));
        frames.push(MatchFrame {
            minute,
            players: at,
        });
        for e in frame
            .get("events")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let time = int(e, "timestamp") as f64 / 1000.0;
            let text = |k: &str| e.get(k).and_then(Value::as_str).unwrap_or("");
            let killer = who.get(&int(e, "killerId")).map(|(side, _)| *side);
            match text("type") {
                "ELITE_MONSTER_KILL" => {
                    let Some(side) = killer else { continue };
                    match text("monsterType") {
                        "DRAGON" => {
                            let element = dragon_element(text("monsterSubType"));
                            if element == Some("Elder") {
                                takes.push((time, side, "elder", None));
                            } else {
                                takes.push((time, side, "dragon", element.map(str::to_string)));
                            }
                        }
                        "BARON_NASHOR" => takes.push((time, side, "baron", None)),
                        "RIFTHERALD" => takes.push((time, side, "herald", None)),
                        _ => {}
                    }
                }
                // `teamId` is the team that lost the building.
                "BUILDING_KILL" if text("buildingType") == "INHIBITOR_BUILDING" => {
                    if let Some(owner) = side_of_team_id(e.get("teamId").and_then(Value::as_i64)) {
                        takes.push((time, owner.opponent(), "inhibitor", None));
                    }
                }
                _ => {}
            }
        }
    }
    // The last frame is the game's end, not a whole minute: keep whole minutes.
    frames.dedup_by_key(|f| f.minute);

    Some(Eog {
        source: "match".to_string(),
        game_id: game.get("gameId").and_then(Value::as_u64).unwrap_or(0),
        game_length: game
            .get("gameDuration")
            .and_then(Value::as_f64)
            .unwrap_or(0.0),
        winner,
        players,
        blue_bans,
        red_bans,
        blue_objectives,
        red_objectives,
        frames,
        events: number(takes),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::usecase::barons::BaronTake;
    use crate::usecase::dragons::DragonTake;
    use crate::usecase::test_util::event;
    use TeamSide::{Blue, Red};

    fn no_dragons() -> Dragons {
        crate::usecase::dragons::compute(&[], &[], &[], None)
    }

    fn no_barons() -> Barons {
        crate::usecase::barons::compute(&[], &[], &[])
    }

    fn take(side: TeamSide, element: &str, time: f64) -> DragonTake {
        DragonTake {
            side,
            element: Some(element.to_string()),
            time,
            own: false,
        }
    }

    #[test]
    fn events_count_per_team_and_mark_the_soul() {
        let mut dragons = no_dragons();
        dragons.takes = vec![
            take(Red, "Infernal", 300.0),
            take(Red, "Infernal", 900.0),
            take(Blue, "Ocean", 1200.0),
            take(Red, "Ocean", 1500.0),
            take(Red, "Ocean", 1800.0),
            take(Blue, "Elder", 2100.0),
        ];
        let mut barons = no_barons();
        barons.takes = vec![
            BaronTake {
                side: Blue,
                time: 1700.0,
            },
            BaronTake {
                side: Blue,
                time: 2200.0,
            },
        ];
        let events = [GameEvent {
            inhib_killed: Some("Inhib_TChaos_L1_P1_2786523670_0".to_string()),
            ..event("InhibKilled", 2250.0)
        }];
        let got: Vec<_> = notable_events(&dragons, &barons, &events)
            .into_iter()
            .map(|e| (e.time as u32, e.side, e.kind, e.nth))
            .collect();
        assert_eq!(
            got,
            vec![
                (300, Red, "dragon".to_string(), 1),
                (900, Red, "dragon".to_string(), 2),
                (1200, Blue, "dragon".to_string(), 1),
                (1500, Red, "dragon".to_string(), 3),
                (1700, Blue, "baron".to_string(), 1),
                (1800, Red, "soul".to_string(), 1),
                (2100, Blue, "elder".to_string(), 1),
                (2200, Blue, "baron".to_string(), 2),
                (2250, Blue, "inhibitor".to_string(), 1),
            ]
        );
    }

    #[test]
    fn a_frame_a_minute_and_rewinds_drop_later_ones() {
        let mut r = GameResult::new((vec![1], vec![2]));
        let roster = Roster::default();
        let sb = Scoreboard::default();
        let (d, b) = (no_dragons(), no_barons());
        assert!(r.record(5.0, &roster, &sb, &d, &b, &[]));
        assert!(!r.record(30.0, &roster, &sb, &d, &b, &[]));
        // A missed minute is filled in.
        assert!(r.record(185.0, &roster, &sb, &d, &b, &[]));
        assert_eq!(
            r.frames.iter().map(|f| f.minute).collect::<Vec<_>>(),
            [0, 1, 2, 3]
        );
        assert!(r.record(70.0, &roster, &sb, &d, &b, &[]));
        assert_eq!(r.frames.len(), 2);
        r.take_bans((vec![1, 3, 5], vec![]));
        assert_eq!((r.blue.bans.len(), r.red.bans.len()), (3, 1));
    }

    #[test]
    fn reads_the_end_of_game_block_and_the_manual_winner_wins() {
        let block = serde_json::json!({
            "gameId": 42, "gameLength": 1800,
            "teams": [
                {"teamId": 100, "isWinningTeam": false, "players": [
                    {"championId": 103, "riotIdGameName": "A", "items": [3089, 0, 6],
                     "stats": {"CHAMPIONS_KILLED": 3, "NUM_DEATHS": 1, "ASSISTS": 4,
                               "MINIONS_KILLED": 200, "NEUTRAL_MINIONS_KILLED": 12,
                               "GOLD_EARNED": 11000, "TOTAL_DAMAGE_DEALT_TO_CHAMPIONS": 21000,
                               "VISION_SCORE": 25}}]},
                {"teamId": 200, "isWinningTeam": true, "players": [
                    {"championId": 64, "summonerName": "B", "stats": {}}]}
            ]
        });
        let eog = parse_eog(&block).unwrap();
        assert_eq!(eog.winner, Some(Red));
        assert_eq!(eog.game_id, 42);
        let a = &eog.players[0];
        assert_eq!((a.side, a.champion_id, a.name.as_str()), (Blue, 103, "A"));
        assert_eq!(
            (a.creep_score, a.gold, a.damage_to_champions),
            (212, 11000, 21000)
        );
        assert_eq!(a.items, [3089, 0, 6]);
        assert_eq!(eog.players[1].name, "B");

        let mut r = GameResult::new((vec![], vec![]));
        r.set_winner(Some(Blue));
        r.set_eog(eog);
        assert_eq!(r.winner, Some(Blue));
        r.set_winner(None);
        assert_eq!(r.winner, Some(Red));
        assert!(parse_eog(&serde_json::json!({"teams": []})).is_none());
    }

    #[test]
    fn reads_the_match_history_and_its_timeline() {
        let game = serde_json::json!({
            "gameId": 614300856, "gameDuration": 1637,
            "participantIdentities": [
                {"participantId": 1, "player": {"gameName": "A", "tagLine": "JP1"}},
                {"participantId": 6, "player": {"gameName": "B"}}],
            "participants": [
                {"participantId": 1, "teamId": 100, "championId": 64, "stats": {
                    "kills": 5, "deaths": 4, "assists": 6, "goldEarned": 11155,
                    "totalDamageDealtToChampions": 16858, "visionScore": 9,
                    "totalMinionsKilled": 30, "neutralMinionsKilled": 151,
                    "item0": 1054, "item6": 3363}},
                {"participantId": 6, "teamId": 200, "championId": 86, "stats": {}}],
            "teams": [
                {"teamId": 100, "win": "Win", "towerKills": 7, "dragonKills": 3, "baronKills": 1,
                 "bans": [{"championId": 350, "pickTurn": 3}, {"championId": 200, "pickTurn": 1},
                          {"championId": -1, "pickTurn": 5}]},
                {"teamId": 200, "win": "Fail", "hordeKills": 3, "bans": []}]
        });
        let frame = |ts: i64, gold: i64, events: serde_json::Value| {
            serde_json::json!({
                "timestamp": ts, "events": events,
                "participantFrames": {
                    "1": {"participantId": 1, "totalGold": gold, "minionsKilled": 10, "jungleMinionsKilled": 80},
                    "6": {"participantId": 6, "totalGold": 4000, "minionsKilled": 89, "jungleMinionsKilled": 0}}
            })
        };
        let timeline = serde_json::json!({"frames": [
            frame(0, 500, serde_json::json!([])),
            frame(60_020, 900, serde_json::json!([
                {"type": "ELITE_MONSTER_KILL", "monsterType": "DRAGON", "monsterSubType": "EARTH_DRAGON",
                 "killerId": 6, "timestamp": 50_000},
                {"type": "ELITE_MONSTER_KILL", "monsterType": "BARON_NASHOR", "killerId": 1, "timestamp": 55_000},
                {"type": "BUILDING_KILL", "buildingType": "INHIBITOR_BUILDING", "teamId": 200,
                 "killerId": 1, "timestamp": 58_000},
                {"type": "BUILDING_KILL", "buildingType": "TOWER_BUILDING", "teamId": 200, "timestamp": 59_000}]))
        ]});
        let m = parse_match(&game, Some(&timeline)).unwrap();
        assert_eq!(
            (m.source.as_str(), m.game_id, m.winner),
            ("match", 614300856, Some(Blue))
        );
        assert_eq!(m.blue_bans, [200, 350]);
        assert!(m.red_bans.is_empty());
        assert_eq!(m.blue_objectives.as_ref().unwrap().towers, 7);
        assert_eq!(m.red_objectives.as_ref().unwrap().grubs, 3);
        let a = &m.players[0];
        assert_eq!(
            (a.name.as_str(), a.creep_score, a.damage_to_champions),
            ("A", 181, 16858)
        );
        assert_eq!(a.items, [1054, 0, 0, 0, 0, 0, 3363]);
        assert_eq!(m.frames.len(), 2);
        assert_eq!(m.frames[1].minute, 1);
        assert_eq!(
            (
                m.frames[1].players[0].total_gold,
                m.frames[1].players[0].creep_score
            ),
            (900, 90)
        );
        let got: Vec<_> = m
            .events
            .iter()
            .map(|e| (e.side, e.kind.as_str(), e.element.as_deref()))
            .collect();
        assert_eq!(
            got,
            [
                (Red, "dragon", Some("Mountain")),
                (Blue, "baron", None),
                (Blue, "inhibitor", None)
            ]
        );
        // The match history wins over the end-of-game stats, whichever comes first.
        let mut r = GameResult::new((vec![], vec![]));
        r.set_game_id(614300856);
        assert_eq!(r.match_status, "waiting");
        r.set_eog(m);
        let eog = parse_eog(
            &serde_json::json!({"teams": [{"teamId": 200, "isWinningTeam": true,
            "players": [{"championId": 86}]}]}),
        )
        .unwrap();
        r.set_eog(eog);
        assert_eq!((r.match_status.as_str(), r.winner), ("ready", Some(Blue)));
    }

    /// The real samples (not in the repository): `RESULT_SAMPLES=<dir with
    /// match-history games and timelines JSON> cargo test -- --ignored samples`.
    #[test]
    #[ignore]
    fn reads_the_samples() {
        let dir = std::path::PathBuf::from(std::env::var("RESULT_SAMPLES").unwrap());
        let read = |f: &str| -> Value {
            serde_json::from_str(&std::fs::read_to_string(dir.join(f)).unwrap()).unwrap()
        };
        let m = parse_match(
            &read("match-historyu-games.json"),
            Some(&read("timelines.json")),
        )
        .unwrap();
        println!(
            "{:?} {:?}/{:?} {} frames",
            m.winner,
            m.blue_bans,
            m.red_bans,
            m.frames.len()
        );
        for e in &m.events {
            println!(
                "{:.1} {:?} {} {} {:?}",
                e.time / 60.0,
                e.side,
                e.kind,
                e.nth,
                e.element
            );
        }
        assert_eq!(m.players.len(), 10);
    }

    #[test]
    fn at_the_end_the_team_with_both_nexus_turrets_down_lost() {
        use crate::usecase::test_util::event;
        let turret = |time: f64, name: &str| GameEvent {
            turret_killed: Some(name.to_string()),
            ..event("TurretKilled", time)
        };
        let blue_nexus = [
            turret(1700.0, "Turret_TOrder_L1_P4_1_0"),
            turret(1710.0, "Turret_TOrder_L1_P5_1_0"),
        ];
        // Not before the end.
        assert_eq!(winner_by_nexus_turrets(&blue_nexus), None);
        let mut ended = blue_nexus.to_vec();
        ended.push(event("GameEnd", 1730.0));
        assert_eq!(winner_by_nexus_turrets(&ended), Some(Red));
        // Only one of the two down: it doesn't tell.
        let one = [
            turret(1700.0, "Turret_TOrder_L1_P4_1_0"),
            event("GameEnd", 1730.0),
        ];
        assert_eq!(winner_by_nexus_turrets(&one), None);
        // Both down long enough ago to be back up: it doesn't tell either.
        let back = [
            turret(1000.0, "Turret_TOrder_L1_P4_1_0"),
            turret(1000.0, "Turret_TOrder_L1_P5_1_0"),
            event("GameEnd", 1730.0),
        ];
        assert_eq!(winner_by_nexus_turrets(&back), None);

        // It decides only when nothing better is known.
        let mut r = GameResult::new((vec![], vec![]));
        r.winner_nexus = Some(Red);
        r.decide_winner();
        assert_eq!(r.winner, Some(Red));
        r.set_winner(Some(Blue));
        assert_eq!(r.winner, Some(Blue));
    }
}
