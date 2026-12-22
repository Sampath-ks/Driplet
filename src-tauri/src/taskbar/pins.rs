//! Pinned taskbar apps: Driplet's own pin list, seeded from the user's
//! Windows taskbar pins.
//!
//! Windows keeps its pins in two places, and Driplet only READS them:
//! * `...\Quick Launch\User Pinned\TaskBar\*.lnk`: one shortcut per pinned
//!   desktop app (target, arguments, icon, AppUserModelID);
//! * `HKCU\...\Explorer\Taskband\Favorites`: an undocumented binary list
//!   that holds the pin order and the pins without a shortcut (Store apps,
//!   by AppUserModelID). Only the readable strings in it are used, to order
//!   the shortcuts and find the Store apps; if it cannot be read, the
//!   shortcuts are imported in folder order instead.
//!
//! Imported shortcuts are copied into `%APPDATA%\Driplet\pins\`, so a pin
//! keeps working after it is unpinned from the Windows taskbar. The list
//! itself lives in `%APPDATA%\Driplet\pins.json`.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State};
use windows::{
    core::{Interface, HSTRING, PCWSTR},
    Win32::{
        Storage::FileSystem::WIN32_FIND_DATAW,
        System::Com::{
            CoCreateInstance, CoTaskMemFree, IPersistFile, StructuredStorage::PropVariantToStringAlloc,
            CLSCTX_INPROC_SERVER, STGM_READ,
        },
        UI::{
            Shell::{
                Common::COMDLG_FILTERSPEC, FileOpenDialog, IFileOpenDialog, IShellLinkW,
                PropertiesSystem::IPropertyStore, ShellExecuteW, ShellLink, SIGDN_FILESYSPATH,
            },
            WindowsAndMessaging::SW_SHOWNORMAL,
        },
    },
};

use crate::settings::data_dir;

/// One pinned app.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pin {
    /// Stable key: the AppUserModelID, else `exe:<lowercase path>`, else
    /// `lnk:<shortcut name>`.
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub aumid: Option<String>,
    #[serde(default)]
    pub exe: Option<String>,
    /// Driplet's own copy of the app's shortcut, when it came from one.
    #[serde(default)]
    pub shortcut: Option<String>,
}

#[derive(Default, Serialize, Deserialize)]
struct Store {
    version: u32,
    pins: Vec<Pin>,
}

pub struct Pins(pub Mutex<Vec<Pin>>);

fn store_path() -> PathBuf {
    data_dir().join("pins.json")
}

fn shortcut_dir() -> PathBuf {
    data_dir().join("pins")
}

fn windows_pin_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| {
        PathBuf::from(a).join(r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar")
    })
}

/// Loads the pin list. The first run (no list yet) imports the Windows
/// taskbar pins.
pub fn load() -> Pins {
    let pins = match fs::read_to_string(store_path()) {
        Ok(text) => serde_json::from_str::<Store>(&text).map(|s| s.pins).unwrap_or_else(|error| {
            log::warn!("pins.json unreadable, starting empty: {error}");
            Vec::new()
        }),
        Err(_) => {
            let mut pins = Vec::new();
            let added = import_into(&mut pins);
            eprintln!("[pins] first run: imported {added} Windows taskbar pins");
            if let Err(error) = save(&pins) {
                log::warn!("could not save pins: {error}");
            }
            pins
        }
    };
    Pins(Mutex::new(pins.into_iter().map(fill_known_exe).collect()))
}

/// File Explorer's pin is a shell location, not a program, so its shortcut
/// names no executable. Its windows usually carry no AppUserModelID either:
/// without the exe they would never match the pin and show twice.
fn fill_known_exe(mut pin: Pin) -> Pin {
    if pin.exe.is_none() && pin.aumid.as_deref() == Some("Microsoft.Windows.Explorer") {
        let windir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
        pin.exe = Some(format!(r"{windir}\explorer.exe"));
    }
    pin
}

