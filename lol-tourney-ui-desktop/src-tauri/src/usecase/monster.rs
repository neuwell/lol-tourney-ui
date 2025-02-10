use std::{env, time::Duration};

use serde::{Deserialize, Serialize};

//use crate::repository::{events, stats};

trait Monster {
    fn get_name(&self) -> &str;
    fn get_next_appear(&self) -> Option<i64>;
}

#[derive(Debug, Serialize)]
struct Dragon {
    name: String,
    next_appear: Option<i64>
}

impl Monster for Dragon {
    fn get_name(&self) -> &str {
        &self.name
    }
    fn get_next_appear(&self) -> Option<i64> {
        self.next_appear
    }
}

// MonsterType Enum (複数のモンスターを扱うため)
#[derive(Debug, Serialize)]
#[serde(tag = "type")] // JSONに"Dragon"などのタグをつける
enum MonsterType {
    Dragon(Dragon),
}

// Monsters 構造体
#[derive(Debug, Serialize)]
pub struct Monsters {
    #[serde(rename(serialize = "monsters"))]
    monsters: Vec<MonsterType>,
}


impl Monsters {
    pub fn new() -> Self {
        Monsters {
            monsters: Vec::new(),
        }
    }

    pub fn add_monster(&mut self, monster: MonsterType) {
        self.monsters.push(monster);
    }
}


pub fn get() -> Result<Monsters, String> {
    // let stats = stats::get()?;
    // let events = events::get_all()?;

    let mut monsters = Monsters::new();

    // 仮のドラゴンを追加
    let dragon = Dragon {
        name: "Fire Dragon".to_string(),
        next_appear: Some(172800), // 2日後（秒）
    };

    monsters.add_monster(MonsterType::Dragon(dragon));

    Ok(monsters)
}


// fn get_time_remaining(events: &[Event], stats: &Stats) -> Option<f64> {
//     // "drake killed" の最新のイベントを探す
//     let latest_event = events
//         .iter()
//         .filter(|e| e.event_name == "drake killed")
//         .max_by(|a, b| a.event_time.partial_cmp(&b.event_time).unwrap());

//     if let Some(event) = latest_event {
//         let time_diff = stats.game_time - event.event_time;
//         let remaining = 300.0 - time_diff; // 5分(300秒)経過までの残り時間
//         Some(remaining.max(0.0)) // 0秒未満なら0にする
//     } else {
//         None // "drake killed" のイベントがなければ None を返す
//     }
// }