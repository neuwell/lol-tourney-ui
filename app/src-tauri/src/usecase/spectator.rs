//! The spectator screen, changed through the game's Replay API
//! (`/replay/render`): which parts of the game's own interface show, and
//! the camera's field of view.
//!
//! - The broadcast interface ([`broadcast_ui`]): no top score bar, chat or
//!   objective timers (the overlay has its own); the bottom scoreboard and the
//!   announcements stay, since the screen reading (OCR) reads them.
//! - The clean screen: also no scoreboard, champion frames, target or
//!   callouts, only the minimap (the overlay's stats panel slides away too).
//! - The field of view: telephoto, normal or wide ([`zoom_fov`]), changed at
//!   once; or free, left to whoever spectates ([`changed_by_hand`] switches
//!   to it).

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use super::champions::RAW_PREFIX;
use super::side::{side_of_team, TeamSide};
use crate::repository::players::Player;

/// What `selectionName` calls a champion: the player's name without the tag
/// (as confirmed on the real game). `None` when the game doesn't give it.
pub fn selection_name(p: &Player) -> Option<&str> {
    [&p.riot_id_game_name, &p.summoner_name]
        .into_iter()
        .find(|name| !name.is_empty())
        .map(String::as_str)
}

/// The player the game means by `name`: the player's, or the champion's
/// (displayed or internal, as `/replay/objects` has it).
pub fn player_called<'a>(name: &str, players: &'a [Player]) -> Option<&'a Player> {
    if name.is_empty() {
        return None;
    }
    let name = name.to_lowercase();
    players.iter().find(|p| {
        [
            selection_name(p),
            Some(p.riot_id.as_str()),
            Some(p.champion_name.as_str()),
            p.raw_champion_name.strip_prefix(RAW_PREFIX),
        ]
        .into_iter()
        .flatten()
        .any(|n| n.to_lowercase() == name)
    })
}

/// Same player in two player lists.
pub fn same_player(a: &Player, b: &Player) -> bool {
    a.team == b.team && a.riot_id == b.riot_id && a.champion_name == b.champion_name
}

/// The champion picked by hand in the Control Panel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Pick {
    pub side: TeamSide,
    /// As in the player list (`PlayerView::champion`).
    pub champion: String,
}

impl Pick {
    pub fn player<'a>(&self, players: &'a [Player]) -> Option<&'a Player> {
        players
            .iter()
            .find(|p| side_of_team(&p.team) == Some(self.side) && p.champion_name == self.champion)
    }
}

/// The camera mode a pick follows the champion with.
pub const PICK_CAMERA: &str = "fps";

/// Selects the picked champion by name, the camera following: the `fps`
/// camera hung above and behind them, looking down as the usual camera does
/// (the values tried on the real game), with the field of view `fov`, which
/// the game wants along with them.
pub fn select_pick(name: &str, fov: f64) -> Value {
    json!({
        "selectionName": name,
        "cameraMode": PICK_CAMERA,
        "cameraAttached": true,
        "selectionOffset": { "x": 0.0, "y": 1800.0, "z": -1200.0 },
        "cameraRotation": { "x": 0.0, "y": 56.0, "z": 0.0 },
        "fieldOfView": fov,
    })
}

/// Lets the picked champion go: the usual overhead camera, following nobody,
/// with the field of view `fov` (changing the camera's mode can lose it).
pub fn release_pick(fov: f64) -> Value {
    json!({
        "selectionName": "",
        "cameraMode": "top",
        "cameraAttached": false,
        "selectionOffset": { "x": 0.0, "y": 0.0, "z": 0.0 },
        "fieldOfView": fov,
    })
}

/// Selects a champion, so the game shows its status at the bottom left,
/// without the camera following it. An empty name selects nothing.
pub fn select(name: &str) -> Value {
    json!({ "selectionName": name, "cameraAttached": false })
}

/// What the Control Panel shows about the spectator screen.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct SpectatorStatus {
    /// Keep the game's interface set for broadcasting (the switch above the tabs).
    pub auto_ui: bool,
    /// The Replay API answered (spectating with `EnableReplayApi=1`).
    pub available: bool,
    /// The clean screen as last chosen in the Control Panel.
    pub clean_wanted: bool,
    /// The game's interface is set for the clean screen.
    pub clean: bool,
    /// The overlay's stats panel is hidden (the clean screen, a moment after
    /// the game's interface; the Viewer reads it).
    pub stats_hidden: bool,
    /// The usual camera's field of view: "tele", "normal" or "wide"
    /// ([`zoom_fov`]), kept by the broadcast setting; or "free", left alone.
    pub zoom: String,
    /// Show the champions' status (the game's own, bottom left). The
    /// overlay's detail card makes way for it.
    pub cycle_status: bool,
    /// Picked by hand: before the automatic ones, until let go.
    pub pick: Option<Pick>,
    /// How many times the game took a pick away (its auto camera, still on
    /// behind it), counted until letting go; each time it is made again.
    pub taken_back: u32,
    /// Press the game's camera keys around the picks: S (manual camera) for
    /// the first one, D (auto camera) when letting go. Not from one pick to
    /// the next: the game's window comes to the front for each press.
    pub camera_keys: bool,
    /// Why the last key press failed; `null` after one that didn't.
    pub key_error: Option<String>,
    /// The name last sent to select a champion.
    pub selection_sent: Option<String>,
    /// The last error from the Replay API, if a change failed.
    pub error: Option<String>,
}