fn save(pins: &[Pin]) -> anyhow::Result<()> {
    let dir = data_dir();
    fs::create_dir_all(&dir)?;
    let tmp = dir.join("pins.json.tmp");
    fs::write(&tmp, serde_json::to_vec_pretty(&Store { version: 1, pins: pins.to_vec() })?)?;
    fs::rename(tmp, store_path())?;
    Ok(())
}

fn exe_key(exe: &str) -> String {
    format!("exe:{}", exe.to_lowercase())
}

/// True when two pins stand for the same app.
fn same_app(a: &Pin, b: &Pin) -> bool {
    if a.id == b.id {
        return true;
    }
    match (&a.aumid, &b.aumid) {
        (Some(x), Some(y)) => x == y,
        _ => matches!((&a.exe, &b.exe), (Some(x), Some(y)) if x.eq_ignore_ascii_case(y)),
    }
}

/// Adds a pin unless the app is already pinned. Returns whether it was added.
fn add(pins: &mut Vec<Pin>, pin: Pin, at: Option<usize>) -> bool {
    if pins.iter().any(|p| same_app(p, &pin)) {
        return false;
    }
    match at {
        Some(i) if i <= pins.len() => pins.insert(i, pin),
        _ => pins.push(pin),
    }
    true
}

// ------------------------------------------------------------------ import

enum WindowsPin {
    Shortcut(PathBuf),
    App(String),
}

/// Readable runs of ASCII in a UTF-16 buffer, at both byte alignments,
/// sorted by where they start.
fn utf16_strings(bytes: &[u8]) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    for align in 0..2 {
        let mut start = 0usize;
        let mut run = String::new();
        let mut i = align;
        while i + 1 < bytes.len() {
            let unit = u16::from_le_bytes([bytes[i], bytes[i + 1]]);
            if (0x20..0x7f).contains(&unit) {
                if run.is_empty() {
                    start = i;
                }
                run.push(unit as u8 as char);
            } else {
                if run.len() >= 4 {
                    found.push((start, std::mem::take(&mut run)));
                }
                run.clear();
            }
            i += 2;
        }
        if run.len() >= 4 {
            found.push((start, run));
        }
    }
    found.sort_by_key(|(offset, _)| *offset);
    found
}

/// `Family_publisherhash!App`: a packaged app's AppUserModelID.
fn is_packaged_aumid(text: &str) -> bool {
    let Some((family, app)) = text.split_once('!') else { return false };
    let Some((_, hash)) = family.rsplit_once('_') else { return false };
    !app.is_empty()
        && hash.len() == 13
        && hash.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && !text.contains(['\\', '/', ' ', ':'])
}

/// The Windows taskbar pins, in taskbar order where it can be recovered.
fn windows_pins() -> Vec<WindowsPin> {
    let Some(dir) = windows_pin_dir() else { return Vec::new() };
    let mut shortcuts: Vec<PathBuf> = fs::read_dir(&dir)
        .map(|entries| {
            entries
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")))
                .collect()
        })
        .unwrap_or_default();
    shortcuts.sort();

    let mut ordered: Vec<WindowsPin> = Vec::new();
    let favorites = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Taskband")
        .and_then(|key| key.get_raw_value("Favorites"));
    match favorites {
        Ok(value) => {
            for (_, text) in utf16_strings(&value.bytes) {
                if text.to_ascii_lowercase().ends_with(".lnk") {
                    if let Some(pos) = shortcuts.iter().position(|p| {
                        p.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(&text))
                    }) {
                        ordered.push(WindowsPin::Shortcut(shortcuts.remove(pos)));
                    }
                } else if is_packaged_aumid(&text)
                    && !ordered.iter().any(|p| matches!(p, WindowsPin::App(id) if *id == text))
                {
                    ordered.push(WindowsPin::App(text));
                }
            }
        }
        Err(error) => log::warn!("taskbar pin order unavailable, using folder order: {error}"),
    }
    // Shortcuts the order list did not mention are kept, never dropped.
    ordered.extend(shortcuts.into_iter().map(WindowsPin::Shortcut));
    ordered
}

