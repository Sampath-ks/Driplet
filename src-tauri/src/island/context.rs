//! Desktop or application? Drives the island's shape: the full pill on the
//! desktop, a thin line while an app window is in front.
//!
//! Event-driven: a WinEvent hook reports foreground changes and
//! minimize/restore, and a slow timer catches the rest (a window closing
//! without a focus event). Shell surfaces (taskbar, Start, task view,
//! menus) and Driplet's own windows are not apps: while one of them is in
//! front, the answer comes from whether any app window is still visible.

use std::sync::{
    atomic::{AtomicBool, Ordering},
    OnceLock,
};

use tauri::{AppHandle, Emitter};
use windows::Win32::{
    Foundation::{BOOL, HWND, LPARAM, TRUE},
    Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED},
    System::Threading::GetCurrentProcessId,
    UI::{
        Accessibility::{SetWinEventHook, HWINEVENTHOOK},
        WindowsAndMessaging::{
            DispatchMessageW, EnumWindows, GetClassNameW, GetForegroundWindow, GetMessageW, GetWindow,
            GetWindowLongPtrW, GetWindowTextLengthW, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
            SetTimer, TranslateMessage, EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND,
            EVENT_SYSTEM_MINIMIZESTART, GWL_EXSTYLE, GW_OWNER, MSG, WINEVENT_OUTOFCONTEXT, WM_TIMER,
            WS_EX_TOOLWINDOW,
        },
    },
};

/// Safety re-check for changes no event reports (a window closing).
const RECHECK_MS: u32 = 1500;

static DESKTOP: AtomicBool = AtomicBool::new(true);
static APP: OnceLock<AppHandle> = OnceLock::new();

/// The desktop itself: wallpaper and icons.
const DESKTOP_CLASSES: &[&str] = &["Progman", "WorkerW"];
/// Shell surfaces and transient UI that are not "an app in front".
const SHELL_CLASSES: &[&str] = &[
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "NotifyIconOverflowWindow",
    "TopLevelWindowForOverflowXamlIsland",
    "Windows.UI.Core.CoreWindow",
    "XamlExplorerHostIslandWindow",
    "MultitaskingViewFrame",
    "ForegroundStaging",
    "TaskListThumbnailWnd",
    "Xaml_WindowedPopupClass",
    "#32768",
];

pub fn is_desktop() -> bool {
    DESKTOP.load(Ordering::Relaxed)
}

pub fn spawn(app: AppHandle) {
    let _ = APP.set(app);
    std::thread::Builder::new()
        .name("island-context".into())
        .spawn(|| unsafe {
            evaluate();
            let flags = WINEVENT_OUTOFCONTEXT;
            let _foreground =
                SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(on_event), 0, 0, flags);
            let _minimize =
                SetWinEventHook(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND, None, Some(on_event), 0, 0, flags);
            let _ = SetTimer(HWND::default(), 0, RECHECK_MS, None);
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
                if msg.message == WM_TIMER {
                    evaluate();
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        })
        .expect("spawn island-context thread");
}

unsafe extern "system" fn on_event(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
    evaluate();
}

fn evaluate() {
    let desktop = unsafe { classify_foreground() };
    if DESKTOP.swap(desktop, Ordering::Relaxed) != desktop {
        if let Some(app) = APP.get() {
            let _ = app.emit("island://desktop", desktop);
        }
    }
    let overlay = unsafe { shell_overlay_in_front() };
    if OVERLAY.swap(overlay, Ordering::Relaxed) != overlay {
        if let Some(app) = APP.get() {
            let _ = app.emit("shell://overlay", overlay);
        }
    }
}

/// A shell flyout or menu (Start, Quick Settings, notifications, a context
/// menu) is in front: the taskbar stays up while the user is in it.
static OVERLAY: AtomicBool = AtomicBool::new(false);

unsafe fn shell_overlay_in_front() -> bool {
    let hwnd = GetForegroundWindow();
    if hwnd.is_invalid() {
        return false;
    }
    let class = class_of(hwnd);
    class != "Shell_TrayWnd" && class != "Shell_SecondaryTrayWnd" && SHELL_CLASSES.contains(&class.as_str())
}

#[tauri::command]
pub fn shell_overlay() -> bool {
    OVERLAY.load(Ordering::Relaxed)
}

unsafe fn class_of(hwnd: HWND) -> String {
    let mut buf = [0u16; 128];
    let len = GetClassNameW(hwnd, &mut buf);
    String::from_utf16_lossy(&buf[..len.max(0) as usize])
}

unsafe fn own_process(hwnd: HWND) -> bool {
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    pid == GetCurrentProcessId()
}

unsafe fn cloaked(hwnd: HWND) -> bool {
    let mut value: u32 = 0;
    let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut value as *mut u32 as *mut _, 4);
    value != 0
}

/// A normal, on-screen application window.
unsafe fn is_visible_app(hwnd: HWND) -> bool {
    if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() || cloaked(hwnd) {
        return false;
    }
    if GetWindowTextLengthW(hwnd) == 0 || own_process(hwnd) {
        return false;
    }
    if GetWindow(hwnd, GW_OWNER).is_ok_and(|owner| !owner.is_invalid()) {
        return false;
    }
    if GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & WS_EX_TOOLWINDOW.0 as isize != 0 {
        return false;
    }
    let class = class_of(hwnd);
    !DESKTOP_CLASSES.contains(&class.as_str()) && !SHELL_CLASSES.contains(&class.as_str())
}

unsafe extern "system" fn find_app(hwnd: HWND, found: LPARAM) -> BOOL {
    if is_visible_app(hwnd) {
        *(found.0 as *mut bool) = true;
        return BOOL(0); // stop
    }
    TRUE
}

unsafe fn any_visible_app() -> bool {
    let mut found = false;
    let _ = EnumWindows(Some(find_app), LPARAM(&mut found as *mut bool as isize));
    found
}

unsafe fn classify_foreground() -> bool {
    let hwnd = GetForegroundWindow();
    if hwnd.is_invalid() {
        return !any_visible_app();
    }
    let class = class_of(hwnd);
    if DESKTOP_CLASSES.contains(&class.as_str()) {
        return true;
    }
    if own_process(hwnd) || SHELL_CLASSES.contains(&class.as_str()) {
        // Start menu over an open app is still "in an app"; the taskbar
        // after Win+M or minimising the last window is the desktop.
        return !any_visible_app();
    }
    if is_visible_app(hwnd) {
        return false;
    }
    // Minimised, cloaked or untitled foreground: judge by what is visible.
    !any_visible_app()
}

#[tauri::command]
pub fn island_desktop() -> bool {
    is_desktop()
}
