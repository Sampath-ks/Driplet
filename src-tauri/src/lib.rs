//! Driplet: a Dynamic Island for Windows.
//!
//! - `island`   the host window, liquid-glass backdrop and hover tracking
//! - `taskbar`  the optional glass dock along the bottom edge
//! - `features` one module per island feature (services + commands)
//! - `settings` persisted user settings

mod com;
mod features;
mod island;
mod settings;
mod glass_quality;
mod glasslab;
mod menu;
mod popup_hook;
mod screenshot;
mod settings_window;
mod taskbar;

use std::sync::Mutex;

use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem},
    tray::TrayIconBuilder,
    AppHandle, DragDropEvent, Emitter, Manager, State, WindowEvent,
};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

use features::{audio, clipboard, media, mic_monitor, reminders, shelf, system_stats};
use settings::Settings;

pub struct AppSettings(pub Mutex<Settings>);

/// Factory values, for the per-section and full resets in Settings.
#[tauri::command]
fn settings_defaults() -> Settings {
    Settings::default()
}

#[tauri::command]
fn settings_get(state: State<'_, AppSettings>) -> Settings {
    state.0.lock().unwrap().clone()
}

#[tauri::command]
fn settings_set(app: AppHandle, state: State<'_, AppSettings>, settings: Settings) -> Result<(), String> {
    settings::save(&settings).map_err(|e| e.to_string())?;
    let previous = std::mem::replace(&mut *state.0.lock().unwrap(), settings.clone());
    glass_quality::apply(&app);
    screenshot::set_enabled(settings.screenshot_visible);
    if previous.launch_at_login != settings.launch_at_login {
        if let Err(error) = settings::apply_launch_at_login(settings.launch_at_login) {
            eprintln!("[settings] launch at login: {error}");
        }
    }
    if previous.taskbar_mode != settings.taskbar_mode {
        taskbar::taskbar_set_enabled(app.clone(), settings.taskbar_mode)?;
    }
    if previous.island_enabled != settings.island_enabled {
        island::set_visible(&app, settings.island_enabled);
    }
    let _ = app.emit("settings://changed", settings);
    Ok(())
}

/// "Restart Interface" in the context menu: a clean relaunch of Driplet.
#[tauri::command]
fn app_restart(app: AppHandle) {
    taskbar::restore_windows_taskbar();
    app.restart();
}

/// "Exit Application" (the Exit event restores the Windows taskbar).
#[tauri::command]
fn app_exit(app: AppHandle) {
    app.exit(0);
}

/// Frontend errors and debug lines, printed to the dev console.
#[tauri::command]
fn debug_log(window: tauri::WebviewWindow, message: String) {
    eprintln!("[{}] {message}", window.label());
}

fn mic_shortcut() -> Shortcut {
    // TODO(settings): parse `Settings::mic_mute_hotkey` instead.
    Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyM)
}

/// Flips taskbar mode, persists it and tells every window.
fn toggle_taskbar(app: &AppHandle) -> bool {
    let state = app.state::<AppSettings>();
    let settings = {
        let mut current = state.0.lock().unwrap();
        current.taskbar_mode = !current.taskbar_mode;
        current.clone()
    };
    if let Err(error) = settings::save(&settings) {
        log::warn!("could not save settings: {error}");
    }
    let _ = taskbar::taskbar_set_enabled(app.clone(), settings.taskbar_mode);
    let _ = app.emit("settings://changed", &settings);
    settings.taskbar_mode
}

