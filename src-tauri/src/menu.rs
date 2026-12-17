//! Driplet's own context menu: a small rounded window on a real glass
//! surface, opened at the pointer by a right-click on empty taskbar space,
//! the island, or (with window actions) a running app's icon.
//!
//! It closes on blur, on Escape (in the page), on a click outside it, and
//! when an item runs. Windows may refuse to give it the focus (foreground
//! lock), so "click outside" is watched by a small poll as well; that poll
//! waits until the button that opened the menu is released first.
//!
//! While a menu is open the taskbar is held visible (`menu://open` /
//! `menu://closed`).

use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    thread,
    time::Duration,
};

use liquid_glass::{GlassConfig, GlassShape, GlassSurface, SurfaceAnchor};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, WebviewUrl, WebviewWindowBuilder,
};
use windows::Win32::{
    Foundation::POINT,
    UI::{
        Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON},
        WindowsAndMessaging::GetCursorPos,
    },
};

use crate::island::window::{apply_host_styles, set_host_input};

pub const MENU_LABEL: &str = "menu";
const RADIUS: f32 = 16.0;
/// Keep the menu this far inside the monitor edges.
const MARGIN: i32 = 8;

const BROWSER_ARGS: &str = "--force-device-scale-factor=1 --disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,CalculateNativeWinOcclusion --disable-background-timer-throttling --disable-renderer-backgrounding";

#[derive(Default)]
pub struct MenuGlass(Mutex<Option<GlassSurface>>);

static OPEN: AtomicBool = AtomicBool::new(false);

/// Opens the menu with its bottom-left (or top-left, if there is room
/// below) at screen point (`x`, `y`). `kind` and `target` are passed to the
/// page: `shell` | `island` | `app` (then `target` is the app's windows).
///
/// `async` on purpose: building a WebView2 window ON the main thread (in a
/// sync command or a `run_on_main_thread` job) deadlocks on Windows: the
/// builder waits for a message the busy main thread can never pump. The
/// window is built here, on a worker; only the native styling, the glass
/// and showing it run on the main thread.
#[tauri::command]
pub async fn menu_open(
    app: AppHandle,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    kind: String,
    target: Option<String>,
) -> Result<(), String> {
    on_main_wait(&app, close)?;
    let (window, left, top) =
        build(&app, x, y, width, height, &kind, target.as_deref()).map_err(|e| e.to_string())?;
    let handle = app.clone();
    app.run_on_main_thread(move || {
        if let Err(error) = finish(&handle, window, left, top, width, height) {
            eprintln!("[menu] {error}");
            close(&handle);
        }
    })
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn menu_close(app: AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || close(&handle));
}

/// Runs `job` on the main thread and waits for it.
fn on_main_wait(app: &AppHandle, job: impl FnOnce(&AppHandle) + Send + 'static) -> Result<(), String> {
    let (tx, rx) = std::sync::mpsc::channel();
    let handle = app.clone();
    app.run_on_main_thread(move || {
        job(&handle);
        let _ = tx.send(());
    })
    .map_err(|e| e.to_string())?;
    rx.recv_timeout(Duration::from_secs(2)).map_err(|e| e.to_string())
}

/// Off the main thread: places and builds the (hidden) menu window.
fn build(
    app: &AppHandle,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    kind: &str,
    target: Option<&str>,
) -> anyhow::Result<(tauri::WebviewWindow, i32, i32)> {
    let (w, h) = (width as i32, height as i32);
    // Prefer opening above the pointer (the taskbar sits at the bottom);
    // fall back to below, and keep the whole menu on the monitor.
    let monitor = app
        .monitor_from_point(x as f64, y as f64)?
        .or(app.primary_monitor()?)
        .ok_or_else(|| anyhow::anyhow!("no monitor"))?;
    let (mx, my) = (monitor.position().x, monitor.position().y);
    let (mw, mh) = (monitor.size().width as i32, monitor.size().height as i32);
    let mut top = if y - h - MARGIN >= my { y - h } else { y };
    top = top.clamp(my + MARGIN, my + mh - h - MARGIN);
    let left = x.clamp(mx + MARGIN, mx + mw - w - MARGIN);

    let query = format!(
        "index.html?view=menu&kind={}&target={}",
        urlencode(kind),
        urlencode(target.unwrap_or(""))
    );
    let window = WebviewWindowBuilder::new(app, MENU_LABEL, WebviewUrl::App(query.into()))
        .title("Driplet menu")
        .inner_size(width as f64, height as f64)
        .position(left as f64, top as f64)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(false)
        .additional_browser_args(BROWSER_ARGS)
        .build()?;
    Ok((window, left, top))
}

