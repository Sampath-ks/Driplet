//! Positioning and native styling of the island host window.

use tauri::{PhysicalPosition, PhysicalSize, WebviewWindow};
use windows::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowLongPtrW, GetWindowThreadProcessId, IsWindow, SetForegroundWindow,
        SetWindowDisplayAffinity, SetWindowLongPtrW, GWL_EXSTYLE,
        WDA_EXCLUDEFROMCAPTURE, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
    },
};

use super::geometry::{CANVAS_HEIGHT, CANVAS_WIDTH, FLOATING_TOP_GAP};
use crate::settings::Placement;

/// Places the canvas on the primary monitor for the chosen placement and
/// returns its top-left corner in screen pixels.
pub fn position(window: &WebviewWindow, placement: Placement) -> tauri::Result<(i32, i32)> {
    window.set_size(PhysicalSize::new(CANVAS_WIDTH, CANVAS_HEIGHT))?;

    let monitor = window
        .primary_monitor()?
        .or(window.current_monitor()?)
        .ok_or(tauri::Error::WindowNotFound)?;
    let origin = monitor.position();
    let size = monitor.size();
    let (w, h) = (CANVAS_WIDTH as i32, CANVAS_HEIGHT as i32);
    let center_x = origin.x + (size.width as i32 - w) / 2;
    let center_y = origin.y + (size.height as i32 - h) / 2;

    // TODO(placement): Left/Right need a vertical island layout in the
    // frontend; for now they reuse the horizontal card at the edge.
    let (x, y) = match placement {
        Placement::Notch => (center_x, origin.y),
        Placement::Island => (center_x, origin.y + FLOATING_TOP_GAP),
        Placement::Left => (origin.x, center_y),
        Placement::Right => (origin.x + size.width as i32 - w, center_y),
    };
    window.set_position(PhysicalPosition::new(x, y))?;
    Ok((x, y))
}

/// `DRIPLET_CAPTURE_DEBUG=1` leaves overlays visible to screenshots so the UI
/// can be inspected. The glass then refracts its own UI, which is fine for
/// a look but not for real use.
pub fn capture_debug() -> bool {
    std::env::var_os("DRIPLET_CAPTURE_DEBUG").is_some_and(|v| v == "1")
}

/// Native styles the glass crate needs on its host:
/// - `WS_EX_LAYERED` so the transparent webview composes over the glass;
/// - excluded from capture so the Global feed never refracts the island's
///   own UI (which would feed back into itself);
/// - `WS_EX_TOOLWINDOW` keeps it out of Alt+Tab.
pub fn apply_host_styles(hwnd: isize) -> windows::core::Result<()> {
    let hwnd = HWND(hwnd as *mut _);
    unsafe {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        // NOACTIVATE from the start: the first show must not take focus.
        let wanted =
            ex | WS_EX_LAYERED.0 as isize | WS_EX_TOOLWINDOW.0 as isize | WS_EX_NOACTIVATE.0 as isize;
        if wanted != ex {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, wanted);
        }
        strip_frame(hwnd);
        if capture_debug() {
            return Ok(());
        }
        SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE)
    }
}

/// Set while a screenshot is being taken with Driplet's overlays in it.
pub static CAPTURE_HANDOFF: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Adds or removes `WS_EX_LAYERED`. A layered host whose content comes only
/// from its webview is invisible to screenshots except as an opaque dark
/// fill, so for the length of a capture (glass frozen) it is made a plain
/// transparent window, which screenshots compose correctly.
pub fn set_layered(hwnd: HWND, layered: bool) {
    unsafe {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let wanted = if layered {
            ex | WS_EX_LAYERED.0 as isize
        } else {
            ex & !(WS_EX_LAYERED.0 as isize)
        };
        if wanted != ex {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, wanted);
        }
    }
}

