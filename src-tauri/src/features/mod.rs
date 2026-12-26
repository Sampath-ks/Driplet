//! Island features. Each module owns its background service (if any) and
//! its `#[tauri::command]`s; `lib.rs` wires them up.

pub mod audio;
pub mod audio_devices;
pub mod brightness;
pub mod clipboard;
pub mod focus;
pub mod media;
pub mod mic_monitor;
pub mod obs;
pub mod power;
pub mod reminders;
pub mod shelf;
pub mod system_stats;

use serde::Serialize;

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    /// Backend works end to end.
    Ready,
    /// Works, with known gaps (see `note`).
    Partial,
    /// Not built yet.
    Planned,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FeatureInfo {
    pub id: &'static str,
    pub status: Status,
    pub note: &'static str,
}

const fn f(id: &'static str, status: Status, note: &'static str) -> FeatureInfo {
    FeatureInfo { id, status, note }
}

/// The single source of truth for what the backend can do today. The
/// frontend greys out tabs that are still `Planned`.
pub const CATALOG: &[FeatureInfo] = &[
    f("media", Status::Partial, "GSMTC polling; move to session change events"),
    f("lyrics", Status::Planned, "LRCLIB lookup by title/artist/duration, synced to media position"),
    f("volume", Status::Ready, ""),
    f("mic-mute", Status::Ready, "Ctrl+Alt+M mutes every active microphone"),
    f("call-timer", Status::Ready, "consent-store polling"),
    f("stats", Status::Partial, "CPU/RAM only; GPU, temps and FPS need a sensor/ETW backend"),
    f("game-mode", Status::Partial, "fullscreen via SHQueryUserNotificationState; borderless check missing"),
    f("clipboard", Status::Partial, "text and links; images and files pending"),
    f("shelf", Status::Partial, "drop in works; native drag out pending"),
    f("reminders", Status::Ready, ""),
    f("quick-settings", Status::Partial, "brightness (WMI/DDC/CI), power mode, audio output and focus timer work; Wi-Fi, Bluetooth and night light pending"),
    f("flyouts", Status::Planned, "hide the system volume/brightness OSD and show ours"),
    f("capture", Status::Planned, "screenshot, snip and recording (Windows.Graphics.Capture)"),
    f("notifications", Status::Planned, "UserNotificationListener; needs package identity (MSIX or sparse package)"),
    f("send-to-phone", Status::Planned, "LAN HTTP server with one-time token + QR code"),
    f("phone-remote", Status::Planned, "LAN WebSocket: trackpad (SendInput), media keys, launcher"),
    f("widgets", Status::Partial, "clock and stats; weather, world clock, photos, batteries pending"),
    f("web-drawer", Status::Planned, "pinned sites in a child webview under the island"),
    f("agents", Status::Planned, "status files / hooks from Claude Code, Codex and others"),
    f("stream", Status::Partial, "OBS WebSocket status and record toggle work; Twitch/YouTube chat drawer pending"),
    f("taskbar", Status::Planned, "bottom bar replacing the Windows taskbar (AppBar + shell hook)"),
];

#[tauri::command]
pub fn features_catalog() -> Vec<FeatureInfo> {
    CATALOG.to_vec()
}

/// Reads the real devices of the PC it runs on; opt in with
/// `cargo test --lib -- --ignored --nocapture live_probe`.
#[cfg(test)]
mod live_probe {
    #[test]
    #[ignore]
    fn live_probe() {
        let outputs = super::audio_devices::outputs().expect("audio outputs");
        for output in &outputs {
            println!("output: {} [{}] default={}", output.name, output.kind, output.is_default);
        }
        assert!(outputs.iter().filter(|o| o.is_default).count() <= 1);
        println!("brightness: {:?}", super::brightness::read());
        println!("power: {:?}", super::power::read());
    }
}

#[cfg(test)]
mod live_write {
    /// Writes the current brightness back (no visible change) to prove the path.
    #[test]
    #[ignore]
    fn brightness_roundtrip() {
        let now = super::brightness::read();
        println!("read: {now:?}");
        println!("write: {:?}", super::brightness::write(now.level));
    }
}