/// The interface parts the broadcast setting decides, as `/replay/render` names them.
pub fn broadcast_ui(clean: bool) -> Value {
    json!({
        "interfaceScore": false,
        "interfaceChat": false,
        "interfaceNeutralTimers": false,
        "interfaceTimeline": false,
        "interfaceMinimap": true,
        "interfaceScoreboard": !clean,
        "interfaceAnnounce": !clean,
        "interfaceKillCallouts": !clean,
        "interfaceFrames": !clean,
        "interfaceTarget": !clean,
    })
}

/// Only the parts the clean screen hides (used without the broadcast setting).
pub fn clean_ui(clean: bool) -> Value {
    json!({
        "interfaceScoreboard": !clean,
        "interfaceAnnounce": !clean,
        "interfaceKillCallouts": !clean,
        "interfaceFrames": !clean,
        "interfaceTarget": !clean,
    })
}

/// The fields of `want` that `current` doesn't have as wanted.
pub fn differences(current: &Value, want: &Value) -> Map<String, Value> {
    want.as_object()
        .into_iter()
        .flatten()
        .filter(|(k, v)| current.get(k.as_str()) != Some(v))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

/// The game's own field of view (degrees): a new game starts with it.
pub const GAME_FOV: f64 = 40.0;
/// The field of view (degrees) of each zoom.
pub const TELE_FOV: f64 = 30.0;
pub const NORMAL_FOV: f64 = 50.0;
pub const WIDE_FOV: f64 = 60.0;

/// The field of view of a zoom ("tele", "normal" or "wide"); `None` for
/// "free" (left alone) or anything else.
pub fn zoom_fov(zoom: &str) -> Option<f64> {
    match zoom {
        "tele" => Some(TELE_FOV),
        "normal" => Some(NORMAL_FOV),
        "wide" => Some(WIDE_FOV),
        _ => None,
    }
}

/// Whether someone else changed the field of view: it is neither what the
/// app wants nor the game's own (a new game starts with that, and the app
/// sets it again).
pub fn changed_by_hand(current: Option<f64>, wanted: f64) -> bool {
    current.is_some_and(|fov| (fov - wanted).abs() > 0.5 && (fov - GAME_FOV).abs() > 0.5)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_broadcast_setting_keeps_what_ocr_reads() {
        let ui = broadcast_ui(false);
        assert_eq!(ui["interfaceScore"], false);
        assert_eq!(ui["interfaceChat"], false);
        assert_eq!(ui["interfaceNeutralTimers"], false);
        assert_eq!(ui["interfaceScoreboard"], true);
        assert_eq!(ui["interfaceAnnounce"], true);
        let clean = broadcast_ui(true);
        assert_eq!(clean["interfaceScoreboard"], false);
        assert_eq!(clean["interfaceMinimap"], true);
        assert_eq!(clean_ui(true)["interfaceScoreboard"], false);
    }

    #[test]
    fn players_are_found_by_any_of_their_names() {
        let players = [Player {
            champion_name: "ウーコン".to_string(),
            raw_champion_name: "game_character_displayname_MonkeyKing".to_string(),
            riot_id: "Faker#KR1".to_string(),
            riot_id_game_name: "Faker".to_string(),
            ..Player::default()
        }];
        assert_eq!(selection_name(&players[0]), Some("Faker"));
        for name in ["Faker", "Faker#KR1", "ウーコン", "monkeyking"] {
            assert!(player_called(name, &players).is_some(), "{name}");
        }
        // Nothing, or a minion or turret.
        assert!(player_called("", &players).is_none());
        assert!(player_called("Turret_T1_C_01", &players).is_none());
        // Unnamed (a bot): no name to send.
        assert_eq!(selection_name(&Player::default()), None);
    }

    #[test]
    fn a_pick_moves_the_camera_and_letting_go_keeps_the_field_of_view() {
        let follow = select_pick("Faker", TELE_FOV);
        assert_eq!(follow["fieldOfView"], TELE_FOV);
        assert_eq!(follow["selectionName"], "Faker");
        assert_eq!(follow["cameraMode"], "fps");
        assert_eq!(follow["cameraAttached"], true);
        // Above and behind, looking down.
        assert_eq!(follow["selectionOffset"]["y"], 1800.0);
        assert_eq!(follow["selectionOffset"]["z"], -1200.0);
        assert_eq!(follow["cameraRotation"]["y"], 56.0);
        // Letting go: the usual camera again.
        let release = release_pick(TELE_FOV);
        assert_eq!(release["selectionName"], "");
        assert_eq!(release["cameraMode"], "top");
        assert_eq!(release["cameraAttached"], false);
        assert_eq!(release["selectionOffset"]["y"], 0.0);
        assert_eq!(release["fieldOfView"], TELE_FOV);
    }

    #[test]
    fn only_what_differs_is_sent() {
        let current = json!({ "interfaceChat": false, "interfaceScore": true, "fogOfWar": true });
        let want = json!({ "interfaceChat": false, "interfaceScore": false });
        let diff = differences(&current, &want);
        assert_eq!(Value::Object(diff), json!({ "interfaceScore": false }));
    }

    #[test]
    fn zooms_and_zooming_by_hand() {
        assert_eq!(zoom_fov("tele"), Some(30.0));
        assert_eq!(zoom_fov("normal"), Some(50.0));
        assert_eq!(zoom_fov("wide"), Some(60.0));
        assert_eq!(zoom_fov("x"), None);
        assert_eq!(zoom_fov("free"), None);
        // Someone zoomed by hand: left alone; a new game's own 40 is not that.
        assert!(changed_by_hand(Some(45.0), 50.0));
        assert!(!changed_by_hand(Some(50.0), 50.0));
        assert!(!changed_by_hand(Some(40.0), 50.0));
        assert!(!changed_by_hand(None, 50.0));
    }
}
