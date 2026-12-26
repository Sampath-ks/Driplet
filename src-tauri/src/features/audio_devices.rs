//! Audio outputs: live volume sync and switching the default output.
//!
//! * Volume: an `IAudioEndpointVolumeCallback` on the default output reports
//!   every change (keyboard volume keys, the Windows flyout, other apps), so
//!   the UI never polls. It follows the default device when that changes.
//! * Outputs: listed with Core Audio (documented). Switching the default
//!   output uses `IPolicyConfig`, an UNDOCUMENTED interface: Windows has no
//!   public API for it. It has been stable since Windows 7 and is what every
//!   output switcher uses, but an update could break it; a failure is
//!   reported to the user, never hidden.

use std::{
    ffi::c_void,
    sync::mpsc::{self, Sender},
    thread,
};

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use windows::{
    core::{implement, interface, IUnknown, IUnknown_Vtbl, GUID, HRESULT, PCWSTR, PWSTR},
    Win32::{
        Devices::FunctionDiscovery::PKEY_Device_FriendlyName,
        Media::Audio::{
            eCommunications, eConsole, eMultimedia, eRender, EDataFlow, ERole,
            Endpoints::{IAudioEndpointVolume, IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Impl},
            IMMDevice, IMMDeviceEnumerator, IMMNotificationClient, IMMNotificationClient_Impl, MMDeviceEnumerator,
            AUDIO_VOLUME_NOTIFICATION_DATA, DEVICE_STATE, DEVICE_STATE_ACTIVE,
        },
        System::Com::{
            CoCreateInstance, CoTaskMemFree, StructuredStorage::PropVariantToStringAlloc, CLSCTX_ALL, STGM_READ,
        },
        UI::Shell::PropertiesSystem::PROPERTYKEY,
    },
};

use super::audio::VolumeState;
use crate::com::ensure_mta;

/// `PKEY_AudioEndpoint_FormFactor`.
const PKEY_FORM_FACTOR: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x1da5d803_d492_4edd_8c23_e0c0ffee7f0e),
    pid: 0,
};

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioOutput {
    pub id: String,
    pub name: String,
    /// speakers | headphones | headset | hdmi | digital | other
    pub kind: &'static str,
    pub is_default: bool,
}

fn enumerator() -> windows::core::Result<IMMDeviceEnumerator> {
    ensure_mta();
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
}

unsafe fn device_id(device: &IMMDevice) -> Option<String> {
    let raw: PWSTR = device.GetId().ok()?;
    let id = raw.to_string().ok();
    CoTaskMemFree(Some(raw.0 as *const c_void));
    id
}

fn form_factor(code: u32) -> &'static str {
    match code {
        1 => "speakers",
        3 => "headphones",
        5 | 6 => "headset",
        9 => "hdmi",
        8 | 7 => "digital",
        _ => "other",
    }
}

/// Active output devices, the default one flagged.
pub fn outputs() -> windows::core::Result<Vec<AudioOutput>> {
    unsafe {
        let enumerator = enumerator()?;
        let default = enumerator
            .GetDefaultAudioEndpoint(eRender, eConsole)
            .ok()
            .and_then(|d| device_id(&d));
        let devices = enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        let mut out = Vec::new();
        for i in 0..devices.GetCount()? {
            let device = devices.Item(i)?;
            let Some(id) = device_id(&device) else { continue };
            let store = device.OpenPropertyStore(STGM_READ)?;
            let name = store
                .GetValue(&PKEY_Device_FriendlyName)
                .ok()
                .and_then(|v| {
                    let text = PropVariantToStringAlloc(&v).ok()?;
                    let s = text.to_string().ok();
                    CoTaskMemFree(Some(text.0 as *const c_void));
                    s
                })
                .unwrap_or_else(|| "Audio device".into());
            let kind = store
                .GetValue(&PKEY_FORM_FACTOR)
                .ok()
                .and_then(|v| u32::try_from(&v).ok())
                .map_or("other", form_factor);
            out.push(AudioOutput { is_default: default.as_deref() == Some(id.as_str()), id, name, kind });
        }
        Ok(out)
    }
}

// --------------------------------------------- IPolicyConfig (undocumented)

/// `IPolicyConfig` (Windows 7+). Only `SetDefaultEndpoint` is called; the
/// other slots exist to keep the vtable layout and are never used.
#[allow(non_snake_case)]
mod policy {
    use super::*;

    #[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
    pub unsafe trait IPolicyConfig: IUnknown {
        fn GetMixFormat(&self, a: PCWSTR, b: *mut *mut c_void) -> HRESULT;
        fn GetDeviceFormat(&self, a: PCWSTR, b: i32, c: *mut *mut c_void) -> HRESULT;
        fn ResetDeviceFormat(&self, a: PCWSTR) -> HRESULT;
        fn SetDeviceFormat(&self, a: PCWSTR, b: *mut c_void, c: *mut c_void) -> HRESULT;
        fn GetProcessingPeriod(&self, a: PCWSTR, b: i32, c: *mut i64, d: *mut i64) -> HRESULT;
        fn SetProcessingPeriod(&self, a: PCWSTR, b: *mut i64) -> HRESULT;
        fn GetShareMode(&self, a: PCWSTR, b: *mut c_void) -> HRESULT;
        fn SetShareMode(&self, a: PCWSTR, b: *mut c_void) -> HRESULT;
        fn GetPropertyValue(&self, a: PCWSTR, b: *const PROPERTYKEY, c: *mut c_void) -> HRESULT;
        fn SetPropertyValue(&self, a: PCWSTR, b: *const PROPERTYKEY, c: *mut c_void) -> HRESULT;
        fn SetDefaultEndpoint(&self, id: PCWSTR, role: ERole) -> HRESULT;
        fn SetEndpointVisibility(&self, a: PCWSTR, b: i32) -> HRESULT;
    }

