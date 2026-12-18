//! Screenshots that include the glass.
//!
//! The glass samples a live capture of the screen, so it must stay hidden
//! from capture or it refracts its own output frame after frame. When the
//! user takes a screenshot (Print Screen in any combination, or
//! Win+Shift+S), Driplet makes it visible just for that moment:
//!
//! 1. the key press is held back by a low-level keyboard hook;
//! 2. every glass surface is paused, which keeps its last frame on screen
//!    and stops it sampling anything (no feedback is possible);
//! 3. Driplet's windows are made capturable;
//! 4. the same key press is replayed, so Windows takes the screenshot;
//! 5. after a moment everything is hidden from capture again and resumed.
//!
//! Continuous recorders (OBS, Game Bar) cannot be covered this way: that
//! needs a backdrop capture that excludes Driplet's windows by itself.

use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Sender},
        Mutex, OnceLock,
    },
    time::Duration,
};

use tauri::AppHandle;
use windows::Win32::{
    Foundation::{BOOL, HINSTANCE, HWND, LPARAM, LRESULT, TRUE, WPARAM},
    System::LibraryLoader::GetModuleHandleW,
    Graphics::Gdi::{RedrawWindow, RDW_ALLCHILDREN, RDW_INVALIDATE, RDW_UPDATENOW},
    System::Threading::GetCurrentProcessId,
    UI::{
        Input::KeyboardAndMouse::{
            GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS,
            KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_CONTROL, VK_LSHIFT, VK_LWIN, VK_MENU,
            VK_RWIN, VK_SHIFT, VK_SNAPSHOT,
        },
        WindowsAndMessaging::{
            CallNextHookEx, DispatchMessageW, EnumWindows, GetMessageW, GetWindowDisplayAffinity,
            GetWindowTextW, GetWindowThreadProcessId, SetTimer, SetWindowDisplayAffinity, SetWindowsHookExW, TranslateMessage,
            UnhookWindowsHookEx, HC_ACTION, KBDLLHOOKSTRUCT, MSG, WDA_EXCLUDEFROMCAPTURE, WDA_NONE,
            WH_KEYBOARD_LL, WM_KEYDOWN, WM_SYSKEYDOWN, WM_TIMER,
        },
    },
};

/// Marks the key events Driplet replays, so the hook lets them through.
const REPLAY_TAG: usize = 0x4452_4950; // "DRIP"
/// An unassigned virtual key: pressing it while Win is held stops the Start
/// menu from opening when Win is released during the hold-back.
const VK_MASK: u16 = 0xE8;
/// Time for DWM to apply the new capture setting before the replay.
const SETTLE: Duration = Duration::from_millis(180);
/// How long the glass stays capturable: covers the Snipping Tool's
/// freeze-frame and the instant Print Screen copy.
const CAPTURE_WINDOW: Duration = Duration::from_millis(1800);
/// How often the keyboard hook is re-armed (see `spawn`).
const REARM_MS: u32 = 5000;

#[derive(Clone, Copy)]
struct Trigger {
    key: u16,
    ctrl: bool,
    shift: bool,
    alt: bool,
    win: bool,
}

static TX: OnceLock<Mutex<Sender<Trigger>>> = OnceLock::new();
/// The held-back key is down; swallow its repeats and release.
static HOLDING: AtomicBool = AtomicBool::new(false);
/// Settings → "Visible in screenshots". Off: captures leave Driplet out.
static ENABLED: AtomicBool = AtomicBool::new(true);

/// Turns the screenshot hand-off on or off (the hook stays armed; when
/// off it passes every key straight through).
pub fn set_enabled(enabled: bool) {
    ENABLED.store(enabled, Ordering::Relaxed);
}


fn down(vk: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(vk.0 as i32) as u16 & 0x8000 != 0 }
}

fn win_down() -> bool {
    down(VK_LWIN) || down(VK_RWIN)
}

