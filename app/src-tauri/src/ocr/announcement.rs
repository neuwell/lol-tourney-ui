//! Turning the text of the centre-screen announcement banner (read by OCR)
//! into "which team took which objective".
//!
//! Each language has a fixed set of phrases. OCR output is noisy (a misread
//! letter, stray characters from the icons beside the text), so the phrase
//! is found by the smallest edit distance against any part of the text,
//! within a tolerance.

use serde::{Deserialize, Serialize};

use crate::usecase::side::TeamSide;

/// Client language of the game, which decides the announcement wording.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub enum Language {
    #[default]
    English,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "element")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub enum Objective {
    Voidgrubs,
    RiftHerald,
    Baron,
    Elder,
    /// An elemental drake: `Infernal`, `Ocean`, `Mountain`, `Cloud`,
    /// `Hextech` or `Chemtech` (the names mapTerrain uses).
    Dragon(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Announcement {
    pub side: TeamSide,
    pub objective: Objective,
}

const ELEMENTS: [&str; 6] = [
    "Infernal", "Ocean", "Mountain", "Cloud", "Hextech", "Chemtech",
];

/// Every phrase of a language with what it means.
fn phrases(language: Language) -> Vec<(String, Announcement)> {
    match language {
        Language::English => {
            let mut out = Vec::new();
            for (side, team) in [(TeamSide::Blue, "Blue"), (TeamSide::Red, "Red")] {
                let mut add = |text: String, objective: Objective| {
                    out.push((text, Announcement { side, objective }));
                };
                add(
                    format!("{team} team has slain the Voidgrubs!"),
                    Objective::Voidgrubs,
                );
                add(
                    format!("{team} team has defeated the Rift Herald!"),
                    Objective::RiftHerald,
                );
                add(
                    format!("{team} team has slain Baron Nashor!"),
                    Objective::Baron,
                );
                add(
                    format!("{team} team has slain the Elder Dragon!"),
                    Objective::Elder,
                );
                for element in ELEMENTS {
                    add(
                        format!("{team} team has slain the {element} Drake!"),
                        Objective::Dragon(element.to_string()),
                    );
                }
            }
            out
        }
    }
}

/// Lowercase letters and digits only (spaces and punctuation are where OCR
/// is least reliable, and they carry no meaning here).
fn normalise(text: &str) -> Vec<char> {
    text.chars()
        .flat_map(char::to_lowercase)
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// Edit distance between `pattern` and the best-matching substring of `text`.
fn substring_distance(pattern: &[char], text: &[char]) -> usize {
    // Sellers' algorithm: free start and end positions in `text`.
    let mut prev = vec![0usize; text.len() + 1];
    for (i, p) in pattern.iter().enumerate() {
        let mut cur = vec![i + 1; text.len() + 1];
        for (j, t) in text.iter().enumerate() {
            let substitute = prev[j] + usize::from(p != t);
            cur[j + 1] = substitute.min(prev[j + 1] + 1).min(cur[j] + 1);
        }
        prev = cur;
    }
    prev.into_iter().min().unwrap_or(pattern.len())
}

/// Allowed misreads: about one in eight characters, at least two.
fn tolerance(len: usize) -> usize {
    (len / 8).max(2)
}

/// The announcement in `text`, if it contains one of the language's phrases.
pub fn parse(text: &str, language: Language) -> Option<Announcement> {
    let text = normalise(text);
    if text.is_empty() {
        return None;
    }
    phrases(language)
        .into_iter()
        .map(|(phrase, meaning)| {
            let phrase = normalise(&phrase);
            let distance = substring_distance(&phrase, &text);
            (distance, phrase.len(), meaning)
        })
        .filter(|(distance, len, _)| *distance <= tolerance(*len))
        // Closest first; on a tie prefer the longer phrase (more specific).
        .min_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)))
        .map(|(_, _, meaning)| meaning)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(text: &str) -> Option<(TeamSide, Objective)> {
        parse(text, Language::English).map(|a| (a.side, a.objective))
    }

    #[test]
    fn reads_the_five_banners_from_the_samples() {
        use Objective::*;
        use TeamSide::*;
        assert_eq!(
            parsed("Blue team has slain the Voidgrubs!"),
            Some((Blue, Voidgrubs))
        );
        assert_eq!(
            parsed("Red team has slain the Hextech Drake!"),
            Some((Red, Dragon("Hextech".into())))
        );
        assert_eq!(
            parsed("Red team has defeated the Rift Herald!"),
            Some((Red, RiftHerald))
        );
        assert_eq!(
            parsed("Red team has slain Baron Nashor!"),
            Some((Red, Baron))
        );
        assert_eq!(
            parsed("Red team has slain the Elder Dragon!"),
            Some((Red, Elder))
        );
    }

    #[test]
    fn tolerates_typical_ocr_noise() {
        use Objective::*;
        use TeamSide::*;
        // Misread letters, lost spaces/punctuation, junk from the icons either side.
        assert_eq!(
            parsed("@) Red tearn has slain the Hextech Drake! ©"),
            Some((Red, Dragon("Hextech".into())))
        );
        assert_eq!(
            parsed("Blueteamhas slain the Voidgrubs"),
            Some((Blue, Voidgrubs))
        );
        assert_eq!(
            parsed("Red team has s1ain Baron Nash0r!"),
            Some((Red, Baron))
        );
        assert_eq!(
            parsed("Red team has slain the Cloud Drakel"),
            Some((Red, Dragon("Cloud".into())))
        );
    }

    #[test]
    fn tells_similar_phrases_apart() {
        use Objective::*;
        use TeamSide::*;
        assert_eq!(
            parsed("Blue team has slain the Ocean Drake!"),
            Some((Blue, Dragon("Ocean".into())))
        );
        assert_eq!(
            parsed("Blue team has slain the Infernal Drake!"),
            Some((Blue, Dragon("Infernal".into())))
        );
        assert_eq!(
            parsed("Red team has slain the Elder Dragon!"),
            Some((Red, Elder))
        );
    }

    #[test]
    fn ignores_other_text() {
        assert_eq!(parsed(""), None);
        assert_eq!(parsed("Ambessa has slain an enemy!"), None);
        assert_eq!(parsed("An ally has been slain!"), None);
        assert_eq!(parsed("Red team has destroyed a turret!"), None);
    }
}
