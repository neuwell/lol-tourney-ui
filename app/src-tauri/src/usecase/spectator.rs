//! The spectator screen, changed through the game's Replay API
//! (`/replay/render`): which parts of the game's own interface show, the fog
//! of war, and the camera.
//!
//! - The broadcast interface ([`broadcast_ui`]): no top score bar, chat or
//!   objective timers (the overlay has its own); the bottom scoreboard and the
//!   announcements stay, since the screen reading (OCR) reads them.
//! - The clean screen: also no scoreboard, champion frames, target or
//!   callouts, only the minimap (the overlay's stats panel slides away too).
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
    /// The clean screen is on.
    pub clean: bool,
    /// The fog of war shows (each team's vision); off shows both teams'.
    pub fog: Option<bool>,
    /// The camera shot set from the Control Panel: "default" or e.g. "blue_spawn".
    pub camera: String,
    /// The usual camera sees wider (a wider field of view, like zooming out
    /// with Ctrl+Shift+Z). On by default; the broadcast setting keeps it.
    pub wide: bool,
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

/// The game's own field of view (degrees), and the wider one.
pub const NORMAL_FOV: f64 = 40.0;
pub const WIDE_FOV: f64 = 52.0;

/// The usual camera's field of view.
pub fn field_of_view(wide: bool) -> Value {
    json!({ "fieldOfView": if wide { WIDE_FOV } else { NORMAL_FOV } })
}

/// The usual spectator camera, and the interface back.
pub fn default_camera(wide: bool) -> Value {
    let mut camera = json!({
        "cameraMode": "top",
        "cameraAttached": false,
        "depthOfFieldEnabled": false,
        "interfaceAll": true,
    });
    camera["fieldOfView"] = field_of_view(wide)["fieldOfView"].clone();
    camera
}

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
        assert_eq!(default_camera(false)["cameraMode"], "top");
        assert_eq!(default_camera(true)["fieldOfView"], WIDE_FOV);
        assert_eq!(field_of_view(false)["fieldOfView"], NORMAL_FOV);
    }
}
