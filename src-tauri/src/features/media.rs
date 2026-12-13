//! Universal now-playing via Windows' Global System Media Transport Controls
//! (the same source as the Windows volume flyout): Spotify, browsers,
//! Apple Music, anything that registers a media session.

use std::{thread, time::Duration};

use base64::{engine::general_purpose::STANDARD, Engine};
use serde::Serialize;
use tauri::{AppHandle, Emitter};
use windows::{
    Media::Control::{
        GlobalSystemMediaTransportControlsSession as Session,
        GlobalSystemMediaTransportControlsSessionManager as SessionManager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as PlaybackStatus,
    },
    Storage::Streams::DataReader,
};

use crate::com::ensure_mta;

/// WinRT TimeSpan ticks (100 ns) per millisecond.
const TICKS_PER_MS: i64 = 10_000;
const POLL: Duration = Duration::from_millis(750);

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NowPlaying {
    pub app_id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub playing: bool,
    pub position_ms: i64,
    pub duration_ms: i64,
    /// `data:` URL, only sent when the track changes.
    pub artwork: Option<String>,
}

fn manager() -> windows::core::Result<SessionManager> {
    ensure_mta();
    SessionManager::RequestAsync()?.get()
}

fn current_session() -> Option<Session> {
    manager().ok()?.GetCurrentSession().ok()
}

fn read_artwork(session: &Session) -> Option<String> {
    let props = session.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
    let stream = props.Thumbnail().ok()?.OpenReadAsync().ok()?.get().ok()?;
    let size = u32::try_from(stream.Size().ok()?).ok()?;
    if size == 0 {
        return None;
    }
    let content_type = stream.ContentType().ok()?.to_string();
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0).ok()?).ok()?;
    reader.LoadAsync(size).ok()?.get().ok()?;
    let mut bytes = vec![0u8; size as usize];
    reader.ReadBytes(&mut bytes).ok()?;
    let mime = if content_type.is_empty() { "image/png" } else { &content_type };
    Some(format!("data:{mime};base64,{}", STANDARD.encode(bytes)))
}

fn snapshot(session: &Session) -> windows::core::Result<NowPlaying> {
    let props = session.TryGetMediaPropertiesAsync()?.get()?;
    let playback = session.GetPlaybackInfo()?;
    let timeline = session.GetTimelineProperties()?;
    Ok(NowPlaying {
        app_id: session.SourceAppUserModelId()?.to_string(),
        title: props.Title()?.to_string(),
        artist: props.Artist()?.to_string(),
        album: props.AlbumTitle()?.to_string(),
        playing: playback.PlaybackStatus()? == PlaybackStatus::Playing,
        position_ms: timeline.Position()?.Duration / TICKS_PER_MS,
        duration_ms: timeline.EndTime()?.Duration / TICKS_PER_MS,
        artwork: None,
    })
}

/// Polls the current session and emits `media://update` on any change
/// (`null` when nothing is playing).
// TODO(perf): switch to the manager's CurrentSessionChanged and the
// session's MediaPropertiesChanged/PlaybackInfoChanged events.
pub fn spawn(app: AppHandle) {
    thread::Builder::new()
        .name("media".into())
        .spawn(move || {
            ensure_mta();
            let mut last: Option<NowPlaying> = None;
            loop {
                let current = current_session().and_then(|session| {
                    let mut now = snapshot(&session).ok()?;
                    let track_changed = last
                        .as_ref()
                        .map_or(true, |l| l.title != now.title || l.app_id != now.app_id);
                    if track_changed {
                        now.artwork = read_artwork(&session);
                    }
                    Some(now)
                });

                let changed = match (&last, &current) {
                    (Some(a), Some(b)) => {
                        a.title != b.title
                            || a.playing != b.playing
                            || a.app_id != b.app_id
                            || (a.position_ms - b.position_ms).abs() > 1500
                    }
                    (None, None) => false,
                    _ => true,
                };
                if changed {
                    let _ = app.emit("media://update", &current);
                }
                last = current;
                thread::sleep(POLL);
            }
        })
        .expect("failed to spawn the media thread");
}

// ---------------------------------------------------------------- commands

#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MediaAction {
    TogglePlay,
    Next,
    Previous,
}

#[tauri::command]
pub async fn media_control(action: MediaAction) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let session = current_session().ok_or("nothing is playing")?;
        let op = match action {
            MediaAction::TogglePlay => session.TryTogglePlayPauseAsync(),
            MediaAction::Next => session.TrySkipNextAsync(),
            MediaAction::Previous => session.TrySkipPreviousAsync(),
        };
        op.and_then(|op| op.get()).map(|_| ()).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn media_seek(position_ms: i64) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let session = current_session().ok_or("nothing is playing")?;
        session
            .TryChangePlaybackPositionAsync(position_ms * TICKS_PER_MS)
            .and_then(|op| op.get())
            .map(|_| ())
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}
