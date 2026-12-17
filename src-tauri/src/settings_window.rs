//! The Settings window: one place for every option (General, Liquid Glass,
//! Water, Taskbar, Dynamic Island, Performance). An ordinary decorated
//! window; its Liquid Glass page reuses the Glass Lab's live controls, test
//! stage and real-glass lens.

use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

pub const SETTINGS_LABEL: &str = "settings";

const BROWSER_ARGS: &str = "--force-device-scale-factor=1 --disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,CalculateNativeWinOcclusion --disable-background-timer-throttling --disable-renderer-backgrounding";

/// Opens (or focuses) Settings on `section`. From a command, call it off
/// the main thread (building a webview on it deadlocks).
pub fn open(app: &AppHandle, section: &str) -> anyhow::Result<()> {
    match app.get_webview_window(SETTINGS_LABEL) {
        Some(window) => {
            window.unminimize()?;
            window.show()?;
            window.set_focus()?;
            let _ = window.emit("settings://section", section);
        }
        None => {
            let url = format!("index.html?view=settings&section={section}");
            let window = WebviewWindowBuilder::new(app, SETTINGS_LABEL, WebviewUrl::App(url.into()))
                .title("Driplet Settings")
                .inner_size(1180.0, 780.0)
                .min_inner_size(900.0, 600.0)
                .center()
                .additional_browser_args(BROWSER_ARGS)
                .build()?;
            let handle = app.clone();
            window.on_window_event(move |event| {
                // The live lens belongs to the Liquid Glass page.
                if let WindowEvent::Destroyed = event {
                    if handle.get_webview_window(crate::glasslab::LAB_LABEL).is_none() {
                        crate::glasslab::close_lens(&handle);
                    }
                }
            });
        }
    }
    Ok(())
}

/// `async`: builds the window off the main thread (see `menu::menu_open`).
#[tauri::command]
pub async fn settings_open(app: AppHandle, section: Option<String>) -> Result<(), String> {
    open(&app, section.as_deref().unwrap_or("general")).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn settings_close_lens(app: AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || crate::glasslab::close_lens(&handle));
}