fn build_tray(app: &AppHandle, taskbar_mode: bool) -> tauri::Result<()> {
    let taskbar_item =
        CheckMenuItem::with_id(app, "taskbar", "Taskbar mode", true, taskbar_mode, None::<&str>)?;
    let settings_item = MenuItem::with_id(app, "settings", "Settings…", true, None::<&str>)?;
    let lab = MenuItem::with_id(app, "glasslab", "Glass Lab…", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Driplet", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&settings_item, &taskbar_item, &lab, &quit])?;
    let mut tray = TrayIconBuilder::new()
        .tooltip("Driplet")
        .menu(&menu)
        .on_menu_event(move |app, event| match event.id().as_ref() {
            "taskbar" => {
                let on = toggle_taskbar(app);
                let _ = taskbar_item.set_checked(on);
            }
            "settings" => {
                if let Err(error) = settings_window::open(app, "general") {
                    eprintln!("[settings] {error}");
                }
            }
            "glasslab" => {
                if let Err(error) = glasslab::open(app) {
                    log::warn!("glass lab: {error}");
                }
            }
            "quit" => app.exit(0),
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

pub fn run() {
    let settings = settings::load();
    let clipboard_history = clipboard::load();
    let clipboard_items = clipboard_history.0.clone();
    let reminder_store = reminders::load();

    // Before any window exists: overlays must be popups from creation on.
    popup_hook::install();

    tauri::Builder::default()
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if shortcut == &mic_shortcut() && event.state() == ShortcutState::Pressed {
                        audio::toggle_mic(app);
                    }
                })
                .build(),
        )
        .manage(AppSettings(Mutex::new(settings.clone())))
        .manage(clipboard_history)
        .manage(shelf::Shelf::default())
        .manage(reminder_store.clone())
        .manage(glasslab::LabGlass::default())
        .manage(menu::MenuGlass::default())
        .setup(move |app| {
            let handle = app.handle().clone();

            // Before any glass exists, so the first surface already uses it.
            glasslab::seed_material();
            island::setup(&handle, &settings)?;
            taskbar::setup(&handle, settings.taskbar_mode)?;
            build_tray(&handle, settings.taskbar_mode)?;
            // Development shortcut: `DRIPLET_OPEN_GLASSLAB=1` opens the lab at start.
            if std::env::var_os("DRIPLET_OPEN_GLASSLAB").is_some_and(|v| v == "1") {
                if let Err(error) = glasslab::open(&handle) {
                    log::warn!("glass lab: {error}");
                }
            }

            if let Err(error) = handle.global_shortcut().register(mic_shortcut()) {
                log::warn!("mic hotkey unavailable (taken by another app?): {error}");
            }

            // Background services.
            media::spawn(handle.clone());
            mic_monitor::spawn(handle.clone());
            system_stats::spawn(handle.clone());
            clipboard::spawn(handle.clone(), clipboard_items, settings.clipboard_history_limit);
            reminders::spawn(handle.clone(), reminder_store);
            glass_quality::spawn(handle.clone());
            island::context::spawn(handle.clone());
            // `driplet.exe --settings[=section]` opens Settings at launch.
            if let Some(arg) = std::env::args().find(|a| a == "--settings" || a.starts_with("--settings=")) {
                let section = arg.strip_prefix("--settings=").unwrap_or("general").to_string();
                if let Err(error) = settings_window::open(&handle, &section) {
                    eprintln!("[settings] {error}");
                }
            }
            screenshot::set_enabled(settings.screenshot_visible);
            screenshot::spawn(handle.clone());
            if !settings.island_enabled {
                island::set_visible(&handle, false);
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) = event {
                let shelf = window.state::<shelf::Shelf>();
                let items = shelf::add_paths(&shelf, paths.clone());
                let _ = window.emit("shelf://update", items);
            }
        })
        .invoke_handler(tauri::generate_handler![
            settings_get,
            settings_set,
            debug_log,
            features::features_catalog,
            island::island_info,
            island::island_set_rect,
            island::island_reposition,
            island::island_set_glass,
            taskbar::taskbar_info,
            taskbar::taskbar_set_shape,
            taskbar::taskbar_set_hit_rect,
            taskbar::taskbar_set_enabled,
            taskbar::apps::taskbar_apps,
            taskbar::apps::taskbar_activate,
            glasslab::glasslab_open,
            glasslab::glasslab_reset_lens,
            glasslab::glass_material_get,
            glasslab::glass_material_set,
            glasslab::glass_material_reset,
            glasslab::glass_material_driplet,
            glass_quality::glass_quality_status,
            island::context::island_desktop,
            island::context::shell_overlay,
            taskbar::shell::shell_action,
            taskbar::apps::taskbar_window_command,
            taskbar::apps::taskbar_launch,
            menu::menu_open,
            menu::menu_close,
            settings_window::settings_open,
            settings_window::settings_close_lens,
            app_restart,
            settings_defaults,
            app_exit,
            media::media_control,
            media::media_seek,
            audio::audio_get_volume,
            audio::audio_set_volume,
            audio::audio_set_muted,
            audio::mic_get_muted,
            audio::mic_set_muted,
            clipboard::clipboard_list,
            clipboard::clipboard_pin,
            clipboard::clipboard_delete,
            clipboard::clipboard_copy,
            shelf::shelf_list,
            shelf::shelf_remove,
            shelf::shelf_clear,
            reminders::reminders_list,
            reminders::reminders_add,
            reminders::reminders_snooze,
            reminders::reminders_done,
            reminders::reminders_delete,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Driplet")
        .run(|_app, event| {
            // Never leave the user without a Windows taskbar.
            if let tauri::RunEvent::Exit = event {
                taskbar::restore_windows_taskbar();
            }
        });
}
