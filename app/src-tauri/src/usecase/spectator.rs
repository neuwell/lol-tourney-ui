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

use super::side::TeamSide;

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

/// A sample cinematic shot: low over the team's base, looking back at its
/// fountain as the champions come out, the background blurred and the
/// interface hidden. Positions are game units (x and z across the map, y up);
/// the angles are degrees (yaw, then pitch down). Tune here.
pub fn spawn_shot(side: TeamSide) -> Value {
    let (position, yaw) = match side {
        TeamSide::Blue => (json!({ "x": 1900.0, "y": 420.0, "z": 1900.0 }), 225.0),
        TeamSide::Red => (json!({ "x": 12950.0, "y": 420.0, "z": 12950.0 }), 45.0),
    };
    json!({
        "cameraMode": "fps",
        "cameraAttached": false,
        "cameraPosition": position,
        "cameraRotation": { "x": yaw, "y": 12.0, "z": 0.0 },
        "fieldOfView": 55.0,
        "depthOfFieldEnabled": true,
        "depthOfFieldNear": 0.0,
        "depthOfFieldMid": 900.0,
        "depthOfFieldFar": 3500.0,
        "depthOfFieldWidth": 1200.0,
        "interfaceAll": false,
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
    fn the_spawn_shot_looks_at_each_fountain() {
        assert_eq!(spawn_shot(TeamSide::Blue)["cameraMode"], "fps");
        assert_eq!(spawn_shot(TeamSide::Red)["cameraRotation"]["x"], 45.0);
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