/// On the main thread: native styles, the glass, show and focus.
fn finish(
    app: &AppHandle,
    window: tauri::WebviewWindow,
    left: i32,
    top: i32,
    width: u32,
    height: u32,
) -> anyhow::Result<()> {
    let (w, h) = (width as i32, height as i32);
    // The builder sizes in logical px (x1.25 at 125 % scaling); the page and
    // the glass are laid out in physical px.
    window.set_size(tauri::PhysicalSize::new(width, height))?;
    window.set_position(PhysicalPosition::new(left, top))?;

    let hwnd = window.hwnd()?.0 as isize;
    apply_host_styles(hwnd)?;
    // Unlike the overlays, the menu takes the focus (keyboard, Esc).
    set_host_input(hwnd, false, true);
    liquid_glass::install_activation_subclass(hwnd).map_err(anyhow::Error::msg)?;

    let mut surface = GlassSurface::create(
        hwnd,
        GlassConfig {
            corner_radius_px: RADIUS,
            shape: GlassShape::Rounded,
            surface_anchor: SurfaceAnchor::HostBounds,
            exclude_from_capture: true,
            ..Default::default()
        },
    )
    .map_err(anyhow::Error::msg)?;
    surface
        .set_shape_rect_px([0.0, 0.0, width as f32, height as f32], RADIUS)
        .map_err(anyhow::Error::msg)?;
    *app.state::<MenuGlass>().0.lock().unwrap() = Some(surface);

    window.show()?;
    let _ = window.set_focus();
    OPEN.store(true, Ordering::Relaxed);
    let _ = app.emit("menu://open", true);

    // No Focused(false) handler: tao reports it whenever focus moves from
    // the window into its own WebView2 child, which closed the menu the
    // moment it opened. The watcher below closes it on a click outside or
    // when another app takes the foreground.
    watch_outside_clicks(app.clone(), (left, top, w, h));
    Ok(())
}

/// Closes the menu on a click anywhere outside it.
fn watch_outside_clicks(app: AppHandle, (left, top, w, h): (i32, i32, i32, i32)) {
    thread::spawn(move || {
        let down = || unsafe {
            [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON]
                .iter()
                .any(|vk| GetAsyncKeyState(vk.0 as i32) as u16 & 0x8000 != 0)
        };
        let foreign_foreground = || unsafe {
            let fg = windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow();
            let mut pid = 0u32;
            windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(fg, Some(&mut pid));
            !fg.0.is_null() && pid != std::process::id()
        };
        // The button that opened the menu is probably still held.
        let mut armed = false;
        while OPEN.load(Ordering::Relaxed) {
            thread::sleep(Duration::from_millis(30));
            if armed && foreign_foreground() {
                let handle = app.clone();
                let _ = app.run_on_main_thread(move || close(&handle));
                break;
            }
            let pressed = down();
            if !armed {
                armed = !pressed;
                continue;
            }
            if pressed {
                let mut p = POINT::default();
                let _ = unsafe { GetCursorPos(&mut p) };
                let inside = p.x >= left && p.x < left + w && p.y >= top && p.y < top + h;
                if !inside {
                    let handle = app.clone();
                    let _ = app.run_on_main_thread(move || close(&handle));
                    break;
                }
            }
        }
    });
}

pub fn close(app: &AppHandle) {
    *app.state::<MenuGlass>().0.lock().unwrap() = None;
    if let Some(window) = app.get_webview_window(MENU_LABEL) {
        let _ = window.destroy();
    }
    if OPEN.swap(false, Ordering::Relaxed) {
        let _ = app.emit("menu://closed", true);
    }
}

/// Freezes the menu glass on its last frame for a screenshot.
pub fn freeze_for_capture(app: &AppHandle, frozen: bool) {
    if let Some(glass) = app.try_state::<MenuGlass>() {
        if let Some(surface) = glass.0.lock().unwrap().as_mut() {
            surface.set_paused(frozen);
        }
    }
}

fn urlencode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b',' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}
