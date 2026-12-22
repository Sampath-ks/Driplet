//! The optional taskbar: a glass dock at the bottom of the screen.
//!
//! Like the island, it is a transparent, click-through canvas with the glass
//! stacked beneath. The bar's silhouette (capsule + the liquid bump that
//! follows the pointer) is a metaball field the frontend recomputes every
//! animation frame and pushes through `taskbar_set_shape`.

pub mod apps;
mod icons;
pub mod pins;
pub mod shell;

use std::sync::{atomic::AtomicBool, Arc, Mutex};

use liquid_glass::{GlassConfig, GlassSurface};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, State, WebviewWindow};

use crate::island::{
    geometry::IslandRect,
    hover,
    window::apply_host_styles,
    IslandShared,
};


pub const WINDOW_LABEL: &str = "taskbar";

/// Canvas height: the bar, its bottom gap, the magnified icons and the bump
/// above it, and room for a tooltip.
pub const CANVAS_HEIGHT: u32 = 170;

pub struct Taskbar {
    shared: Arc<IslandShared>,
    glass: Mutex<Option<GlassSurface>>,
    /// The last silhouette the frontend sent. Applied the moment a glass
    /// surface is created, so a new surface never shows its default
    /// full-canvas rectangle while it waits for the next animation frame.
    shape: Mutex<Option<(Vec<[f32; 6]>, f32)>>,
    hwnd: isize,
    window: WebviewWindow,
}

/// Places the canvas along the bottom edge of the primary monitor, full width.
fn position(window: &WebviewWindow) -> tauri::Result<(i32, i32, u32)> {
    let monitor = window
        .primary_monitor()?
        .or(window.current_monitor()?)
        .ok_or(tauri::Error::WindowNotFound)?;
    let origin = monitor.position();
    let size = monitor.size();
    window.set_size(PhysicalSize::new(size.width, CANVAS_HEIGHT))?;
    let x = origin.x;
    let y = origin.y + size.height as i32 - CANVAS_HEIGHT as i32;
    window.set_position(PhysicalPosition::new(x, y))?;
    Ok((x, y, size.width))
}

pub fn setup(app: &AppHandle, enabled: bool) -> anyhow::Result<()> {
    let window = app
        .get_webview_window(WINDOW_LABEL)
        .ok_or_else(|| anyhow::anyhow!("taskbar window missing from tauri.conf.json"))?;
    let (x, y, _) = position(&window)?;
    let hwnd = window.hwnd()?.0 as isize;
    apply_host_styles(hwnd)?;

    let shared = Arc::new(IslandShared {
        origin: Mutex::new((x, y)),
        // Empty until the frontend reports the bar: nothing is hoverable.
        rect: Mutex::new(IslandRect::default()),
        shutdown: AtomicBool::new(false),
    });
    hover::spawn(window.clone(), shared.clone(), "taskbar://hover", hover::Payload::Pointer);

    let taskbar = Taskbar {
        shared,
        glass: Mutex::new(None),
        shape: Mutex::new(None),
        hwnd,
        window: window.clone(),
    };
    if enabled {
        taskbar.show()?;
    } else {
        // A previous run that was killed while taskbar mode was on left the
        // Windows taskbar hidden; bring it back.
        shell::set_windows_taskbar_visible(true);
    }
    app.manage(taskbar);
    Ok(())
}

impl Taskbar {
    fn show(&self) -> anyhow::Result<()> {
        crate::island::window::without_stealing_focus(|| self.show_inner())
    }

