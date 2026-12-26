//! The spectator screen, changed through the game's Replay API
//! (`/replay/render`): which parts of the game's own interface show, and
//! the camera's field of view.
//!
//! - The broadcast interface ([`broadcast_ui`]): no top score bar, chat or
//!   objective timers (the overlay has its own); the bottom scoreboard and the
//!   announcements stay, since the screen reading (OCR) reads them.
//! - The clean screen: also no scoreboard, champion frames, target or
//!   callouts, only the minimap (the overlay's stats panel slides away too).
//! - The field of view: telephoto, normal or wide ([`zoom_fov`]), changed
//!   a step a second by the caller ([`zoom_step`]); or free, left to whoever
//!   spectates ([`changed_by_hand`] switches to it).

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

/// Whose status shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub enum StatusMode {
    /// All ten in turn.
    #[default]
    Turns,
    /// Whoever the game's auto camera is on.
    Camera,
}

/// How the champion the camera is on was found.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub enum TargetSource {
    /// The game named it as selected.
    Selection,
    /// The closest to the middle of the picture.
    Position,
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

/// Further than this from the middle of the picture (about half a screen),
/// the camera isn't on a champion.
const ON_CAMERA: f64 = 1500.0;
/// The one the camera is on stays so until another is closer by this much:
/// champions pass each other in a fight.
const CLOSER_BY: f64 = 300.0;

/// Where the camera looks on the ground (x, z): `y` is the height, the
/// rotation is yaw and pitch in degrees.
fn looked_at(render: &Value) -> Option<(f64, f64)> {
    let get = |field: &str, axis: &str| render.get(field)?.get(axis)?.as_f64();
    let (yaw, pitch) = (get("cameraRotation", "x")?, get("cameraRotation", "y")?);
    if !(10.0..=90.0).contains(&pitch) {
        return None; // not looking down at the map
    }
    let ahead = get("cameraPosition", "y")? / pitch.to_radians().tan();
    Some((
        get("cameraPosition", "x")? + ahead * yaw.to_radians().sin(),
        get("cameraPosition", "z")? + ahead * yaw.to_radians().cos(),
    ))
}

/// The player closest to where the camera looks, from the game's
/// `/replay/objects` (undocumented, so read leniently: a list, or one under
/// `objects`, of `characterName` and `position`). `current` is the one so far.
pub fn on_camera<'a>(
    render: &Value,
    objects: &Value,
    players: &'a [Player],
    current: Option<&Player>,
) -> Option<&'a Player> {
    let (x, z) = looked_at(render)?;
    let list = objects.get("objects").unwrap_or(objects).as_array()?;
    let distances: Vec<(f64, &Player)> = list
        .iter()
        .filter_map(|o| {
            let player = player_called(o.get("characterName")?.as_str()?, players)?;
            let at = |axis: &str| o.get("position")?.get(axis)?.as_f64();
            Some(((at("x")? - x).hypot(at("z")? - z), player))
        })
        .filter(|(distance, _)| *distance <= ON_CAMERA)
        .collect();
    let closest = distances.iter().min_by(|a, b| a.0.total_cmp(&b.0))?;
    let kept = distances.iter().find(|(distance, p)| {
        current.is_some_and(|c| same_player(c, p)) && *distance < closest.0 + CLOSER_BY
    });
    Some(kept.unwrap_or(closest).1)
}

/// The champion picked by hand in the Control Panel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Pick {
    pub side: TeamSide,
    /// As in the player list (`PlayerView::champion`).
    pub champion: String,
    /// The camera follows them too, not only the status.
    pub camera: bool,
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

/// Selects the picked champion by name, the camera following if wanted: the
/// `fps` camera hung above and behind them, looking down as the usual camera
/// does (the values tried on the real game), with the field of view `fov`,
/// which the game wants along with them. Without the camera, the usual
/// overhead camera again, following nobody.
pub fn select_pick(name: &str, pick: &Pick, fov: f64) -> Value {
    if !pick.camera {
        return overhead(name);
    }
    json!({
        "selectionName": name,
        "cameraMode": PICK_CAMERA,
        "cameraAttached": true,
        "selectionOffset": { "x": 0.0, "y": 1800.0, "z": -1200.0 },
        "cameraRotation": { "x": 0.0, "y": 56.0, "z": 0.0 },
        "fieldOfView": fov,
    })
}

/// Lets the picked champion go: the usual overhead camera, following nobody.
pub fn release_pick() -> Value {
    overhead("")
}

