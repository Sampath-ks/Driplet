//! Glass Lab: an isolated test bench for the liquid-glass material.
//!
//! Two windows:
//! - `glasslab`: an ordinary window full of moving test content (scrolling
//!   text, gradients, checkerboards, video) plus live material controls;
//! - `glasslab-lens`: a small transparent, always-on-top window with a real
//!   glass surface beneath it, dragged over the content to judge refraction,
//!   dispersion and lighting on pixels that actually move.
//!
//! The material lives in the broker-owned `material.json`, which every
//! running glass re-reads when it changes: tuning in the lab retunes the
//! island and the taskbar at the same time.

use std::sync::Mutex;

use liquid_glass::{params::Material, GlassConfig, GlassShape, GlassSurface, SurfaceAnchor};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};

use crate::island::window::apply_host_styles;

pub const LAB_LABEL: &str = "glasslab";
pub const LENS_LABEL: &str = "glasslab-lens";

const LENS_WIDTH: f64 = 440.0;
const LENS_HEIGHT: f64 = 150.0;

/// Must match `additionalBrowserArgs` in tauri.conf.json: every webview in
/// the process shares one WebView2 environment, and a window asking for
/// different arguments fails to open.
const BROWSER_ARGS: &str = "--force-device-scale-factor=1 --disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,CalculateNativeWinOcclusion --disable-background-timer-throttling --disable-renderer-backgrounding";

/// The lens window's glass surface (dropped with the lens).
#[derive(Default)]
pub struct LabGlass(Mutex<Option<GlassSurface>>);

/// Opens (or focuses) the lab and its lens. Creates windows and a glass
/// surface, so it must run on the main thread.
pub fn open(app: &AppHandle) -> anyhow::Result<()> {
    match app.get_webview_window(LAB_LABEL) {
        Some(lab) => {
            lab.unminimize()?;
            lab.show()?;
            lab.set_focus()?;
        }
        None => {
            let lab = WebviewWindowBuilder::new(app, LAB_LABEL, WebviewUrl::App("index.html?view=glasslab".into()))
                .title("Driplet Glass Lab")
                .inner_size(1360.0, 860.0)
                .min_inner_size(900.0, 600.0)
                .center()
                .additional_browser_args(BROWSER_ARGS)
                .build()?;
            let handle = app.clone();
            lab.on_window_event(move |event| {
                if let WindowEvent::Destroyed = event {
                    close_lens(&handle);
                }
            });
        }
    }
    if app.get_webview_window(LENS_LABEL).is_none() {
        open_lens(app)?;
    }
    Ok(())
}

fn open_lens(app: &AppHandle) -> anyhow::Result<()> {
    let lens = build_lens(app)?;
    finish_lens(app, lens)
}

/// Builds the (hidden-styled) lens window. Safe off the main thread, and
/// must be off it when called from a command: see `menu::menu_open`.
fn build_lens(app: &AppHandle) -> anyhow::Result<WebviewWindow> {
    Ok(WebviewWindowBuilder::new(app, LENS_LABEL, WebviewUrl::App("index.html?view=glasslens".into()))
        .title("Glass Lab lens")
        .inner_size(LENS_WIDTH, LENS_HEIGHT)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .center()
        .additional_browser_args(BROWSER_ARGS)
        .build()?)
}

/// On the main thread: host styles and the glass surface under the lens.
fn finish_lens(app: &AppHandle, lens: WebviewWindow) -> anyhow::Result<()> {
    let hwnd = lens.hwnd()?.0 as isize;
    // Same host treatment as the island: borderless, tool window, and
    // excluded from capture so the glass never refracts the lens's own UI.
    apply_host_styles(hwnd)?;
    liquid_glass::install_activation_subclass(hwnd).map_err(anyhow::Error::msg)?;

    let size = lens.inner_size()?;
    let radius = size.height as f32 / 2.0;
    let mut surface = GlassSurface::create(
        hwnd,
        GlassConfig {
            corner_radius_px: radius,
            shape: GlassShape::Rounded,
            surface_anchor: SurfaceAnchor::HostBounds,
            // The backdrop is a screen capture: a capturable surface would
            // refract its own previous frame.
            exclude_from_capture: true,
            ..Default::default()
        },
    )
    .map_err(anyhow::Error::msg)?;
    surface
        .set_shape_rect_px([0.0, 0.0, size.width as f32, size.height as f32], radius)
        .map_err(anyhow::Error::msg)?;
    *app.state::<LabGlass>().0.lock().unwrap() = Some(surface);

    let handle = app.clone();
    lens.on_window_event(move |event| match event {
        // Keep the glass stacked exactly under the lens while it is dragged.
        WindowEvent::Moved(_) => {
            if let Some(surface) = handle.state::<LabGlass>().0.lock().unwrap().as_mut() {
                let _ = surface.sync_bounds_nonblocking(hwnd);
            }
        }
        WindowEvent::Destroyed => {
            *handle.state::<LabGlass>().0.lock().unwrap() = None;
        }
        _ => {}
    });
    Ok(())
}

/// Freezes the lens glass on its last frame for a screenshot.
pub fn freeze_for_capture(app: &AppHandle, frozen: bool) {
    if let Some(lab) = app.try_state::<LabGlass>() {
        if let Some(surface) = lab.0.lock().unwrap().as_mut() {
            surface.set_paused(frozen);
        }
    }
}

