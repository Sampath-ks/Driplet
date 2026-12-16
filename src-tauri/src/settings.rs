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
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            placement: Placement::default(),
            theme: Theme::default(),
            compact_width: 200,
            compact_height: 34,
            corner_radius: 17.0,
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
            line_width: 160,
            line_thickness: 4.0,
            expanded_width: 400,
            expanded_height: 168,
            expanded_radius: 44.0,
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
    fs::read_to_string(settings_path())
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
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
