use serde::Serialize;

use super::barons::Barons;

// Patch 26.1: Atakhan removed, Baron back to 20:00 (was 25:00).
const FIRST_BARON_SPAWN_TIME: f64 = 1200.0;
const BARON_RESPAWN_TIME: f64 = 300.0;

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

/// The next top-side objective (Grub / Herald / Baron) for the given game time.
pub fn next_status(game_time: f64, barons: &Barons) -> NextBaronStatus {
    match game_time {
        t if (0.0..360.0).contains(&t) => NextBaronStatus::new("Grub", 330.0),
        t if (360.0..900.0).contains(&t) => NextBaronStatus::new("Herald", 900.0),
        _ => {
            let respawn_time = match barons.takes.last() {
                Some(take) => take.time + BARON_RESPAWN_TIME,
                None => FIRST_BARON_SPAWN_TIME,
            };
            NextBaronStatus::new("Baron", respawn_time)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::usecase::barons::BaronTake;
    use crate::usecase::dragons::DragonSource;
    use crate::usecase::side::TeamSide;

    fn status(game_time: f64, takes: &[f64]) -> (String, f64) {
        let barons = Barons {
            takes: takes
                .iter()
                .map(|&time| BaronTake {
                    side: TeamSide::Blue,
                    time,
                })
                .collect(),
            source: DragonSource::Manual,
        };
        let s = next_status(game_time, &barons);
        (s.name, s.respawn_time)
    }

    #[test]
    fn early_game_objectives_by_time() {
        assert_eq!(status(0.0, &[]), ("Grub".into(), 330.0));
        assert_eq!(status(359.9, &[]), ("Grub".into(), 330.0));
        assert_eq!(status(360.0, &[]), ("Herald".into(), 900.0));
    }

    #[test]
    fn baron_follows_herald_at_20_minutes() {
        // No Atakhan since patch 26.1: Baron is next right after Herald spawns.
        assert_eq!(status(900.0, &[]), ("Baron".into(), 1200.0));
        assert_eq!(status(1199.0, &[]), ("Baron".into(), 1200.0));
    }

    #[test]
    fn baron_respawns_5_minutes_after_last_kill() {
        assert_eq!(status(1800.0, &[1550.0]), ("Baron".into(), 1850.0));
    }
}
