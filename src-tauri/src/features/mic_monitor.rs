//! Detects when any app is using a microphone, to run the call timer.
//!
//! Windows records microphone use per app under the CapabilityAccessManager
//! consent store: an entry whose `LastUsedTimeStop` is 0 while
//! `LastUsedTimeStart` is set is recording right now. This is the same data
//! that drives the mic icon in the system tray.

use std::{thread, time::Duration};

use tauri::{AppHandle, Emitter};
use winreg::{enums::HKEY_CURRENT_USER, RegKey};

const CONSENT_STORE: &str =
    r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone";
const POLL: Duration = Duration::from_millis(1000);

fn key_in_use(key: &RegKey) -> bool {
    let start: u64 = key.get_value("LastUsedTimeStart").unwrap_or(0);
    let stop: u64 = key.get_value("LastUsedTimeStop").unwrap_or(1);
    start != 0 && stop == 0
}

/// Names of apps currently holding a microphone (packaged app ids and,
/// under `NonPackaged`, exe paths with `#` for `\`).
pub fn apps_using_mic() -> Vec<String> {
    let Ok(store) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(CONSENT_STORE) else {
        return Vec::new();
    };
    let mut users = Vec::new();
    for name in store.enum_keys().flatten() {
        let Ok(key) = store.open_subkey(&name) else { continue };
        if name == "NonPackaged" {
            for exe in key.enum_keys().flatten() {
                if key.open_subkey(&exe).map_or(false, |k| key_in_use(&k)) {
                    users.push(exe.replace('#', "\\"));
                }
            }
        } else if key_in_use(&key) {
            users.push(name);
        }
    }
    users
}

/// Emits `mic://in-use` with the list of apps whenever it changes.
pub fn spawn(app: AppHandle) {
    thread::Builder::new()
        .name("mic-monitor".into())
        .spawn(move || {
            let mut last: Vec<String> = Vec::new();
            loop {
                let now = apps_using_mic();
                if now != last {
                    let _ = app.emit("mic://in-use", &now);
                    last = now;
                }
                thread::sleep(POLL);
            }
        })
        .expect("failed to spawn the mic monitor thread");
}
