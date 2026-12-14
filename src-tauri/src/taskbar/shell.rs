//! Hides the Windows taskbar while Driplet's taskbar is on, and brings it
//! back when it is switched off or Driplet exits.
//!
//! If Driplet is killed while the Windows taskbar is hidden, restarting
//! Explorer (or switching taskbar mode off and on) shows it again.

use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::HWND,
        UI::WindowsAndMessaging::{FindWindowExW, FindWindowW, ShowWindow, SW_HIDE, SW_SHOW},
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

pub fn set_windows_taskbar_visible(visible: bool) {
    for hwnd in taskbar_windows() {
        unsafe {
            let _ = ShowWindow(hwnd, if visible { SW_SHOW } else { SW_HIDE });
        }
    }
}