unsafe extern "system" fn keyboard_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let event = &*(lparam.0 as *const KBDLLHOOKSTRUCT);

        if event.dwExtraInfo != REPLAY_TAG && (ENABLED.load(Ordering::Relaxed) || HOLDING.load(Ordering::Relaxed)) {
            let vk = event.vkCode as u16;
            let is_capture_key =
                vk == VK_SNAPSHOT.0 || (vk == b'S' as u16 && win_down() && down(VK_SHIFT));
            if is_capture_key || (HOLDING.load(Ordering::Relaxed) && vk == b'S' as u16) {
                let pressed = wparam.0 as u32 == WM_KEYDOWN || wparam.0 as u32 == WM_SYSKEYDOWN;
                if pressed {
                    if !HOLDING.swap(true, Ordering::Relaxed) {
                        let trigger = Trigger {
                            key: vk,
                            ctrl: down(VK_CONTROL),
                            shift: down(VK_SHIFT),
                            alt: down(VK_MENU),
                            win: win_down(),
                        };
                        if let Some(tx) = TX.get() {
                            let _ = tx.lock().unwrap().send(trigger);
                        }
                    }
                } else {
                    HOLDING.store(false, Ordering::Relaxed);
                }
                return LRESULT(1);
            }
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

fn key(vk: u16, up: bool) -> INPUT {
    let mut flags = KEYBD_EVENT_FLAGS(0);
    if up {
        flags |= KEYEVENTF_KEYUP;
    }
    if vk == VK_SNAPSHOT.0 || vk == VK_LWIN.0 {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: REPLAY_TAG },
        },
    }
}

fn send(inputs: &[INPUT]) {
    unsafe {
        SendInput(inputs, std::mem::size_of::<INPUT>() as i32);
    }
}

/// Replays the key with the modifiers that were held when it was pressed,
/// pressing (and afterwards releasing) any the user already let go of.
fn replay(trigger: Trigger) {
    let wanted = [
        (trigger.win, VK_LWIN.0, win_down()),
        (trigger.ctrl, VK_CONTROL.0, down(VK_CONTROL)),
        (trigger.alt, VK_MENU.0, down(VK_MENU)),
        (trigger.shift, VK_LSHIFT.0, down(VK_SHIFT)),
    ];
    let mut inputs = Vec::new();
    let mut pressed = Vec::new();
    for (needed, vk, held) in wanted {
        if needed && !held {
            inputs.push(key(vk, false));
            pressed.push(vk);
        }
    }
    inputs.push(key(trigger.key, false));
    inputs.push(key(trigger.key, true));
    for vk in pressed.into_iter().rev() {
        inputs.push(key(vk, true));
    }
    send(&inputs);
}

// ------------------------------------------------------- capture visibility

unsafe extern "system" fn collect_own(hwnd: HWND, out: LPARAM) -> BOOL {
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == GetCurrentProcessId() {
        let mut affinity = 0u32;
        // The glass surfaces stay excluded: with their feed paused they
        // capture as flat dark boxes. Only the UI hosts are handed over.
        let mut title = [0u16; 64];
        let len = GetWindowTextW(hwnd, &mut title) as usize;
        let is_glass = String::from_utf16_lossy(&title[..len]).starts_with("Liquid Glass");
        if !is_glass
            && GetWindowDisplayAffinity(hwnd, &mut affinity).is_ok()
            && affinity == WDA_EXCLUDEFROMCAPTURE.0
        {
            (*(out.0 as *mut Vec<isize>)).push(hwnd.0 as isize);
        }
    }
    TRUE
}

/// Driplet's windows currently hidden from capture.
fn excluded_windows() -> Vec<isize> {
    let mut found: Vec<isize> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(collect_own), LPARAM(&mut found as *mut _ as isize));
    }
    found
}

fn set_capturable(windows: &[isize], capturable: bool) -> usize {
    use crate::island::window::{set_layered, CAPTURE_HANDOFF};
    use std::sync::atomic::Ordering;

    let affinity = if capturable { WDA_NONE } else { WDA_EXCLUDEFROMCAPTURE };
    if capturable {
        CAPTURE_HANDOFF.store(true, Ordering::SeqCst);
    }
    let count = windows
        .iter()
        .filter(|&&hwnd| {
            let hwnd = HWND(hwnd as *mut _);
            // Not layered while shown to the screenshot (see `set_layered`).
            set_layered(hwnd, !capturable);
            let ok = unsafe { SetWindowDisplayAffinity(hwnd, affinity) }.is_ok();
            // A window that just became capturable can be composed from a
            // stale (black) surface until it paints again: repaint the
            // client only. Never RDW_FRAME: these hosts are frameless, and a
            // forced non-client paint draws the default dark caption frame
            // (min/max/close) into what screenshots see.
            unsafe {
                let _ = RedrawWindow(hwnd, None, None, RDW_INVALIDATE | RDW_ALLCHILDREN | RDW_UPDATENOW);
            }
            ok
        })
        .count();
    if !capturable {
        CAPTURE_HANDOFF.store(false, Ordering::SeqCst);
    }
    count
}

