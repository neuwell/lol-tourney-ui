//! The result scene's data: what the app saw of the last game, kept after it
//! ends so the scene can show it once everyone is back in the lobby.
//!
//! - While the game runs, every poll updates the players (KDA, CS, items,
//!   vision), the teams' objectives and the notable events, and once a game
//!   minute each player's CS, gold and items are kept as a frame (for the gold
//!   graph and CS at 15:00).
//! - After it, the League client's end-of-game stats ([`Eog`]) add who won,
//!   the damage dealt to champions and the final numbers. A spectator may not
//!   get them; then the winner can be set in the Control Panel.
//! - The bans are taken from the draft when the game starts.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::barons::Barons;
use super::base::inhibitor;
use super::dragons::Dragons;
use super::roster::{PlayerView, Roster};
use super::scoreboard::{Scoreboard, TeamScore};
use super::side::TeamSide;
use crate::repository::game_events::GameEvent;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct GameResult {
    /// The game this is ([`super::timeline::game_key`]).
    pub game: String,
    /// The last game time seen, seconds.
    pub game_time: f64,
    /// Who won: from the end-of-game stats, or set in the Control Panel
    /// (which wins).
    pub winner: Option<TeamSide>,
    /// The winner set in the Control Panel.
    pub winner_manual: Option<TeamSide>,
    pub blue: ResultTeam,
    pub red: ResultTeam,
    /// One a game minute, from 0:00.
    pub frames: Vec<ResultFrame>,
    /// Barons, dragons, soul and inhibitors, oldest first.
    pub events: Vec<ResultEvent>,
    /// The League client's end-of-game stats, once the game is over.
    pub eog: Option<Eog>,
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

/// The League client's end-of-game stats (`/lol-end-of-game/v1/eog-stats-block`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Eog {
    #[cfg_attr(test, ts(type = "number"))]
    pub game_id: u64,
    /// Seconds.
    pub game_length: f64,
    pub winner: Option<TeamSide>,
    pub players: Vec<EogPlayer>,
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
    pub fn new(game: &str, bans: (Vec<i32>, Vec<i32>)) -> Self {
        Self {
            game: game.to_string(),
            game_time: 0.0,
            winner: None,
            winner_manual: None,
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
        changed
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

    /// The end-of-game stats arrived.
    pub fn set_eog(&mut self, eog: Eog) {
        self.winner = self.winner_manual.or(eog.winner);
        self.eog = Some(eog);
    }

    pub fn set_winner(&mut self, winner: Option<TeamSide>) {
        self.winner_manual = winner;
        self.winner = winner.or(self.eog.as_ref().and_then(|e| e.winner));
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

/// Barons, elder dragons, the other dragons (the soul marked) and inhibitors.
fn notable_events(dragons: &Dragons, barons: &Barons, events: &[GameEvent]) -> Vec<ResultEvent> {
    let mut out: Vec<ResultEvent> = Vec::new();
    let count = |out: &[ResultEvent], side: TeamSide, kind: &str| {
        out.iter()
            .filter(|e| e.side == side && e.kind == kind)
            .count() as u32
            + 1
    };
    let mut elemental = [0u32; 2];
    let mut soul_taken = false;
    for d in &dragons.takes {
        let elder = d.element.as_deref() == Some("Elder");
        let kind = if elder {
            "elder"
        } else {
            let n = &mut elemental[d.side as usize];
            *n += 1;
            if *n == 4 && !soul_taken {
                soul_taken = true;
                "soul"
            } else {
                "dragon"
            }
        };
        let nth = count(&out, d.side, kind);
        out.push(ResultEvent {
            time: d.time,
            side: d.side,
            kind: kind.to_string(),
            nth,
            element: (!elder).then(|| d.element.clone()).flatten(),
        });
    }
    for b in &barons.takes {
        let nth = count(&out, b.side, "baron");
        out.push(ResultEvent {
            time: b.time,
            side: b.side,
            kind: "baron".to_string(),
            nth,
            element: None,
        });
    }
    let mut inhibs: Vec<&GameEvent> = events
        .iter()
        .filter(|e| e.event_name == "InhibKilled")
        .collect();
    inhibs.sort_by(|a, b| a.event_time.total_cmp(&b.event_time));
    for e in inhibs {
        // The side whose inhibitor it was lost it: the other took it.
        let Some((owner, _)) = e.inhib_killed.as_deref().and_then(inhibitor) else {
            continue;
        };
        let side = owner.opponent();
        let nth = count(&out, side, "inhibitor");
        out.push(ResultEvent {
            time: e.event_time,
            side,
            kind: "inhibitor".to_string(),
            nth,
            element: None,
        });
    }
    out.sort_by(|a, b| a.time.total_cmp(&b.time));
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
        game_id: block.get("gameId").and_then(Value::as_u64).unwrap_or(0),
        game_length: block
            .get("gameLength")
            .and_then(Value::as_f64)
            .unwrap_or(0.0),
        winner,
        players,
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
        let mut r = GameResult::new("g", (vec![1], vec![2]));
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

        let mut r = GameResult::new("g", (vec![], vec![]));
        r.set_winner(Some(Blue));
        r.set_eog(eog);
        assert_eq!(r.winner, Some(Blue));
        r.set_winner(None);
        assert_eq!(r.winner, Some(Red));
        assert!(parse_eog(&serde_json::json!({"teams": []})).is_none());
    }
}
