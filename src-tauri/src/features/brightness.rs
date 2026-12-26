//! Display brightness that really changes the screen.
//!
//! * Built-in panels (laptops): WMI `root\WMI` — `WmiMonitorBrightness` to
//!   read, `WmiMonitorBrightnessMethods.WmiSetBrightness` to write, and the
//!   `WmiMonitorBrightnessEvent` notification for brightness keys and the
//!   Windows slider (no polling).
//! * External monitors: DDC/CI (`dxva2` monitor configuration), when the
//!   monitor supports it. Many do not, or have it switched off in their OSD.
//! * Neither: `supported: false`, and the UI shows an unavailable state
//!   instead of a slider that does nothing.

use std::thread;

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use windows::{
    core::{w, BSTR, PCWSTR, VARIANT},
    Win32::{
        Devices::Display::{
            DestroyPhysicalMonitors, GetMonitorBrightness, GetNumberOfPhysicalMonitorsFromHMONITOR,
            GetPhysicalMonitorsFromHMONITOR, SetMonitorBrightness, PHYSICAL_MONITOR,
        },
        Foundation::{BOOL, LPARAM, RECT, TRUE},
        Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR},
        System::{
            Com::{
                CoCreateInstance, CoSetProxyBlanket, CLSCTX_INPROC_SERVER, EOAC_NONE, RPC_C_AUTHN_LEVEL_CALL,
                RPC_C_IMP_LEVEL_IMPERSONATE,
            },
            Wmi::{
                IEnumWbemClassObject, IWbemClassObject, IWbemLocator, IWbemServices, WbemLocator,
                WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY, WBEM_INFINITE,
            },
        },
    },
};

use crate::com::ensure_mta;

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Brightness {
    pub supported: bool,
    /// 0.0 – 1.0
    pub level: f32,
    /// "internal" (WMI), "external" (DDC/CI) or "none".
    pub source: &'static str,
}

const UNSUPPORTED: Brightness = Brightness { supported: false, level: 0.0, source: "none" };

// ---------------------------------------------------------------- WMI

fn wmi() -> windows::core::Result<IWbemServices> {
    ensure_mta();
    unsafe {
        let locator: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)?;
        let services =
            locator.ConnectServer(&BSTR::from(r"ROOT\WMI"), &BSTR::new(), &BSTR::new(), &BSTR::new(), 0, &BSTR::new(), None)?;
        CoSetProxyBlanket(
            &services,
            10, // RPC_C_AUTHN_WINNT
            0,  // RPC_C_AUTHZ_NONE
            PCWSTR::null(),
            RPC_C_AUTHN_LEVEL_CALL,
            RPC_C_IMP_LEVEL_IMPERSONATE,
            None,
            EOAC_NONE,
        )?;
        Ok(services)
    }
}

fn query(services: &IWbemServices, wql: &str) -> windows::core::Result<IEnumWbemClassObject> {
    unsafe {
        services.ExecQuery(
            &BSTR::from("WQL"),
            &BSTR::from(wql),
            WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
            None,
        )
    }
}

fn next(rows: &IEnumWbemClassObject) -> Option<IWbemClassObject> {
    let mut row = [None];
    let mut count = 0u32;
    unsafe {
        let _ = rows.Next(WBEM_INFINITE, &mut row, &mut count);
    }
    if count == 0 {
        None
    } else {
        row[0].take()
    }
}

fn get(object: &IWbemClassObject, name: PCWSTR) -> Option<VARIANT> {
    let mut value = VARIANT::default();
    unsafe { object.Get(name, 0, &mut value, None, None).ok()? };
    Some(value)
}

/// WMI hands `uint8` back as VT_UI1; the u32 conversion (VariantToUInt32)
/// widens it, and the i32 one covers providers that send VT_I4.
fn variant_u32(value: &VARIANT) -> Option<u32> {
    u32::try_from(value).ok().or_else(|| i32::try_from(value).ok().map(|v| v as u32))
}

fn internal_get(services: &IWbemServices) -> Option<f32> {
    let rows = query(services, "SELECT CurrentBrightness FROM WmiMonitorBrightness WHERE Active=TRUE").ok()?;
    let row = next(&rows)?;
    let value = variant_u32(&get(&row, w!("CurrentBrightness"))?)?;
    Some(value.min(100) as f32 / 100.0)
}

