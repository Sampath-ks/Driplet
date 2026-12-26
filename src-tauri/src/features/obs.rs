//! OBS Studio: connection, recording and streaming state, record toggle.
//!
//! Talks obs-websocket v5 (built into OBS 28+) on `ws://127.0.0.1:4455`.
//! The status the UI shows is what was actually observed:
//! * `not-running`    no OBS process;
//! * `server-off`     OBS runs but its WebSocket server is off
//!                    (OBS → Tools → WebSocket Server Settings);
//! * `needs-password` the server asks for a password Driplet does not have;
//! * `auth-failed`    the saved password was rejected;
//! * `connected`      live recording / streaming state from OBS events.
//!
//! The password is stored encrypted with Windows DPAPI (only this Windows
//! account can decrypt it) in `%APPDATA%\Driplet\obs.bin`.

use std::{
    fs,
    io::ErrorKind,
    net::{SocketAddr, TcpStream},
    sync::{
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
        Mutex,
    },
    thread,
    time::Duration,
};

use base64::{engine::general_purpose::STANDARD, Engine};
use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter, Manager, State};
use tungstenite::{protocol::frame::coding::CloseCode, Message, WebSocket};
use windows::Win32::{
    Foundation::{LocalFree, HLOCAL},
    Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPT_INTEGER_BLOB},
};

use crate::settings::data_dir;

const ADDRESS: &str = "127.0.0.1:4455";
const RETRY: Duration = Duration::from_secs(4);
/// obs-websocket event subscription bit for output (record/stream) events.
const SUBSCRIBE_OUTPUTS: u32 = 1 << 6;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObsStatus {
    pub state: &'static str,
    pub recording: bool,
    pub recording_paused: bool,
    /// Unix ms when the current recording started.
    pub recording_since: Option<i64>,
    pub streaming: bool,
    pub streaming_since: Option<i64>,
}

enum Command {
    ToggleRecord,
    /// The password changed: drop the connection and try again now.
    Reconnect,
}

pub struct Obs {
    status: Mutex<ObsStatus>,
    tx: Mutex<Option<Sender<Command>>>,
}

impl Default for Obs {
    fn default() -> Self {
        Obs { status: Mutex::new(ObsStatus { state: "not-running", ..Default::default() }), tx: Mutex::new(None) }
    }
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn update(app: &AppHandle, f: impl FnOnce(&mut ObsStatus)) {
    let obs = app.state::<Obs>();
    let next = {
        let mut status = obs.status.lock().unwrap();
        let before = status.clone();
        f(&mut status);
        if *status == before {
            return;
        }
        status.clone()
    };
    crate::tray::sync_obs(app, &next);
    let _ = app.emit("obs://status", next);
}

fn set_offline(app: &AppHandle, state: &'static str) {
    update(app, |s| *s = ObsStatus { state, ..Default::default() });
}

fn obs_running() -> bool {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};
    let mut system = System::new();
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    system.processes().values().any(|p| {
        let name = p.name().to_string_lossy().to_ascii_lowercase();
        name == "obs64.exe" || name == "obs32.exe" || name == "obs.exe"
    })
}

// ---------------------------------------------------------------- password

fn password_path() -> std::path::PathBuf {
    data_dir().join("obs.bin")
}

fn protect(plain: &[u8], encrypt: bool) -> Option<Vec<u8>> {
    unsafe {
        let input = CRYPT_INTEGER_BLOB { cbData: plain.len() as u32, pbData: plain.as_ptr() as *mut u8 };
        let mut output = CRYPT_INTEGER_BLOB::default();
        let ok = if encrypt {
            CryptProtectData(&input, None, None, None, None, 0, &mut output)
        } else {
            CryptUnprotectData(&input, None, None, None, None, 0, &mut output)
        };
        ok.ok()?;
        let bytes = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        let _ = LocalFree(HLOCAL(output.pbData as *mut _));
        Some(bytes)
    }
}

fn load_password() -> Option<String> {
    let sealed = fs::read(password_path()).ok()?;
    String::from_utf8(protect(&sealed, false)?).ok()
}