struct ShortcutInfo {
    target: Option<String>,
    aumid: Option<String>,
}

/// Target and AppUserModelID of a `.lnk` (COM: call on an STA/MTA thread).
fn read_shortcut(path: &Path) -> Option<ShortcutInfo> {
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        link.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(path.as_os_str()), STGM_READ).ok()?;
        let mut buf = [0u16; 1024];
        let mut find = WIN32_FIND_DATAW::default();
        let target = link
            .GetPath(&mut buf, &mut find, 0)
            .ok()
            .map(|_| PCWSTR(buf.as_ptr()).to_string().unwrap_or_default())
            .filter(|t| !t.is_empty());
        let aumid = link.cast::<IPropertyStore>().ok().and_then(|store| {
            let value = store.GetValue(&super::icons::PKEY_APP_USER_MODEL_ID).ok()?;
            let text = PropVariantToStringAlloc(&value).ok()?;
            let id = text.to_string().ok();
            CoTaskMemFree(Some(text.0 as *const _));
            id.filter(|s| !s.is_empty())
        });
        Some(ShortcutInfo { target, aumid })
    }
}

/// Copies a shortcut into Driplet's pin folder under a free name.
fn keep_copy(source: &Path) -> Option<PathBuf> {
    let dir = shortcut_dir();
    fs::create_dir_all(&dir).ok()?;
    let stem = source.file_stem()?.to_string_lossy().into_owned();
    let mut dest = dir.join(format!("{stem}.lnk"));
    let mut n = 2;
    while dest.exists() {
        if fs::read(&dest).ok() == fs::read(source).ok() {
            return Some(dest);
        }
        dest = dir.join(format!("{stem} ({n}).lnk"));
        n += 1;
    }
    fs::copy(source, &dest).ok()?;
    Some(dest)
}

fn pin_from_shortcut(path: &Path) -> Option<Pin> {
    let info = read_shortcut(path)?;
    let name = path.file_stem()?.to_string_lossy().into_owned();
    let copy = keep_copy(path)?;
    let id = info
        .aumid
        .clone()
        .or_else(|| info.target.as_deref().map(exe_key))
        .unwrap_or_else(|| format!("lnk:{}", name.to_lowercase()));
    Some(fill_known_exe(Pin {
        id,
        name,
        aumid: info.aumid,
        exe: info.target,
        shortcut: Some(copy.to_string_lossy().into_owned()),
    }))
}

fn pin_from_aumid(aumid: String) -> Pin {
    let name = super::icons::identity(Some(&aumid), "").name.unwrap_or_else(|| aumid.clone());
    Pin { id: aumid.clone(), name, aumid: Some(aumid), exe: None, shortcut: None }
}

/// Adds every Windows pin not already pinned, in Windows order.
fn import_into(pins: &mut Vec<Pin>) -> usize {
    let mut added = 0;
    for found in windows_pins() {
        let pin = match found {
            WindowsPin::Shortcut(path) => match pin_from_shortcut(&path) {
                Some(pin) => pin,
                None => {
                    log::warn!("could not read pinned shortcut {}", path.display());
                    continue;
                }
            },
            WindowsPin::App(aumid) => pin_from_aumid(aumid),
        };
        if add(pins, pin, None) {
            added += 1;
        }
    }
    added
}

// ------------------------------------------------------------------ launch

/// Starts a pinned app the way the Windows taskbar would.
pub fn launch(pin: &Pin) -> Result<(), String> {
    if let Some(shortcut) = pin.shortcut.as_deref().filter(|s| Path::new(s).exists()) {
        let result = unsafe {
            ShellExecuteW(None, &HSTRING::from("open"), &HSTRING::from(shortcut), None, None, SW_SHOWNORMAL)
        };
        // ShellExecute reports success as a value above 32.
        return if result.0 as isize > 32 { Ok(()) } else { Err(format!("could not open {}", pin.name)) };
    }
    match (&pin.aumid, &pin.exe) {
        (Some(aumid), _) if aumid.contains('!') => {
            super::apps::taskbar_launch(aumid.clone(), String::new())
        }
        (_, Some(exe)) => super::apps::taskbar_launch(String::new(), exe.clone()),
        _ => Err(format!("{} is no longer installed", pin.name)),
    }
}

