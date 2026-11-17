use serde::Serialize;

use super::barons::Barons;

/// Voidgrubs spawn at 8:00.
const GRUB_SPAWN_TIME: f64 = 480.0;
/// The Rift Herald spawns at 15:00 and leaves at 19:45 if nobody takes it.
const HERALD_SPAWN_TIME: f64 = 900.0;
const HERALD_DESPAWN_TIME: f64 = 1185.0;
// Patch 26.1: Atakhan removed, Baron back to 20:00 (was 25:00).
const FIRST_BARON_SPAWN_TIME: f64 = 1200.0;
/// Baron comes back 6 minutes after it was taken.
const BARON_RESPAWN_TIME: f64 = 360.0;

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct NextBaronStatus {
    pub name: String,
    pub respawn_time: f64,
}

impl NextBaronStatus {
    fn new(name: &str, respawn_time: f64) -> Self {
        Self {
            name: name.to_string(),
            respawn_time,
        }
    }
}

/// What has been taken on the top side so far (from the announcement banner;
/// both stay false while OCR is off, and the timer then goes by the clock).
#[derive(Debug, Clone, Copy, Default)]
pub struct TopSideTaken {
    pub grubs: bool,
    pub herald: bool,
}

/// The next top-side objective: voidgrubs until they are taken (or the Herald
/// spawns), then the Herald until it is taken (or leaves at 19:45), then Baron.
pub fn next_status(game_time: f64, barons: &Barons, taken: TopSideTaken) -> NextBaronStatus {
    if !taken.grubs && game_time < HERALD_SPAWN_TIME {
        return NextBaronStatus::new("Grub", GRUB_SPAWN_TIME);
    }
    if !taken.herald && game_time < HERALD_DESPAWN_TIME {
        return NextBaronStatus::new("Herald", HERALD_SPAWN_TIME);
    }
    let respawn_time = match barons.takes.last() {
        Some(take) => take.time + BARON_RESPAWN_TIME,
        None => FIRST_BARON_SPAWN_TIME,
    };
    NextBaronStatus::new("Baron", respawn_time)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::usecase::barons::BaronTake;
    use crate::usecase::dragons::DragonSource;
    use crate::usecase::side::TeamSide;

    fn barons(takes: &[f64]) -> Barons {
        Barons {
            takes: takes
                .iter()
                .map(|&time| BaronTake {
                    side: TeamSide::Blue,
                    time,
                })
                .collect(),
            source: DragonSource::Manual,
        }
    }

    fn status(game_time: f64, takes: &[f64], taken: TopSideTaken) -> (String, f64) {
        let s = next_status(game_time, &barons(takes), taken);
        (s.name, s.respawn_time)
    }

    const NOTHING: TopSideTaken = TopSideTaken {
        grubs: false,
        herald: false,
    };

    #[test]
    fn by_the_clock_without_announcements() {
        // Grubs (8:00) until the Herald spawns, the Herald (15:00) until it leaves at 19:45, then Baron (20:00).
        assert_eq!(status(0.0, &[], NOTHING), ("Grub".into(), 480.0));
        assert_eq!(status(899.0, &[], NOTHING), ("Grub".into(), 480.0));
        assert_eq!(status(900.0, &[], NOTHING), ("Herald".into(), 900.0));
        assert_eq!(status(1184.0, &[], NOTHING), ("Herald".into(), 900.0));
        assert_eq!(status(1185.0, &[], NOTHING), ("Baron".into(), 1200.0));
    }

    #[test]
    fn moves_on_as_soon_as_an_objective_is_taken() {
        let grubs = TopSideTaken {
            grubs: true,
            herald: false,
        };
        assert_eq!(status(560.0, &[], grubs), ("Herald".into(), 900.0));
        let both = TopSideTaken {
            grubs: true,
            herald: true,
        };
        assert_eq!(status(960.0, &[], both), ("Baron".into(), 1200.0));
    }

    #[test]
    fn baron_respawns_6_minutes_after_last_kill() {
        assert_eq!(status(1800.0, &[1550.0], NOTHING), ("Baron".into(), 1910.0));
    }
}
