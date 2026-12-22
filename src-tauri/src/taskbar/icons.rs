//! Real app identity for taskbar entries: the icon and friendly name
//! Windows itself shows.
//!
//! An entry is identified the way the Windows taskbar groups windows: by the
//! window's AppUserModelID when it has one (Store apps, Chrome profiles,
//! Explorer...), otherwise by its executable. Store apps all run inside
//! `ApplicationFrameHost.exe`, so the exe alone would merge them into one
//! entry with the wrong icon.
//!
//! Icons are rendered by the shell (`IShellItemImageFactory`), converted to
//! PNG data URLs and cached for the life of the process.

use std::{
    collections::HashMap,
    ffi::c_void,
    sync::{Mutex, OnceLock},
};

use base64::Engine;
use windows::{
    core::{GUID, HSTRING, PCWSTR, PWSTR},
    Win32::{
        Foundation::{HWND, SIZE},
        Graphics::Gdi::{
            CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetObjectW, BITMAP, BITMAPINFO,
            BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP,
        },
        Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW},
        System::Com::{CoTaskMemFree, StructuredStorage::PropVariantToStringAlloc},
        UI::Shell::{
            IShellItem, IShellItemImageFactory,
            PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow, PROPERTYKEY},
            SHCreateItemFromParsingName, SIGDN_NORMALDISPLAY, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY,
        },
    },
};

/// Rendered icon edge in px: the 30 px glyph magnified Ã—1.62 is ~49 px.
const ICON_PX: i32 = 64;

/// `PKEY_AppUserModel_ID`.
pub const PKEY_APP_USER_MODEL_ID: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3),
    pid: 5,
};

#[derive(Clone, Default)]
pub struct Identity {
    pub name: Option<String>,
    pub icon: Option<String>,
}

fn cache() -> &'static Mutex<HashMap<String, Identity>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Identity>>> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

/// The window's explicit AppUserModelID, if it has one.
pub fn app_id_of(hwnd: HWND) -> Option<String> {
    unsafe {
        let store: IPropertyStore = SHGetPropertyStoreForWindow(hwnd).ok()?;
        let value = store.GetValue(&PKEY_APP_USER_MODEL_ID).ok()?;
        let text = PropVariantToStringAlloc(&value).ok()?;
        let id = text.to_string().ok();
        CoTaskMemFree(Some(text.0 as *const c_void));
        id.filter(|s| !s.is_empty())
    }
}

/// Icon and name for a group key (`app_id` or exe path), cached.
pub fn identity(app_id: Option<&str>, exe: &str) -> Identity {
    let key = app_id.unwrap_or(exe).to_owned();
    if let Some(hit) = cache().lock().unwrap().get(&key) {
        return hit.clone();
    }
    let found = resolve(app_id, exe);
    cache().lock().unwrap().insert(key, found.clone());
    found
}

/// Icon and name for a pin: its own shortcut's icon when it has one (custom
/// icons, browser profiles), else the app's.
pub fn pin_identity(pin: &super::pins::Pin) -> Identity {
    let key = format!("pin:{}:{}", pin.id, pin.shortcut.as_deref().unwrap_or(""));
    if let Some(hit) = cache().lock().unwrap().get(&key) {
        return hit.clone();
    }
    let from_shortcut = pin
        .shortcut
        .as_deref()
        .and_then(shell_item)
        .and_then(|item| render_icon(&item))
        .map(|icon| Identity { name: Some(pin.name.clone()), icon: Some(icon) });
    let found = from_shortcut.unwrap_or_else(|| {
        let mut identity = resolve(pin.aumid.as_deref(), pin.exe.as_deref().unwrap_or(""));
        identity.name = Some(pin.name.clone());
        identity
    });
    cache().lock().unwrap().insert(key, found.clone());
    found
}

fn resolve(app_id: Option<&str>, exe: &str) -> Identity {
    // The Apps folder knows every installed app by its id, with the name
    // and icon the Start menu uses. Fall back to the exe for the rest.
    if let Some(id) = app_id {
        if let Some(item) = shell_item(&format!("shell:AppsFolder\\{id}")) {
            let icon = render_icon(&item);
            if icon.is_some() {
                return Identity { name: display_name(&item), icon };
            }
        }
    }
    let icon = shell_item(exe).and_then(|item| render_icon(&item));
    Identity { name: file_description(exe), icon }
}

