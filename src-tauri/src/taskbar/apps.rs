//! Open app windows for the taskbar, grouped by executable.

use std::collections::HashMap;

use serde::Serialize;
use windows::{
    core::PWSTR,
    Win32::{
        Foundation::{CloseHandle, BOOL, HWND, LPARAM, TRUE, WPARAM},
        Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED},
        System::Threading::{
            OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
            PROCESS_QUERY_LIMITED_INFORMATION,
        },
        UI::WindowsAndMessaging::{
            EnumWindows, GetForegroundWindow, GetWindow, GetWindowLongPtrW, GetWindowTextLengthW,
            GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, PostMessageW,
            SetForegroundWindow, ShowWindow, GWL_EXSTYLE, GW_OWNER, SC_CLOSE, SC_MAXIMIZE, SC_MINIMIZE,
            SC_RESTORE, SW_MINIMIZE, SW_RESTORE, WM_SYSCOMMAND, WS_EX_TOOLWINDOW,
        },
    },
};

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppGroup {
    /// Group key: the AppUserModelID when the window has one, else the exe.
    pub id: String,
    /// Full exe path.
    pub exe: String,
    /// Friendly name ("Google Chrome"), falling back to the file stem.
    pub name: String,
    /// PNG data URL of the app's icon, when the shell provides one.
    pub icon: Option<String>,
    /// Title of the most recent window.
    pub title: String,
    /// Window handles, most recent first. Empty for a pin that is closed.
    pub windows: Vec<isize>,
    /// The windows' AppUserModelID, when they carry one.
    pub aumid: Option<String>,
    /// Pinned: the pin's id. Stays on the bar while the app is closed.
    pub pin_id: Option<String>,
    /// False for a pinned app that is no longer installed.
    pub available: bool,
}

struct RawWindow {
    hwnd: HWND,
    title: String,
    exe: String,
    app_id: Option<String>,
}

/// Visible, uncloaked, unowned, non-tool windows with a title: the same
/// rule the Windows taskbar uses, minus edge cases (WS_EX_APPWINDOW etc.).
unsafe fn is_app_window(hwnd: HWND) -> bool {
    if !IsWindowVisible(hwnd).as_bool() || GetWindowTextLengthW(hwnd) == 0 {
        return false;
    }
    if GetWindow(hwnd, GW_OWNER).is_ok_and(|owner| !owner.is_invalid()) {
        return false;
    }
    if GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & WS_EX_TOOLWINDOW.0 as isize != 0 {
        return false;
    }
    let mut cloaked: u32 = 0;
    let _ = DwmGetWindowAttribute(
        hwnd,
        DWMWA_CLOAKED,
        &mut cloaked as *mut u32 as *mut _,
        std::mem::size_of::<u32>() as u32,
    );
    cloaked == 0
}

unsafe fn exe_of(hwnd: HWND) -> Option<String> {
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    let ok = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
    let _ = CloseHandle(process);
    ok.ok()?;
    Some(String::from_utf16_lossy(&buf[..len as usize]))
}

/// True for Driplet's own windows (island, taskbar, Settings…), which never
/// belong on the bar. Compared by process, not path: path casing differs
/// between how the exe was started and what Windows reports.
unsafe fn is_own(hwnd: HWND) -> bool {
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    pid == std::process::id()
}

unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let out = &mut *(lparam.0 as *mut Vec<RawWindow>);
    if !is_own(hwnd) && is_app_window(hwnd) {
        let mut buf = [0u16; 512];
        let len = GetWindowTextW(hwnd, &mut buf);
        if let Some(exe) = exe_of(hwnd) {
            out.push(RawWindow {
                hwnd,
                title: String::from_utf16_lossy(&buf[..len.max(0) as usize]),
                exe,
                app_id: super::icons::app_id_of(hwnd),
            });
        }
    }
    TRUE
}

/// Open apps in Z-order (most recent first), one entry per executable.
#[tauri::command]
pub fn taskbar_apps() -> Vec<AppGroup> {
    let mut raw: Vec<RawWindow> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(collect), LPARAM(&mut raw as *mut _ as isize));
    }

    let mut order: Vec<String> = Vec::new();
    let mut groups: HashMap<String, AppGroup> = HashMap::new();
    for w in raw {
        let id = w.app_id.clone().unwrap_or_else(|| w.exe.clone());
        let group = groups.entry(id.clone()).or_insert_with(|| {
            order.push(id.clone());
            let identity = super::icons::identity(w.app_id.as_deref(), &w.exe);
            AppGroup {
                id,
                name: identity.name.unwrap_or_else(|| {
                    std::path::Path::new(&w.exe)
                        .file_stem()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_default()
                }),
                icon: identity.icon,
                exe: w.exe.clone(),
                title: w.title.clone(),
                windows: Vec::new(),
                aumid: w.app_id.clone(),
                pin_id: None,
                available: true,
            }
        });
        group.windows.push(w.hwnd.0 as isize);
    }
    order.into_iter().filter_map(|id| groups.remove(&id)).collect()
}

