//! Pointer tracking for overlay canvases (the island and the taskbar).
//!
//! A canvas window ignores the pointer (click-through) except while the
//! pointer is on its visible shape, so a webview `mouseenter` can never fire
//! on its own. This thread polls the cursor instead, tests it against the
//! exact silhouette the glass draws (rounded-rect SDF, see
//! [`IslandRect::contains`]), flips click-through on transitions and tells
//! the frontend with `<event>`.
//!
//! The island gets a bool on transitions. The taskbar (`Payload::Pointer`)
//! also gets the pointer position on every poll that moved it, so ONE
//! ordered channel drives its liquid deformation: the leave event is always
//! the last word, and no stray webview mousemove queued behind it can
//! re-arm the wave (that race left the bulge frozen after a fast exit).

use std::{
    sync::{atomic::Ordering, Arc},
    thread,
    time::Duration,
};

use serde::Serialize;
use tauri::{Emitter, WebviewWindow};
use windows::Win32::{Foundation::POINT, UI::WindowsAndMessaging::GetCursorPos};

use super::IslandShared;

const POLL_IDLE: Duration = Duration::from_millis(33);
const POLL_HOVERING: Duration = Duration::from_millis(16);
/// Repeats of a leave event, one every LEAVE_ECHO_EVERY idle polls (~330 ms).
const LEAVE_ECHOES: u32 = 3;
const LEAVE_ECHO_EVERY: u32 = 10;

/// What the hover event carries.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Payload {
    /// `true` / `false` on enter / leave.
    Bool,
    /// [`PointerEvent`] on enter, leave and every move while inside.
    Pointer,
}

/// Canvas-relative pointer state (physical px = CSS px at scale 1).
#[derive(Clone, Copy, Serialize)]
pub struct PointerEvent {
    pub inside: bool,
    pub x: i32,
    pub y: i32,
}

pub fn spawn(window: WebviewWindow, shared: Arc<IslandShared>, event: &'static str, payload: Payload) {
    thread::Builder::new()
        .name(format!("hover:{}", window.label()))
        .spawn(move || run(window, shared, event, payload))
        .expect("failed to spawn a hover thread");
}

fn run(window: WebviewWindow, shared: Arc<IslandShared>, event: &'static str, payload: Payload) {
    let mut inside = false;
    let mut last = (i32::MIN, i32::MIN);
    let mut leave_echo = 0u32;
    // The island has text fields; the taskbar never takes focus.
    let activatable = payload == Payload::Bool;
    let Ok(hwnd) = window.hwnd().map(|h| h.0 as isize) else {
        return;
    };

    loop {
        // Start click-through; the first hover turns input back on. Applied
        // every poll so a style rewrite by tao is repaired within a frame.
        super::window::set_host_input(hwnd, !inside, activatable);
        thread::sleep(if inside { POLL_HOVERING } else { POLL_IDLE });
        if shared.shutdown.load(Ordering::Relaxed) {
            break;
        }

        let mut point = POINT::default();
        if unsafe { GetCursorPos(&mut point) }.is_err() {
            continue;
        }

        let (origin_x, origin_y) = *shared.origin.lock().unwrap();
        let rect = *shared.rect.lock().unwrap();
        let (x, y) = (point.x - origin_x, point.y - origin_y);
        let now_inside = rect.contains(x, y);
        let changed = now_inside != inside;

        if changed {
            inside = now_inside;
            super::window::set_host_input(hwnd, !inside, activatable);
        }
        match payload {
            Payload::Bool if changed => {
                let _ = window.emit(event, inside);
            }
            Payload::Pointer if changed || (inside && (x, y) != last) => {
                last = (x, y);
                // A leave is repeated a few times (idempotent on the
                // frontend): one lost event must never strand the wave.
                leave_echo = if inside { 0 } else { LEAVE_ECHOES * LEAVE_ECHO_EVERY };
                let _ = window.emit(event, PointerEvent { inside, x, y });
            }
            Payload::Pointer if !inside && leave_echo > 0 => {
                leave_echo -= 1;
                if leave_echo % LEAVE_ECHO_EVERY == 0 {
                    let _ = window.emit(event, PointerEvent { inside: false, x, y });
                }
            }
            _ => {}
        }
    }
}
