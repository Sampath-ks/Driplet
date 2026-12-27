//! Settings > About and Settings > Advanced: version information, the data
//! folder and the diagnostic report.

use serde::Serialize;
use tauri::AppHandle;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AboutInfo {
    version: String,
    windows: String,
    webview: String,
    data_dir: String,
}

/// Windows edition and build, read from the registry (`ProductName` still
/// says "Windows 10" on Windows 11, so the build number decides).
fn windows_version() -> String {
    let key = winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE)
        .open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion");
    let Ok(key) = key else { return "Windows".into() };
    let build: String = key.get_value("CurrentBuild").unwrap_or_default();
    let ubr: u32 = key.get_value("UBR").unwrap_or_default();
    let major = if build.parse::<u32>().unwrap_or(0) >= 22000 { "Windows 11" } else { "Windows 10" };
    // ProductName still says "Windows 10 ..." on Windows 11; keep only its edition part.
    let product: String = key.get_value("ProductName").unwrap_or_default();
    let edition = product.trim_start_matches("Windows 10").trim_start_matches("Windows 11").trim();
    let release: String = key.get_value("DisplayVersion").unwrap_or_default();
    let mut name = format!("{major} {edition}");
    if !release.is_empty() {
        name.push_str(&format!(" {release}"));
    }
    format!("{}, build {build}.{ubr}", name.trim())
}

#[tauri::command]
pub fn about_info(app: AppHandle) -> AboutInfo {
    AboutInfo {
        version: app.package_info().version.to_string(),
        windows: windows_version(),
        webview: tauri::webview_version().unwrap_or_else(|_| "unknown".into()),
        data_dir: crate::settings::data_dir().display().to_string(),
    }
}

/// Opens `%APPDATA%\Driplet` (settings, pins, reminders, reports) in Explorer.
#[tauri::command]
pub fn open_data_folder() -> Result<(), String> {
    let dir = crate::settings::data_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::process::Command::new("explorer.exe").arg(dir).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// Writes the diagnostic report (the tray's "Save diagnostic report") and
/// shows it in Explorer. Returns its path.
#[tauri::command]
pub fn diagnostics_save(app: AppHandle) -> Result<String, String> {
    let path = crate::tray::save_report(&app).map_err(|e| e.to_string())?;
    let _ = std::process::Command::new("explorer.exe").arg(format!("/select,{}", path.display())).spawn();
    Ok(path.display().to_string())
}
