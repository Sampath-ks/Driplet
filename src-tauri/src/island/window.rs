//! Positioning and native styling of the island host window.

use tauri::{PhysicalPosition, PhysicalSize, WebviewWindow};
use windows::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowDisplayAffinity, SetWindowLongPtrW, GWL_EXSTYLE,
        WDA_EXCLUDEFROMCAPTURE, WS_EX_LAYERED, WS_EX_TOOLWINDOW,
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
        let wanted = ex | WS_EX_LAYERED.0 as isize | WS_EX_TOOLWINDOW.0 as isize;
        if wanted != ex {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, wanted);
        }
        if capture_debug() {
            return Ok(());
        }
        SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE)
    }
}