fn freeze_glass(app: &AppHandle, frozen: bool) {
    crate::island::freeze_for_capture(app, frozen);
    crate::taskbar::freeze_for_capture(app, frozen);
    crate::glasslab::freeze_for_capture(app, frozen);
    crate::menu::freeze_for_capture(app, frozen);
}

/// Runs `job` on the main thread (which owns the windows) and waits for it.
fn on_main<T: Send + 'static>(app: &AppHandle, job: impl FnOnce(&AppHandle) -> T + Send + 'static) -> Option<T> {
    let (tx, rx) = mpsc::channel();
    let handle = app.clone();
    app.run_on_main_thread(move || {
        let _ = tx.send(job(&handle));
    })
    .ok()?;
    rx.recv_timeout(Duration::from_secs(2)).ok()
}

fn handle(app: &AppHandle, trigger: Trigger) {
    // Keep Win from opening Start if it is released while we hold back.
    send(&[key(VK_MASK, false), key(VK_MASK, true)]);

    let windows = on_main(app, |app| {
        freeze_glass(app, true);
        let windows = excluded_windows();
        let shown = set_capturable(&windows, true);
        eprintln!("[screenshot] {shown}/{} Driplet windows made capturable", windows.len());
        windows
    })
    .unwrap_or_default();

    std::thread::sleep(SETTLE);
    replay(trigger);
    std::thread::sleep(CAPTURE_WINDOW);

    let _ = on_main(app, move |app| {
        let hidden = set_capturable(&windows, false);
        eprintln!("[screenshot] {hidden}/{} Driplet windows hidden from capture again", windows.len());
        freeze_glass(app, false);
    });
}

pub fn spawn(app: AppHandle) {
    let (tx, rx) = mpsc::channel::<Trigger>();
    let _ = TX.set(Mutex::new(tx));

    std::thread::Builder::new()
        .name("screenshot-worker".into())
        .spawn(move || {
            for trigger in rx {
                handle(&app, trigger);
            }
        })
        .expect("spawn screenshot worker");

    // Dev builds only: creating `%TEMP%\driplet-capture.flag` runs the same
    // hand-off as a Win+PrtSc press, for automated visual checks when no
    // physical key can be pressed.
    #[cfg(debug_assertions)]
    std::thread::Builder::new()
        .name("screenshot-dev-trigger".into())
        .spawn(|| {
            let flag = std::env::temp_dir().join("driplet-capture.flag");
            loop {
                std::thread::sleep(Duration::from_millis(250));
                if std::fs::remove_file(&flag).is_ok() {
                    if let Some(tx) = TX.get() {
                        let trigger = Trigger { key: VK_SNAPSHOT.0, ctrl: false, shift: false, alt: false, win: true };
                        let _ = tx.lock().unwrap().send(trigger);
                    }
                }
            }
        })
        .expect("spawn screenshot dev trigger");

    // The hook needs a thread with a message loop.
    //
    // Windows (7+) SILENTLY uninstalls a low-level hook whose call once
    // exceeds LowLevelHooksTimeout — easy under load (a build on every core,
    // a page fault in a debug binary). There is no notification, so the hook
    // is re-armed on a timer: install the new one first, then drop the old,
    // so there is never a gap in which a key press slips past.
    std::thread::Builder::new()
        .name("screenshot-hook".into())
        .spawn(|| unsafe {
            // The documented form: the module that holds the hook procedure.
            let module = GetModuleHandleW(None).map(|m| HINSTANCE(m.0)).unwrap_or_default();
            let mut hook = match SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_hook), module, 0) {
                Ok(hook) => hook,
                Err(error) => {
                    eprintln!("[screenshot] keyboard hook unavailable: {error}");
                    return;
                }
            };
            eprintln!("[screenshot] keyboard hook armed");
            SetTimer(HWND::default(), 0, REARM_MS, None);
            let mut rearmed = 0u32;

            let mut msg = MSG::default();
            while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
                if msg.message == WM_TIMER {
                    match SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_hook), module, 0) {
                        Ok(fresh) => {
                            let _ = UnhookWindowsHookEx(hook);
                            hook = fresh;
                            rearmed += 1;
                            if rearmed == 1 {
                                eprintln!("[screenshot] keyboard hook re-armed (every {REARM_MS} ms)");
                            }

                        }
                        Err(error) => eprintln!("[screenshot] re-arm failed: {error}"),
                    }
                    continue;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        })
        .expect("spawn screenshot hook");
}