fn overhead(name: &str) -> Value {
    json!({
        "selectionName": name,
        "cameraMode": "top",
        "cameraAttached": false,
        "selectionOffset": { "x": 0.0, "y": 0.0, "z": 0.0 },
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
    /// Whose status that is.
    pub status_mode: StatusMode,
    /// How the champion the camera is on was found; `null` while it isn't known.
    pub target_source: Option<TargetSource>,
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
/// A zoom changes in this many steps, one a second.
pub const ZOOM_STEPS: u32 = 5;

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

/// The field of view after `step` (1 to [`ZOOM_STEPS`]) of the way from `from`
/// to `to`. Equal steps with nothing in between: many small changes are hard
/// on the eyes.
pub fn zoom_step(from: f64, to: f64, step: u32) -> f64 {
    from + (to - from) * f64::from(step) / f64::from(ZOOM_STEPS)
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
    fn a_pick_changes_the_camera_only_if_wanted() {
        let pick = |camera: bool| Pick {
            side: TeamSide::Blue,
            champion: "Ahri".to_string(),
            camera,
        };
        let follow = select_pick("Faker", &pick(true), TELE_FOV);
        assert_eq!(follow["fieldOfView"], TELE_FOV);
        assert_eq!(follow["selectionName"], "Faker");
        assert_eq!(follow["cameraMode"], "fps");
        assert_eq!(follow["cameraAttached"], true);
        // Above and behind, looking down.
        assert_eq!(follow["selectionOffset"]["y"], 1800.0);
        assert_eq!(follow["selectionOffset"]["z"], -1200.0);
        assert_eq!(follow["cameraRotation"]["y"], 56.0);
        // Without the camera, and letting go: the usual camera again.
        let status = select_pick("Faker", &pick(false), TELE_FOV);
        // The usual camera's zoom is kept by its own setting.
        assert!(status.get("fieldOfView").is_none());
        assert_eq!(status["selectionName"], "Faker");
        assert_eq!(status["cameraMode"], "top");
        assert_eq!(status["cameraAttached"], false);
        assert_eq!(status["selectionOffset"]["y"], 0.0);
        assert_eq!(release_pick()["selectionName"], "");
        assert_eq!(release_pick()["cameraMode"], "top");
    }

    #[test]
    fn the_champion_on_camera_is_the_closest_to_the_middle() {
        let player = |key: &str| Player {
            team: "ORDER".to_string(),
            riot_id: format!("{key}#1"),
            champion_name: key.to_string(),
            raw_champion_name: format!("{RAW_PREFIX}{key}"),
            ..Player::default()
        };
        let players = [player("Ahri"), player("Zac")];
        // As read from a real game: looks at about (12767, 2367).
        let render = json!({
            "cameraPosition": { "x": 12767.0, "y": 1911.8, "z": 1078.3 },
            "cameraRotation": { "x": 0.0, "y": 56.0, "z": 0.0 },
        });
        let objects = |ahri: f64, zac: f64| {
            json!({ "objects": [
                { "characterName": "Ahri", "position": { "x": ahri, "y": 50.0, "z": 2367.0 } },
                { "characterName": "zac", "position": { "x": zac, "y": 50.0, "z": 2367.0 } },
                { "characterName": "SRU_Baron", "position": { "x": 12767.0, "y": 0.0, "z": 2367.0 } },
            ]})
        };
        let on = |objects: &Value, current: Option<&Player>| {
            on_camera(&render, objects, &players, current).map(|p| p.champion_name.clone())
        };
        let near = objects(12800.0, 13000.0);
        assert_eq!(on(&near, None).as_deref(), Some("Ahri"));
        // The one so far stays while about as close, and not once it's away.
        assert_eq!(on(&near, Some(&players[1])).as_deref(), Some("Zac"));
        let away = objects(12800.0, 13700.0);
        assert_eq!(on(&away, Some(&players[1])).as_deref(), Some("Ahri"));
        // Nobody in the picture, or an answer of another shape.
        assert_eq!(on(&objects(1000.0, 2000.0), None), None);
        assert_eq!(on(&json!({ "errorCode": "NOT_FOUND" }), None), None);
        // A bare list is read too.
        assert_eq!(on(&near["objects"], None).as_deref(), Some("Ahri"));
        assert!(player_called("AHRI#1", &players).is_some());
        assert!(player_called("", &players).is_none());
    }

    #[test]
    fn only_what_differs_is_sent() {
        let current = json!({ "interfaceChat": false, "interfaceScore": true, "fogOfWar": true });
        let want = json!({ "interfaceChat": false, "interfaceScore": false });
        let diff = differences(&current, &want);
        assert_eq!(Value::Object(diff), json!({ "interfaceScore": false }));
    }

    #[test]
    fn zooms_change_in_equal_steps() {
        assert_eq!(zoom_fov("tele"), Some(30.0));
        assert_eq!(zoom_fov("normal"), Some(50.0));
        assert_eq!(zoom_fov("wide"), Some(60.0));
        assert_eq!(zoom_fov("x"), None);
        assert_eq!(zoom_fov("free"), None);
        let steps: Vec<f64> = (1..=ZOOM_STEPS)
            .map(|step| zoom_step(50.0, 30.0, step))
            .collect();
        assert_eq!(steps, [46.0, 42.0, 38.0, 34.0, 30.0]);
        // Someone zoomed by hand: left alone; a new game's own 40 is not that.
        assert!(changed_by_hand(Some(45.0), 50.0));
        assert!(!changed_by_hand(Some(50.0), 50.0));
        assert!(!changed_by_hand(Some(40.0), 50.0));
        assert!(!changed_by_hand(None, 50.0));
    }
}
