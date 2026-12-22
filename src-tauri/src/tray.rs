//! The notification-area icon and its right-click menu.
//!
//! Every entry does something real. Quick actions that need an integration
//! Driplet does not have yet (focus timer, audio output, power mode, OBS) are
//! added here as each one lands (docs/ROADMAP.md, phase 2); until then they
//! are left out rather than shown as dead entries.

use std::{fs, path::PathBuf, sync::Mutex};

use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, Wry,
};

use crate::{
    settings::{self, Settings, TaskbarVisibility},
    AppSettings,
};

/// A settings switch in the menu: its id, label, and how it reads and
/// writes the setting.
struct Toggle {
    id: &'static str,
    label: &'static str,
    get: fn(&Settings) -> bool,
    set: fn(&mut Settings, bool),
}

const TOGGLES: &[Toggle] = &[
    Toggle { id: "login", label: "Run at Windows startup", get: |s| s.launch_at_login, set: |s, v| s.launch_at_login = v },
    Toggle { id: "taskbar", label: "Liquid Glass taskbar", get: |s| s.taskbar_mode, set: |s, v| s.taskbar_mode = v },
    Toggle { id: "island", label: "Dynamic Island", get: |s| s.island_enabled, set: |s, v| s.island_enabled = v },
    Toggle {
        id: "autohide",
        label: "Smart taskbar auto-hide",
        get: |s| s.taskbar_visibility == TaskbarVisibility::Smart,
        set: |s, v| s.taskbar_visibility = if v { TaskbarVisibility::Smart } else { TaskbarVisibility::Always },
    },
    Toggle {
        id: "slim",
        label: "Slim island while apps are open",
        get: |s| s.island_app_aware,
        set: |s, v| s.island_app_aware = v,
    },
    Toggle {
        id: "fullscreen",
        label: "Hide in fullscreen apps and games",
        get: |s| s.hide_in_fullscreen,
        set: |s, v| s.hide_in_fullscreen = v,
    },
    Toggle {
        id: "screenshots",
        label: "Visible in screenshots",
        get: |s| s.screenshot_visible,
        set: |s, v| s.screenshot_visible = v,
    },
];

/// The check items, kept so they follow changes made in Settings.
pub struct TrayChecks(Mutex<Vec<(&'static str, CheckMenuItem<Wry>)>>);

fn heading(app: &AppHandle, label: &str) -> tauri::Result<MenuItem<Wry>> {
    MenuItem::new(app, label, false, None::<&str>)
}

pub fn build(app: &AppHandle, current: &Settings) -> tauri::Result<()> {
    let sep = || PredefinedMenuItem::separator(app);

    let quick = [
        MenuItem::with_id(app, "reminder", "New reminder…", true, None::<&str>)?,
        MenuItem::with_id(app, "media", "Media controls", true, None::<&str>)?,
    ];

    let mut checks = Vec::new();
    for toggle in TOGGLES {
        let item = CheckMenuItem::with_id(app, toggle.id, toggle.label, true, (toggle.get)(current), None::<&str>)?;
        checks.push((toggle.id, item));
    }
    let behaviour = Submenu::with_id(app, "behaviour", "Behaviour", true)?;
    for (_, item) in &checks {
        behaviour.append(item)?;
    }

    let pins = Submenu::with_items(
        app,
        "Taskbar pins",
        true,
        &[
            &MenuItem::with_id(app, "pin-file", "Pin an app…", true, None::<&str>)?,
            &MenuItem::with_id(app, "pin-import", "Import Windows taskbar pins", true, None::<&str>)?,
            &MenuItem::with_id(app, "pin-restore", "Reset to Windows taskbar pins", true, None::<&str>)?,
        ],
    )?;

    let menu = Menu::with_items(
        app,
        &[
            &heading(app, "Quick actions")?,
            &quick[0],
            &quick[1],
            &sep()?,
            &behaviour,
            &pins,
            &sep()?,
            &MenuItem::with_id(app, "settings", "Settings…", true, None::<&str>)?,
            &MenuItem::with_id(app, "glass", "Customize Liquid Glass…", true, None::<&str>)?,
            &MenuItem::with_id(app, "glasslab", "Glass Lab…", true, None::<&str>)?,
            &MenuItem::with_id(app, "diagnostics", "Save diagnostic report", true, None::<&str>)?,
            &sep()?,
            &MenuItem::with_id(app, "restart", "Restart interface", true, None::<&str>)?,
            &MenuItem::with_id(app, "quit", "Quit Driplet", true, None::<&str>)?,
        ],
    )?;
    app.manage(TrayChecks(Mutex::new(checks)));

    let mut tray = TrayIconBuilder::with_id("driplet")
        .tooltip("Driplet")
        .menu(&menu)
        // Right-click opens the menu; left-click opens Settings.
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                open_settings(tray.app_handle(), "general");
            }
        })
        .on_menu_event(|app, event| on_menu(app, event.id().as_ref()));
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

