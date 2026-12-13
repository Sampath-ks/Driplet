//! PC stats for the widgets and the game strip, plus fullscreen detection.

use std::{thread, time::Duration};

use serde::Serialize;
use sysinfo::System;
use tauri::{AppHandle, Emitter};
use windows::Win32::UI::Shell::{
    SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
};

const POLL: Duration = Duration::from_secs(2);

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub cpu_percent: f32,
    pub ram_used_mb: u64,
    pub ram_total_mb: u64,
    // TODO(game-strip): GPU load, temperatures and FPS need a vendor or
    // ETW source (PresentMon-style DXGI present events for FPS; LHM/NVML/ADL
    // for GPU and sensors). They stay `None` until that backend lands.
    pub gpu_percent: Option<f32>,
    pub cpu_temp_c: Option<f32>,
    pub gpu_temp_c: Option<f32>,
    pub fps: Option<f32>,
}

/// Whether a fullscreen app (game, presentation, video) owns the screen.
pub fn fullscreen_active() -> bool {
    match unsafe { SHQueryUserNotificationState() } {
        Ok(state) => {
            state == QUNS_RUNNING_D3D_FULL_SCREEN
                || state == QUNS_BUSY
                || state == QUNS_PRESENTATION_MODE
        }
        Err(_) => false,
    }
}

/// Emits `stats://update` every couple of seconds and `game://fullscreen`
/// when a fullscreen app starts or stops. The glass pauses while one runs.
// TODO(game-strip): QUNS_BUSY misses some borderless-windowed games;
// add a foreground-window-covers-monitor check.
pub fn spawn(app: AppHandle) {
    thread::Builder::new()
        .name("system-stats".into())
        .spawn(move || {
            let mut system = System::new();
            let mut was_fullscreen = false;
            loop {
                system.refresh_cpu_usage();
                system.refresh_memory();
                let stats = Stats {
                    cpu_percent: system.global_cpu_usage(),
                    ram_used_mb: system.used_memory() / 1_048_576,
                    ram_total_mb: system.total_memory() / 1_048_576,
                    ..Default::default()
                };
                let _ = app.emit("stats://update", &stats);

                let fullscreen = fullscreen_active();
                if fullscreen != was_fullscreen {
                    was_fullscreen = fullscreen;
                    crate::island::set_glass_paused(&app, fullscreen);
                    let _ = app.emit("game://fullscreen", fullscreen);
                }
                thread::sleep(POLL);
            }
        })
        .expect("failed to spawn the stats thread");
}
