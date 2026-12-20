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
//!   gradually by the caller ([`eased_fov`]); or free, left to whoever
//!   spectates ([`changed_by_hand`] switches to it).

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use super::champions::RAW_PREFIX;
use crate::repository::players::Player;

/// What `selectionName` calls a champion. No documentation says, so it is a
/// choice in the Control Panel, also set by what the game itself reports when
/// a champion is clicked there ([`name_kind`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub enum NameKind {
    /// The player's name, without the tag.
    #[default]
    Player,
    /// `Name#TAG`.
    RiotId,
    /// The champion's name in the client's language.
    Champion,
    /// The champion's internal name (`MonkeyKing`).
    Internal,
}

impl NameKind {
    const ALL: [Self; 4] = [Self::Player, Self::RiotId, Self::Champion, Self::Internal];

    /// The player's name of this kind; `None` when the game doesn't give it.
    pub fn of(self, p: &Player) -> Option<&str> {
        let name = match self {
            Self::Player if !p.riot_id_game_name.is_empty() => &p.riot_id_game_name,
            Self::Player => &p.summoner_name,
            Self::RiotId => &p.riot_id,
            Self::Champion => &p.champion_name,
            Self::Internal => p.raw_champion_name.strip_prefix(RAW_PREFIX)?,
        };
        (!name.is_empty()).then_some(name)
    }
}

/// The kind of name `selection` is, if it is one of the players.
pub fn name_kind(selection: &str, players: &[Player]) -> Option<NameKind> {
    NameKind::ALL
        .into_iter()
        .find(|kind| players.iter().any(|p| kind.of(p) == Some(selection)))
}

/// Selects a champion, so the game shows its status at the bottom left,
/// without the camera following it. An empty name selects nothing.
pub fn select(name: &str) -> Value {
    json!({ "selectionName": name, "cameraAttached": false })
}

/// The same as a sequence (`/replay/sequence`): the game itself keeps the
/// champion selected, whatever its auto camera does, through a whole game.
pub fn hold(name: &str) -> Value {
    let key = |time: u32| json!({ "time": time, "blend": "snap", "value": name });
    json!({ "selectionName": [key(0), key(LONGEST_GAME)] })
}

/// Longer than any game (seconds).
const LONGEST_GAME: u32 = 7200;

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
    /// Show the champions' status (the game's own, bottom left) in turn. The
    /// overlay's detail card makes way for it.
    pub cycle_status: bool,
    /// What the champions are called when selecting them.
    pub name_kind: NameKind,
    /// The name last sent to select a champion.
    pub selection_sent: Option<String>,
    /// What the game says is selected, as last read (empty: nothing).
    pub selection: Option<String>,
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
pub const ZOOM_SECS: f64 = 5.0;
/// In how many equal stages: one a second.
const ZOOM_STAGES: f64 = 5.0;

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

/// The field of view `t` (0 to 1) of the way from `from` to `to`: a little
/// each second ([`ZOOM_STAGES`]), each of those starting and ending gently,
/// which is easier on the eyes than one long sweep.
pub fn eased_fov(from: f64, to: f64, t: f64) -> f64 {
    let at = t.clamp(0.0, 1.0) * ZOOM_STAGES;
    let done = at.floor();
    let t = at - done;
    let eased = t * t * (3.0 - 2.0 * t);
    from + (to - from) * (done + eased) / ZOOM_STAGES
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
    fn a_selection_tells_what_names_the_game_uses() {
        let players = [Player {
            champion_name: "ウーコン".to_string(),
            raw_champion_name: "game_character_displayname_MonkeyKing".to_string(),
            riot_id: "Faker#KR1".to_string(),
            riot_id_game_name: "Faker".to_string(),
            ..Player::default()
        }];
        for (name, kind) in [
            ("Faker", NameKind::Player),
            ("Faker#KR1", NameKind::RiotId),
            ("ウーコン", NameKind::Champion),
            ("MonkeyKing", NameKind::Internal),
        ] {
            assert_eq!(name_kind(name, &players), Some(kind));
            assert_eq!(kind.of(&players[0]), Some(name));
        }
        // Nothing, or a minion or turret.
        assert_eq!(name_kind("", &players), None);
        assert_eq!(name_kind("Turret_T1_C_01", &players), None);
        // Unnamed (a bot): no name to send.
        assert_eq!(NameKind::RiotId.of(&Player::default()), None);
    }

    #[test]
    fn only_what_differs_is_sent() {
        let current = json!({ "interfaceChat": false, "interfaceScore": true, "fogOfWar": true });
        let want = json!({ "interfaceChat": false, "interfaceScore": false });
        let diff = differences(&current, &want);
        assert_eq!(Value::Object(diff), json!({ "interfaceScore": false }));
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
        // One stage a second: 4 degrees of the 20 after each.
        for second in 0..=5 {
            let fov = eased_fov(50.0, 30.0, f64::from(second) / ZOOM_SECS);
            assert!((fov - (50.0 - 4.0 * f64::from(second))).abs() < 1e-9);
        }
        // Slow at the start and the end of a stage.
        assert!(eased_fov(50.0, 30.0, 0.02) > 49.8);
        assert!(eased_fov(50.0, 30.0, 0.18) < 46.2);
    }
}
