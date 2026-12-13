//! Output volume and the global microphone mute (Core Audio).

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use windows::Win32::{
    Foundation::BOOL,
    Media::Audio::{
        eCapture, eConsole, eRender, Endpoints::IAudioEndpointVolume, IMMDeviceEnumerator,
        MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
    },
    System::Com::{CoCreateInstance, CLSCTX_ALL},
};

use crate::com::ensure_mta;

fn enumerator() -> windows::core::Result<IMMDeviceEnumerator> {
    ensure_mta();
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
}

fn default_output() -> windows::core::Result<IAudioEndpointVolume> {
    unsafe {
        enumerator()?
            .GetDefaultAudioEndpoint(eRender, eConsole)?
            .Activate(CLSCTX_ALL, None)
    }
}

/// Every active microphone. Muting only the default one would leave apps
/// that picked another device (a headset, a webcam mic) still hearing you.
fn all_microphones() -> windows::core::Result<Vec<IAudioEndpointVolume>> {
    unsafe {
        let devices = enumerator()?.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
        let mut out = Vec::new();
        for i in 0..devices.GetCount()? {
            if let Ok(volume) = devices.Item(i)?.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                out.push(volume);
            }
        }
        Ok(out)
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VolumeState {
    /// 0.0 – 1.0
    pub level: f32,
    pub muted: bool,
}

pub fn volume() -> windows::core::Result<VolumeState> {
    let endpoint = default_output()?;
    unsafe {
        Ok(VolumeState {
            level: endpoint.GetMasterVolumeLevelScalar()?,
            muted: endpoint.GetMute()?.as_bool(),
        })
    }
}

/// True when every active microphone is muted.
pub fn mic_muted() -> windows::core::Result<bool> {
    let mics = all_microphones()?;
    let mut all = !mics.is_empty();
    for mic in &mics {
        all &= unsafe { mic.GetMute()? }.as_bool();
    }
    Ok(all)
}

pub fn set_mic_muted(muted: bool) -> windows::core::Result<()> {
    for mic in all_microphones()? {
        unsafe { mic.SetMute(BOOL::from(muted), std::ptr::null())? };
    }
    Ok(())
}

/// Hotkey handler: flips every microphone and tells the island.
pub fn toggle_mic(app: &AppHandle) {
    let result = mic_muted().and_then(|muted| set_mic_muted(!muted).map(|_| !muted));
    match result {
        Ok(muted) => {
            let _ = app.emit("mic://muted", muted);
        }
        Err(error) => log::warn!("mic toggle failed: {error}"),
    }
}

// ---------------------------------------------------------------- commands

fn err(e: windows::core::Error) -> String {
    e.to_string()
}

#[tauri::command]
pub fn audio_get_volume() -> Result<VolumeState, String> {
    volume().map_err(err)
}

#[tauri::command]
pub fn audio_set_volume(app: AppHandle, level: f32) -> Result<(), String> {
    let endpoint = default_output().map_err(err)?;
    unsafe {
        endpoint
            .SetMasterVolumeLevelScalar(level.clamp(0.0, 1.0), std::ptr::null())
            .map_err(err)?;
    }
    if let Ok(state) = volume() {
        let _ = app.emit("audio://volume", state);
    }
    Ok(())
}

#[tauri::command]
pub fn audio_set_muted(muted: bool) -> Result<(), String> {
    let endpoint = default_output().map_err(err)?;
    unsafe { endpoint.SetMute(BOOL::from(muted), std::ptr::null()).map_err(err) }
}

#[tauri::command]
pub fn mic_get_muted() -> Result<bool, String> {
    mic_muted().map_err(err)
}

#[tauri::command]
pub fn mic_set_muted(app: AppHandle, muted: bool) -> Result<(), String> {
    set_mic_muted(muted).map_err(err)?;
    let _ = app.emit("mic://muted", muted);
    Ok(())
}