fn save_password(password: &str) -> Result<(), String> {
    if password.is_empty() {
        let _ = fs::remove_file(password_path());
        return Ok(());
    }
    let sealed = protect(password.as_bytes(), true).ok_or("could not encrypt the password")?;
    fs::create_dir_all(data_dir()).map_err(|e| e.to_string())?;
    fs::write(password_path(), sealed).map_err(|e| e.to_string())
}

/// obs-websocket v5 auth: base64(sha256(base64(sha256(password + salt)) + challenge)).
fn auth_string(password: &str, salt: &str, challenge: &str) -> String {
    let secret = STANDARD.encode(Sha256::digest(format!("{password}{salt}")));
    STANDARD.encode(Sha256::digest(format!("{secret}{challenge}")))
}

// -------------------------------------------------------------- connection

type Socket = WebSocket<TcpStream>;

fn read_json(socket: &mut Socket) -> Result<Option<Value>, tungstenite::Error> {
    match socket.read() {
        Ok(Message::Text(text)) => Ok(serde_json::from_str(&text).ok()),
        Ok(_) => Ok(None),
        Err(tungstenite::Error::Io(e)) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => Ok(None),
        Err(e) => Err(e),
    }
}

fn send(socket: &mut Socket, op: u8, d: Value) -> Result<(), tungstenite::Error> {
    socket.send(Message::Text(json!({ "op": op, "d": d }).to_string()))
}

fn request(socket: &mut Socket, kind: &str) -> Result<(), tungstenite::Error> {
    send(socket, 6, json!({ "requestType": kind, "requestId": kind }))
}

fn apply_output(app: &AppHandle, record: bool, data: &Value) {
    let active = data["outputActive"].as_bool().unwrap_or(false);
    let paused = data["outputPaused"].as_bool().unwrap_or(false)
        || data["outputState"].as_str() == Some("OBS_WEBSOCKET_OUTPUT_PAUSED");
    let since = data["outputDuration"].as_i64().map(|d| now_ms() - d);
    update(app, |s| {
        if record {
            if active && !s.recording {
                s.recording_since = since.or(Some(now_ms()));
            }
            s.recording = active;
            s.recording_paused = active && paused;
            if !active {
                s.recording_since = None;
            }
        } else {
            if active && !s.streaming {
                s.streaming_since = since.or(Some(now_ms()));
            }
            s.streaming = active;
            if !active {
                s.streaming_since = None;
            }
        }
    });
}