/// Removes the caption/frame styles tao keeps on undecorated windows. They
/// are invisible on screen, but a screenshot of an overlay draws them as a
/// dark frame with minimize/maximize/close buttons. Overlays are popups.
pub fn strip_frame(hwnd: HWND) {
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, GWL_STYLE, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
        WS_CAPTION, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU, WS_THICKFRAME,
    };
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        let frame = (WS_CAPTION.0 | WS_THICKFRAME.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0 | WS_MAXIMIZEBOX.0) as isize;
        let wanted = (style & !frame) | WS_POPUP.0 as isize;
        if wanted != style {
            SetWindowLongPtrW(hwnd, GWL_STYLE, wanted);
            let _ = SetWindowPos(
                hwnd,
                None,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
    }
}

/// Runs `show` (anything that shows an overlay) without letting Driplet
/// keep the keyboard focus. Showing can activate an overlay despite
/// `WS_EX_NOACTIVATE`: hiding the shell taskbar that held the focus hands
/// it to the next topmost window, and the glass and tao activate on their
/// own schedule. So the window that had the focus before is remembered and
/// given it back if, over the next moments, the focus lands on Driplet.
pub fn without_stealing_focus<T>(show: impl FnOnce() -> T) -> T {
    let previous = unsafe { GetForegroundWindow() };
    let previous_addr = previous.0 as isize;
    let result = show();
    if previous.0.is_null() || is_own(previous) {
        return result;
    }
    std::thread::spawn(move || {
        for delay in [0u64, 150, 450, 900] {
            std::thread::sleep(std::time::Duration::from_millis(delay));
            let previous = HWND(previous_addr as *mut _);
            let now = unsafe { GetForegroundWindow() };
            if is_own(now) && unsafe { IsWindow(previous) }.as_bool() {
                unsafe {
                    let _ = SetForegroundWindow(previous);
                }
            }
        }
    });
    result
}

fn is_own(hwnd: HWND) -> bool {
    if hwnd.0.is_null() {
        return false;
    }
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    // Only Driplet's overlays (tool windows) count as stolen focus: an
    // ordinary window such as Settings is meant to take it.
    let ex = unsafe {
        windows::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(
            hwnd,
            windows::Win32::UI::WindowsAndMessaging::GWL_EXSTYLE,
        )
    } as u32;
    pid == std::process::id() && ex & windows::Win32::UI::WindowsAndMessaging::WS_EX_TOOLWINDOW.0 != 0
}

/// Click-through on or off, keeping `WS_EX_LAYERED` set.
///
/// Tao's `set_ignore_cursor_events(false)` clears `WS_EX_LAYERED` along with
/// `WS_EX_TRANSPARENT`, and tao rewrites the extended style on show/hide and
/// similar calls. A capture-excluded host that is not layered shows up in the
/// glass backdrop as a black block where its webview content is, so this is
/// re-asserted on every hover poll (a no-op when nothing changed).
///
/// `WS_EX_NOACTIVATE` keeps the overlay from ever stealing keyboard focus
/// from the user's app (on show, or on a click). `activatable_on_hover`
/// lifts it while the pointer is on the shape, for hosts with text fields
/// (the island's panels); the taskbar never takes focus, like the shell's.
pub fn set_host_input(hwnd: isize, click_through: bool, activatable_on_hover: bool) {
    let hwnd = HWND(hwnd as *mut _);
    unsafe {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let transparent = WS_EX_TRANSPARENT.0 as isize;
        let no_activate = WS_EX_NOACTIVATE.0 as isize;
        // During a screenshot hand-off the hosts are briefly not layered
        // (see `set_layered`): leave that alone until it ends.
        let layered = if CAPTURE_HANDOFF.load(std::sync::atomic::Ordering::SeqCst) {
            0
        } else {
            WS_EX_LAYERED.0 as isize
        };
        let mut wanted = ex | layered;
        if click_through {
            wanted |= transparent;
        } else {
            wanted &= !transparent;
        }
        if click_through || !activatable_on_hover {
            wanted |= no_activate;
        } else {
            wanted &= !no_activate;
        }
        if wanted != ex {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, wanted);
        }
    }
    // tao re-applies its styles on show/hide: keep the frame off too.
    strip_frame(hwnd);
}
