//! Open app windows for the taskbar, grouped by executable.

use std::collections::HashMap;

use serde::Serialize;
use windows::{
    core::PWSTR,
    Win32::{
        Foundation::{CloseHandle, BOOL, HWND, LPARAM, TRUE},
        Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED},
        System::Threading::{
            OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
            PROCESS_QUERY_LIMITED_INFORMATION,
        },
        UI::WindowsAndMessaging::{
            EnumWindows, GetWindow, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
            GetWindowThreadProcessId, IsIconic, IsWindowVisible, SetForegroundWindow, ShowWindow,
            GWL_EXSTYLE, GW_OWNER, SW_RESTORE, WS_EX_TOOLWINDOW,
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
    /// Window handles, most recent first.
    pub windows: Vec<isize>,
    // TODO(taskbar): pinned apps.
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

unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let out = &mut *(lparam.0 as *mut Vec<RawWindow>);
    if is_app_window(hwnd) {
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
    let own = std::env::current_exe().ok().map(|p| p.to_string_lossy().into_owned());

    let mut order: Vec<String> = Vec::new();
    let mut groups: HashMap<String, AppGroup> = HashMap::new();
    for w in raw {
        if own.as_deref() == Some(w.exe.as_str()) {
            continue;
        }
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
            }
        });
        group.windows.push(w.hwnd.0 as isize);
    }
    order.into_iter().filter_map(|id| groups.remove(&id)).collect()
}

/// Brings a window to the front, restoring it if minimized.
#[tauri::command]
pub fn taskbar_activate(hwnd: isize) -> Result<(), String> {
    let hwnd = HWND(hwnd as *mut _);
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        if !SetForegroundWindow(hwnd).as_bool() {
            return Err("Windows refused to focus that window".into());
        }
    }
    Ok(())
}
