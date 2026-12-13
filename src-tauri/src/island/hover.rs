//! Pointer tracking for the island.
//!
//! The canvas window ignores the pointer (click-through) except while the
//! pointer is on the visible island, so a webview `mouseenter` can never
//! fire on its own. This thread polls the cursor instead, flips click-through
//! on transitions and tells the frontend with `island://hover`.

use std::{
    sync::{atomic::Ordering, Arc},
    thread,
    time::Duration,
};

use tauri::{Emitter, WebviewWindow};
use windows::Win32::{Foundation::POINT, UI::WindowsAndMessaging::GetCursorPos};

use super::IslandShared;

const POLL_IDLE: Duration = Duration::from_millis(33);
const POLL_HOVERING: Duration = Duration::from_millis(16);

pub fn spawn(window: WebviewWindow, shared: Arc<IslandShared>) {
    thread::Builder::new()
        .name("island-hover".into())
        .spawn(move || run(window, shared))
        .expect("failed to spawn the island hover thread");
}

fn run(window: WebviewWindow, shared: Arc<IslandShared>) {
    let mut inside = false;
    // Start click-through; the first hover turns input back on.
    let _ = window.set_ignore_cursor_events(true);

    loop {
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
        let now_inside = rect.contains(point.x - origin_x, point.y - origin_y);

        if now_inside != inside {
            inside = now_inside;
            let _ = window.set_ignore_cursor_events(!inside);
            let _ = window.emit("island://hover", inside);
        }
    }
}
