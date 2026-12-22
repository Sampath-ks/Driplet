//! Makes Driplet's transparent overlays real popup windows.
//!
//! tao creates every window with title-bar styles (`WS_CAPTION`,
//! `WS_THICKFRAME`, ...) and hides the frame itself, even with
//! `decorations: false`, and re-applies those styles after creation. On
//! Windows 11 build 26300 (since Dec 2026) DWM then draws its own dark frame,
//! with minimize/maximize/close buttons, under the transparent content: the
//! island and taskbar turned into opaque dark boxes with no glass visible.
//! Every transparent Tauri window does it, not only Driplet's.
//!
//! A window that is a popup from creation on and never gets those styles
//! stays transparent. So a thread-local CBT hook on the main thread (tao
//! creates all windows on its event-loop thread) turns the overlays into
//! popups as they are created, and subclasses them so tao cannot put the
//! frame styles back later. Ordinary windows (Settings, Glass Lab) keep
//! their frame.

use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    System::Threading::GetCurrentThreadId,
    UI::{
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::{
            CallNextHookEx, SetWindowLongPtrW, SetWindowsHookExW, CBT_CREATEWNDW, GWL_STYLE, HCBT_CREATEWND,
            HHOOK, STYLESTRUCT, WH_CBT, WM_STYLECHANGING, WS_CAPTION, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_POPUP,
            WS_SYSMENU, WS_THICKFRAME,
        },
    },
};

/// Titles of the transparent overlay windows (tauri.conf.json, menu.rs,
/// glasslab.rs).
const OVERLAY_TITLES: [&str; 4] = ["Driplet", "Driplet Taskbar", "Driplet menu", "Glass Lab lens"];

const FRAME: u32 = WS_CAPTION.0 | WS_THICKFRAME.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0 | WS_MAXIMIZEBOX.0;
const SUBCLASS_ID: usize = 0x4452_5050; // "DRPP"

unsafe extern "system" fn keep_popup(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    if msg == WM_STYLECHANGING && wparam.0 as i32 == GWL_STYLE.0 {
        let style = &mut *(lparam.0 as *mut STYLESTRUCT);
        if style.styleNew & FRAME != 0 {
            style.styleNew = (style.styleNew & !FRAME) | WS_POPUP.0;
        }
    }
    DefSubclassProc(hwnd, msg, wparam, lparam)
}

unsafe extern "system" fn on_create(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HCBT_CREATEWND as i32 {
        let create = &mut *(lparam.0 as *mut CBT_CREATEWNDW);
        if let Some(cs) = create.lpcs.as_mut() {
            let title = if cs.lpszName.is_null() { String::new() } else { cs.lpszName.to_string().unwrap_or_default() };
            if OVERLAY_TITLES.contains(&title.as_str()) {
                let hwnd = HWND(wparam.0 as *mut _);
                cs.style = (cs.style & !(FRAME as i32)) | WS_POPUP.0 as i32;
                SetWindowLongPtrW(hwnd, GWL_STYLE, cs.style as isize);
                let _ = SetWindowSubclass(hwnd, Some(keep_popup), SUBCLASS_ID, 0);
            }
        }
    }
    CallNextHookEx(HHOOK::default(), code, wparam, lparam)
}

/// Installs the hook for the calling thread. Call on the main thread before
/// the Tauri app (and so any window) is built.
pub fn install() {
    unsafe {
        if let Err(error) = SetWindowsHookExW(WH_CBT, Some(on_create), None, GetCurrentThreadId()) {
            eprintln!("[popup] creation hook unavailable, overlays may render opaque: {error}");
        }
    }
}