/// One connection, from TCP connect to disconnect. Returns early on a
/// `Reconnect` command.
fn session(app: &AppHandle, rx: &Receiver<Command>) {
    let address: SocketAddr = ADDRESS.parse().expect("valid address");
    let Ok(stream) = TcpStream::connect_timeout(&address, Duration::from_millis(300)) else {
        set_offline(app, if obs_running() { "server-off" } else { "not-running" });
        return;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let Ok((mut socket, _)) = tungstenite::client::client("ws://127.0.0.1:4455", stream) else {
        set_offline(app, "server-off");
        return;
    };

    // Hello → Identify → Identified.
    let hello = match read_json(&mut socket) {
        Ok(Some(v)) if v["op"] == 0 => v,
        _ => return set_offline(app, "server-off"),
    };
    let mut identify = json!({ "rpcVersion": 1, "eventSubscriptions": SUBSCRIBE_OUTPUTS });
    if let Some(auth) = hello["d"].get("authentication") {
        let Some(password) = load_password() else {
            let _ = socket.close(None);
            return set_offline(app, "needs-password");
        };
        identify["authentication"] =
            json!(auth_string(&password, auth["salt"].as_str().unwrap_or(""), auth["challenge"].as_str().unwrap_or("")));
    }
    if send(&mut socket, 1, identify).is_err() {
        return set_offline(app, "server-off");
    }
    match socket.read() {
        Ok(Message::Text(text)) if serde_json::from_str::<Value>(&text).is_ok_and(|v| v["op"] == 2) => {}
        Ok(Message::Close(Some(frame))) if frame.code == CloseCode::Library(4009) => {
            return set_offline(app, "auth-failed");
        }
        _ => return set_offline(app, "server-off"),
    }

    update(app, |s| s.state = "connected");
    let _ = socket.get_ref().set_read_timeout(Some(Duration::from_millis(200)));
    if request(&mut socket, "GetRecordStatus").is_err() || request(&mut socket, "GetStreamStatus").is_err() {
        return set_offline(app, "server-off");
    }

    loop {
        match read_json(&mut socket) {
            Ok(Some(message)) => {
                let d = &message["d"];
                match message["op"].as_u64() {
                    // Event
                    Some(5) => match d["eventType"].as_str() {
                        Some("RecordStateChanged") => apply_output(app, true, &d["eventData"]),
                        Some("StreamStateChanged") => apply_output(app, false, &d["eventData"]),
                        _ => {}
                    },
                    // Request response
                    Some(7) => match d["requestType"].as_str() {
                        Some("GetRecordStatus") => apply_output(app, true, &d["responseData"]),
                        Some("GetStreamStatus") => apply_output(app, false, &d["responseData"]),
                        Some("ToggleRecord") => {
                            let _ = request(&mut socket, "GetRecordStatus");
                        }
                        _ => {}
                    },
                    _ => {}
                }
            }
            Ok(None) => {}
            Err(_) => break, // OBS closed or the server was switched off
        }
        match rx.try_recv() {
            Ok(Command::ToggleRecord) => {
                let _ = request(&mut socket, "ToggleRecord");
            }
            Ok(Command::Reconnect) => {
                let _ = socket.close(None);
                return;
            }
            Err(_) => {}
        }
    }
    set_offline(app, if obs_running() { "server-off" } else { "not-running" });
}

pub fn spawn(app: AppHandle) {
    let (tx, rx) = mpsc::channel();
    *app.state::<Obs>().tx.lock().unwrap() = Some(tx);
    thread::Builder::new()
        .name("obs".into())
        .spawn(move || loop {
            session(&app, &rx);
            // Wait before retrying; a password change retries at once.
            match rx.recv_timeout(RETRY) {
                Ok(Command::Reconnect) | Err(RecvTimeoutError::Timeout) => {}
                Ok(Command::ToggleRecord) => {} // not connected: nothing to toggle
                Err(RecvTimeoutError::Disconnected) => break,
            }
        })
        .expect("spawn obs");
}

fn command(app: &AppHandle, command: Command) -> Result<(), String> {
    match app.state::<Obs>().tx.lock().unwrap().as_ref() {
        Some(tx) => tx.send(command).map_err(|e| e.to_string()),
        None => Err("OBS support is not running".into()),
    }
}

/// For the tray: start or stop recording.
pub fn toggle_record(app: &AppHandle) -> Result<(), String> {
    if app.state::<Obs>().status.lock().unwrap().state != "connected" {
        return Err("OBS is not connected".into());
    }
    command(app, Command::ToggleRecord)
}

#[tauri::command]
pub fn obs_status(obs: State<'_, Obs>) -> ObsStatus {
    obs.status.lock().unwrap().clone()
}

#[tauri::command]
pub fn obs_toggle_record(app: AppHandle) -> Result<(), String> {
    toggle_record(&app)
}

/// Saves (or, when empty, forgets) the OBS WebSocket password and reconnects.
#[tauri::command]
pub fn obs_set_password(app: AppHandle, password: String) -> Result<(), String> {
    save_password(&password)?;
    command(&app, Command::Reconnect)
}

#[tauri::command]
pub fn obs_has_password() -> bool {
    password_path().exists()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Worked example from the obs-websocket v5 protocol documentation.
    #[test]
    fn auth_matches_protocol_example() {
        let auth = auth_string(
            "supersecretpassword",
            "lM1GncleQOaCu9lT1yeUZhFYnqhsLLP1G5lAGo3ixaI=",
            "+IxH4CnCiqpX1rM9scsNynZzbOe4KhDeYcTNS3PDaeY=",
        );
        assert_eq!(auth, "1Ct943GAT+6YQUUX47Ia/ncufilbe6+oD6lY+5kaCu4=");
    }
}
