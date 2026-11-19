//! Team-wide buffs from Baron and the Elder Dragon, and when they run out.
//! (Each player loses the buff on death; the team timer ignores that.)

use serde::Serialize;

use super::barons::Barons;
use super::dragons::Dragons;
use super::side::TeamSide;

/// Hand of Baron lasts 3 minutes.
const BARON_BUFF_SECS: f64 = 180.0;
/// Aspect of the Elder Dragon lasts 2 minutes 30 seconds (to confirm per patch).
const ELDER_BUFF_SECS: f64 = 150.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Buff {
    pub side: TeamSide,
    /// Game time at which it runs out.
    pub expires_at: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Buffs {
    pub baron: Option<Buff>,
    pub elder: Option<Buff>,
}

fn active(side: TeamSide, taken_at: f64, secs: f64, now: f64) -> Option<Buff> {
    let expires_at = taken_at + secs;
    (now >= taken_at && now < expires_at).then_some(Buff { side, expires_at })
}

pub fn compute(barons: &Barons, dragons: &Dragons, now: f64) -> Buffs {
    let baron = barons
        .takes
        .last()
        .and_then(|t| active(t.side, t.time, BARON_BUFF_SECS, now));
    let elder = dragons
        .takes
        .iter()
        .rev()
        .find(|t| t.element.as_deref() == Some("Elder"))
        .and_then(|t| active(t.side, t.time, ELDER_BUFF_SECS, now));
    Buffs { baron, elder }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::usecase::barons::BaronTake;
    use crate::usecase::dragons::{DragonSource, DragonTake};

    fn barons(takes: &[(TeamSide, f64)]) -> Barons {
        Barons {
            takes: takes
                .iter()
                .map(|&(side, time)| BaronTake { side, time })
                .collect(),
            source: DragonSource::Manual,
        }
    }

    fn dragons(takes: &[(TeamSide, &str, f64)]) -> Dragons {
        Dragons {
            takes: takes
                .iter()
                .map(|&(side, element, time)| DragonTake {
                    side,
                    element: Some(element.to_string()),
                    time,
                    own: true,
                })
                .collect(),
            soul_owner: None,
            source: DragonSource::Manual,
        }
    }

    #[test]
    fn baron_buff_lasts_three_minutes() {
        let b = barons(&[(TeamSide::Blue, 1500.0)]);
        let d = dragons(&[]);
        assert_eq!(
            compute(&b, &d, 1600.0).baron,
            Some(Buff {
                side: TeamSide::Blue,
                expires_at: 1680.0
            })
        );
        assert_eq!(compute(&b, &d, 1680.0).baron, None);
    }

    #[test]
    fn elder_buff_comes_from_the_latest_elder_take() {
        let b = barons(&[]);
        let d = dragons(&[
            (TeamSide::Blue, "Mountain", 1600.0),
            (TeamSide::Red, "Elder", 2000.0),
        ]);
        assert_eq!(
            compute(&b, &d, 2100.0)
                .elder
                .map(|e| (e.side, e.expires_at)),
            Some((TeamSide::Red, 2150.0))
        );
        assert_eq!(compute(&b, &d, 2150.0).elder, None);
        assert_eq!(compute(&b, &d, 1700.0).elder, None);
    }
}
