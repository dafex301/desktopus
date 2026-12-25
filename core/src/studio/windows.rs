//! DirectShow's standard camera settings and Core Audio's input level.
//! Opening a camera here does not start a picture, so its light stays off.
use super::camera::{Camera, Control};
use super::microphone::{Level, Microphone};
use super::{Device, Kind};
use crate::Result;
use std::sync::Mutex;
use windows::core::{w, Interface, BSTR, HSTRING, PCWSTR};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::E_ACCESSDENIED;
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioMeterInformation};
use windows::Win32::Media::Audio::{eCapture, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, DEVICE_STATE_ACTIVE};
use windows::Win32::Media::DirectShow::{IAMCameraControl, IAMVideoProcAmp, IBaseFilter, ICreateDevEnum};
use windows::Win32::Media::MediaFoundation::{CLSID_SystemDeviceEnum, CLSID_VideoInputDeviceCategory};
use windows::Win32::System::Com::StructuredStorage::IPropertyBag;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, IMoniker, CLSCTX_ALL, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, STGM_READ};
use windows::Win32::System::Variant::VARIANT;

struct Com(bool);

impl Com {
    fn start() -> Com {
        // It fails when this thread already uses COM in another way, which is fine.
        Com(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok())
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() }
        }
    }
}

fn text(e: windows::core::Error) -> String {
    if e.code() == E_ACCESSDENIED {
        "Windows does not allow access. Check Settings > Privacy & security > Camera or Microphone.".into()
    } else {
        format!("Windows reported: {}", e.message())
    }
}

/// Friendly name, device path and handle of each real camera.
fn cameras() -> windows::core::Result<Vec<(String, String, IMoniker)>> {
    let mut out = vec![];
    unsafe {
        let all: ICreateDevEnum = CoCreateInstance(&CLSID_SystemDeviceEnum, None, CLSCTX_INPROC_SERVER)?;
        let mut list = None;
        all.CreateClassEnumerator(&CLSID_VideoInputDeviceCategory, &mut list, 0)?;
        // Windows gives no list at all when there is no camera.
        let Some(list) = list else { return Ok(out) };
        loop {
            let mut one = [None];
            if list.Next(&mut one, None).is_err() {
                break;
            }
            let [Some(camera)] = one else { break };
            let bag: IPropertyBag = camera.BindToStorage(None, None)?;
            let read = |name: PCWSTR| {
                let mut value = VARIANT::default();
                bag.Read(name, &mut value, None).ok()?;
                BSTR::try_from(&value).ok().map(|s| s.to_string())
            };
            // Virtual cameras, such as the one from OBS, have no device path.
            if let (Some(name), Some(path)) = (read(w!("FriendlyName")), read(w!("DevicePath"))) {
                out.push((name, path, camera));
            }
        }
    }
    Ok(out)
}

/// Friendly name and id of each microphone that is plugged in and enabled.
fn microphones() -> windows::core::Result<Vec<(String, String)>> {
    let mut out = vec![];
    unsafe {
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let list = all.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
        for i in 0..list.GetCount()? {
            let device = list.Item(i)?;
            let id = device.GetId()?;
            let path = id.to_string().unwrap_or_default();
            windows::Win32::System::Com::CoTaskMemFree(Some(id.0 as _));
            let name = device.OpenPropertyStore(STGM_READ)?.GetValue(&PKEY_Device_FriendlyName)?.to_string();
            out.push((name, path));
        }
    }
    Ok(out)
}

pub fn devices() -> Result<Vec<Device>> {
    let _com = Com::start();
    let mut out: Vec<Device> = cameras().map_err(text)?.into_iter().map(|(name, path, _)| Device::new(Kind::Camera, name, path)).collect();
    out.extend(microphones().map_err(text)?.into_iter().map(|(name, path)| Device::new(Kind::Microphone, name, path)));
    Ok(out)
}

pub fn with_camera<T>(path: &str, job: impl FnOnce(&dyn Camera) -> Result<T>) -> Result<T> {
    let _com = Com::start();
    let (.., camera) = cameras().map_err(text)?.into_iter().find(|(_, p, _)| p == path).ok_or("The camera is no longer connected")?;
    let filter: IBaseFilter = unsafe { camera.BindToObject(None, None) }.map_err(text)?;
    job(&WindowsCamera { image: filter.cast().ok(), lens: filter.cast().ok() })
}

struct WindowsCamera {
    image: Option<IAMVideoProcAmp>,
    lens: Option<IAMCameraControl>,
}

// Both interfaces use 1 for automatic and 2 for manual.
const AUTO: i32 = 1;
const MANUAL: i32 = 2;

