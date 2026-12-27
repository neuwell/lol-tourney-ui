//! The spectator screen, changed through the game's Replay API
//! (`/replay/render`): which parts of the game's own interface show, the
//! camera's field of view, and camera shots.
//!
//! - The broadcast interface ([`broadcast_ui`]): no top score bar, chat or
//!   objective timers (the overlay has its own); the bottom scoreboard and the
//!   announcements stay, since the screen reading (OCR) reads them.
//! - The clean screen: also no scoreboard, champion frames, target or
//!   callouts, only the minimap (the overlay's stats panel slides away too).
//! - The field of view: telephoto, normal or wide ([`zoom_fov`]), changed at
//!   once; or free, left to whoever spectates ([`changed_by_hand`] switches
//!   to it).
//! - Camera shots: a sample cinematic shot of a team's fountain, where the
//!   champions come out at the start of the game; and a look all round the
//!   dragon pit ([`DRAGON_PIT`]), played by the game itself from keyframes
//!   (`/replay/sequence`, [`orbit_sequence`]) so it moves smoothly.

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
    /// The camera shot set from the Control Panel: "default" or e.g. "blue_spawn".
    pub camera: String,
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
    /// Press the game's camera keys around a pick: S (manual camera) when a
    /// champion is picked with the camera, D (auto camera) when letting go.
    /// Only then: the game's window comes to the front for each press.
    pub camera_keys: bool,
    /// Why the last key press failed; `null` after one that didn't.
    pub key_error: Option<String>,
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

/// The usual spectator camera at `fov`, the interface back, and the depth of
/// field off and as the game has it (a cinematic shot changes it).
pub fn default_camera(fov: f64) -> Value {
    json!({
        "cameraMode": "top",
        "cameraAttached": false,
        "fieldOfView": fov,
        "depthOfFieldEnabled": false,
        "depthOfFieldNear": 0.0,
        "depthOfFieldMid": 2000.0,
        "depthOfFieldFar": 5000.0,
        "depthOfFieldWidth": 800.0,
        "interfaceAll": true,
    })
}

/// Camera shots can be set only this far into the game: right after it
/// starts (still loading), one froze the game.
pub const SHOT_AFTER_SECS: f64 = 10.0;

/// A camera move: from one position to another over `secs`, looking one way
/// the whole time. Positions are game units (x and z across the map, y up);
/// the rotation is degrees (x: the way it faces, y: how far it looks down).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraMove {
    pub from: (f64, f64, f64),
    pub to: (f64, f64, f64),
    pub rotation: (f64, f64),
    pub secs: f64,
}

/// A test shot: the blue side's champions coming out of their fountain at
/// the start of the game, the camera gliding up and away over 4 s (values
/// found with League Director).
pub const BLUE_SPAWN: CameraMove = CameraMove {
    from: (1398.0, 842.0, 1729.0),
    to: (2845.0, 1532.0, 3700.0),
    rotation: (215.0, 15.0),
    secs: 4.0,
};

/// The camera going once round a point, looking at it from above at the
/// same height and distance. Positions are game units (x and z across the
/// map, y up). The way it faces is degrees: 0 faces +z (up the map), 90 +x
/// (to the right), as with `BLUE_SPAWN` and a pick's camera.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Orbit {
    /// The point it looks at.
    pub center: (f64, f64, f64),
    /// How far from it across the map.
    pub radius: f64,
    /// How high above it.
    pub height: f64,
    /// The way it faces at the start (0: from below the point, facing up the map).
    pub from_facing: f64,
    /// How far round it goes, degrees (more than 0: clockwise seen from above).
    pub sweep: f64,
    /// How long it takes.
    pub secs: f64,
}

/// Round the dragon pit once in 22 s, from the bottom of the map (where the
/// usual camera looks from). The pit's middle is where the dragons spawn in
/// Riot's match data. Far enough for the river beside the pit to be in the
/// picture (1700 and 1300, in 14 s, was too close and too fast on the real game).
pub const DRAGON_PIT: Orbit = Orbit {
    center: (9866.0, -70.0, 4414.0),
    radius: 2100.0,
    height: 1600.0,
    from_facing: 0.0,
    sweep: 360.0,
    secs: 22.0,
};

