//! The island: host window, glass backdrop, pointer tracking.

pub mod context;
pub mod geometry;
mod glass;
pub(crate) mod hover;
pub(crate) mod window;

use std::sync::{atomic::AtomicBool, Arc, Mutex};

use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};

use crate::settings::{Settings, Theme};
use geometry::{IslandRect, RectTransition};
use glass::IslandGlass;

pub const WINDOW_LABEL: &str = "island";

/// State the hover thread reads without touching the glass lock.
pub struct IslandShared {
    /// Canvas top-left in screen pixels.
    pub origin: Mutex<(i32, i32)>,
    /// The visible island inside the canvas.
    pub rect: Mutex<IslandRect>,
    pub shutdown: AtomicBool,
}

pub struct Island {
    pub shared: Arc<IslandShared>,
    glass: Mutex<IslandGlass>,
}

/// The collapsed island, centred at the top of the canvas, until the
/// frontend reports its own rect.
fn compact_rect(settings: &Settings) -> IslandRect {
    let scale = geometry::scale() as f32;
    let (canvas_width, _) = geometry::canvas_size(geometry::scale());
    let width = settings.compact_width as f32 * scale;
    IslandRect {
        x: (canvas_width as f32 - width) / 2.0,
        y: 0.0,
        width,
        height: settings.compact_height as f32 * scale,
        radius: settings.corner_radius * scale,
    }
}

/// Builds the island on the main thread during app setup.
pub fn setup(app: &AppHandle, settings: &Settings) -> anyhow::Result<()> {
    let window: WebviewWindow = app
        .get_webview_window(WINDOW_LABEL)
        .ok_or_else(|| anyhow::anyhow!("island window missing from tauri.conf.json"))?;

    let origin = window::position(&window, settings.placement)?;
    let hwnd = window.hwnd()?.0 as isize;
    window::apply_host_styles(hwnd)?;

    let rect = compact_rect(settings);
    let mut glass = IslandGlass::new(hwnd);
    if settings.theme == Theme::LiquidGlass {
        // Glass failing (old GPU, capture blocked by policy) must not stop
        // the island: the frontend falls back to a solid theme.
        if let Err(error) = glass.enable(rect) {
            log::warn!("liquid glass unavailable, using a solid island: {error}");
        }
    }

    let shared = Arc::new(IslandShared {
        origin: Mutex::new(origin),
        rect: Mutex::new(rect),
        shutdown: AtomicBool::new(false),
    });
    hover::spawn(window.clone(), shared.clone(), "island://hover", hover::Payload::Bool);

    app.manage(Island {
        shared,
        glass: Mutex::new(glass),
    });
    window::without_stealing_focus(|| window.show())?;
    Ok(())
}

// ---------------------------------------------------------------- commands

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IslandInfo {
    canvas_width: u32,
    canvas_height: u32,
    /// Monitor scale factor: island sizes in the settings are multiplied by it.
    scale: f64,
    glass: bool,
}

fn info(island: &Island) -> IslandInfo {
    let (canvas_width, canvas_height) = geometry::canvas_size(geometry::scale());
    IslandInfo {
        canvas_width,
        canvas_height,
        scale: geometry::scale(),
        glass: island.glass.lock().unwrap().is_enabled(),
    }
}

#[tauri::command]
pub fn island_info(island: State<'_, Island>) -> IslandInfo {
    info(&island)
}

/// The frontend reports where the island is going; the hover hit-area
/// follows instantly and the glass glides there with the same easing as
/// the DOM transition.
#[tauri::command]
pub fn island_set_rect(
    island: State<'_, Island>,
    rect: IslandRect,
    transition: Option<RectTransition>,
) -> Result<(), String> {
    *island.shared.rect.lock().unwrap() = rect;
    island
        .glass
        .lock()
        .unwrap()
        .move_to(rect, transition.unwrap_or_default())
}

/// Re-applies placement after a settings change or a display change.
#[tauri::command]
pub fn island_reposition(
    app: AppHandle,
    island: State<'_, Island>,
    settings: State<'_, crate::AppSettings>,
) -> Result<(), String> {
    let window = app
        .get_webview_window(WINDOW_LABEL)
        .ok_or("island window missing")?;
    let placement = settings.0.lock().unwrap().placement;
    let origin = window::position(&window, placement).map_err(|e| e.to_string())?;
    *island.shared.origin.lock().unwrap() = origin;
    island.glass.lock().unwrap().sync_bounds()?;
    // The monitor (or its scaling) may have changed: resize the island too.
    let _ = app.emit("island://info", info(&island));
    Ok(())
}

/// Switches between the glass and the solid themes. Creating the glass
/// surface touches the host window, so it runs on the main thread.
#[tauri::command]
pub fn island_set_glass(app: AppHandle, enabled: bool) -> Result<(), String> {
    let handle = app.clone();
    app.run_on_main_thread(move || {
        let island = handle.state::<Island>();
        let rect = *island.shared.rect.lock().unwrap();
        let mut glass = island.glass.lock().unwrap();
        if enabled {
            if let Err(error) = glass.enable(rect) {
                log::warn!("could not enable liquid glass: {error}");
            }
        } else {
            glass.disable();
        }
        drop(glass);
        // The frontend picks the matching surface (glass or solid) from this.
        let _ = handle.emit("island://info", info(&island));
    })
    .map_err(|e| e.to_string())
}

/// Whether the glass was already paused (fullscreen game) when a capture
/// froze it, so the thaw leaves that pause in place.
static PAUSED_BEFORE_CAPTURE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Freezes the glass on its last frame for a screenshot (see `screenshot`).
pub fn freeze_for_capture(app: &AppHandle, frozen: bool) {
    use std::sync::atomic::Ordering;
    if let Some(island) = app.try_state::<Island>() {
        let mut glass = island.glass.lock().unwrap();
        if frozen {
            PAUSED_BEFORE_CAPTURE.store(glass.is_paused(), Ordering::Relaxed);
            glass.set_paused(true);
        } else if !PAUSED_BEFORE_CAPTURE.load(Ordering::Relaxed) {
            glass.set_paused(false);
        }
    }
}

/// Settings → "Dynamic Island" on/off: hides the window and pauses its glass.
pub fn set_visible(app: &AppHandle, visible: bool) {
    let Some(window) = app.get_webview_window(WINDOW_LABEL) else { return };
    set_glass_paused(app, !visible);
    if visible {
        let _ = window::without_stealing_focus(|| window.show());
    } else {
        let _ = window.hide();
    }
}

/// Pauses glass rendering while a fullscreen app owns the screen.
pub fn set_glass_paused(app: &AppHandle, paused: bool) {
    if let Some(island) = app.try_state::<Island>() {
        island.glass.lock().unwrap().set_paused(paused);
    }
}
