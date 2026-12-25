//! Outputs, volume and where Equalizer APO is attached. Nothing here needs
//! administrator rights, and the registry is only read.
use super::{Attached, Output, System};
use crate::Result;
use std::path::PathBuf;
use windows::core::{HSTRING, PWSTR};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows_registry::LOCAL_MACHINE;

const RENDER: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Render";
const NO_ENHANCEMENTS: &str = "{1da5d803-d492-4edd-8c23-e0c0ffee7f0e},5";
/// Equalizer APO's two effect classes, before and after Windows mixes the sound.
const CLASSES: [&str; 2] = ["{EACD2258-FCAC-4FF4-B36D-419E924A6D79}", "{EC1CC9CE-FAED-4822-828A-82A81A6F018F}"];

pub struct Windows;

/// Equalizer APO attaches by listing itself among the effects of an output.
fn attached(guid: &str) -> Attached {
    let open = |part: &str| LOCAL_MACHINE.open(format!(r"{RENDER}\{guid}\{part}"));
    let Ok(effects) = open("FxProperties") else { return Attached::No };
    let ours = |s: &String| CLASSES.iter().any(|c| s.eq_ignore_ascii_case(c));
    let found = effects.values().is_ok_and(|mut all| {
        all.any(|(name, _)| {
            effects.get_string(&name).is_ok_and(|s| ours(&s)) || effects.get_multi_string(&name).is_ok_and(|m| m.iter().any(ours))
        })
    });
    let off = ["FxProperties", "Properties"].iter().any(|p| open(p).and_then(|k| k.get_u32(NO_ENHANCEMENTS)).is_ok_and(|v| v == 1));
    match (found, off) {
        (false, _) => Attached::No,
        (true, true) => Attached::EnhancementsOff,
        (true, false) => Attached::Yes,
    }
}

fn problem(e: windows::core::Error) -> String {
    format!("Windows audio: {}", e.message())
}

/// Windows hands out strings that the caller frees.
unsafe fn text(p: PWSTR) -> String {
    let s = p.to_string().unwrap_or_default();
    CoTaskMemFree(Some(p.0 as _));
    s
}

fn enumerator() -> windows::core::Result<IMMDeviceEnumerator> {
    unsafe {
        // Harmless when this thread is set up already.
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
    }
}

fn volume(id: &str) -> windows::core::Result<IAudioEndpointVolume> {
    unsafe { enumerator()?.GetDevice(&HSTRING::from(id))?.Activate(CLSCTX_ALL, None) }
}

fn outputs() -> windows::core::Result<Vec<Output>> {
    let all = enumerator()?;
    let mut list = vec![];
    unsafe {
        let default = all.GetDefaultAudioEndpoint(eRender, eConsole).and_then(|d| d.GetId()).map(|p| text(p)).unwrap_or_default();
        let devices = all.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        for i in 0..devices.GetCount()? {
            let device = devices.Item(i)?;
            let id = text(device.GetId()?);
            let name = device.OpenPropertyStore(STGM_READ).and_then(|s| s.GetValue(&PKEY_Device_FriendlyName)).map(|v| v.to_string());
            let level = device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None);
            list.push(Output {
                name: name.ok().filter(|n| !n.is_empty()).unwrap_or_else(|| "Unnamed output".into()),
                default: id == default,
                attached: attached(id.rfind('{').map(|i| &id[i..]).unwrap_or_default()),
                volume: level.as_ref().ok().and_then(|l| l.GetMasterVolumeLevelScalar().ok()).map(|v| (v * 100.0).round()),
                muted: level.is_ok_and(|l| l.GetMute().is_ok_and(|m| m.as_bool())),
                id,
            });
        }
    }
    list.sort_by_key(|o| (!o.default, o.name.to_lowercase()));
    Ok(list)
}

impl System for Windows {
    fn config_folder(&self) -> Option<PathBuf> {
        let key = LOCAL_MACHINE.open(r"SOFTWARE\EqualizerAPO").ok()?;
        let folder = key.get_string("ConfigPath").map(PathBuf::from);
        folder.or_else(|_| key.get_string("InstallPath").map(|p| PathBuf::from(p).join("config"))).ok().filter(|f| f.is_dir())
    }

    fn outputs(&self) -> Result<Vec<Output>> {
        outputs().map_err(problem)
    }

    fn usb(&self) -> Vec<String> {
        crate::hid::plugged_in()
    }

    fn set_volume(&self, id: &str, percent: f32) -> Result<()> {
        unsafe { volume(id).and_then(|v| v.SetMasterVolumeLevelScalar(percent / 100.0, std::ptr::null())) }.map_err(problem)
    }

    fn set_muted(&self, id: &str, muted: bool) -> Result<()> {
        unsafe { volume(id).and_then(|v| v.SetMute(muted, std::ptr::null())) }.map_err(problem)
    }
}
