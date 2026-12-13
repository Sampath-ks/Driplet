//! Island features. Each module owns its background service (if any) and
//! its `#[tauri::command]`s; `lib.rs` wires them up.

pub mod audio;
pub mod clipboard;
pub mod media;
pub mod mic_monitor;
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
    f("quick-settings", Status::Planned, "Wi-Fi/Bluetooth (Windows.Devices.Radios), brightness (WMI/DDC), night light, focus, power mode"),
    f("flyouts", Status::Planned, "hide the system volume/brightness OSD and show ours"),
    f("capture", Status::Planned, "screenshot, snip and recording (Windows.Graphics.Capture)"),
    f("notifications", Status::Planned, "UserNotificationListener; needs package identity (MSIX or sparse package)"),
    f("send-to-phone", Status::Planned, "LAN HTTP server with one-time token + QR code"),
    f("phone-remote", Status::Planned, "LAN WebSocket: trackpad (SendInput), media keys, launcher"),
    f("widgets", Status::Partial, "clock and stats; weather, world clock, photos, batteries pending"),
    f("web-drawer", Status::Planned, "pinned sites in a child webview under the island"),
    f("agents", Status::Planned, "status files / hooks from Claude Code, Codex and others"),
    f("stream", Status::Planned, "Twitch/YouTube chat drawer, OBS WebSocket recording pill"),
    f("taskbar", Status::Planned, "bottom bar replacing the Windows taskbar (AppBar + shell hook)"),
];

#[tauri::command]
pub fn features_catalog() -> Vec<FeatureInfo> {
    CATALOG.to_vec()
}
