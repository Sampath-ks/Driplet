//! Hides the Windows taskbar while Driplet's taskbar is on, and brings it
//! back when it is switched off or Driplet exits.
//!
//! If Driplet is killed while the Windows taskbar is hidden, restarting
//! Explorer (or switching taskbar mode off and on) shows it again.

use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::HWND,
        UI::WindowsAndMessaging::{FindWindowExW, FindWindowW, SW_HIDE, SW_SHOW},
    },
};

/// Primary taskbar plus the taskbars on every other monitor.
fn taskbar_windows() -> Vec<HWND> {
    let mut found = Vec::new();
    unsafe {
        if let Ok(primary) = FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) {
            found.push(primary);
        }
        let mut after = HWND::default();
        while let Ok(secondary) =
            FindWindowExW(HWND::default(), after, w!("Shell_SecondaryTrayWnd"), PCWSTR::null())
        {
            if secondary.is_invalid() {
                break;
            }
            found.push(secondary);
            after = secondary;
        }
    }
    found
}

// A hidden (SW_HIDE) taskbar still reserves its strip of the work area, so
// maximized apps would stop short of the screen bottom. While Driplet's bar
// is on, the native one is also switched to auto-hide (which gives the
// strip back) and restored afterwards. A marker file remembers that WE set
// auto-hide, so a crash is repaired on the next start or exit instead of
// leaving the user's own preference changed.
const ABM_GETSTATE: u32 = 4;
const ABM_SETSTATE: u32 = 10;
const ABS_AUTOHIDE: u32 = 1;

fn autohide_marker() -> std::path::PathBuf {
    crate::settings::data_dir().join("taskbar-autohide.flag")
}

fn appbar_state() -> u32 {
    let mut data = windows::Win32::UI::Shell::APPBARDATA {
        cbSize: std::mem::size_of::<windows::Win32::UI::Shell::APPBARDATA>() as u32,
        ..Default::default()
    };
    unsafe { windows::Win32::UI::Shell::SHAppBarMessage(ABM_GETSTATE, &mut data) as u32 }
}

fn set_appbar_state(state: u32) {
    let mut data = windows::Win32::UI::Shell::APPBARDATA {
        cbSize: std::mem::size_of::<windows::Win32::UI::Shell::APPBARDATA>() as u32,
        lParam: windows::Win32::Foundation::LPARAM(state as isize),
        ..Default::default()
    };
    if let Ok(primary) = unsafe { FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) } {
        data.hWnd = primary;
    }
    unsafe {
        windows::Win32::UI::Shell::SHAppBarMessage(ABM_SETSTATE, &mut data);
    }
}

fn set_reserves_work_area(reserve: bool) {
    let marker = autohide_marker();
    let state = appbar_state();
    if reserve {
        if marker.exists() {
            set_appbar_state(state & !ABS_AUTOHIDE);
            let _ = std::fs::remove_file(&marker);
        }
    } else if state & ABS_AUTOHIDE == 0 {
        set_appbar_state(state | ABS_AUTOHIDE);
        let _ = std::fs::write(&marker, b"driplet set taskbar auto-hide");
    }
}

/// Driplet's bar is on, so the native one must stay hidden.
static KEEP_HIDDEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static WATCHDOG: std::sync::Once = std::sync::Once::new();
const WATCHDOG_EVERY: std::time::Duration = std::time::Duration::from_millis(1500);

/// Asynchronous on purpose: these are Explorer's windows, and a synchronous
/// ShowWindow blocks the caller (Driplet's main thread) for as long as
/// Explorer's taskbar thread is busy, e.g. re-laying out after an
/// auto-hide change.
fn show_native(visible: bool) {
    for hwnd in taskbar_windows() {
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::ShowWindowAsync(hwnd, if visible { SW_SHOW } else { SW_HIDE });
        }
    }
}

pub fn set_windows_taskbar_visible(visible: bool) {
    use std::sync::atomic::Ordering;
    KEEP_HIDDEN.store(!visible, Ordering::Relaxed);
    if visible {
        // Synchronous: on exit this must finish before the process ends.
        set_reserves_work_area(true);
    } else {
        // A SendMessage to Explorer: keep it off the caller's (main) thread.
        std::thread::spawn(|| set_reserves_work_area(false));
    }
    show_native(visible);
    if visible {
        return;
    }
    // Explorer applies the auto-hide change asynchronously and re-shows its
    // taskbar while doing so (it also does after an Explorer restart or a
    // display change), which put the native bar under Driplet's. A light
    // watchdog hides it again whenever that happens.
    WATCHDOG.call_once(|| {
        let _ = std::thread::Builder::new().name("native-taskbar-watchdog".into()).spawn(|| loop {
            std::thread::sleep(WATCHDOG_EVERY);
            if !KEEP_HIDDEN.load(Ordering::Relaxed) {
                continue;
            }
            let shown = taskbar_windows()
                .into_iter()
                .any(|hwnd| unsafe { windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(hwnd).as_bool() });
            if shown {
                show_native(false);
            }
        });
    });
}

// ------------------------------------------------------------ shell actions
//
// The dock's system buttons DELEGATE to the real Windows surfaces instead of
// imitating them: Start, Quick Settings (Wi-Fi, volume, battery), the
// notification centre and calendar, and the input-language switcher all
// open through their own shortcuts, so they keep every native feature.

use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_LWIN, VK_SPACE,
};

fn key(vk: VIRTUAL_KEY, up: bool) -> INPUT {
    let mut flags = KEYBD_EVENT_FLAGS(0);
    if up {
        flags |= KEYEVENTF_KEYUP;
    }
    if vk == VK_LWIN {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
    }
}

/// Win, or Win + `with` (pressed and released in order).
fn win_chord(with: Option<VIRTUAL_KEY>) {
    let mut inputs = vec![key(VK_LWIN, false)];
    if let Some(vk) = with {
        inputs.push(key(vk, false));
        inputs.push(key(vk, true));
    }
    inputs.push(key(VK_LWIN, true));
    unsafe {
        SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
}

/// `start` | `quick-settings` | `notifications` | `language` | `tray-settings`
#[tauri::command]
pub fn shell_action(action: String) -> Result<(), String> {
    match action.as_str() {
        "start" => win_chord(None),
        "power-menu" => win_chord(Some(VIRTUAL_KEY(b'X' as u16))),
        "quick-settings" => win_chord(Some(VIRTUAL_KEY(b'A' as u16))),
        "notifications" => win_chord(Some(VIRTUAL_KEY(b'N' as u16))),
        "language" => win_chord(Some(VK_SPACE)),
        // The overflow flyout belongs to the hidden shell taskbar; its icons
        // are managed in Settings ▸ Personalisation ▸ Taskbar.
        "tray-settings" => open_uri("ms-settings:taskbar")?,
        other => return Err(format!("unknown shell action {other}")),
    }
    Ok(())
}

fn open_uri(uri: &str) -> Result<(), String> {
    std::process::Command::new("explorer.exe").arg(uri).spawn().map(|_| ()).map_err(|e| e.to_string())
}
