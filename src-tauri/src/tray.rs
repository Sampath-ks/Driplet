//! The notification-area icon and its right-click menu.
//!
//! Every entry does something real. The live entries (focus timer, audio
//! output, power mode, OBS) are kept current by their watchers through the
//! `sync_*` functions below.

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

/// The live parts of the menu, kept so they follow changes made elsewhere.
pub struct TrayState {
    checks: Vec<(&'static str, CheckMenuItem<Wry>)>,
    focus_menu: Submenu<Wry>,
    focus_toggle: MenuItem<Wry>,
    focus_stop: MenuItem<Wry>,
    outputs_menu: Submenu<Wry>,
    /// Output device ids, by their position in the menu.
    outputs: Mutex<Vec<(String, CheckMenuItem<Wry>)>>,
    power: Vec<(&'static str, CheckMenuItem<Wry>)>,
    obs_state: MenuItem<Wry>,
    obs_record: MenuItem<Wry>,
}

const FOCUS_PRESETS: [u32; 3] = [15, 25, 50];
const POWER_MODES: [(&str, &str); 3] = [
    ("efficiency", "Best power efficiency"),
    ("balanced", "Balanced"),
    ("performance", "Best performance"),
];

fn heading(app: &AppHandle, label: &str) -> tauri::Result<MenuItem<Wry>> {
    MenuItem::new(app, label, false, None::<&str>)
}

pub fn build(app: &AppHandle, current: &Settings) -> tauri::Result<()> {
    let sep = || PredefinedMenuItem::separator(app);

    let quick = [
        MenuItem::with_id(app, "reminder", "New reminder…", true, None::<&str>)?,
        MenuItem::with_id(app, "media", "Media controls", true, None::<&str>)?,
    ];

    let focus_menu = Submenu::with_id(app, "focus", "Focus timer", true)?;
    for minutes in FOCUS_PRESETS {
        let label = format!("Start {minutes} minutes");
        focus_menu.append(&MenuItem::with_id(app, format!("focus-{minutes}"), label, true, None::<&str>)?)?;
    }
    let focus_toggle = MenuItem::with_id(app, "focus-toggle", "Pause", false, None::<&str>)?;
    let focus_stop = MenuItem::with_id(app, "focus-stop", "Stop", false, None::<&str>)?;
    focus_menu.append(&sep()?)?;
    focus_menu.append(&focus_toggle)?;
    focus_menu.append(&focus_stop)?;

    // Filled by the audio watcher as soon as it has the device list.
    let outputs_menu = Submenu::with_id(app, "outputs", "Audio output", true)?;
    outputs_menu.append(&MenuItem::new(app, "Looking for devices…", false, None::<&str>)?)?;

    let power_menu = Submenu::with_id(app, "power", "Power mode", true)?;
    let mut power = Vec::new();
    for (id, label) in POWER_MODES {
        let item = CheckMenuItem::with_id(app, format!("power-{id}"), label, true, false, None::<&str>)?;
        power_menu.append(&item)?;
        power.push((id, item));
    }

    let obs_menu = Submenu::with_id(app, "obs", "OBS Studio", true)?;
    let obs_state = MenuItem::new(app, "OBS is not running", false, None::<&str>)?;
    let obs_record = MenuItem::with_id(app, "obs-record", "Start recording", false, None::<&str>)?;
    obs_menu.append(&obs_state)?;
    obs_menu.append(&obs_record)?;
    obs_menu.append(&sep()?)?;
    obs_menu.append(&MenuItem::with_id(app, "obs-settings", "OBS connection settings…", true, None::<&str>)?)?;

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
            &focus_menu,
            &outputs_menu,
            &power_menu,
            &obs_menu,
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
    app.manage(TrayState {
        checks,
        focus_menu,
        focus_toggle,
        focus_stop,
        outputs_menu,
        outputs: Mutex::new(Vec::new()),
        power,
        obs_state,
        obs_record,
    });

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
    let Some(tray) = app.try_state::<TrayState>() else { return };
    for (id, item) in tray.checks.iter() {
        if let Some(toggle) = TOGGLES.iter().find(|t| t.id == *id) {
            let _ = item.set_checked((toggle.get)(current));
        }
    }
}

/// The focus submenu follows the timer: its title says what is running.
pub fn sync_focus(app: &AppHandle, state: &crate::features::focus::FocusState) {
    use crate::features::focus::Phase;
    let Some(tray) = app.try_state::<TrayState>() else { return };
    let (title, toggle) = match state.phase {
        Phase::Running => ("Focus timer (running)", "Pause"),
        Phase::Paused => ("Focus timer (paused)", "Resume"),
        _ => ("Focus timer", "Pause"),
    };
    let active = matches!(state.phase, Phase::Running | Phase::Paused);
    let _ = tray.focus_menu.set_text(title);
    let _ = tray.focus_toggle.set_text(toggle);
    let _ = tray.focus_toggle.set_enabled(active);
    let _ = tray.focus_stop.set_enabled(active || state.phase == Phase::Done);
}

/// Rebuilds the output list (devices come and go) with the default checked.
pub fn sync_outputs(app: &AppHandle, list: &[crate::features::audio_devices::AudioOutput]) {
    let Some(tray) = app.try_state::<TrayState>() else { return };
    let mut items = tray.outputs.lock().unwrap();
    if let Ok(old) = tray.outputs_menu.items() {
        for item in old {
            let _ = tray.outputs_menu.remove(&item);
        }
    }
    items.clear();
    if list.is_empty() {
        if let Ok(none) = MenuItem::new(app, "No audio outputs", false, None::<&str>) {
            let _ = tray.outputs_menu.append(&none);
        }
        return;
    }
    for (i, output) in list.iter().enumerate() {
        let item = CheckMenuItem::with_id(app, format!("out-{i}"), &output.name, true, output.is_default, None::<&str>);
        if let Ok(item) = item {
            let _ = tray.outputs_menu.append(&item);
            items.push((output.id.clone(), item));
        }
    }
}

pub fn sync_power(app: &AppHandle, mode: crate::features::power::PowerMode) {
    let Some(tray) = app.try_state::<TrayState>() else { return };
    for (id, item) in &tray.power {
        let _ = item.set_enabled(mode.supported);
        let _ = item.set_checked(mode.supported && mode.mode == *id);
    }
}

pub fn sync_obs(app: &AppHandle, status: &crate::features::obs::ObsStatus) {
    let Some(tray) = app.try_state::<TrayState>() else { return };
    let connected = status.state == "connected";
    let text = match status.state {
        "connected" if status.recording && status.recording_paused => "Recording paused",
        "connected" if status.recording => "Recording",
        "connected" if status.streaming => "Connected, streaming",
        "connected" => "Connected",
        "server-off" => "OBS is running, its WebSocket server is off",
        "needs-password" => "OBS needs its WebSocket password",
        "auth-failed" => "OBS rejected the saved password",
        _ => "OBS is not running",
    };
    let _ = tray.obs_state.set_text(text);
    let _ = tray.obs_record.set_enabled(connected);
    let _ = tray.obs_record.set_text(if status.recording { "Stop recording" } else { "Start recording" });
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
        "focus-toggle" => {
            crate::features::focus::pause_or_resume(app);
        }
        "focus-stop" => {
            crate::features::focus::stop(app);
        }
        "obs-record" => {
            if let Err(error) = crate::features::obs::toggle_record(app) {
                eprintln!("[tray] obs: {error}");
            }
        }
        "obs-settings" => open_settings(app, "widgets"),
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
        other => on_dynamic(app, other),
    }
}

/// Ids that carry a value: focus-<minutes>, power-<mode>, out-<index>.
fn on_dynamic(app: &AppHandle, id: &str) {
    if let Some(minutes) = id.strip_prefix("focus-").and_then(|m| m.parse::<u32>().ok()) {
        crate::features::focus::start(app, minutes);
        open_island(app, "controls");
    } else if let Some(mode) = id.strip_prefix("power-") {
        if let Err(error) = crate::features::power::power_mode_set(app.clone(), mode.to_string()) {
            eprintln!("[tray] power mode: {error}");
            sync_power(app, crate::features::power::read());
        }
    } else if let Some(index) = id.strip_prefix("out-").and_then(|i| i.parse::<usize>().ok()) {
        let tray = app.state::<TrayState>();
        let target = tray.outputs.lock().unwrap().get(index).map(|(id, _)| id.clone());
        if let Some(target) = target {
            // The device watcher re-checks the list once Windows has switched.
            if let Err(error) = crate::features::audio_devices::set_default_output(&target) {
                eprintln!("[tray] audio output: {error}");
            }
        }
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
pub fn save_report(app: &AppHandle) -> anyhow::Result<PathBuf> {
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