fn shell_item(parsing_name: &str) -> Option<IShellItem> {
    unsafe { SHCreateItemFromParsingName(&HSTRING::from(parsing_name), None).ok() }
}

fn display_name(item: &IShellItem) -> Option<String> {
    unsafe {
        let name: PWSTR = item.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?;
        let text = name.to_string().ok();
        CoTaskMemFree(Some(name.0 as *const c_void));
        text.filter(|s| !s.is_empty())
    }
}

/// `FileDescription` from the exe's version resource ("Google Chrome",
/// "OBS Studio"); falls back to nothing so the caller keeps the file stem.
fn file_description(exe: &str) -> Option<String> {
    unsafe {
        let path = HSTRING::from(exe);
        let size = GetFileVersionInfoSizeW(&path, None);
        if size == 0 {
            return None;
        }
        let mut block = vec![0u8; size as usize];
        GetFileVersionInfoW(&path, 0, size, block.as_mut_ptr() as *mut c_void).ok()?;

        let mut ptr: *mut c_void = std::ptr::null_mut();
        let mut len = 0u32;
        let translation = HSTRING::from("\\VarFileInfo\\Translation");
        let mut lang_cp = (0x0409u16, 0x04B0u16); // en-US, Unicode
        if VerQueryValueW(block.as_ptr() as *const c_void, &translation, &mut ptr, &mut len).as_bool()
            && len >= 4
        {
            let pair = ptr as *const u16;
            lang_cp = (*pair, *pair.add(1));
        }
        let query = HSTRING::from(format!(
            "\\StringFileInfo\\{:04x}{:04x}\\FileDescription",
            lang_cp.0, lang_cp.1
        ));
        if !VerQueryValueW(block.as_ptr() as *const c_void, &query, &mut ptr, &mut len).as_bool()
            || len == 0
        {
            return None;
        }
        let text = PCWSTR(ptr as *const u16).to_string().ok()?;
        let text = text.trim().to_owned();
        (!text.is_empty()).then_some(text)
    }
}

fn render_icon(item: &IShellItem) -> Option<String> {
    unsafe {
        let factory: IShellItemImageFactory = windows::core::Interface::cast(item).ok()?;
        let bitmap = factory
            .GetImage(SIZE { cx: ICON_PX, cy: ICON_PX }, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK)
            .ok()?;
        let png = bitmap_to_png(bitmap);
        let _ = DeleteObject(bitmap);
        png.map(|bytes| {
            format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))
        })
    }
}

/// Reads a 32-bit shell bitmap (premultiplied BGRA) into a straight-alpha
/// RGBA PNG.
unsafe fn bitmap_to_png(bitmap: HBITMAP) -> Option<Vec<u8>> {
    let mut info = BITMAP::default();
    if GetObjectW(bitmap, std::mem::size_of::<BITMAP>() as i32, Some(&mut info as *mut _ as *mut c_void)) == 0 {
        return None;
    }
    let (width, height) = (info.bmWidth, info.bmHeight.abs());
    if width <= 0 || height <= 0 {
        return None;
    }

    let mut header = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height, // top-down rows
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut pixels = vec![0u8; (width * height * 4) as usize];
    let dc = CreateCompatibleDC(None);
    let rows = GetDIBits(
        dc,
        bitmap,
        0,
        height as u32,
        Some(pixels.as_mut_ptr() as *mut c_void),
        &mut header,
        DIB_RGB_COLORS,
    );
    let _ = DeleteDC(dc);
    if rows == 0 {
        return None;
    }

    // Icons without an alpha channel come back fully transparent: treat
    // them as opaque instead of invisible.
    let has_alpha = pixels.chunks_exact(4).any(|p| p[3] != 0);
    for p in pixels.chunks_exact_mut(4) {
        let (b, g, r, a) = (p[0], p[1], p[2], if has_alpha { p[3] } else { 255 });
        let unpremultiply = |c: u8| -> u8 {
            if a == 0 || !has_alpha {
                c
            } else {
                ((c as u32 * 255 + a as u32 / 2) / a as u32).min(255) as u8
            }
        };
        p[0] = unpremultiply(r);
        p[1] = unpremultiply(g);
        p[2] = unpremultiply(b);
        p[3] = a;
    }

    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width as u32, height as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(&pixels).ok()?;
    }
    Some(out)
}
