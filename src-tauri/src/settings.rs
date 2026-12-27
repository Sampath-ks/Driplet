//! User settings: one JSON file in %APPDATA%\Driplet. Nothing leaves the PC.

use std::{fs, path::PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Placement {
    /// Hangs from the top edge like a hardware notch.
    #[default]
    Notch,
    /// Floats a few pixels below the top edge.
    Island,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Theme {
    #[default]
    LiquidGlass,
    Black,
    Graphite,
    Acrylic,
    Soft,
}

/// How hard the liquid glass works.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GlassQuality {
    /// High on the charger; on battery the engine adapts (efficient tier on
    /// integrated GPUs), and Windows battery saver forces the efficient tier.
    #[default]
    Auto,
    /// Maximum fidelity everywhere.
    High,
    /// Efficient tier everywhere.
    BatterySaver,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub placement: Placement,
    pub theme: Theme,
    /// Collapsed island size in logical pixels.
    pub compact_width: u32,
    pub compact_height: u32,
    pub corner_radius: f32,
    /// Delay before a resting pointer opens the island.
    pub hover_open_delay_ms: u32,
    /// Stay out of sight until hovered; alerts still surface.
    pub hover_only: bool,
    pub replace_system_flyouts: bool,
    pub mic_mute_hotkey: String,
    pub lyrics_enabled: bool,
    pub clipboard_history_limit: usize,
    pub game_strip_enabled: bool,
    pub launch_at_login: bool,
    /// Show the glass dock along the bottom edge.
    pub taskbar_mode: bool,
    pub glass_quality: GlassQuality,
    /// The collapsed line shown while an app is in front (logical px).
    pub line_width: u32,
    pub line_thickness: f32,
    /// The hover-expanded island: a large, round capsule (logical px).
    pub expanded_width: u32,
    pub expanded_height: u32,
    pub expanded_radius: f32,

    // ---- General
    pub island_enabled: bool,
    /// Off: every spring snaps straight to its target.
    pub animations_enabled: bool,
    pub appearance: Appearance,
    /// Make the glass visible to Print Screen / Win+Shift+S (see screenshot.rs).
    pub screenshot_visible: bool,

    // ---- Water deformation (taskbar)
    pub water_enabled: bool,
    /// Peak rise of the liquid swell above the bar edge (logical px).
    pub water_max_displacement: f32,
    /// Half-width of the swell around the pointer (logical px).
    pub water_radius: f32,
    /// Spring period of the swell (seconds): lower is snappier.
    pub water_period: f32,
    /// Damping ratio: 1 = critically damped, no overshoot.
    pub water_damping: f32,
    /// How much of the swell survives near the rounded ends (0..1).
    pub water_corner_sensitivity: f32,

    // ---- Taskbar
    pub taskbar_visibility: TaskbarVisibility,
    pub taskbar_hide_delay_ms: u32,
    pub taskbar_reveal_ms: u32,
    pub taskbar_icon_size: u32,
    pub taskbar_bottom_margin: u32,
    pub taskbar_show_tray: bool,
    pub taskbar_show_media: bool,
    pub taskbar_show_clock: bool,
    pub taskbar_show_indicators: bool,

    // ---- Island
    /// Collapse to the thin line while an app is in front.
    pub island_app_aware: bool,
    /// Step aside (island and taskbar) while a fullscreen app or game runs.
    pub hide_in_fullscreen: bool,
    /// Peek the island open when the volume changes (keys, mixer, Driplet).
    pub island_volume_popup: bool,
    /// Peek the island open when the brightness changes.
    pub island_brightness_popup: bool,

    // ---- Performance
    pub show_diagnostics: bool,

    /// Settings layout revision, for one-time migrations (`migrate`). A file
    /// without it predates revisions, so it reads as 0, not the default.
    #[serde(default)]
    pub layout_version: u32,
}

/// The revision `Settings::default()` is written in.
const LAYOUT_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TaskbarVisibility {
    /// Visible on the desktop, hidden while an app is in front.
    #[default]
    Smart,
    Always,
    AutoHide,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            placement: Placement::default(),
            theme: Theme::default(),
            compact_width: 240,
            compact_height: 38,
            corner_radius: 19.0,
            hover_open_delay_ms: 120,
            hover_only: false,
            replace_system_flyouts: true,
            mic_mute_hotkey: "Ctrl+Alt+M".into(),
            lyrics_enabled: true,
            clipboard_history_limit: 200,
            game_strip_enabled: true,
            launch_at_login: false,
            taskbar_mode: false,
            glass_quality: GlassQuality::Auto,
            line_width: 136,
            line_thickness: 4.0,
            expanded_width: 470,
            expanded_height: 224,
            expanded_radius: 52.0,
            island_enabled: true,
            animations_enabled: true,
            appearance: Appearance::System,
            screenshot_visible: true,
            water_enabled: true,
            water_max_displacement: 18.0,
            water_radius: 110.0,
            water_period: 0.34,
            water_damping: 0.95,
            water_corner_sensitivity: 0.3,
            taskbar_visibility: TaskbarVisibility::Smart,
            taskbar_hide_delay_ms: 450,
            taskbar_reveal_ms: 220,
            taskbar_icon_size: 30,
            taskbar_bottom_margin: 6,
            taskbar_show_tray: true,
            taskbar_show_media: true,
            taskbar_show_clock: true,
            taskbar_show_indicators: true,
            island_app_aware: true,
            hide_in_fullscreen: true,
            island_volume_popup: true,
            island_brightness_popup: true,
            show_diagnostics: false,
            layout_version: LAYOUT_VERSION,
        }
    }
}

pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("Driplet")
}

fn settings_path() -> PathBuf {
    data_dir().join("settings.json")
}

/// Loads settings, falling back to defaults when the file is missing or
/// unreadable (a corrupt file must never stop the island from starting).
pub fn load() -> Settings {
    let mut settings: Settings = fs::read_to_string(settings_path())
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    migrate(&mut settings);
    settings
}

/// One-time upgrades of settings saved by older versions.
///
/// Layout 1: island sizes became logical (DPI-aware) pixels and the brief's
/// larger sizes became the defaults. Values still at the old defaults move
/// to the new ones; values the user changed are kept.
fn migrate(settings: &mut Settings) {
    if settings.layout_version >= LAYOUT_VERSION {
        return;
    }
    let new = Settings::default();
    if (settings.compact_width, settings.compact_height) == (200, 34) && settings.corner_radius == 17.0 {
        settings.compact_width = new.compact_width;
        settings.compact_height = new.compact_height;
        settings.corner_radius = new.corner_radius;
    }
    if settings.line_width == 160 {
        settings.line_width = new.line_width;
    }
    if (settings.expanded_width, settings.expanded_height) == (400, 168) && settings.expanded_radius == 44.0 {
        settings.expanded_width = new.expanded_width;
        settings.expanded_height = new.expanded_height;
        settings.expanded_radius = new.expanded_radius;
    }
    settings.layout_version = LAYOUT_VERSION;
}

/// Writes atomically: temp file first, then rename over the old one.
pub fn save(settings: &Settings) -> anyhow::Result<()> {
    let dir = data_dir();
    fs::create_dir_all(&dir)?;
    let tmp = dir.join("settings.json.tmp");
    fs::write(&tmp, serde_json::to_vec_pretty(settings)?)?;
    fs::rename(tmp, settings_path())?;
    Ok(())
}

/// Launch with Windows: one value under the per-user Run key (no admin
/// rights, removed again when the setting is turned off).
pub fn apply_launch_at_login(enabled: bool) -> std::io::Result<()> {
    use winreg::{enums::{HKEY_CURRENT_USER, KEY_SET_VALUE}, RegKey};
    let run = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(r"Software\Microsoft\Windows\CurrentVersion\Run", KEY_SET_VALUE)?;
    if enabled {
        let exe = std::env::current_exe()?;
        run.set_value("Driplet", &format!("\"{}\"", exe.display()))
    } else {
        match run.delete_value("Driplet") {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            other => other,
        }
    }
}

#[cfg(test)]
mod migrate_tests {
    use super::*;

    #[test]
    fn old_default_sizes_move_to_the_new_ones() {
        let old = r#"{"compactWidth":200,"compactHeight":34,"cornerRadius":17.0,"lineWidth":160,
                      "expandedWidth":400,"expandedHeight":168,"expandedRadius":44.0}"#;
        let mut s: Settings = serde_json::from_str(old).unwrap();
        assert_eq!(s.layout_version, 0);
        migrate(&mut s);
        let new = Settings::default();
        assert_eq!((s.compact_width, s.expanded_width, s.expanded_height), (new.compact_width, new.expanded_width, new.expanded_height));
        assert_eq!(s.line_width, new.line_width);
        assert_eq!(s.layout_version, LAYOUT_VERSION);
    }

    #[test]
    fn customised_sizes_are_kept() {
        let old = r#"{"expandedWidth":480,"expandedHeight":240,"expandedRadius":50.0}"#;
        let mut s: Settings = serde_json::from_str(old).unwrap();
        migrate(&mut s);
        assert_eq!((s.expanded_width, s.expanded_height), (480, 240));
    }
}
