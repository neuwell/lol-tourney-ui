use serde::Serialize;

use crate::repository::game_events::{self, GameEvent, GameEvents};

pub struct DrakeUsecase;

#[derive(Serialize)]
pub struct NextDrakeStatus {
    pub name: String,
    pub respawn_time: f64,
}

impl DrakeUsecase {
    pub fn get_next_status() -> Result<NextDrakeStatus, String> {
        let game_events = match game_events::get_all() {
            Ok(events) => events,
            Err(e) => GameEvents::new(),
        };
        
        let next_dragon_time = get_next_dragon_spawn_time(&game_events.game_events);

        Ok(NextDrakeStatus {
            name: "UNKNOWN".to_string(),
            respawn_time: next_dragon_time,
        })
    }
}

fn get_next_dragon_spawn_time(events: &Vec<GameEvent>) -> f64 {
    let dragon_respawn_time = 300.0; // ドラゴンのリスポーン時間（5分）
    let first_dragon_spawn_time = 300.0; // 最初のドラゴンの出現時間（5分）

    // DragonKill イベントを取得
    let last_dragon_kill = events
        .iter()
        .filter(|e| e.event_name == "DragonKill")
        .max_by(|a, b| a.event_time.partial_cmp(&b.event_time).unwrap());

    match last_dragon_kill {
        Some(event) => event.event_time + dragon_respawn_time,
        None => first_dragon_spawn_time, // まだ倒されていない場合は最初のドラゴン出現時間
    }
}