/// Whether a running group is this pin's app: same AppUserModelID, or the
/// same executable when the windows carry no id of their own (an id that
/// differs means another app on the same exe, a web app in a browser say).
fn pin_matches(pin: &super::pins::Pin, group: &AppGroup) -> bool {
    if pin.aumid.is_some() && pin.aumid == group.aumid {
        return true;
    }
    let same_exe = pin.exe.as_deref().is_some_and(|exe| exe.eq_ignore_ascii_case(&group.exe));
    same_exe && (group.aumid.is_none() || pin.aumid.is_none())
}

/// What the taskbar shows: the pins in their order (with their windows when
/// running), then the running apps that are not pinned. A pinned app that
/// is running appears once.
#[tauri::command]
pub fn taskbar_items(pins: tauri::State<'_, super::pins::Pins>) -> Vec<AppGroup> {
    let mut running = taskbar_apps();
    let pins = pins.0.lock().unwrap().clone();
    let mut items = Vec::with_capacity(pins.len() + running.len());
    for pin in &pins {
        let identity = super::icons::pin_identity(pin);
        let mut item = AppGroup {
            id: pin.id.clone(),
            exe: pin.exe.clone().unwrap_or_default(),
            name: pin.name.clone(),
            icon: identity.icon,
            title: String::new(),
            windows: Vec::new(),
            aumid: pin.aumid.clone(),
            pin_id: Some(pin.id.clone()),
            available: super::pins::available(pin),
        };
        let mut i = 0;
        while i < running.len() {
            if pin_matches(pin, &running[i]) {
                let group = running.remove(i);
                if item.title.is_empty() {
                    item.title = group.title;
                }
                if item.exe.is_empty() {
                    item.exe = group.exe;
                }
                if item.icon.is_none() {
                    item.icon = group.icon;
                }
                item.windows.extend(group.windows);
                item.available = true;
            } else {
                i += 1;
            }
        }
        items.push(item);
    }
    items.extend(running);
    items
}

/// Brings a window to the front, restoring it if minimized.
#[tauri::command]
pub fn taskbar_activate(hwnd: isize) -> Result<(), String> {
    let hwnd = HWND(hwnd as *mut _);
    unsafe {
        // Taskbar semantics: clicking the window already in front minimizes it.
        if GetForegroundWindow() == hwnd && !IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_MINIMIZE);
            return Ok(());
        }
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        if !SetForegroundWindow(hwnd).as_bool() {
            return Err("Windows refused to focus that window".into());
        }
    }
    Ok(())
}

/// The window menu's actions, delivered as the app's own WM_SYSCOMMAND so
/// the app handles them exactly as from its title bar (it may still ask
/// to save before closing, for example).
#[tauri::command]
pub fn taskbar_window_command(hwnd: isize, command: String) -> Result<(), String> {
    let hwnd = HWND(hwnd as *mut _);
    let sc = match command.as_str() {
        "restore" => SC_RESTORE,
        "minimize" => SC_MINIMIZE,
        "maximize" => SC_MAXIMIZE,
        "close" => SC_CLOSE,
        other => return Err(format!("unknown window command {other}")),
    };
    unsafe {
        PostMessageW(hwnd, WM_SYSCOMMAND, WPARAM(sc as usize), LPARAM(0)).map_err(|e| e.to_string())
    }
}
/// "New window" in an app's menu: starts the app again. A packaged app
/// (AppUserModelID `Family!App`) is started through the shell, like the
/// Start menu does; anything else from its executable.
#[tauri::command]
pub fn taskbar_launch(id: String, exe: String) -> Result<(), String> {
    use std::process::Command;
    let spawned = if id.contains('!') && !id.contains(['\\', '/']) {
        Command::new("explorer.exe").arg(format!("shell:AppsFolder\\{id}")).spawn()
    } else {
        let path = std::path::Path::new(&exe);
        if !path.is_absolute() || !path.exists() || path.extension().map_or(true, |e| !e.eq_ignore_ascii_case("exe")) {
            return Err(format!("not an executable: {exe}"));
        }
        Command::new(path).current_dir(path.parent().unwrap_or(path)).spawn()
    };
    spawned.map(|_| ()).map_err(|e| e.to_string())
}