/// Whether the app behind a pin still exists.
pub fn available(pin: &Pin) -> bool {
    if let Some(shortcut) = &pin.shortcut {
        if !Path::new(shortcut).exists() {
            return false;
        }
    }
    match (&pin.exe, &pin.aumid) {
        (Some(exe), _) => Path::new(exe).exists(),
        (None, Some(aumid)) => super::icons::identity(Some(aumid), "").icon.is_some(),
        (None, None) => pin.shortcut.is_some(),
    }
}

// ---------------------------------------------------------------- commands

fn changed(app: &AppHandle, pins: &[Pin]) -> Result<(), String> {
    save(pins).map_err(|e| e.to_string())?;
    let _ = app.emit("pins://changed", ());
    Ok(())
}

/// The app a menu or drag asks to pin.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PinRequest {
    name: String,
    aumid: Option<String>,
    exe: Option<String>,
    /// Insert position; the end when absent.
    at: Option<usize>,
}

#[tauri::command]
pub fn pins_list(pins: State<'_, Pins>) -> Vec<Pin> {
    pins.0.lock().unwrap().clone()
}

#[tauri::command]
pub fn pins_pin(app: AppHandle, pins: State<'_, Pins>, request: PinRequest) -> Result<(), String> {
    let aumid = request.aumid.filter(|a| !a.is_empty());
    let exe = request.exe.filter(|e| !e.is_empty());
    let id = match (&aumid, &exe) {
        (Some(a), _) => a.clone(),
        (None, Some(e)) => exe_key(e),
        (None, None) => return Err("nothing to pin".into()),
    };
    let pin = Pin { id, name: request.name, aumid, exe, shortcut: None };
    let mut list = pins.0.lock().unwrap();
    if add(&mut list, pin, request.at) {
        changed(&app, &list)?;
    }
    Ok(())
}

#[tauri::command]
pub fn pins_unpin(app: AppHandle, pins: State<'_, Pins>, id: String) -> Result<(), String> {
    let mut list = pins.0.lock().unwrap();
    let Some(pos) = list.iter().position(|p| p.id == id) else { return Ok(()) };
    let pin = list.remove(pos);
    // Only Driplet's own copy is removed, never a Windows shortcut.
    if let Some(shortcut) = pin.shortcut {
        if Path::new(&shortcut).starts_with(shortcut_dir()) {
            let _ = fs::remove_file(shortcut);
        }
    }
    changed(&app, &list)
}

/// New order: `ids` lists pins front to back; pins it leaves out keep their
/// relative order at the end.
#[tauri::command]
pub fn pins_reorder(app: AppHandle, pins: State<'_, Pins>, ids: Vec<String>) -> Result<(), String> {
    let mut list = pins.0.lock().unwrap();
    let mut ordered: Vec<Pin> = ids.iter().filter_map(|id| list.iter().find(|p| &p.id == id).cloned()).collect();
    ordered.extend(list.iter().filter(|p| !ids.contains(&p.id)).cloned());
    if *list != ordered {
        *list = ordered;
        changed(&app, &list)?;
    }
    Ok(())
}

/// "Import Windows taskbar pins": adds the ones not pinned yet. Returns how
/// many were added.
#[tauri::command]
pub fn pins_import(app: AppHandle, pins: State<'_, Pins>) -> Result<usize, String> {
    let mut list = pins.0.lock().unwrap();
    let added = import_into(&mut list);
    if added > 0 {
        changed(&app, &list)?;
    }
    Ok(added)
}