    pub unsafe fn set_default(policy: &IPolicyConfig, id: PCWSTR, role: ERole) -> HRESULT {
        policy.SetDefaultEndpoint(id, role)
    }
}
use policy::IPolicyConfig;

const CLSID_POLICY_CONFIG_CLIENT: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

/// Makes an output the default for every role (media, system, calls).
pub fn set_default_output(id: &str) -> Result<(), String> {
    ensure_mta();
    let wide: Vec<u16> = id.encode_utf16().chain(Some(0)).collect();
    unsafe {
        let config: IPolicyConfig = CoCreateInstance(&CLSID_POLICY_CONFIG_CLIENT, None, CLSCTX_ALL)
            .map_err(|e| format!("output switching is unavailable on this Windows build ({e})"))?;
        for role in [eConsole, eMultimedia, eCommunications] {
            policy::set_default(&config, PCWSTR(wide.as_ptr()), role).ok().map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

// ------------------------------------------------------------- live events

enum Signal {
    /// The default output changed (or appeared): watch the new one.
    Rewatch,
    /// Devices came or went: send the list again.
    Devices,
}

#[implement(IAudioEndpointVolumeCallback)]
struct VolumeWatcher {
    app: AppHandle,
}

impl IAudioEndpointVolumeCallback_Impl for VolumeWatcher_Impl {
    fn OnNotify(&self, data: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> windows::core::Result<()> {
        if let Some(data) = unsafe { data.as_ref() } {
            let state = VolumeState { level: data.fMasterVolume, muted: data.bMuted.as_bool() };
            let _ = self.app.emit("audio://volume", state);
        }
        Ok(())
    }
}

#[implement(IMMNotificationClient)]
struct DeviceWatcher {
    tx: Sender<Signal>,
}

impl IMMNotificationClient_Impl for DeviceWatcher_Impl {
    fn OnDeviceStateChanged(&self, _id: &PCWSTR, _state: DEVICE_STATE) -> windows::core::Result<()> {
        let _ = self.tx.send(Signal::Devices);
        Ok(())
    }
    fn OnDeviceAdded(&self, _id: &PCWSTR) -> windows::core::Result<()> {
        let _ = self.tx.send(Signal::Devices);
        Ok(())
    }
    fn OnDeviceRemoved(&self, _id: &PCWSTR) -> windows::core::Result<()> {
        let _ = self.tx.send(Signal::Devices);
        Ok(())
    }
    fn OnDefaultDeviceChanged(&self, flow: EDataFlow, role: ERole, _id: &PCWSTR) -> windows::core::Result<()> {
        if flow == eRender && role == eConsole {
            let _ = self.tx.send(Signal::Rewatch);
        }
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _id: &PCWSTR, _key: &PROPERTYKEY) -> windows::core::Result<()> {
        Ok(())
    }
}

/// Watches volume and devices for the life of the app. Registration and
/// re-registration happen on this thread only: Core Audio forbids doing it
/// from inside its own callbacks.
pub fn spawn(app: AppHandle) {
    thread::Builder::new()
        .name("audio-watch".into())
        .spawn(move || {
            let Ok(enumerator) = enumerator() else {
                log::warn!("audio watch unavailable");
                return;
            };
            let (tx, rx) = mpsc::channel();
            let client: IMMNotificationClient = DeviceWatcher { tx: tx.clone() }.into();
            if let Err(error) = unsafe { enumerator.RegisterEndpointNotificationCallback(&client) } {
                log::warn!("audio device events unavailable: {error}");
            }
            let callback: IAudioEndpointVolumeCallback = VolumeWatcher { app: app.clone() }.into();
            let mut watched: Option<IAudioEndpointVolume> = None;
            let _ = tx.send(Signal::Rewatch);

            for signal in rx {
                if let Signal::Rewatch = signal {
                    if let Some(old) = watched.take() {
                        let _ = unsafe { old.UnregisterControlChangeNotify(&callback) };
                    }
                    let endpoint: Option<IAudioEndpointVolume> = unsafe {
                        enumerator
                            .GetDefaultAudioEndpoint(eRender, eConsole)
                            .and_then(|d| d.Activate(CLSCTX_ALL, None))
                            .ok()
                    };
                    if let Some(endpoint) = endpoint {
                        if unsafe { endpoint.RegisterControlChangeNotify(&callback) }.is_ok() {
                            watched = Some(endpoint);
                        }
                    }
                    if let Ok(state) = super::audio::volume() {
                        let _ = app.emit("audio://volume-sync", state);
                    }
                }
                if let Ok(list) = outputs() {
                    crate::tray::sync_outputs(&app, &list);
                    let _ = app.emit("audio://outputs", list);
                }
            }
            // Keep the registration alive with the thread.
            drop(client);
        })
        .expect("spawn audio watcher");
}

// ---------------------------------------------------------------- commands

#[tauri::command]
pub fn audio_outputs() -> Result<Vec<AudioOutput>, String> {
    outputs().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn audio_set_output(id: String) -> Result<(), String> {
    set_default_output(&id)
}
