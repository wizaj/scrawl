mod storage;

use std::sync::Mutex;
use storage::{
    AppSettings, ContentLoadResult, SettingsLoadResult, StorageError, StoragePaths,
};
use tauri::{
    menu::{Menu, MenuBuilder, MenuItemBuilder, SubmenuBuilder},
    window::{Effect, EffectState, EffectsBuilder},
    Manager, State, Theme, WebviewWindow, Window, Wry,
};

struct AppState {
    paths: StoragePaths,
}

fn storage_paths(state: &State<Mutex<AppState>>) -> Result<StoragePaths, StorageError> {
    state
        .lock()
        .map(|s| s.paths.clone())
        .map_err(|_| StorageError::new("STATE_LOCK_FAILED", "Internal storage state lock failed", None))
}

#[allow(dead_code)]
fn build_macos_menu(app: &tauri::App) -> tauri::Result<Menu<Wry>> {
    let quit_item = MenuItemBuilder::with_id("quit", "Quit Scrawl")
        .accelerator("CmdOrCtrl+Q")
        .build(app)?;

    let app_menu = SubmenuBuilder::new(app, "Scrawl")
        .about(None)
        .separator()
        .hide()
        .hide_others()
        .show_all()
        .separator()
        .item(&quit_item)
        .build()?;

    let edit_menu = SubmenuBuilder::new(app, "Edit")
        .undo()
        .redo()
        .separator()
        .cut()
        .copy()
        .paste()
        .select_all()
        .build()?;

    let window_menu = SubmenuBuilder::new(app, "Window")
        .minimize()
        .fullscreen()
        .separator()
        .close_window()
        .build()?;

    MenuBuilder::new(app)
        .items(&[&app_menu, &edit_menu, &window_menu])
        .build()
}

fn apply_window_appearance(window: &Window, light_theme: bool) -> Result<(), String> {
    let theme = if light_theme { Theme::Light } else { Theme::Dark };
    window.set_theme(Some(theme)).map_err(|e| e.to_string())?;

    if cfg!(target_os = "macos") {
        let effects = EffectsBuilder::new()
            .effect(Effect::HudWindow)
            .state(EffectState::FollowsWindowActiveState)
            .build();
        window.set_effects(effects).map_err(|e| e.to_string())?;
    }

    Ok(())
}

fn apply_webview_window_appearance(window: &WebviewWindow, light_theme: bool) {
    let theme = if light_theme { Theme::Light } else { Theme::Dark };
    let _ = window.set_theme(Some(theme));

    if cfg!(target_os = "macos") {
        let effects = EffectsBuilder::new()
            .effect(Effect::HudWindow)
            .state(EffectState::FollowsWindowActiveState)
            .build();
        let _ = window.set_effects(effects);
    }
}

#[tauri::command]
fn read_content(state: State<Mutex<AppState>>) -> Result<ContentLoadResult, StorageError> {
    let paths = storage_paths(&state)?;
    storage::load_content(&paths)
}

#[tauri::command]
fn write_content(state: State<Mutex<AppState>>, content: String) -> Result<(), StorageError> {
    let paths = storage_paths(&state)?;
    storage::save_content(&paths, &content)
}

#[tauri::command]
fn read_settings(state: State<Mutex<AppState>>) -> Result<SettingsLoadResult, StorageError> {
    let paths = storage_paths(&state)?;
    storage::load_settings(&paths)
}

#[tauri::command]
fn write_settings(
    state: State<Mutex<AppState>>,
    settings: AppSettings,
) -> Result<AppSettings, StorageError> {
    let paths = storage_paths(&state)?;
    storage::save_settings(&paths, settings)
}

#[tauri::command]
fn set_window_theme(window: Window, light_theme: bool) -> Result<(), String> {
    apply_window_appearance(&window, light_theme)
}

#[tauri::command]
fn toggle_fullscreen(window: Window) -> Result<bool, String> {
    let next = !window.is_fullscreen().map_err(|e| e.to_string())?;
    window.set_fullscreen(next).map_err(|e| e.to_string())?;
    Ok(next)
}

#[tauri::command]
fn exit_fullscreen(window: Window) -> Result<bool, String> {
    if window.is_fullscreen().map_err(|e| e.to_string())? {
        window.set_fullscreen(false).map_err(|e| e.to_string())?;
        return Ok(true);
    }
    Ok(false)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let paths = StoragePaths::from_environment();
    let initial_light_theme = storage::load_settings(&paths)
        .map(|res| res.settings.light_theme)
        .unwrap_or(false);

    tauri::Builder::default()
        .manage(Mutex::new(AppState { paths }))
        .setup(move |app| {
            if cfg!(target_os = "macos") {
                let menu = build_macos_menu(app)?;
                app.set_menu(menu)?;
            }

            if let Some(window) = app.get_webview_window("main") {
                apply_webview_window_appearance(&window, initial_light_theme);
                let _ = window.show();
                let _ = window.set_focus();
            }
            Ok(())
        })
        .on_menu_event(|app, event| {
            if event.id() == "quit" {
                if let Some(window) = app.get_webview_window("main") {
                    // Route through window close so the frontend flushes pending saves.
                    let _ = window.close();
                } else {
                    app.exit(0);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            read_content,
            write_content,
            read_settings,
            write_settings,
            set_window_theme,
            toggle_fullscreen,
            exit_fullscreen,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
