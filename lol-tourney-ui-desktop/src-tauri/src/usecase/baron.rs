use serde::Serialize;

use crate::repository::game_events::{self, GameEvent, GameEvents};
use crate::repository::stats;

pub struct BaronUsecase;

#[derive(Serialize)]
pub struct NextBaronStatus {
    pub name: String,
    pub respawn_time: f64,
}

impl BaronUsecase {
    pub fn get_next_status() -> Result<NextBaronStatus, String> {
        let game_stats = stats::get()?;
        let game_events = game_events::get_all()?;

        Ok(match game_stats.game_time {
            v if (0.0..360.00).contains(&v) => NextBaronStatus {
                name: "Grub".to_string(),
                respawn_time: 330.0,
            },
            v if (360.00..900.00).contains(&v) => NextBaronStatus {
                name: "Herald".to_string(),
                respawn_time: 900.0,
            },
            v if (900.00..1200.00).contains(&v) => NextBaronStatus {
                name: "Atakhan".to_string(),
                respawn_time: 1200.0,
            },
            _ => get_next_baron_spawn_time(&game_events.game_events),
        })
    }
}

fn get_next_baron_spawn_time(events: &Vec<GameEvent>) -> NextBaronStatus {
    const BARON_RESPAWN_TIME: f64 = 300.0;
    const FIRST_BARON_SPAWN_TIME: f64 = 1500.0; // 最初のドラゴンの出現時間（5分）

    // BaronKill イベントを取得
    let last_baron_kill = events
        .iter()
        .filter(|e| e.event_name == "BaronKill")
        .max_by(|a, b| a.event_time.partial_cmp(&b.event_time).unwrap());

    let respawn_time = match last_baron_kill {
        Some(event) => event.event_time + BARON_RESPAWN_TIME,
        None => FIRST_BARON_SPAWN_TIME, // まだ倒されていない場合は最初のドラゴン出現時間
    };
    println!("Next Baron Spawn Time: {}", respawn_time);

    NextBaronStatus {
        name: "Baron".to_string(),
        respawn_time: respawn_time,
    }
}