    fn show_inner(&self) -> anyhow::Result<()> {
        shell::set_windows_taskbar_visible(false);
        self.window.show()?;
        let mut glass = self.glass.lock().unwrap();
        // `DRIPLET_TASKBAR_GLASS=0` falls back to the solid fill.
        let glass_allowed = std::env::var_os("DRIPLET_TASKBAR_GLASS").map_or(true, |v| v != "0");
        if glass.is_none() && glass_allowed {
            liquid_glass::install_activation_subclass(self.hwnd).map_err(anyhow::Error::msg)?;
            // Always excluded from capture: the Global backdrop is a screen
            // capture, so a capturable surface refracts its own output frame
            // after frame and collapses into an opaque tinted blob.
            let config = GlassConfig {
                exclude_from_capture: true,
                ..Default::default()
            };
            match GlassSurface::create(self.hwnd, config) {
                Ok(mut surface) => {
                    // A new surface draws its default shape (a rectangle
                    // over the whole canvas) until it gets a silhouette.
                    // Give it the last one at once, or an invisible
                    // off-canvas dot until the frontend sends the bar.
                    let result = match self.shape.lock().unwrap().as_ref() {
                        Some((balls, tension)) => surface.set_metaballs_px(balls, *tension),
                        None => surface.set_metaballs_px(&[[-1000.0, -1000.0, 1.0, 1.0, 1.0, 2.0]], 1.0),
                    };
                    if let Err(error) = result {
                        log::warn!("taskbar glass shape rejected: {error}");
                    }
                    *glass = Some(surface);
                }
                Err(error) => log::warn!("taskbar glass unavailable: {error}"),
            }
        }
        let _ = self.window.emit("taskbar://glass", glass.is_some());
        Ok(())
    }

    fn hide(&self) -> anyhow::Result<()> {
        *self.glass.lock().unwrap() = None;
        *self.shared.rect.lock().unwrap() = IslandRect::default();
        self.window.hide()?;
        shell::set_windows_taskbar_visible(true);
        Ok(())
    }
}

// ---------------------------------------------------------------- commands

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskbarInfo {
    canvas_width: u32,
    canvas_height: u32,
    glass: bool,
}

#[tauri::command]
pub fn taskbar_info(taskbar: State<'_, Taskbar>) -> Result<TaskbarInfo, String> {
    let size = taskbar.window.inner_size().map_err(|e| e.to_string())?;
    Ok(TaskbarInfo {
        canvas_width: size.width,
        canvas_height: size.height,
        glass: taskbar.glass.lock().unwrap().is_some(),
    })
}

/// The bar's silhouette as metaballs in canvas pixels:
/// `(x, y, extentX, extentY, weight, exponent)` per ball (max 6).
#[tauri::command]
pub fn taskbar_set_shape(
    taskbar: State<'_, Taskbar>,
    balls: Vec<[f32; 6]>,
    tension: f32,
    hit: Option<IslandRect>,
) -> Result<(), String> {
    // The hit shape travels with the drawn one, frame for frame, so hover
    // is tested against exactly what is on screen. A hidden bar keeps the
    // empty rect `hide` gave it.
    if let Some(hit) = hit {
        if taskbar.window.is_visible().unwrap_or(false) {
            *taskbar.shared.rect.lock().unwrap() = hit;
        }
    }
    let result = match taskbar.glass.lock().unwrap().as_mut() {
        Some(surface) => surface.set_metaballs_px(&balls, tension),
        None => Ok(()),
    };
    *taskbar.shape.lock().unwrap() = Some((balls, tension));
    result
}

/// The area that turns click-through off. Normally sent with each shape
/// frame through `taskbar_set_shape`; kept for callers without a frame.
#[tauri::command]
pub fn taskbar_set_hit_rect(taskbar: State<'_, Taskbar>, rect: IslandRect) {
    *taskbar.shared.rect.lock().unwrap() = rect;
}

/// Shows or hides the taskbar. Creating the glass touches the window, so
/// it runs on the main thread.
#[tauri::command]
pub fn taskbar_set_enabled(app: AppHandle, enabled: bool) -> Result<(), String> {
    let handle = app.clone();
    app.run_on_main_thread(move || {
        let taskbar = handle.state::<Taskbar>();
        let result = if enabled { taskbar.show() } else { taskbar.hide() };
        if let Err(error) = result {
            log::warn!("taskbar toggle failed: {error}");
        }
    })
    .map_err(|e| e.to_string())
}

/// Freezes the bar's glass on its last frame for a screenshot.
pub fn freeze_for_capture(app: &AppHandle, frozen: bool) {
    if let Some(taskbar) = app.try_state::<Taskbar>() {
        if let Some(surface) = taskbar.glass.lock().unwrap().as_mut() {
            surface.set_paused(frozen);
        }
    }
}

/// Brings the Windows taskbar back. Call on exit.
pub fn restore_windows_taskbar() {
    shell::set_windows_taskbar_visible(true);
}
