//! Champions by name, for players whose internal name the game doesn't give.
//!
//! The image keys (`Seraphine`) normally come from the player list's
//! `rawChampionName` (`game_character_displayname_Seraphine`). In a 2026-12
//! spectated game three of the ten players had it in some other shape, with
//! only the display name, in the client's language, to go by. Data Dragon's
//! champion lists turn that name into the key.

use std::collections::HashMap;

use serde::Deserialize;

use crate::repository::players::Player;

pub const RAW_PREFIX: &str = "game_character_displayname_";

/// The languages the game may be in (those the OCR reads too).
pub const LOCALES: [&str; 2] = ["ja_JP", "en_US"];

/// Data Dragon's `champion.json`, only what's needed.
#[derive(Deserialize)]
struct ChampionList {
    data: HashMap<String, Champion>,
}

#[derive(Deserialize)]
struct Champion {
    name: String,
}

/// Names (display names in every loaded language, and the keys themselves) to keys.
#[derive(Debug, Default)]
pub struct ChampionNames(HashMap<String, String>);

/// Without case, spaces or marks: `Kai'Sa` and `KaiSa` are the same.
fn plain(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

impl ChampionNames {
    /// Adds a language's `champion.json`.
    pub fn add(&mut self, json: &str) -> Result<(), serde_json::Error> {
        let list: ChampionList = serde_json::from_str(json)?;
        for (key, champion) in list.data {
            self.0.insert(plain(&champion.name), key.clone());
            self.0.insert(plain(&key), key);
        }
        Ok(())
    }

    /// The key of a player whose internal name isn't usable as it is: by the
    /// display name, else by a part of the internal name that is a champion.
    fn find(&self, p: &Player) -> Option<&String> {
        self.0.get(&plain(&p.champion_name)).or_else(|| {
            p.raw_champion_name
                .split('_')
                .find_map(|part| self.0.get(&plain(part)))
        })
    }

    /// Gives the players without a usable internal name the one they should
    /// have. Returns a line for the log about each of them.
    pub fn fill(&self, players: &mut [Player]) -> Vec<String> {
        let usable = |p: &Player| {
            p.raw_champion_name
                .strip_prefix(RAW_PREFIX)
                .is_some_and(|key| !key.is_empty())
        };
        players
            .iter_mut()
            .filter(|p| !usable(p))
            .map(|p| {
                let key = self.find(p);
                let line = format!(
                    "rawChampionName {:?}, championName {:?}: {}",
                    p.raw_champion_name,
                    p.champion_name,
                    key.map_or("unknown champion", String::as_str)
                );
                if let Some(key) = key {
                    p.raw_champion_name = format!("{RAW_PREFIX}{key}");
                }
                line
            })
            .collect()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub const JA: &str = r#"{"data":{"Seraphine":{"name":"セラフィーン"},"Aatrox":{"name":"エイトロックス"},"KSante":{"name":"カ・サンテ"}}}"#;
    const EN: &str = r#"{"data":{"Kaisa":{"name":"Kai'Sa"},"MonkeyKing":{"name":"Wukong"},"Nunu":{"name":"Nunu & Willump"}}}"#;

    fn filled(raw: &str, name: &str) -> (String, usize) {
        let mut names = ChampionNames::default();
        names.add(JA).unwrap();
        names.add(EN).unwrap();
        let mut players = [Player {
            raw_champion_name: raw.to_string(),
            champion_name: name.to_string(),
            ..Player::default()
        }];
        let lines = names.fill(&mut players).len();
        (players[0].raw_champion_name.clone(), lines)
    }

    #[test]
    fn the_display_name_gives_the_key() {
        for (name, key) in [
            ("セラフィーン", "Seraphine"),
            ("エイトロックス", "Aatrox"),
            ("カ・サンテ", "KSante"),
            ("Kai'Sa", "Kaisa"),
            ("Wukong", "MonkeyKing"),
            ("Nunu & Willump", "Nunu"),
        ] {
            for raw in ["", RAW_PREFIX, "some_other_shape"] {
                assert_eq!(filled(raw, name), (format!("{RAW_PREFIX}{key}"), 1));
            }
        }
    }

    #[test]
    fn a_champion_within_another_shape_of_internal_name_is_found() {
        let want = format!("{RAW_PREFIX}Seraphine");
        assert_eq!(filled("Character_Seraphine_Name", "???").0, want);
    }

    #[test]
    fn usable_internal_names_and_unknown_champions_are_left_alone() {
        let good = "game_character_displayname_FiddleSticks";
        assert_eq!(filled(good, "セラフィーン"), (good.to_string(), 0));
        assert_eq!(filled("", "だれか"), (String::new(), 1));
    }
}