fn internal_set(services: &IWbemServices, level: f32) -> windows::core::Result<()> {
    unsafe {
        let rows = query(services, "SELECT * FROM WmiMonitorBrightnessMethods WHERE Active=TRUE")?;
        let instance = next(&rows).ok_or_else(|| windows::core::Error::from(windows::Win32::Foundation::E_FAIL))?;
        let path = get(&instance, w!("__PATH"))
            .and_then(|v| BSTR::try_from(&v).ok())
            .ok_or_else(|| windows::core::Error::from(windows::Win32::Foundation::E_FAIL))?;

        let mut class = None;
        services.GetObject(&BSTR::from("WmiMonitorBrightnessMethods"), Default::default(), None, Some(&mut class), None)?;
        let class: IWbemClassObject = class.ok_or_else(|| windows::core::Error::from(windows::Win32::Foundation::E_FAIL))?;
        let mut signature = None;
        class.GetMethod(w!("WmiSetBrightness"), 0, &mut signature, std::ptr::null_mut())?;
        let signature = signature.ok_or_else(|| windows::core::Error::from(windows::Win32::Foundation::E_FAIL))?;
        let args = signature.SpawnInstance(0)?;
        // WMI wants CIM uint32 as VT_I4 (VT_UI4 is a type mismatch) and uint8 as VT_UI1.
        args.Put(w!("Timeout"), 0, &VARIANT::from(0i32), 0)?;
        args.Put(w!("Brightness"), 0, &VARIANT::from((level.clamp(0.0, 1.0) * 100.0).round() as u8), 0)?;
        services.ExecMethod(&path, &BSTR::from("WmiSetBrightness"), Default::default(), None, &args, None, None)?;
    }
    Ok(())
}

// ------------------------------------------------------------- DDC/CI

unsafe extern "system" fn collect_monitor(monitor: HMONITOR, _: HDC, _: *mut RECT, out: LPARAM) -> BOOL {
    (*(out.0 as *mut Vec<HMONITOR>)).push(monitor);
    TRUE
}

/// Runs `f` on every physical monitor that answers DDC/CI brightness.
fn with_ddc_monitors<T>(mut f: impl FnMut(&PHYSICAL_MONITOR, u32, u32, u32) -> Option<T>) -> Option<T> {
    let mut monitors: Vec<HMONITOR> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(collect_monitor), LPARAM(&mut monitors as *mut _ as isize));
        for monitor in monitors {
            let mut count = 0u32;
            if GetNumberOfPhysicalMonitorsFromHMONITOR(monitor, &mut count).is_err() || count == 0 {
                continue;
            }
            let mut physical = vec![PHYSICAL_MONITOR::default(); count as usize];
            if GetPhysicalMonitorsFromHMONITOR(monitor, &mut physical).is_err() {
                continue;
            }
            let mut result = None;
            for p in &physical {
                let (mut min, mut cur, mut max) = (0u32, 0u32, 0u32);
                if result.is_none() && GetMonitorBrightness(p.hPhysicalMonitor, &mut min, &mut cur, &mut max) != 0 && max > min {
                    result = f(p, min, cur, max);
                }
            }
            let _ = DestroyPhysicalMonitors(&physical);
            if result.is_some() {
                return result;
            }
        }
    }
    None
}

fn external_get() -> Option<f32> {
    with_ddc_monitors(|_, min, cur, max| Some((cur - min) as f32 / (max - min) as f32))
}

fn external_set(level: f32) -> bool {
    with_ddc_monitors(|p, min, _, max| {
        let value = min + ((max - min) as f32 * level.clamp(0.0, 1.0)).round() as u32;
        (unsafe { SetMonitorBrightness(p.hPhysicalMonitor, value) } != 0).then_some(())
    })
    .is_some()
}

// ------------------------------------------------------------- public

pub fn read() -> Brightness {
    if let Some(level) = wmi().ok().and_then(|s| internal_get(&s)) {
        return Brightness { supported: true, level, source: "internal" };
    }
    match external_get() {
        Some(level) => Brightness { supported: true, level, source: "external" },
        None => UNSUPPORTED,
    }
}

pub fn write(level: f32) -> Result<Brightness, String> {
    if let Ok(services) = wmi() {
        if internal_get(&services).is_some() {
            internal_set(&services, level).map_err(|e| e.to_string())?;
            return Ok(Brightness { supported: true, level, source: "internal" });
        }
    }
    if external_set(level) {
        return Ok(Brightness { supported: true, level, source: "external" });
    }
    Err("this display does not let apps change its brightness".into())
}

/// Brightness keys and the Windows slider raise a WMI event; forward it.
pub fn spawn(app: AppHandle) {
    thread::Builder::new()
        .name("brightness-watch".into())
        .spawn(move || {
            let Ok(services) = wmi() else { return };
            let events = unsafe {
                services.ExecNotificationQuery(
                    &BSTR::from("WQL"),
                    &BSTR::from("SELECT * FROM WmiMonitorBrightnessEvent"),
                    WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
                    None,
                )
            };
            let Ok(events) = events else {
                // No built-in panel: nothing to watch.
                return;
            };
            while let Some(event) = next(&events) {
                if let Some(value) = get(&event, w!("Brightness")).as_ref().and_then(variant_u32) {
                    let state = Brightness { supported: true, level: value.min(100) as f32 / 100.0, source: "internal" };
                    let _ = app.emit("display://brightness", state);
                }
            }
        })
        .expect("spawn brightness watcher");
}

// ---------------------------------------------------------------- commands

#[tauri::command]
pub async fn brightness_get() -> Brightness {
    read()
}

#[tauri::command]
pub async fn brightness_set(level: f32) -> Result<Brightness, String> {
    write(level)
}