pub fn close_lens(app: &AppHandle) {
    *app.state::<LabGlass>().0.lock().unwrap() = None;
    if let Some(lens) = app.get_webview_window(LENS_LABEL) {
        let _ = lens.destroy();
    }
}

fn on_main(app: &AppHandle, job: impl FnOnce(&AppHandle) -> anyhow::Result<()> + Send + 'static) -> Result<(), String> {
    let handle = app.clone();
    app.run_on_main_thread(move || {
        if let Err(error) = job(&handle) {
            log::warn!("glass lab: {error}");
        }
    })
    .map_err(|e| e.to_string())
}

// ---------------------------------------------------------------- commands

#[tauri::command]
pub async fn glasslab_open(app: AppHandle) -> Result<(), String> {
    // Windows are built here, off the main thread (see `menu::menu_open`).
    match app.get_webview_window(LAB_LABEL) {
        Some(lab) => {
            let _ = lab.unminimize();
            let _ = lab.show();
            let _ = lab.set_focus();
        }
        None => {
            let lab = WebviewWindowBuilder::new(&app, LAB_LABEL, WebviewUrl::App("index.html?view=glasslab".into()))
                .title("Driplet Glass Lab")
                .inner_size(1360.0, 860.0)
                .min_inner_size(900.0, 600.0)
                .center()
                .additional_browser_args(BROWSER_ARGS)
                .build()
                .map_err(|e| e.to_string())?;
            let handle = app.clone();
            lab.on_window_event(move |event| {
                if let WindowEvent::Destroyed = event {
                    close_lens(&handle);
                }
            });
        }
    }
    ensure_lens(app).await
}

/// Shows the lens again after it was closed, centred over the lab (or over
/// Settings, whose Liquid Glass page uses it).
#[tauri::command]
pub async fn glasslab_reset_lens(app: AppHandle) -> Result<(), String> {
    ensure_lens(app).await
}

async fn ensure_lens(app: AppHandle) -> Result<(), String> {
    if let Some(lens) = app.get_webview_window(LENS_LABEL) {
        return on_main(&app, move |app| center_over_lab(app, &lens));
    }
    let lens = build_lens(&app).map_err(|e| e.to_string())?;
    on_main(&app, move |app| {
        finish_lens(app, lens.clone())?;
        center_over_lab(app, &lens)
    })
}

fn center_over_lab(app: &AppHandle, lens: &WebviewWindow) -> anyhow::Result<()> {
    // Over the lab, or over Settings (its Liquid Glass page uses the lens).
    let Some(lab) = app
        .get_webview_window(LAB_LABEL)
        .or_else(|| app.get_webview_window(crate::settings_window::SETTINGS_LABEL))
    else {
        return Ok(());
    };
    let (pos, size, own) = (lab.outer_position()?, lab.outer_size()?, lens.outer_size()?);
    let x = pos.x + (size.width as i32 - own.width as i32) / 2;
    let y = pos.y + (size.height as i32 - own.height as i32) / 2;
    lens.set_position(tauri::PhysicalPosition::new(x, y))?;
    Ok(())
}

/// The shared material (`material.json`), with library defaults filled in.
#[tauri::command]
pub fn glass_material_get() -> Result<serde_json::Value, String> {
    serde_json::to_value(liquid_glass::broker::read_material()).map_err(|e| e.to_string())
}

/// Writes the shared material; every running glass picks it up.
#[tauri::command]
pub fn glass_material_set(material: serde_json::Value) -> Result<(), String> {
    let mut material: Material = serde_json::from_value(material).map_err(|e| e.to_string())?;
    // The tier belongs to the power manager (glass_quality.rs), not the sliders.
    material.quality = liquid_glass::broker::read_material().quality;
    liquid_glass::broker::write_material(&material)
}

/// Driplet's own material, tuned in the Glass Lab. Quality is `auto` so
/// laptops on integrated graphics pick the efficient tier.
const DRIPLET_MATERIAL: &str = include_str!("driplet_material.json");

fn driplet_material() -> Material {
    serde_json::from_str(DRIPLET_MATERIAL).expect("driplet_material.json is valid")
}

/// First run on this machine (no shared material yet): start from Driplet's
/// material instead of the library's. An existing file is never touched —
/// it may hold the user's own tuning or another glass app's.
pub fn seed_material() {
    let exists = liquid_glass::broker::material_path().is_some_and(|path| path.exists());
    if !exists {
        if let Err(error) = liquid_glass::broker::write_material(&driplet_material()) {
            log::warn!("could not seed the glass material: {error}");
        }
    }
}

/// Restores Driplet's tuned material and returns it.
#[tauri::command]
pub fn glass_material_driplet() -> Result<serde_json::Value, String> {
    let mut material = driplet_material();
    material.quality = liquid_glass::broker::read_material().quality;
    liquid_glass::broker::write_material(&material)?;
    serde_json::to_value(material).map_err(|e| e.to_string())
}

/// Restores the library's default material and returns it.
#[tauri::command]
pub fn glass_material_reset() -> Result<serde_json::Value, String> {
    let mut material = Material::default();
    material.quality = liquid_glass::broker::read_material().quality;
    liquid_glass::broker::write_material(&material)?;
    serde_json::to_value(material).map_err(|e| e.to_string())
}