/// A keyframe this often: the game goes straight from one to the next, so
/// many make the round a circle (9° each at full speed, about 6 units off
/// the circle in between) and the start and the end gentle.
pub const ORBIT_KEY_SECS: f64 = 0.5;
/// Speeding up at the start and slowing down at the end take this long.
pub const ORBIT_EASE_SECS: f64 = 2.0;

/// The camera's orbits by name: `None` for any other shot.
pub fn camera_orbit(name: &str) -> Option<Orbit> {
    match name {
        "dragon_pit" => Some(DRAGON_PIT),
        _ => None,
    }
}

/// How far round (0 to 1) an orbit of `secs` is after `t` seconds: speeding
/// up evenly for [`ORBIT_EASE_SECS`], then steady, then slowing down evenly.
pub fn orbit_progress(t: f64, secs: f64) -> f64 {
    let ease = ORBIT_EASE_SECS.min(secs / 2.0);
    let t = t.clamp(0.0, secs);
    let top = 1.0 / (secs - ease); // the steady speed
    if t < ease {
        0.5 * top * t * t / ease
    } else if t <= secs - ease {
        0.5 * top * ease + top * (t - ease)
    } else {
        1.0 - 0.5 * top * (secs - t).powi(2) / ease
    }
}

/// Where the camera is and which way it faces `t` seconds into the orbit:
/// (position, rotation) as `/replay/render` takes them.
pub fn orbit_at(o: &Orbit, t: f64) -> (Value, Value) {
    let facing = o.from_facing + o.sweep * orbit_progress(t, o.secs);
    let (sin, cos) = facing.to_radians().sin_cos();
    // Behind the point, the way it faces.
    let position = json!({
        "x": o.center.0 - o.radius * sin,
        "y": o.center.1 + o.height,
        "z": o.center.2 - o.radius * cos,
    });
    let down = o.height.atan2(o.radius).to_degrees();
    // Not wrapped round at 360: the game would turn back the long way.
    let rotation = json!({ "x": facing, "y": down, "z": 0.0 });
    (position, rotation)
}

/// The orbit as keyframes for `/replay/sequence`, starting at the game time
/// `start` (seconds, as `/replay/playback` has it).
pub fn orbit_sequence(o: &Orbit, start: f64) -> Value {
    let steps = (o.secs / ORBIT_KEY_SECS).ceil().max(1.0) as usize;
    let (mut positions, mut rotations) = (Vec::new(), Vec::new());
    for i in 0..=steps {
        let t = o.secs * i as f64 / steps as f64;
        let (position, rotation) = orbit_at(o, t);
        let key = |value| json!({ "time": start + t, "value": value, "blend": "linear" });
        positions.push(key(position));
        rotations.push(key(rotation));
    }
    json!({ "cameraPosition": positions, "cameraRotation": rotations })
}

/// The free camera where the orbit starts, sent just before its keyframes.
pub fn orbit_start(o: &Orbit) -> Value {
    let (position, rotation) = orbit_at(o, 0.0);
    json!({
        "cameraMode": "fps",
        "cameraAttached": false,
        "cameraPosition": position,
        "cameraRotation": rotation,
    })
}

/// The camera's moves by name: `None` for an unknown one.
pub fn camera_move(name: &str) -> Option<CameraMove> {
    match name {
        "blue_spawn" => Some(BLUE_SPAWN),
        _ => None,
    }
}

