//! Each team's inhibitors and nexus turrets: standing or destroyed, and when
//! a destroyed one comes back.

use serde::Serialize;

use super::side::TeamSide;
use crate::repository::game_events::GameEvent;

/// Destroyed inhibitors respawn after 5 minutes (League wiki, Inhibitor).
const INHIBITOR_RESPAWN_SECS: f64 = 300.0;
/// Nexus turrets respawn 3 minutes after being destroyed (League wiki,
/// Turret). Patch 26.01 notes say "after X seconds" without a value; adjust
/// here if it turns out different.
const NEXUS_TURRET_RESPAWN_SECS: f64 = 180.0;

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Structure {
    pub destroyed: bool,
    /// Game time at which it comes back, while destroyed.
    pub respawn_time: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct TeamBase {
    /// Top, mid, bot.
    pub inhibitors: [Structure; 3],
    /// The two turrets in front of the nexus.
    pub nexus_turrets: [Structure; 2],
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Bases {
    pub blue: TeamBase,
    pub red: TeamBase,
}

impl Bases {
    fn team_mut(&mut self, side: TeamSide) -> &mut TeamBase {
        match side {
            TeamSide::Blue => &mut self.blue,
            TeamSide::Red => &mut self.red,
        }
    }
}

/// `T1` structures belong to blue (ORDER), `T2` to red (CHAOS).
fn owner(name: &str) -> Option<TeamSide> {
    if name.contains("_T1_") {
        Some(TeamSide::Blue)
    } else if name.contains("_T2_") {
        Some(TeamSide::Red)
    } else {
        None
    }
}

/// `Barracks_T1_L1` -> (blue, 0): lanes L (top), C (mid), R (bot).
fn inhibitor(name: &str) -> Option<(TeamSide, usize)> {
    let lane = match name.rsplit('_').next()? {
        "L1" => 0,
        "C1" => 1,
        "R1" => 2,
        _ => return None,
    };
    Some((owner(name)?, lane))
}

/// `Turret_T1_C_01_A` / `Turret_T1_C_02_A` are the nexus turrets.
fn nexus_turret(name: &str) -> Option<(TeamSide, usize)> {
    let index = if name.contains("_C_01_") {
        0
    } else if name.contains("_C_02_") {
        1
    } else {
        return None;
    };
    Some((owner(name)?, index))
}

fn mark(slot: &mut Structure, killed_at: f64, respawn_secs: f64, now: f64) {
    let back = killed_at + respawn_secs;
    *slot = if now < back {
        Structure {
            destroyed: true,
            respawn_time: Some(back),
        }
    } else {
        Structure::default()
    };
}

pub fn compute(events: &[GameEvent], now: f64) -> Bases {
    let mut bases = Bases::default();
    let mut events: Vec<&GameEvent> = events.iter().collect();
    events.sort_by(|a, b| a.event_time.total_cmp(&b.event_time));
    for e in events {
        match e.event_name.as_str() {
            "InhibKilled" => {
                if let Some((side, lane)) = e.inhib_killed.as_deref().and_then(inhibitor) {
                    let slot = &mut bases.team_mut(side).inhibitors[lane];
                    mark(slot, e.event_time, INHIBITOR_RESPAWN_SECS, now);
                }
            }
            "TurretKilled" => {
                if let Some((side, i)) = e.turret_killed.as_deref().and_then(nexus_turret) {
                    let slot = &mut bases.team_mut(side).nexus_turrets[i];
                    mark(slot, e.event_time, NEXUS_TURRET_RESPAWN_SECS, now);
                }
            }
            _ => {}
        }
    }
    bases
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::usecase::test_util::event;

    fn inhib(time: f64, name: &str) -> GameEvent {
        GameEvent {
            inhib_killed: Some(name.to_string()),
            ..event("InhibKilled", time)
        }
    }

    fn turret(time: f64, name: &str) -> GameEvent {
        GameEvent {
            turret_killed: Some(name.to_string()),
            ..event("TurretKilled", time)
        }
    }

    #[test]
    fn inhibitors_are_down_for_five_minutes() {
        let events = [
            inhib(1700.0, "Barracks_T2_C1"),
            inhib(100.0, "Barracks_T1_R1"),
        ];
        let b = compute(&events, 1800.0);
        assert_eq!(
            b.red.inhibitors[1],
            Structure {
                destroyed: true,
                respawn_time: Some(2000.0)
            }
        );
        assert!(!b.red.inhibitors[0].destroyed);
        // Blue's bot inhibitor came back long ago.
        assert!(!b.blue.inhibitors[2].destroyed);
        assert!(!compute(&events, 2000.0).red.inhibitors[1].destroyed);
    }

    #[test]
    fn nexus_turrets_are_down_for_three_minutes() {
        let events = [
            turret(1760.0, "Turret_T2_C_01_A"),
            turret(1500.0, "Turret_T2_C_05_A"), // a mid lane turret, not the nexus
        ];
        let b = compute(&events, 1800.0);
        assert_eq!(b.red.nexus_turrets[0].respawn_time, Some(1940.0));
        assert!(!b.red.nexus_turrets[1].destroyed);
        assert!(!compute(&events, 1940.0).red.nexus_turrets[0].destroyed);
    }

    #[test]
    fn a_later_kill_restarts_the_timer() {
        let events = [
            inhib(1000.0, "Barracks_T1_L1"),
            inhib(1400.0, "Barracks_T1_L1"),
        ];
        assert_eq!(
            compute(&events, 1450.0).blue.inhibitors[0].respawn_time,
            Some(1700.0)
        );
    }
}
