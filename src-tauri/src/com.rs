//! COM / WinRT apartment setup for worker threads.

use std::cell::Cell;

use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

thread_local! {
    static INITIALIZED: Cell<bool> = const { Cell::new(false) };
}

/// Joins the multithreaded apartment once per thread. Core Audio and the
/// WinRT media APIs need it; blocking `.get()` on WinRT async operations
/// must never run on the UI (STA) thread.
pub fn ensure_mta() {
    INITIALIZED.with(|done| {
        if !done.get() {
            // S_FALSE (already initialized) is fine; a mode clash means the
            // thread is already usable for our calls, so the result is ignored.
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            done.set(true);
        }
    });
}
