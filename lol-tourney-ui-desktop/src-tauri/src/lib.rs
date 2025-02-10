mod view;
mod usecase;
mod repository;
use log::error;

// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/
#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}

#[tauri::command]
fn events() -> repository::events::Events {
    let res = repository::events::get_all();
    match res {
        Ok(o) =>  {
            return o;
        },
        Err(e) => {
            error!("event not found: {}", e);
            return repository::events::Events::new()
        }
    };
}

#[tauri::command]
fn stats() -> repository::stats::Stats {
    let res = repository::stats::get();
    match res {
        Ok(o) =>  {
            return o;
        },
        Err(e) => {
            error!("stats not found: {}", e);
            return repository::stats::Stats::new()
        }
    };
}

#[tauri::command]
fn monsters() -> usecase::monster::Monsters {
    let res = usecase::monster::get();
    match res {
        Ok(o) =>  {
            return o;
        },
        Err(e) => {
            error!("stats not found: {}", e);
            return usecase::monster::Monsters::new()
        }
    };
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![greet, events, stats, monsters])
        .plugin(tauri_plugin_opener::init())
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
