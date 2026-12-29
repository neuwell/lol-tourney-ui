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
//! - Camera shots: a look at where the river comes into the dragon pit or
//!   the Baron pit, 60° round ([`DRAGON_PIT`], [`BARON_PIT`]), played by the game itself
//!   from keyframes (`/replay/sequence`, [`orbit_sequence`]) so it moves
//!   smoothly.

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
    /// The camera shot set from the Control Panel: "default", "dragon_pit" or
    /// "baron_pit".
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

/// The camera going round a point, looking at it from above at the same
/// height and distance. Positions are game units (x and z across the map,
/// y up). The way it faces is degrees: 0 faces +z (up the map), 90 +x (to
/// the right), as with a pick's camera.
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
    /// How far round it goes, degrees (more than 0: clockwise seen from
    /// above; less than 0: anticlockwise).
    pub sweep: f64,
    /// How long it takes.
    pub secs: f64,
    /// Whom the camera goes back to after it, with nobody picked: the
    /// laners near the pit, by their place in lane order (0 top to 4
    /// support), after the junglers ([`return_to`]).
    pub near: [usize; 4],
}

/// The dragon pit, seen where the river comes into it: 60° round from the
/// lower left, anticlockwise, in 6 s, ending facing up the map as the usual
/// camera does. The point it looks at is 750 from the pit's middle (where
/// the dragons spawn in Riot's match data) towards the middle of the map.
/// A little further out than 2100 and 1600 (tried on the real game), at the
/// same angle.
pub const DRAGON_PIT: Orbit = Orbit {
    center: (9388.0, -70.0, 4992.0),
    radius: 2400.0,
    height: 1830.0,
    from_facing: 60.0,
    sweep: -60.0,
    secs: 6.0,
    // Mid, then the bot lane, then top.
    near: [2, 3, 4, 0],
};

/// The Baron pit, the same: where the river comes into it (750 from the
/// pit's middle towards the middle of the map), 60° anticlockwise from the
/// lower left in 6 s.
pub const BARON_PIT: Orbit = Orbit {
    center: (5468.0, -70.0, 9879.0),
    // Mid, then top, then the bot lane.
    near: [2, 0, 4, 3],
    ..DRAGON_PIT
};

/// A keyframe this often: the game goes straight from one to the next, so
/// many make the round a circle (11° each at full speed, about 10 units off
/// the circle in between) and the start and the end gentle.
pub const ORBIT_KEY_SECS: f64 = 0.25;
/// Speeding up at the start and slowing down at the end take this long.
pub const ORBIT_EASE_SECS: f64 = 2.0;

