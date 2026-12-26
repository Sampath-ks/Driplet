//! Focus timer. The backend owns the state, so a session survives the
//! island reloading and the tray can control it. Nothing ticks every
//! second: the state carries its end time and the UI draws progress from
//! it; one sleeping thread fires completion.

use std::{
    sync::{Condvar, Mutex},
    thread,
    time::Duration,
};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Phase {
    #[default]
    Idle,
    Running,
    Paused,
    Done,
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FocusState {
    pub phase: Phase,
    /// Session length, ms.
    pub duration_ms: u64,
    /// Running: wall-clock end (Unix ms).
    pub ends_at: Option<i64>,
    /// Paused: time left, ms.
    pub remaining_ms: u64,
}

#[derive(Default)]
pub struct Focus {
    state: Mutex<FocusState>,
    wake: Condvar,
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn publish(app: &AppHandle, state: FocusState) {
    crate::tray::sync_focus(app, &state);
    let _ = app.emit("focus://state", state);
}

/// The completion thread: sleeps until the running session ends (woken
/// early by any change), then marks it done.
pub fn spawn(app: AppHandle) {
    thread::Builder::new()
        .name("focus-timer".into())
        .spawn(move || {
            let focus = app.state::<Focus>();
            let mut state = focus.state.lock().unwrap();
            loop {
                match (state.phase, state.ends_at) {
                    (Phase::Running, Some(end)) => {
                        let left = end - now_ms();
                        if left <= 0 {
                            *state = FocusState { phase: Phase::Done, duration_ms: state.duration_ms, ends_at: None, remaining_ms: 0 };
                            let done = *state;
                            drop(state);
                            publish(&app, done);
                            let _ = app.emit("focus://done", done);
                            state = focus.state.lock().unwrap();
                        } else {
                            state = focus.wake.wait_timeout(state, Duration::from_millis(left as u64)).unwrap().0;
                        }
                    }
                    _ => state = focus.wake.wait(state).unwrap(),
                }
            }
        })
        .expect("spawn focus timer");
}

fn change(app: &AppHandle, focus: &Focus, f: impl FnOnce(&mut FocusState)) -> FocusState {
    let next = {
        let mut state = focus.state.lock().unwrap();
        f(&mut state);
        *state
    };
    focus.wake.notify_all();
    publish(app, next);
    next
}

pub fn start(app: &AppHandle, minutes: u32) -> FocusState {
    let focus = app.state::<Focus>();
    let duration_ms = u64::from(minutes.clamp(1, 240)) * 60_000;
    change(app, &focus, |s| {
        *s = FocusState { phase: Phase::Running, duration_ms, ends_at: Some(now_ms() + duration_ms as i64), remaining_ms: duration_ms };
    })
}

pub fn pause_or_resume(app: &AppHandle) -> FocusState {
    let focus = app.state::<Focus>();
    change(app, &focus, |s| match s.phase {
        Phase::Running => {
            s.remaining_ms = s.ends_at.map_or(0, |end| (end - now_ms()).max(0) as u64);
            s.ends_at = None;
            s.phase = Phase::Paused;
        }
        Phase::Paused => {
            s.ends_at = Some(now_ms() + s.remaining_ms as i64);
            s.phase = Phase::Running;
        }
        _ => {}
    })
}

pub fn stop(app: &AppHandle) -> FocusState {
    let focus = app.state::<Focus>();
    change(app, &focus, |s| *s = FocusState::default())
}

#[tauri::command]
pub fn focus_get(focus: State<'_, Focus>) -> FocusState {
    *focus.state.lock().unwrap()
}

#[tauri::command]
pub fn focus_start(app: AppHandle, minutes: u32) -> FocusState {
    start(&app, minutes)
}

#[tauri::command]
pub fn focus_toggle(app: AppHandle) -> FocusState {
    pause_or_resume(&app)
}

#[tauri::command]
pub fn focus_stop(app: AppHandle) -> FocusState {
    stop(&app)
}
