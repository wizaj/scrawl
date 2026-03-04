use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{Manager, State};

struct AppState {
    portable_dir: Option<PathBuf>,
}

fn data_dir(state: &State<Mutex<AppState>>) -> PathBuf {
    let s = state.lock().unwrap();
    if let Some(ref dir) = s.portable_dir {
        dir.clone()
    } else {
        dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(".scrawl")
    }
}

#[tauri::command]
fn read_content(state: State<Mutex<AppState>>) -> String {
    let path = data_dir(&state).join("content.txt");
    fs::read_to_string(&path).unwrap_or_default()
}

#[tauri::command]
fn write_content(state: State<Mutex<AppState>>, content: String) -> Result<(), String> {
    let dir = data_dir(&state);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    fs::write(dir.join("content.txt"), content).map_err(|e| e.to_string())
}

#[tauri::command]
fn read_settings(state: State<Mutex<AppState>>) -> serde_json::Value {
    let path = data_dir(&state).join("settings.json");
    fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| serde_json::json!({}))
}

#[tauri::command]
fn write_settings(
    state: State<Mutex<AppState>>,
    settings: serde_json::Value,
) -> Result<(), String> {
    let dir = data_dir(&state);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let s = serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?;
    fs::write(dir.join("settings.json"), s).map_err(|e| e.to_string())
}

#[tauri::command]
fn toggle_fullscreen(window: tauri::Window) -> Result<(), String> {
    let is_fullscreen = window.is_fullscreen().map_err(|e| e.to_string())?;
    window
        .set_fullscreen(!is_fullscreen)
        .map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Check for --portable flag
    let portable_dir = std::env::args().any(|a| a == "--portable").then(|| {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("scrawl-data")))
            .unwrap_or_else(|| PathBuf::from("scrawl-data"))
    });

    tauri::Builder::default()
        .manage(Mutex::new(AppState { portable_dir }))
        .setup(|app| {
            let window = app.get_webview_window("main").unwrap();
            window.show().unwrap();
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            read_content,
            write_content,
            read_settings,
            write_settings,
            toggle_fullscreen,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