/// Puts the check marks in step with the settings (after any change).
pub fn sync(app: &AppHandle, current: &Settings) {
    let Some(checks) = app.try_state::<TrayChecks>() else { return };
    for (id, item) in checks.0.lock().unwrap().iter() {
        if let Some(toggle) = TOGGLES.iter().find(|t| t.id == *id) {
            let _ = item.set_checked((toggle.get)(current));
        }
    }
}

fn open_settings(app: &AppHandle, section: &str) {
    if let Err(error) = crate::settings_window::open(app, section) {
        eprintln!("[tray] settings: {error}");
    }
}

fn on_menu(app: &AppHandle, id: &str) {
    if let Some(toggle) = TOGGLES.iter().find(|t| t.id == id) {
        let mut next = app.state::<AppSettings>().0.lock().unwrap().clone();
        let value = !(toggle.get)(&next);
        (toggle.set)(&mut next, value);
        if let Err(error) = crate::apply_settings(app, next) {
            eprintln!("[tray] {id}: {error}");
        }
        return;
    }
    match id {
        "reminder" => open_island(app, "reminders"),
        "media" => open_island(app, "media"),
        "pin-file" | "pin-import" | "pin-restore" => pins_action(app, id),
        "settings" => open_settings(app, "general"),
        "glass" => open_settings(app, "glass"),
        "glasslab" => {
            if let Err(error) = crate::glasslab::open(app) {
                eprintln!("[tray] glass lab: {error}");
            }
        }
        "diagnostics" => match save_report(app) {
            Ok(path) => {
                let _ = std::process::Command::new("explorer.exe").arg(format!("/select,{}", path.display())).spawn();
            }
            Err(error) => eprintln!("[tray] diagnostic report: {error}"),
        },
        "restart" => {
            crate::taskbar::restore_windows_taskbar();
            app.restart();
        }
        "quit" => app.exit(0),
        _ => {}
    }
}

/// Opens the island on one of its panels (the island must be on).
fn open_island(app: &AppHandle, tab: &str) {
    let enabled = app.state::<AppSettings>().0.lock().unwrap().island_enabled;
    if !enabled {
        let mut next = app.state::<AppSettings>().0.lock().unwrap().clone();
        next.island_enabled = true;
        let _ = crate::apply_settings(app, next);
    }
    let _ = app.emit("island://open", tab);
}

fn pins_action(app: &AppHandle, id: &str) {
    use crate::taskbar::pins;
    let state = app.state::<pins::Pins>();
    let result = match id {
        "pin-file" => pins::pins_add_file(app.clone(), state).map(|_| ()),
        "pin-import" => pins::pins_import(app.clone(), state).map(|n| eprintln!("[tray] imported {n} pins")),
        _ => pins::pins_restore_windows(app.clone(), state).map(|n| eprintln!("[tray] reset to {n} Windows pins")),
    };
    if let Err(error) = result {
        eprintln!("[tray] {id}: {error}");
    }
}

/// Writes a plain-text report (versions, Windows build, settings, glass
/// state, pins, memory) to `%APPDATA%\Driplet\diagnostics\`. It stays on
/// the PC; the user decides whether to share it.
fn save_report(app: &AppHandle) -> anyhow::Result<PathBuf> {
    use std::fmt::Write;
    let mut out = String::new();
    writeln!(out, "Driplet diagnostic report")?;
    writeln!(out, "Created: {}", chrono::Local::now().to_rfc3339())?;
    writeln!(out, "Driplet: {}", app.package_info().version)?;

    let windows = winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE)
        .open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion");
    if let Ok(key) = windows {
        let build: String = key.get_value("CurrentBuild").unwrap_or_default();
        let ubr: u32 = key.get_value("UBR").unwrap_or_default();
        let name: String = key.get_value("ProductName").unwrap_or_default();
        writeln!(out, "Windows: {name}, build {build}.{ubr}")?;
    }
    let webview = tauri::webview_version().unwrap_or_else(|e| format!("unknown ({e})"));
    writeln!(out, "WebView2: {webview}")?;

    let quality = crate::glass_quality::glass_quality_status(app.clone());
    writeln!(out, "\nGlass quality:\n{}", serde_json::to_string_pretty(&quality)?)?;

    let mut system = sysinfo::System::new();
    let pid = sysinfo::Pid::from_u32(std::process::id());
    system.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[pid]), true);
    if let Some(process) = system.process(pid) {
        writeln!(out, "\nDriplet memory: {:.1} MB", process.memory() as f64 / 1_048_576.0)?;
    }

    let pins = app.state::<crate::taskbar::pins::Pins>().0.lock().unwrap().clone();
    writeln!(out, "\nPins ({}):", pins.len())?;
    for pin in &pins {
        writeln!(out, "  {} [{}] available={}", pin.name, pin.id, crate::taskbar::pins::available(pin))?;
    }

    let current = app.state::<AppSettings>().0.lock().unwrap().clone();
    writeln!(out, "\nSettings:\n{}", serde_json::to_string_pretty(&current)?)?;

    let dir = settings::data_dir().join("diagnostics");
    fs::create_dir_all(&dir)?;
    let path = dir.join(format!("driplet-report-{}.txt", chrono::Local::now().format("%Y%m%d-%H%M%S")));
    fs::write(&path, out)?;
    Ok(path)
}
