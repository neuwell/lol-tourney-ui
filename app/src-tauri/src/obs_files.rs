//! The files that set up OBS: a scene collection to import, and the image and
//! the video it uses.
//!
//! OBS has no documented format for a scene collection; this writes what OBS
//! itself saves (`OBSBasic::Save`, `obs_save_source`, `scene_save` in its
//! source), leaving out what it fills in when loading. Two things to know:
//! - a scene's items are listed from the bottom up;
//! - the audio devices belong to the collection too: without them, switching
//!   to it would silence the PC's sound.

use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::obs::ObsScenes;

/// The collection's name in OBS, and its file's.
pub const COLLECTION: &str = "LOL TOURNEY UI";
const BACKGROUND: (&str, &[u8]) = (
    "replay-background.png",
    include_bytes!("../../../assets/replay-background.png"),
);
const STINGER: (&str, &[u8]) = (
    "stinger.webm",
    include_bytes!("../../../assets/stinger.webm"),
);
/// While the stinger covers the screen, ms (see `assets/make-assets.sh`).
const STINGER_POINT: u32 = 600;
/// The game's window, as OBS writes one: title, class, program.
const GAME_WINDOW: &str = "League of Legends (TM) Client:RiotWindowClass:League of Legends.exe";

const CANVAS: (u32, u32) = (1920, 1080);
/// x, y, width, height.
type Place = (u32, u32, u32, u32);
/// Inside the replay background's gold frame.
const REPLAY_FRAME: Place = (192, 150, 1536, 864);

// From OBS: top left, scaled to fit.
const ALIGN_TOP_LEFT: u32 = 5;
const BOUNDS_SCALE_INNER: u32 = 2;

/// The app's pages for OBS.
pub struct Pages {
    pub overlay: String,
    pub draft: String,
    pub replay: String,
    pub result: String,
}

/// Writes the three files in `folder` (made if needed); other files in it are
/// left alone. Gives the path of the one to import.
pub fn write(folder: &Path, scenes: &ObsScenes, pages: &Pages) -> Result<PathBuf, String> {
    std::fs::create_dir_all(folder)
        .map_err(|e| format!("保存先のフォルダーを作れません: {}: {e}", folder.display()))?;
    let background = write_file(folder, BACKGROUND.0, BACKGROUND.1)?;
    let stinger = write_file(folder, STINGER.0, STINGER.1)?;
    let collection = collection(scenes, pages, &background, &stinger);
    let json = serde_json::to_vec_pretty(&collection).map_err(|e| e.to_string())?;
    write_file(folder, &format!("{COLLECTION}.json"), &json)
}

fn write_file(folder: &Path, name: &str, content: &[u8]) -> Result<PathBuf, String> {
    let path = folder.join(name);
    // OBS may have the video open, and then it can't be written: no need to
    // if it is the same.
    if std::fs::read(&path).is_ok_and(|old| old == content) {
        return Ok(path);
    }
    std::fs::write(&path, content).map_err(|e| format!("{name} を保存できません: {e}"))?;
    Ok(path)
}

/// As OBS writes paths, on Windows too.
fn obs_path(path: &Path) -> String {
    let path = path.display().to_string();
    if cfg!(windows) {
        path.replace('\\', "/")
    } else {
        path
    }
}

/// Each screen's scene name; the usual names if two are the same or one is
/// empty (a scene can't be made twice).
fn scene_names(scenes: &ObsScenes) -> ObsScenes {
    let names = [&scenes.draft, &scenes.game, &scenes.replay, &scenes.result];
    let distinct: std::collections::HashSet<_> = names.iter().collect();
    let sources = SOURCES.iter().any(|s| names.iter().any(|n| n == s));
    if distinct.len() < names.len() || names.iter().any(|n| n.trim().is_empty()) || sources {
        ObsScenes::default()
    } else {
        scenes.clone()
    }
}

const GAME: &str = "ゲーム画面";
const OVERLAY: &str = "オーバーレイ（試合中）";
const DRAFT: &str = "バンピック画面";
const REPLAY_BACKGROUND: &str = "リプレイの背景";
const REPLAY: &str = "リプレイ画面";
const RESULT: &str = "リザルト画面";
/// Scenes and sources share their names in OBS: none may be used twice.
const SOURCES: [&str; 6] = [GAME, OVERLAY, DRAFT, REPLAY_BACKGROUND, REPLAY, RESULT];

