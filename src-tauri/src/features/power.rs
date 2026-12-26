//! Power mode: the Settings → System → Power "Power mode" slider
//! (Best power efficiency / Balanced / Best performance).
//!
//! Windows stores it as the active power *overlay* scheme. The two
//! `powrprof.dll` functions that read and set it are exported but not in
//! the Windows SDK headers, so they are looked up at run time; when they are
//! missing (old builds, some OEM images) the feature reports itself
//! unsupported instead of failing.

use std::{thread, time::Duration};

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use windows::{
    core::{s, w, GUID},
    Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW},
};

const EFFICIENCY: GUID = GUID::from_u128(0x961cc777_2547_4f9d_8174_7d86181b8a7a);
const BALANCED: GUID = GUID::zeroed();
const PERFORMANCE: GUID = GUID::from_u128(0xded574b5_45a0_4f42_8737_46345c09c238);
/// "Better battery" on some builds; shown as efficiency.
const BETTER_BATTERY: GUID = GUID::from_u128(0x3af9b8d9_7c97_431d_ad78_34a8bfea439f);

type GetOverlay = unsafe extern "system" fn(*mut GUID) -> u32;
type SetOverlay = unsafe extern "system" fn(*const GUID) -> u32;

fn functions() -> Option<(GetOverlay, SetOverlay)> {
    unsafe {
        let module = LoadLibraryW(w!("powrprof.dll")).ok()?;
        let get = GetProcAddress(module, s!("PowerGetEffectiveOverlayScheme"))?;
        let set = GetProcAddress(module, s!("PowerSetActiveOverlayScheme"))?;
        Some((std::mem::transmute::<_, GetOverlay>(get), std::mem::transmute::<_, SetOverlay>(set)))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PowerMode {
    pub supported: bool,
    /// "efficiency" | "balanced" | "performance" | "custom"
    pub mode: &'static str,
}

pub fn read() -> PowerMode {
    let Some((get, _)) = functions() else { return PowerMode { supported: false, mode: "balanced" } };
    let mut guid = GUID::zeroed();
    if unsafe { get(&mut guid) } != 0 {
        return PowerMode { supported: false, mode: "balanced" };
    }
    let mode = match guid {
        g if g == EFFICIENCY || g == BETTER_BATTERY => "efficiency",
        g if g == BALANCED => "balanced",
        g if g == PERFORMANCE => "performance",
        _ => "custom",
    };
    PowerMode { supported: true, mode }
}

pub fn write(mode: &str) -> Result<PowerMode, String> {
    let (_, set) = functions().ok_or("power modes are not available on this PC")?;
    let guid = match mode {
        "efficiency" => EFFICIENCY,
        "balanced" => BALANCED,
        "performance" => PERFORMANCE,
        other => return Err(format!("unknown power mode {other}")),
    };
    let code = unsafe { set(&guid) };
    if code != 0 {
        return Err(format!("Windows refused that power mode (error {code})"));
    }
    Ok(read())
}

/// Follows changes made elsewhere (Windows Settings, the battery flyout,
/// plugging in). Reading the mode is a cheap local call.
pub fn spawn(app: AppHandle) {
    thread::Builder::new()
        .name("power-mode-watch".into())
        .spawn(move || {
            let mut last = read();
            let _ = app.emit("power://mode", last);
            crate::tray::sync_power(&app, last);
            loop {
                thread::sleep(Duration::from_secs(2));
                let now = read();
                if now != last {
                    last = now;
                    crate::tray::sync_power(&app, now);
                    let _ = app.emit("power://mode", now);
                }
            }
        })
        .expect("spawn power watcher");
}

#[tauri::command]
pub fn power_mode_get() -> PowerMode {
    read()
}

#[tauri::command]
pub fn power_mode_set(app: AppHandle, mode: String) -> Result<PowerMode, String> {
    let now = write(&mode)?;
    crate::tray::sync_power(&app, now);
    let _ = app.emit("power://mode", now);
    Ok(now)
}
