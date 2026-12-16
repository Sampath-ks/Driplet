//! Power-aware glass quality.
//!
//! The user picks Auto (default), High or Battery Saver. Auto resolves
//! against the power state:
//! - on the charger (or a PC without a battery)  -> High
//! - Windows battery saver on, or battery <= 20% -> Efficiency
//! - otherwise on battery                         -> the engine's own Auto,
//!   which weighs the GPU class and battery state itself.
//!
//! The resolved tier is written into the shared material's `quality`; the
//! glass engine re-reads the file and switches tiers in place, with no
//! surface recreated. Power state is a cheap syscall, checked every few
//! seconds and immediately after a settings change.

use std::time::Duration;

use liquid_glass::QualityMode;
use serde::Serialize;
use tauri::{AppHandle, Manager};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

use crate::{settings::GlassQuality, AppSettings};

const POLL: Duration = Duration::from_secs(3);
const LOW_BATTERY_PERCENT: u8 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PowerState {
    pub on_charger: bool,
    pub battery_saver: bool,
    /// 0–100, or `None` without a battery.
    pub battery_percent: Option<u8>,
}

pub fn power_state() -> PowerState {
    let mut status = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut status) }.is_err() {
        // Unknown: behave like a desktop.
        return PowerState { on_charger: true, battery_saver: false, battery_percent: None };
    }
    let no_battery = status.BatteryFlag == 128;
    PowerState {
        on_charger: no_battery || status.ACLineStatus == 1,
        battery_saver: status.SystemStatusFlag == 1,
        battery_percent: (!no_battery && status.BatteryLifePercent <= 100).then_some(status.BatteryLifePercent),
    }
}

pub fn resolve(choice: GlassQuality, power: PowerState) -> QualityMode {
    match choice {
        GlassQuality::High => QualityMode::High,
        GlassQuality::BatterySaver => QualityMode::Efficiency,
        GlassQuality::Auto if power.on_charger => QualityMode::High,
        GlassQuality::Auto
            if power.battery_saver || power.battery_percent.is_some_and(|p| p <= LOW_BATTERY_PERCENT) =>
        {
            QualityMode::Efficiency
        }
        GlassQuality::Auto => QualityMode::Auto,
    }
}

/// Writes the resolved tier into the shared material when it differs.
pub fn apply(app: &AppHandle) -> QualityMode {
    let choice = app.state::<AppSettings>().0.lock().unwrap().glass_quality;
    let target = resolve(choice, power_state());
    let mut material = liquid_glass::broker::read_material();
    if material.quality != target {
        material.quality = target;
        if let Err(error) = liquid_glass::broker::write_material(&material) {
            log::warn!("could not switch glass quality: {error}");
        }
    }
    target
}

pub fn spawn(app: AppHandle) {
    std::thread::Builder::new()
        .name("glass-quality".into())
        .spawn(move || loop {
            apply(&app);
            std::thread::sleep(POLL);
        })
        .expect("spawn glass-quality thread");
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QualityStatus {
    power: PowerState,
    choice: GlassQuality,
    /// The tier in use: "high" | "auto" | "balanced" | "efficiency".
    applied: QualityMode,
}

#[tauri::command]
pub fn glass_quality_status(app: AppHandle) -> QualityStatus {
    let applied = apply(&app);
    QualityStatus {
        power: power_state(),
        choice: app.state::<AppSettings>().0.lock().unwrap().glass_quality,
        applied,
    }
}
