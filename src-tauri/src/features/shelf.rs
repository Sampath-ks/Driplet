//! File shelf: files dropped on the island are held here until the user
//! drags them out into another app or folder. Only paths are stored; the
//! files themselves are never copied or moved.

use std::{path::PathBuf, sync::Mutex};

use serde::Serialize;
use tauri::State;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShelfItem {
    pub path: String,
    pub name: String,
    pub size_bytes: u64,
    pub is_dir: bool,
}

#[derive(Default)]
pub struct Shelf(pub Mutex<Vec<ShelfItem>>);

fn describe(path: PathBuf) -> Option<ShelfItem> {
    let meta = std::fs::metadata(&path).ok()?;
    Some(ShelfItem {
        name: path.file_name()?.to_string_lossy().into_owned(),
        path: path.to_string_lossy().into_owned(),
        size_bytes: meta.len(),
        is_dir: meta.is_dir(),
    })
}

/// Called from the window's drag-drop event with the dropped paths.
pub fn add_paths(shelf: &Shelf, paths: Vec<PathBuf>) -> Vec<ShelfItem> {
    let mut items = shelf.0.lock().unwrap();
    for item in paths.into_iter().filter_map(describe) {
        if !items.iter().any(|i| i.path == item.path) {
            items.push(item);
        }
    }
    items.clone()
}

// TODO(shelf): drag OUT of the island needs a native OLE drag source
// (DoDragDrop with a CF_HDROP data object) started from a command, since
// HTML5 drag cannot hand real files to Explorer.

#[tauri::command]
pub fn shelf_list(shelf: State<'_, Shelf>) -> Vec<ShelfItem> {
    shelf.0.lock().unwrap().clone()
}

#[tauri::command]
pub fn shelf_remove(shelf: State<'_, Shelf>, path: String) -> Vec<ShelfItem> {
    let mut items = shelf.0.lock().unwrap();
    items.retain(|i| i.path != path);
    items.clone()
}

#[tauri::command]
pub fn shelf_clear(shelf: State<'_, Shelf>) {
    shelf.0.lock().unwrap().clear();
}
