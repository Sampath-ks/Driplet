//! The optional taskbar: a glass dock at the bottom of the screen.
//!
//! Like the island, it is a transparent, click-through canvas with the glass
//! stacked beneath. The bar's silhouette (capsule + the liquid bump that
//! follows the pointer) is a metaball field the frontend recomputes every
//! animation frame and pushes through `taskbar_set_shape`.

pub mod apps;

use std::sync::{atomic::AtomicBool, Arc, Mutex};

use liquid_glass::{GlassConfig, GlassSurface};
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, State, WebviewWindow};

use crate::island::{geometry::IslandRect, hover, window::apply_host_styles, IslandShared};


pub const WINDOW_LABEL: &str = "taskbar";

/// Canvas height: the bar, its bottom gap, the magnified icons and the bump
/// above it, and room for a tooltip.
pub const CANVAS_HEIGHT: u32 = 170;

pub struct Taskbar {
    shared: Arc<IslandShared>,
    glass: Mutex<Option<GlassSurface>>,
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
    hover::spawn(window.clone(), shared.clone(), "taskbar://hover");

    let taskbar = Taskbar {
        shared,
        glass: Mutex::new(None),
        hwnd,
        window: window.clone(),
    };
    if enabled {
        taskbar.show()?;
    }
    app.manage(taskbar);
    Ok(())
}

impl Taskbar {
    fn show(&self) -> anyhow::Result<()> {
        self.window.show()?;
        let mut glass = self.glass.lock().unwrap();
        if glass.is_none() {
            liquid_glass::install_activation_subclass(self.hwnd).map_err(anyhow::Error::msg)?;
            match GlassSurface::create(self.hwnd, GlassConfig::default()) {
                Ok(surface) => *glass = Some(surface),
                Err(error) => log::warn!("taskbar glass unavailable: {error}"),
            }
        }
        Ok(())
    }

    fn hide(&self) -> anyhow::Result<()> {
        *self.glass.lock().unwrap() = None;
        *self.shared.rect.lock().unwrap() = IslandRect::default();
        self.window.hide()?;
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
) -> Result<(), String> {
    match taskbar.glass.lock().unwrap().as_mut() {
        Some(surface) => surface.set_metaballs_px(&balls, tension),
        None => Ok(()),
    }
}

/// The area that turns click-through off (the bar, plus headroom for the
/// magnified icons while hovered).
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
