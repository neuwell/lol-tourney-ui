use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct OldGameStatus {
    timer: i64,
}

impl OldGameStatus {
    pub fn new(timer: i64) -> Self {
        OldGameStatus {
            timer: timer
        }
    }
}
