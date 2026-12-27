//! Clipboard history, kept on disk in %APPDATA%\Driplet\clipboard.json.

use std::{
    fs,
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use windows::Win32::System::DataExchange::GetClipboardSequenceNumber;

use crate::settings::data_dir;

const POLL: Duration = Duration::from_millis(400);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ClipKind {
    Text,
    Link,
    // TODO(clipboard): images (arboard::get_image → PNG on disk) and file
    // lists (CF_HDROP) get their own tabs.
    Image,
    Files,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipItem {
    pub id: String,
    pub kind: ClipKind,
    pub text: String,
    pub pinned: bool,
    pub copied_at: i64,
}

#[derive(Default)]
pub struct ClipboardHistory(pub Arc<Mutex<Vec<ClipItem>>>);

fn store_path() -> std::path::PathBuf {
    data_dir().join("clipboard.json")
}

pub fn load() -> ClipboardHistory {
    let items = fs::read_to_string(store_path())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    ClipboardHistory(Arc::new(Mutex::new(items)))
}

fn persist(items: &[ClipItem]) {
    let _ = fs::create_dir_all(data_dir());
    if let Ok(bytes) = serde_json::to_vec(items) {
        let _ = fs::write(store_path(), bytes);
    }
}

fn classify(text: &str) -> ClipKind {
    let t = text.trim();
    if !t.contains(char::is_whitespace) && (t.starts_with("http://") || t.starts_with("https://")) {
        ClipKind::Link
    } else {
        ClipKind::Text
    }
}

/// Adds an entry, moving an identical older one to the top and trimming
/// unpinned entries beyond `limit`.
fn push(items: &mut Vec<ClipItem>, text: String, limit: usize) {
    let pinned = items.iter().position(|i| i.text == text).map(|idx| items.remove(idx).pinned);
    items.insert(
        0,
        ClipItem {
            id: uuid::Uuid::new_v4().to_string(),
            kind: classify(&text),
            text,
            pinned: pinned.unwrap_or(false),
            copied_at: chrono::Utc::now().timestamp_millis(),
        },
    );
    let mut unpinned = 0;
    items.retain(|i| {
        if i.pinned {
            return true;
        }
        unpinned += 1;
        unpinned <= limit
    });
}

/// Watches the clipboard sequence number (cheap; no clipboard open unless
/// it changed) and records new text. Emits `clipboard://update`. The history
/// length is read from the settings on each copy, so a change applies at once.
pub fn spawn(app: AppHandle, history: Arc<Mutex<Vec<ClipItem>>>) {
    thread::Builder::new()
        .name("clipboard".into())
        .spawn(move || {
            let mut clipboard = arboard::Clipboard::new().ok();
            let mut last_seq = unsafe { GetClipboardSequenceNumber() };
            loop {
                thread::sleep(POLL);
                let seq = unsafe { GetClipboardSequenceNumber() };
                if seq == last_seq {
                    continue;
                }
                last_seq = seq;
                if clipboard.is_none() {
                    clipboard = arboard::Clipboard::new().ok();
                }
                let Some(text) = clipboard.as_mut().and_then(|c| c.get_text().ok()) else {
                    continue;
                };
                if text.trim().is_empty() {
                    continue;
                }
                let snapshot = {
                    let mut items = history.lock().unwrap();
                    let limit = app.state::<crate::AppSettings>().0.lock().unwrap().clipboard_history_limit;
                    push(&mut items, text, limit);
                    persist(&items);
                    items.clone()
                };
                let _ = app.emit("clipboard://update", snapshot);
            }
        })
        .expect("failed to spawn the clipboard thread");
}

// ---------------------------------------------------------------- commands

#[tauri::command]
pub fn clipboard_list(history: State<'_, ClipboardHistory>) -> Vec<ClipItem> {
    history.0.lock().unwrap().clone()
}

#[tauri::command]
pub fn clipboard_pin(history: State<'_, ClipboardHistory>, id: String, pinned: bool) -> Vec<ClipItem> {
    let mut items = history.0.lock().unwrap();
    if let Some(item) = items.iter_mut().find(|i| i.id == id) {
        item.pinned = pinned;
    }
    persist(&items);
    items.clone()
}

#[tauri::command]
pub fn clipboard_delete(history: State<'_, ClipboardHistory>, id: String) -> Vec<ClipItem> {
    let mut items = history.0.lock().unwrap();
    items.retain(|i| i.id != id);
    persist(&items);
    items.clone()
}

/// Puts an entry back on the clipboard so the user can paste it.
#[tauri::command]
pub fn clipboard_copy(history: State<'_, ClipboardHistory>, id: String) -> Result<(), String> {
    let text = history
        .0
        .lock()
        .unwrap()
        .iter()
        .find(|i| i.id == id)
        .map(|i| i.text.clone())
        .ok_or("entry not found")?;
    arboard::Clipboard::new()
        .and_then(|mut c| c.set_text(text))
        .map_err(|e| e.to_string())
}
