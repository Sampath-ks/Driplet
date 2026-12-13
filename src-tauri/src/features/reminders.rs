//! Reminders with snooze and repeats, stored in %APPDATA%\Driplet.

use std::{
    fs,
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

use chrono::Utc;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State};

use crate::settings::data_dir;

const TICK: Duration = Duration::from_secs(1);
const MS_PER_MINUTE: i64 = 60_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Repeat {
    Never,
    Daily,
    Weekdays,
    Weekly,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reminder {
    pub id: String,
    pub text: String,
    /// Unix time in milliseconds.
    pub due_at: i64,
    pub repeat: Repeat,
    /// Set once it has been announced, cleared when rescheduled.
    pub fired: bool,
}

#[derive(Default, Clone)]
pub struct Reminders(pub Arc<Mutex<Vec<Reminder>>>);

fn store_path() -> std::path::PathBuf {
    data_dir().join("reminders.json")
}

pub fn load() -> Reminders {
    let items = fs::read_to_string(store_path())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    Reminders(Arc::new(Mutex::new(items)))
}

fn persist(items: &[Reminder]) {
    let _ = fs::create_dir_all(data_dir());
    if let Ok(bytes) = serde_json::to_vec_pretty(items) {
        let _ = fs::write(store_path(), bytes);
    }
}

/// The next occurrence after `due_at`, or `None` for one-off reminders.
fn next_occurrence(due_at: i64, repeat: Repeat) -> Option<i64> {
    use chrono::{Datelike, TimeZone, Weekday};
    const DAY: i64 = 24 * 60 * MS_PER_MINUTE;
    match repeat {
        Repeat::Never => None,
        Repeat::Daily => Some(due_at + DAY),
        Repeat::Weekly => Some(due_at + 7 * DAY),
        Repeat::Weekdays => {
            let mut next = due_at + DAY;
            loop {
                let local = chrono::Local.timestamp_millis_opt(next).single()?;
                if !matches!(local.weekday(), Weekday::Sat | Weekday::Sun) {
                    return Some(next);
                }
                next += DAY;
            }
        }
    }
}

/// Announces due reminders with `reminders://due`. They show over
/// fullscreen games too, because the island window is always on top.
pub fn spawn(app: AppHandle, reminders: Reminders) {
    thread::Builder::new()
        .name("reminders".into())
        .spawn(move || loop {
            thread::sleep(TICK);
            let now = Utc::now().timestamp_millis();
            let due: Vec<Reminder> = {
                let mut items = reminders.0.lock().unwrap();
                let due: Vec<Reminder> = items
                    .iter_mut()
                    .filter(|r| !r.fired && r.due_at <= now)
                    .map(|r| {
                        r.fired = true;
                        r.clone()
                    })
                    .collect();
                if !due.is_empty() {
                    persist(&items);
                }
                due
            };
            for reminder in due {
                let _ = app.emit("reminders://due", reminder);
            }
        })
        .expect("failed to spawn the reminders thread");
}

// ---------------------------------------------------------------- commands

#[tauri::command]
pub fn reminders_list(state: State<'_, Reminders>) -> Vec<Reminder> {
    state.0.lock().unwrap().clone()
}

#[tauri::command]
pub fn reminders_add(
    state: State<'_, Reminders>,
    text: String,
    due_at: i64,
    repeat: Repeat,
) -> Vec<Reminder> {
    let mut items = state.0.lock().unwrap();
    items.push(Reminder {
        id: uuid::Uuid::new_v4().to_string(),
        text,
        due_at,
        repeat,
        fired: false,
    });
    items.sort_by_key(|r| r.due_at);
    persist(&items);
    items.clone()
}

#[tauri::command]
pub fn reminders_snooze(state: State<'_, Reminders>, id: String, minutes: i64) -> Vec<Reminder> {
    let mut items = state.0.lock().unwrap();
    if let Some(r) = items.iter_mut().find(|r| r.id == id) {
        r.due_at = Utc::now().timestamp_millis() + minutes.max(1) * MS_PER_MINUTE;
        r.fired = false;
    }
    items.sort_by_key(|r| r.due_at);
    persist(&items);
    items.clone()
}

/// "Done": repeating reminders move to their next occurrence, one-offs go.
#[tauri::command]
pub fn reminders_done(state: State<'_, Reminders>, id: String) -> Vec<Reminder> {
    let mut items = state.0.lock().unwrap();
    if let Some(idx) = items.iter().position(|r| r.id == id) {
        let r = &mut items[idx];
        // Skip occurrences missed while the PC was off, so "Done" never
        // re-fires a backlog of past repeats.
        let now = Utc::now().timestamp_millis();
        let mut next = next_occurrence(r.due_at, r.repeat);
        while let Some(t) = next.filter(|t| *t <= now) {
            next = next_occurrence(t, r.repeat);
        }
        match next {
            Some(next) => {
                r.due_at = next;
                r.fired = false;
            }
            None => {
                items.remove(idx);
            }
        }
    }
    items.sort_by_key(|r| r.due_at);
    persist(&items);
    items.clone()
}

#[tauri::command]
pub fn reminders_delete(state: State<'_, Reminders>, id: String) -> Vec<Reminder> {
    let mut items = state.0.lock().unwrap();
    items.retain(|r| r.id != id);
    persist(&items);
    items.clone()
}