/// Id, name, whether it belongs to the lens interface, and its number there.
const CONTROLS: &[(&str, &str, bool, i32)] = &[
    ("exposure", "Exposure", true, 4),
    ("gain", "Gain", false, 9),
    ("backlight", "Backlight compensation", false, 8),
    ("white_balance", "White balance", false, 7),
    ("brightness", "Brightness", false, 0),
    ("contrast", "Contrast", false, 1),
    ("saturation", "Saturation", false, 3),
    ("hue", "Hue", false, 2),
    ("sharpness", "Sharpness", false, 4),
    ("gamma", "Gamma", false, 5),
    ("focus", "Focus", true, 6),
    ("zoom", "Zoom", true, 3),
    ("pan", "Pan", true, 0),
    ("tilt", "Tilt", true, 1),
    ("roll", "Roll", true, 2),
    ("iris", "Iris", true, 5),
];

impl WindowsCamera {
    fn read(&self, lens: bool, number: i32) -> Option<[i32; 7]> {
        let [mut min, mut max, mut step, mut default, mut can, mut value, mut mode] = [0; 7];
        // A camera answers with an error for every setting it does not have.
        unsafe {
            if lens {
                let l = self.lens.as_ref()?;
                l.GetRange(number, &mut min, &mut max, &mut step, &mut default, &mut can).ok()?;
                l.Get(number, &mut value, &mut mode).ok()?;
            } else {
                let i = self.image.as_ref()?;
                i.GetRange(number, &mut min, &mut max, &mut step, &mut default, &mut can).ok()?;
                i.Get(number, &mut value, &mut mode).ok()?;
            }
        }
        Some([min, max, step, default, can, value, mode])
    }
}

impl Camera for WindowsCamera {
    fn controls(&self) -> Result<Vec<Control>> {
        let read = |&(id, name, lens, number): &(&str, &str, bool, i32)| {
            let [min, max, step, default, can, value, mode] = self.read(lens, number)?;
            Some(Control { id: id.into(), name: name.into(), min, max, step: step.max(1), default, value, auto: mode & AUTO != 0, can_auto: can & AUTO != 0, can_manual: can & MANUAL != 0 })
        };
        Ok(CONTROLS.iter().filter_map(read).filter(|c| c.max > c.min).collect())
    }

    fn set(&self, id: &str, value: i32, auto: bool) -> Result<()> {
        let &(_, _, lens, number) = CONTROLS.iter().find(|c| c.0 == id).ok_or("Unknown camera setting")?;
        let mode = if auto { AUTO } else { MANUAL };
        let gone = "This camera does not have that setting";
        unsafe {
            if lens { self.lens.as_ref().ok_or(gone)?.Set(number, value, mode) } else { self.image.as_ref().ok_or(gone)?.Set(number, value, mode) }
        }
        .map_err(text)
    }
}

fn endpoint(path: &str) -> windows::core::Result<IMMDevice> {
    unsafe {
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        all.GetDevice(&HSTRING::from(path))
    }
}

pub fn with_microphone<T>(path: &str, job: impl FnOnce(&dyn Microphone) -> Result<T>) -> Result<T> {
    let _com = Com::start();
    job(&WindowsMicrophone(endpoint(path).map_err(text)?))
}

struct WindowsMicrophone(IMMDevice);

impl WindowsMicrophone {
    fn volume(&self) -> Result<IAudioEndpointVolume> {
        unsafe { self.0.Activate(CLSCTX_ALL, None) }.map_err(text)
    }
}

impl Microphone for WindowsMicrophone {
    fn level(&self) -> Result<Level> {
        let v = self.volume()?;
        let (scalar, muted) = unsafe { (v.GetMasterVolumeLevelScalar().map_err(text)?, v.GetMute().map_err(text)?) };
        Ok(Level { percent: (scalar * 100.0).round() as u8, muted: muted.as_bool() })
    }

    fn set_percent(&self, percent: u8) -> Result<()> {
        unsafe { self.volume()?.SetMasterVolumeLevelScalar(f32::from(percent) / 100.0, std::ptr::null()) }.map_err(text)
    }

    fn set_muted(&self, muted: bool) -> Result<()> {
        unsafe { self.volume()?.SetMute(muted, std::ptr::null()) }.map_err(text)
    }

    fn peak(&self) -> Result<f32> {
        let meter: IAudioMeterInformation = unsafe { self.0.Activate(CLSCTX_ALL, None) }.map_err(text)?;
        unsafe { meter.GetPeakValue() }.map_err(text)
    }
}

/// Remembers the last device, because looking it up takes longer than reading it.
pub fn peak(key: &str) -> Result<f32> {
    static LAST: Mutex<(String, String)> = Mutex::new((String::new(), String::new()));
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if last.0 != key {
        *last = (key.into(), super::find(key)?.path);
    }
    with_microphone(&last.1, |mic| mic.peak())
}