/// "Restore Windows pins": the pin list becomes the Windows taskbar's again.
#[tauri::command]
pub fn pins_restore_windows(app: AppHandle, pins: State<'_, Pins>) -> Result<usize, String> {
    let mut list = pins.0.lock().unwrap();
    let mut fresh = Vec::new();
    let added = import_into(&mut fresh);
    *list = fresh;
    changed(&app, &list)?;
    Ok(added)
}

#[tauri::command]
pub fn pins_launch(pins: State<'_, Pins>, id: String) -> Result<(), String> {
    let pin = pins.0.lock().unwrap().iter().find(|p| p.id == id).cloned();
    match pin {
        Some(pin) => launch(&pin),
        None => Err("that app is not pinned".into()),
    }
}

/// "Pin an app…": a file picker for programs and shortcuts.
#[tauri::command]
pub fn pins_add_file(app: AppHandle, pins: State<'_, Pins>) -> Result<Option<String>, String> {
    let Some(path) = pick_file()? else { return Ok(None) };
    let path = PathBuf::from(path);
    let pin = if path.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")) {
        pin_from_shortcut(&path).ok_or("that shortcut could not be read")?
    } else {
        let exe = path.to_string_lossy().into_owned();
        let name = super::icons::identity(None, &exe)
            .name
            .or_else(|| path.file_stem().map(|s| s.to_string_lossy().into_owned()))
            .unwrap_or_else(|| exe.clone());
        Pin { id: exe_key(&exe), name, aumid: None, exe: Some(exe), shortcut: None }
    };
    let name = pin.name.clone();
    let mut list = pins.0.lock().unwrap();
    if !add(&mut list, pin, None) {
        return Err(format!("{name} is already pinned"));
    }
    changed(&app, &list)?;
    Ok(Some(name))
}

fn pick_file() -> Result<Option<String>, String> {
    unsafe {
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).map_err(|e| e.to_string())?;
        let name = HSTRING::from("Programs and shortcuts");
        let spec = HSTRING::from("*.exe;*.lnk");
        let filters = [COMDLG_FILTERSPEC { pszName: PCWSTR(name.as_ptr()), pszSpec: PCWSTR(spec.as_ptr()) }];
        dialog.SetFileTypes(&filters).map_err(|e| e.to_string())?;
        let _ = dialog.SetTitle(&HSTRING::from("Pin an app to the Driplet taskbar"));
        if dialog.Show(None).is_err() {
            return Ok(None); // cancelled
        }
        let item = dialog.GetResult().map_err(|e| e.to_string())?;
        let raw = item.GetDisplayName(SIGDN_FILESYSPATH).map_err(|e| e.to_string())?;
        let path = raw.to_string().map_err(|e| e.to_string())?;
        CoTaskMemFree(Some(raw.0 as *const _));
        Ok(Some(path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_packaged_app_ids() {
        assert!(is_packaged_aumid("5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App"));
        assert!(!is_packaged_aumid("Microsoft.Windows.Explorer"));
        assert!(!is_packaged_aumid(r"C:\Program Files\x_cv1g1gvanyjgm!App"));
    }

    #[test]
    fn finds_strings_at_both_alignments_in_order() {
        let mut bytes = vec![0u8];
        bytes.extend("Abc.lnk".encode_utf16().flat_map(|u| u.to_le_bytes()));
        bytes.extend([0, 0, 7]);
        bytes.extend("Two.lnk".encode_utf16().flat_map(|u| u.to_le_bytes()));
        let found: Vec<String> = utf16_strings(&bytes).into_iter().map(|(_, s)| s).collect();
        assert_eq!(found, vec!["Abc.lnk", "Two.lnk"]);
    }

    #[test]
    fn duplicate_apps_are_not_pinned_twice() {
        let mut pins = Vec::new();
        let chrome = |id: &str| Pin {
            id: id.into(),
            name: "Chrome".into(),
            aumid: None,
            exe: Some(r"C:\Chrome\chrome.exe".into()),
            shortcut: None,
        };
        assert!(add(&mut pins, chrome("a"), None));
        assert!(!add(&mut pins, chrome("b"), None));
    }
}
