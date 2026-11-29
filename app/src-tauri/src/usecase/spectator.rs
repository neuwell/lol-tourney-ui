//! The spectator screen, changed through the game's Replay API
//! (`/replay/render`): which parts of the game's own interface show, the
//! camera's field of view, and camera shots.
//!
//! - The broadcast interface ([`broadcast_ui`]): no top score bar, chat or
//!   objective timers (the overlay has its own); the bottom scoreboard and the
//!   announcements stay, since the screen reading (OCR) reads them.
//! - The clean screen: also no scoreboard, champion frames, target or
//!   callouts, only the minimap (the overlay's stats panel slides away too).
//! - The field of view: telephoto, normal or wide ([`zoom_fov`]), changed
//!   gradually by the caller ([`eased_fov`]); or free, left to whoever
//!   spectates ([`changed_by_hand`] switches to it).
//! - Camera shots: a sample cinematic shot of a team's fountain, where the
//!   champions come out at the start of the game.

use serde::Serialize;
use serde_json::{json, Map, Value};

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
/// How long a change of zoom takes.
pub const ZOOM_SECS: f64 = 2.0;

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

/// The field of view `t` (0 to 1) of the way from `from` to `to`, easing in
/// and out so the change starts and ends gently.
pub fn eased_fov(from: f64, to: f64, t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    let eased = t * t * (3.0 - 2.0 * t);
    from + (to - from) * eased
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
    fn zooms_ease_in_and_out() {
        assert_eq!(zoom_fov("tele"), Some(30.0));
        assert_eq!(zoom_fov("normal"), Some(50.0));
        assert_eq!(zoom_fov("wide"), Some(60.0));
        assert_eq!(zoom_fov("x"), None);
        assert_eq!(zoom_fov("free"), None);
        assert_eq!(eased_fov(50.0, 30.0, 0.0), 50.0);
        assert_eq!(eased_fov(50.0, 30.0, 0.5), 40.0);
        assert_eq!(eased_fov(50.0, 30.0, 1.0), 30.0);
        // Someone zoomed by hand: left alone; a new game's own 40 is not that.
        assert!(changed_by_hand(Some(45.0), 50.0));
        assert!(!changed_by_hand(Some(50.0), 50.0));
        assert!(!changed_by_hand(Some(40.0), 50.0));
        assert!(!changed_by_hand(None, 50.0));
        // Slow at the start.
        assert!(eased_fov(50.0, 60.0, 0.1) < 51.0);
    }
}