fn collection(scenes: &ObsScenes, pages: &Pages, background: &Path, stinger: &Path) -> Value {
    let scenes = scene_names(scenes);
    let full = (0, 0, CANVAS.0, CANVAS.1);
    json!({
        "name": COLLECTION,
        // Positions follow the canvas from version 2 on.
        "version": 2,
        "current_scene": scenes.draft,
        "current_program_scene": scenes.draft,
        "scene_order": [
            { "name": scenes.draft },
            { "name": scenes.game },
            { "name": scenes.replay },
            { "name": scenes.result },
        ],
        "DesktopAudioDevice1": source(
            "デスクトップ音声",
            "wasapi_output_capture",
            json!({ "device_id": "default" }),
        ),
        "sources": [
            source(GAME, "game_capture", json!({
                "capture_mode": "window",
                "window": GAME_WINDOW,
                // Found by the program's name.
                "priority": 2,
            })),
            browser(OVERLAY, &pages.overlay, false),
            browser(DRAFT, &pages.draft, false),
            source(REPLAY_BACKGROUND, "image_source", json!({ "file": obs_path(background) })),
            // These two play from the start each time their scene comes on.
            browser(REPLAY, &pages.replay, true),
            browser(RESULT, &pages.result, true),
            scene(&scenes.draft, &[(DRAFT, full)]),
            scene(&scenes.game, &[(GAME, full), (OVERLAY, full)]),
            scene(&scenes.replay, &[(REPLAY_BACKGROUND, full), (REPLAY, REPLAY_FRAME)]),
            scene(&scenes.result, &[(RESULT, full)]),
        ],
        "groups": [],
        "transitions": [{
            "name": "スティンガー",
            "id": "obs_stinger_transition",
            "settings": {
                "path": obs_path(stinger),
                // By time, not frames.
                "tp_type": 0,
                "transition_point": STINGER_POINT,
            },
        }],
        "current_transition": "スティンガー",
        "transition_duration": 300,
    })
}

fn source(name: &str, id: &str, settings: Value) -> Value {
    json!({ "name": name, "id": id, "versioned_id": id, "settings": settings })
}

fn browser(name: &str, url: &str, restart: bool) -> Value {
    source(
        name,
        "browser_source",
        json!({
            "url": url,
            "width": CANVAS.0,
            "height": CANVAS.1,
            // Kept running while hidden: a replay plays on to its end.
            "shutdown": false,
            "restart_when_active": restart,
        }),
    )
}

/// `items`: the sources and where each goes, from the bottom up.
fn scene(name: &str, items: &[(&str, Place)]) -> Value {
    let items: Vec<Value> = items
        .iter()
        .enumerate()
        .map(|(i, (source, (x, y, width, height)))| {
            json!({
                "name": source,
                "id": i + 1,
                "visible": true,
                // Nothing moves by a stray drag; the lock icon undoes it.
                "locked": true,
                "align": ALIGN_TOP_LEFT,
                "pos": { "x": x, "y": y },
                "scale": { "x": 1.0, "y": 1.0 },
                "bounds_type": BOUNDS_SCALE_INNER,
                "bounds_align": 0,
                "bounds": { "x": width, "y": height },
            })
        })
        .collect();
    source(
        name,
        "scene",
        json!({ "id_counter": items.len(), "custom_size": false, "items": items }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pages() -> Pages {
        let page = |p: &str| format!("http://localhost:3939/{p}");
        Pages {
            overlay: page(""),
            draft: page("draft"),
            replay: page("replay"),
            result: page("result"),
        }
    }

    fn read(path: &Path) -> Value {
        serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
    }

    fn names(array: &Value) -> Vec<&str> {
        array
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["name"].as_str().unwrap())
            .collect()
    }

    #[test]
    fn writes_a_collection_whose_parts_all_exist() {
        let folder = std::env::temp_dir().join(format!("obs-files-{}/OBS 用", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let roles = ObsScenes {
            game: "Game".to_string(),
            ..ObsScenes::default()
        };
        let path = write(&folder, &roles, &pages()).unwrap();
        assert_eq!(path, folder.join("LOL TOURNEY UI.json"));
        let c = read(&path);
        // What OBS's importer asks for.
        assert!(c["name"].is_string() && c["current_scene"].is_string());
        // The scenes have the names the app switches to.
        assert_eq!(
            names(&c["scene_order"]),
            ["バンピック", "Game", "リプレイ", "リザルト"]
        );
        let sources = names(&c["sources"]);
        let unique: std::collections::HashSet<_> = sources.iter().collect();
        assert_eq!(unique.len(), sources.len());
        for s in c["sources"].as_array().unwrap() {
            if s["id"] == "scene" {
                for item in names(&s["settings"]["items"]) {
                    assert!(sources.contains(&item), "{item}");
                }
            }
            if let Some(file) = s["settings"]["file"].as_str() {
                assert!(Path::new(file).is_file());
            }
        }
        let stinger = &c["transitions"][0];
        assert_eq!(c["current_transition"], stinger["name"]);
        assert!(Path::new(stinger["settings"]["path"].as_str().unwrap()).is_file());

        // Again, over the same files; anything else there stays.
        let other = folder.join("notes.txt");
        std::fs::write(&other, "mine").unwrap();
        write(&folder, &ObsScenes::default(), &pages()).unwrap();
        assert_eq!(read(&path)["scene_order"][1]["name"], "インゲーム");
        assert!(other.exists());
        let _ = std::fs::remove_dir_all(folder.parent().unwrap());
    }

    #[test]
    fn names_that_clash_give_way_to_the_usual_ones() {
        let clash = |game: &str| {
            scene_names(&ObsScenes {
                game: game.to_string(),
                ..ObsScenes::default()
            })
            .game
        };
        assert_eq!(clash("Game"), "Game");
        assert_eq!(clash("リプレイ"), "インゲーム");
        assert_eq!(clash(" "), "インゲーム");
        assert_eq!(clash(OVERLAY), "インゲーム");
    }
}