/// Where the move is `t` (0 to 1) of the way, easing in and out, as
/// `/replay/render` takes it: the free camera, its position and rotation.
pub fn camera_move_at(m: &CameraMove, t: f64) -> Value {
    let t = t.clamp(0.0, 1.0);
    let eased = t * t * (3.0 - 2.0 * t);
    let at = |a: f64, b: f64| a + (b - a) * eased;
    json!({
        "cameraMode": "fps",
        "cameraAttached": false,
        "cameraPosition": {
            "x": at(m.from.0, m.to.0),
            "y": at(m.from.1, m.to.1),
            "z": at(m.from.2, m.to.2),
        },
        "cameraRotation": { "x": m.rotation.0, "y": m.rotation.1, "z": 0.0 },
    })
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
    fn the_blue_spawn_move_glides_from_start_to_end() {
        let m = camera_move("blue_spawn").unwrap();
        let start = camera_move_at(&m, 0.0);
        assert_eq!(start["cameraMode"], "fps");
        assert_eq!(
            start["cameraPosition"],
            json!({ "x": 1398.0, "y": 842.0, "z": 1729.0 })
        );
        assert_eq!(
            start["cameraRotation"],
            json!({ "x": 215.0, "y": 15.0, "z": 0.0 })
        );
        let end = camera_move_at(&m, 1.0);
        assert_eq!(
            end["cameraPosition"],
            json!({ "x": 2845.0, "y": 1532.0, "z": 3700.0 })
        );
        let half = camera_move_at(&m, 0.5);
        assert_eq!(half["cameraPosition"]["y"], 1187.0);
        assert!(camera_move("red_spawn").is_none());
        assert_eq!(default_camera(NORMAL_FOV)["cameraMode"], "top");
        assert_eq!(default_camera(WIDE_FOV)["depthOfFieldMid"], 2000.0);
    }

    #[test]
    fn the_dragon_pit_orbit_goes_round_it_looking_at_it() {
        let o = camera_orbit("dragon_pit").unwrap();
        assert!(camera_orbit("blue_spawn").is_none());
        // It starts and ends still, and goes evenly in the middle.
        let secs = o.secs;
        assert_eq!(orbit_progress(0.0, secs), 0.0);
        assert!((orbit_progress(secs, secs) - 1.0).abs() < 1e-9);
        assert!((orbit_progress(secs / 2.0, secs) - 0.5).abs() < 1e-9);
        let step = |t: f64| orbit_progress(t + 0.01, secs) - orbit_progress(t, secs);
        assert!(step(0.0) < step(1.0) && step(1.0) < step(3.0));
        assert!((step(4.0) - step(9.0)).abs() < 1e-9);
        // From below the pit facing up the map, then from its left facing right.
        let (p, r) = orbit_at(&o, 0.0);
        assert_eq!(p, json!({ "x": 9866.0, "y": 1530.0, "z": 4414.0 - 2100.0 }));
        assert_eq!(r["x"], 0.0);
        let down = r["y"].as_f64().unwrap();
        assert!((down - 37.3).abs() < 0.1, "{down}");
        let quarter = (0..=2200)
            .map(|i| i as f64 / 100.0)
            .find(|&t| orbit_progress(t, secs) >= 0.25)
            .unwrap();
        let (p, r) = orbit_at(&o, quarter);
        assert!(
            (p["x"].as_f64().unwrap() - (9866.0 - 2100.0)).abs() < 5.0,
            "{p}"
        );
        assert!((r["x"].as_f64().unwrap() - 90.0).abs() < 1.0, "{r}");
        // The facing goes on past 360 rather than back to 0.
        let (_, r) = orbit_at(&o, secs);
        assert!((r["x"].as_f64().unwrap() - 360.0).abs() < 1e-6);

        let seq = orbit_sequence(&o, 1200.0);
        let keys = seq["cameraPosition"].as_array().unwrap();
        assert_eq!(keys.len(), 45);
        assert_eq!(seq["cameraRotation"].as_array().unwrap().len(), 45);
        assert_eq!(keys[0]["time"], 1200.0);
        assert_eq!(keys[44]["time"], 1222.0);
        assert_eq!(keys[1]["blend"], "linear");
        assert_eq!(keys[0]["value"], orbit_at(&o, 0.0).0);
        let start = orbit_start(&o);
        assert_eq!(start["cameraMode"], "fps");
        assert_eq!(start["cameraAttached"], false);
        assert_eq!(start["cameraPosition"], keys[0]["value"]);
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