/// The camera's orbits by name: `None` for any other shot.
pub fn camera_orbit(name: &str) -> Option<Orbit> {
    match name {
        "dragon_pit" => Some(DRAGON_PIT),
        "baron_pit" => Some(BARON_PIT),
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

/// Whom the camera goes back to after an orbit, with nobody picked, so it
/// is on someone at once rather than wherever it was left until the game's
/// auto camera takes over: the jungler of the team ahead (`ahead`, its lane
/// order), else the other's; else a laner near the pit ([`Orbit::near`]),
/// the team ahead's first. Never one who is dead. `None` when all are.
pub fn return_to<'a>(o: &Orbit, ahead: &[&'a Player], behind: &[&'a Player]) -> Option<&'a Player> {
    let alive = |team: &[&'a Player], lane: usize| team.get(lane).copied().filter(|p| !p.is_dead);
    const JUNGLE: usize = 1;
    std::iter::once(JUNGLE)
        .chain(o.near)
        .flat_map(|lane| [alive(ahead, lane), alive(behind, lane)])
        .flatten()
        .find(|p| selection_name(p).is_some())
}

/// The usual camera on `name`, following them from above, at the field of
/// view `fov`.
pub fn follow_from_above(name: &str, fov: f64) -> Value {
    let mut camera = default_camera(fov);
    camera["selectionName"] = json!(name);
    camera["cameraAttached"] = json!(true);
    camera["selectionOffset"] = json!({ "x": 0.0, "y": 0.0, "z": 0.0 });
    camera
}

/// The free camera where the orbit starts, at the field of view `fov`,
/// sent just before its keyframes.
pub fn orbit_start(o: &Orbit, fov: f64) -> Value {
    let (position, rotation) = orbit_at(o, 0.0);
    json!({
        "cameraMode": "fps",
        "cameraAttached": false,
        "cameraPosition": position,
        "cameraRotation": rotation,
        "fieldOfView": fov,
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
    fn orbits_start_and_end_still_and_go_evenly_in_between() {
        let secs = 6.0;
        assert_eq!(orbit_progress(0.0, secs), 0.0);
        assert!((orbit_progress(secs, secs) - 1.0).abs() < 1e-9);
        assert!((orbit_progress(secs / 2.0, secs) - 0.5).abs() < 1e-9);
        let step = |t: f64| orbit_progress(t + 0.01, secs) - orbit_progress(t, secs);
        assert!(step(0.0) < step(1.0) && step(1.0) < step(2.0));
        assert!((step(2.0) - step(3.5)).abs() < 1e-9);
        assert!(step(5.0) < step(3.0));
    }

    #[test]
    fn the_camera_faces_the_pit_from_where_it_is() {
        let o = Orbit {
            center: (1000.0, 0.0, 2000.0),
            radius: 2100.0,
            height: 1600.0,
            from_facing: 0.0,
            sweep: 360.0,
            secs: 22.0,
            near: [2, 3, 4, 0],
        };
        // Facing 0 (up the map): below the point.
        let (p, r) = orbit_at(&o, 0.0);
        assert_eq!(p, json!({ "x": 1000.0, "y": 1600.0, "z": 2000.0 - 2100.0 }));
        assert_eq!(r["x"], 0.0);
        let down = r["y"].as_f64().unwrap();
        assert!((down - 37.3).abs() < 0.1, "{down}");
        // Facing 90 (right): left of it.
        let o90 = Orbit {
            from_facing: 90.0,
            sweep: 0.0,
            ..o
        };
        let (p, r) = orbit_at(&o90, 0.0);
        assert!(
            (p["x"].as_f64().unwrap() - (1000.0 - 2100.0)).abs() < 1e-6,
            "{p}"
        );
        assert!((p["z"].as_f64().unwrap() - 2000.0).abs() < 1e-6, "{p}");
        assert_eq!(r["x"], 90.0);
        // The facing goes on past 360 rather than back to 0.
        let (_, r) = orbit_at(&o, o.secs);
        assert!((r["x"].as_f64().unwrap() - 360.0).abs() < 1e-6);
    }

    #[test]
    fn each_pit_is_seen_where_the_river_comes_in_from_the_lower_left() {
        assert!(camera_orbit("blue_spawn").is_none());
        // The middle of the map, on the river (x, z), and where the dragons
        // and Baron spawn.
        const MAP_MIDDLE: (f64, f64) = (7400.0, 7400.0);
        for (name, pit) in [
            ("dragon_pit", (9866.0, 4414.0)),
            ("baron_pit", (5007.0, 10471.0)),
        ] {
            let o = camera_orbit(name).unwrap();
            assert_eq!((o.sweep, o.secs), (-60.0, 6.0), "{name}");
            // It looks 750 from the pit's middle towards the river.
            let (dx, dz) = (o.center.0 - pit.0, o.center.2 - pit.1);
            assert!(((dx * dx + dz * dz).sqrt() - 750.0).abs() < 2.0, "{name}");
            let (mx, mz) = (MAP_MIDDLE.0 - pit.0, MAP_MIDDLE.1 - pit.1);
            let cos =
                (dx * mx + dz * mz) / ((dx * dx + dz * dz).sqrt() * (mx * mx + mz * mz).sqrt());
            assert!(cos > 0.9999, "{name}: {cos}");
            // From the lower left (left of and below the point, facing up
            // and right), round anticlockwise to below it, facing up.
            let (p, r) = orbit_at(&o, 0.0);
            assert!(p["x"].as_f64().unwrap() < o.center.0 && p["z"].as_f64().unwrap() < o.center.2);
            assert_eq!(r["x"], 60.0);
            let (p, r) = orbit_at(&o, o.secs);
            assert!(
                (p["x"].as_f64().unwrap() - o.center.0).abs() < 1e-6,
                "{name}: {p}"
            );
            assert!(p["z"].as_f64().unwrap() < o.center.2);
            assert!(r["x"].as_f64().unwrap().abs() < 1e-9, "{name}: {r}");
            // About as steep as before, a little further out.
            let down = r["y"].as_f64().unwrap();
            assert!((down - 37.3).abs() < 0.1, "{name}: {down}");
        }
    }

    #[test]
    fn after_an_orbit_the_camera_goes_to_the_jungler_ahead_or_someone_near() {
        let player = |name: &str, dead: bool| Player {
            riot_id_game_name: name.to_string(),
            is_dead: dead,
            ..Default::default()
        };
        let lanes = |team: &str, dead: &[usize]| -> Vec<Player> {
            ["top", "jg", "mid", "bot", "sup"]
                .iter()
                .enumerate()
                .map(|(i, l)| player(&format!("{team}-{l}"), dead.contains(&i)))
                .collect()
        };
        let pick = |o: &Orbit, a: &[Player], b: &[Player]| {
            let (a, b): (Vec<_>, Vec<_>) = (a.iter().collect(), b.iter().collect());
            return_to(o, &a, &b).map(|p| p.riot_id_game_name.clone())
        };
        let (dragon, baron) = (DRAGON_PIT, BARON_PIT);
        let name = |s: &str| Some(s.to_string());
        assert_eq!(
            pick(&dragon, &lanes("a", &[]), &lanes("b", &[])),
            name("a-jg")
        );
        assert_eq!(
            pick(&dragon, &lanes("a", &[1]), &lanes("b", &[])),
            name("b-jg")
        );
        // Both junglers dead: mid, then the bot lane at the dragon, top at Baron.
        assert_eq!(
            pick(&dragon, &lanes("a", &[1]), &lanes("b", &[1])),
            name("a-mid")
        );
        assert_eq!(
            pick(&dragon, &lanes("a", &[1, 2]), &lanes("b", &[1, 2])),
            name("a-bot")
        );
        assert_eq!(
            pick(&baron, &lanes("a", &[1, 2]), &lanes("b", &[1, 2])),
            name("a-top")
        );
        assert_eq!(
            pick(&dragon, &lanes("a", &[1, 2, 3]), &lanes("b", &[1])),
            name("b-mid")
        );
        assert_eq!(
            pick(
                &dragon,
                &lanes("a", &[0, 1, 2, 3, 4]),
                &lanes("b", &[0, 1, 2, 3, 4])
            ),
            None
        );
        // Short teams (players still coming in) don't matter.
        assert_eq!(pick(&dragon, &[], &lanes("b", &[1])), name("b-mid"));

        let camera = follow_from_above("a-jg", 50.0);
        assert_eq!(camera["cameraMode"], "top");
        assert_eq!(camera["cameraAttached"], true);
        assert_eq!(camera["selectionName"], "a-jg");
        assert_eq!(camera["fieldOfView"], 50.0);
    }

    #[test]
    fn orbits_go_to_the_game_as_keyframes() {
        let o = camera_orbit("dragon_pit").unwrap();
        let seq = orbit_sequence(&o, 1200.0);
        let keys = seq["cameraPosition"].as_array().unwrap();
        assert_eq!(keys.len(), 25);
        assert_eq!(seq["cameraRotation"].as_array().unwrap().len(), 25);
        assert_eq!(keys[0]["time"], 1200.0);
        assert_eq!(keys[24]["time"], 1206.0);
        assert_eq!(keys[1]["blend"], "linear");
        assert_eq!(keys[0]["value"], orbit_at(&o, 0.0).0);
        let start = orbit_start(&o, 50.0);
        assert_eq!(start["fieldOfView"], 50.0);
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
