//! Voidgrub and Rift Herald takes. The game client reports neither, so they
//! come from the announcement banner (OCR).

use super::side::TeamSide;

/// One banner ("Blue team has slain the Voidgrubs!") is shown for the whole
/// camp of three, so it credits that team with all three. (A split camp would
/// be miscounted; the banner doesn't say.)
const GRUBS_PER_BANNER: u32 = 3;
/// Voidgrubs per game.
const GRUBS_PER_GAME: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CampTake {
    pub side: TeamSide,
    pub time: f64,
}

fn count(takes: &[CampTake], side: TeamSide) -> u32 {
    takes.iter().filter(|t| t.side == side).count() as u32
}

/// Voidgrubs per team as (blue, red), or `None` while no banner has been read.
pub fn grubs(takes: &[CampTake]) -> Option<(u32, u32)> {
    if takes.is_empty() {
        return None;
    }
    let of = |side| (count(takes, side) * GRUBS_PER_BANNER).min(GRUBS_PER_GAME);
    Some((of(TeamSide::Blue), of(TeamSide::Red)))
}

/// Rift Heralds per team as (blue, red), or `None` while none has been read.
pub fn heralds(takes: &[CampTake]) -> Option<(u32, u32)> {
    (!takes.is_empty()).then(|| (count(takes, TeamSide::Blue), count(takes, TeamSide::Red)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn take(side: TeamSide) -> CampTake {
        CampTake { side, time: 0.0 }
    }

    #[test]
    fn a_grub_banner_credits_the_whole_camp() {
        assert_eq!(grubs(&[]), None);
        assert_eq!(grubs(&[take(TeamSide::Blue)]), Some((3, 0)));
        assert_eq!(
            grubs(&[take(TeamSide::Blue), take(TeamSide::Blue)]),
            Some((3, 0))
        );
    }

    #[test]
    fn heralds_are_counted_per_team() {
        assert_eq!(heralds(&[]), None);
        assert_eq!(heralds(&[take(TeamSide::Red)]), Some((0, 1)));
    }
}
