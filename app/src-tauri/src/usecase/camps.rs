//! Voidgrub and Rift Herald takes. The game client reports neither, so they
//! come from the announcement banner (OCR).

use super::side::TeamSide;

/// Voidgrubs per game.
pub const GRUBS_PER_GAME: u32 = 3;

/// Voidgrubs taken per team. The two add up to at most [`GRUBS_PER_GAME`].
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct GrubCounts {
    pub blue: u32,
    pub red: u32,
}

impl GrubCounts {
    pub fn of(self, side: TeamSide) -> u32 {
        match side {
            TeamSide::Blue => self.blue,
            TeamSide::Red => self.red,
        }
    }

    pub fn total(self) -> u32 {
        self.blue + self.red
    }

    /// `side` set to `count`, capped so both teams add up to at most 3.
    pub fn with(self, side: TeamSide, count: u32) -> Self {
        let count = count.min(GRUBS_PER_GAME - self.of(side.opponent()).min(GRUBS_PER_GAME));
        match side {
            TeamSide::Blue => Self {
                blue: count,
                ..self
            },
            TeamSide::Red => Self { red: count, ..self },
        }
    }

    /// A banner ("Blue team has slain the Voidgrubs!") is shown once for the
    /// camp and doesn't say how many: the team gets every grub not already
    /// counted for the other one (all three, unless some were entered by hand).
    pub fn after_banner(self, side: TeamSide) -> Self {
        self.with(side, GRUBS_PER_GAME)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CampTake {
    pub side: TeamSide,
    pub time: f64,
}

fn count(takes: &[CampTake], side: TeamSide) -> u32 {
    takes.iter().filter(|t| t.side == side).count() as u32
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

    fn counts(blue: u32, red: u32) -> GrubCounts {
        GrubCounts { blue, red }
    }

    #[test]
    fn a_grub_banner_credits_the_whole_camp() {
        let none = GrubCounts::default();
        assert_eq!(none.after_banner(TeamSide::Blue), counts(3, 0));
        // A second banner (a misread, or the other team's) never makes more than 3 in all.
        assert_eq!(
            none.after_banner(TeamSide::Blue)
                .after_banner(TeamSide::Red),
            counts(3, 0)
        );
        // Grubs entered by hand for one team stay; the banner's team gets the rest.
        assert_eq!(counts(1, 0).after_banner(TeamSide::Red), counts(1, 2));
    }

    #[test]
    fn counts_set_by_hand_add_up_to_at_most_3() {
        assert_eq!(counts(0, 0).with(TeamSide::Blue, 2), counts(2, 0));
        assert_eq!(counts(2, 0).with(TeamSide::Red, 3), counts(2, 1));
        assert_eq!(counts(2, 1).with(TeamSide::Blue, 0), counts(0, 1));
        assert_eq!(counts(0, 0).with(TeamSide::Red, 9), counts(0, 3));
    }

    #[test]
    fn heralds_are_counted_per_team() {
        assert_eq!(heralds(&[]), None);
        assert_eq!(heralds(&[take(TeamSide::Red)]), Some((0, 1)));
    }
}
