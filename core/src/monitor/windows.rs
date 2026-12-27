//! Windows: names and HDR come from the display configuration, the settings
//! from the monitor functions in dxva2, and a laptop panel from its own driver.
use super::{Fault, Feature, Info, Screen, Screens};
use crate::Result;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Devices::Display::*;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::Storage::FileSystem::{CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
use windows_sys::Win32::System::IO::DeviceIoControl;

pub struct SystemScreens;

/// A connected monitor as Windows describes it.
struct Target {
    /// Connected monitors can be left out of the desktop. Those get no control channel.
    in_use: bool,
    /// `\\.\DISPLAY1` when in use, shared by monitors that show the same picture.
    desktop: String,
    /// `\\?\DISPLAY#AOCB442#7&32042ff5&0&UID260#{...}`
    path: String,
    name: String,
    technology: i32,
    hdr: bool,
    hdr_ready: bool,
    port: Port,
}

/// How Windows calls the way to one monitor.
type Port = (LUID, u32);

struct Panel {
    info: Info,
    port: Option<Port>,
    /// Null when Windows offers no control channel.
    handle: HANDLE,
}

impl Drop for Panel {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe { DestroyPhysicalMonitor(self.handle) };
        }
    }
}

impl Screens for SystemScreens {
    fn list(&self) -> Result<Vec<Box<dyn Screen>>> {
        let targets = targets();
        let mut out: Vec<Box<dyn Screen>> = vec![];
        for monitor in desktop_monitors() {
            let Some((desktop, area)) = desktop_name(monitor) else { continue };
            let mut handles = physical(monitor).into_iter();
            // A mirrored picture has several monitors behind one name. Both this
            // list and the handles come in the driver's order.
            for path in device_paths(&desktop) {
                let handle = handles.next().unwrap_or(null_mut());
                let target = targets.iter().find(|t| t.path.eq_ignore_ascii_case(&path));
                let target = target.or_else(|| targets.iter().find(|t| t.in_use && t.desktop == desktop));
                let target = target;
                let port = target.map(|t| t.port);
                let info = Info { area: Some(area), ..describe(&path, target) };
                if info.built_in {
                    unsafe { DestroyPhysicalMonitor(handle) };
                    out.push(Box::new(Laptop { info, port }));
                } else {
                    out.push(Box::new(Panel { info, port, handle }));
                }
            }
            handles.for_each(|h| unsafe {
                DestroyPhysicalMonitor(h);
            });
        }
        for t in targets.iter().filter(|t| !t.in_use) {
            out.push(Box::new(Panel { info: describe(&t.path, Some(t)), port: Some(t.port), handle: null_mut() }));
        }
        Ok(out)
    }
}

fn describe(path: &str, target: Option<&Target>) -> Info {
    // The middle of the path: model id and the port it is on.
    let mut parts = path.split('#').skip(1);
    let model = parts.next().unwrap_or("monitor");
    let port = parts.next().unwrap_or("0");
    let technology = target.map_or(-1, |t| t.technology);
    // Embedded DisplayPort, embedded UDI, LVDS and "internal".
    let built_in = matches!(technology, 6 | 11 | 13 | i32::MIN);
    let name = target.map(|t| t.name.clone()).filter(|n| !n.is_empty());
    Info {
        key: format!("{model}-{port}"),
        maker: super::protocol::brand(model).into(),
        name: name.unwrap_or_else(|| if built_in { "Built-in display".into() } else { model.to_string() }),
        connection: match technology {
            0 => "VGA",
            4 => "DVI",
            5 => "HDMI",
            10 => "DisplayPort",
            15 => "Miracast",
            _ if built_in => "Laptop panel",
            _ => "",
        }
        .into(),
        hdr: target.is_some_and(|t| t.hdr),
        hdr_ready: target.is_some_and(|t| t.in_use && t.hdr_ready),
        built_in,
        in_use: target.is_none_or(|t| t.in_use),
        area: None,
    }
}

fn text(wide: &[u16]) -> String {
    String::from_utf16_lossy(&wide[..wide.iter().position(|c| *c == 0).unwrap_or(wide.len())])
}

fn targets() -> Vec<Target> {
    unsafe {
        let mut paths = vec![];
        // The number of screens can change between the two calls.
        for _ in 0..3 {
            let (mut n, mut m) = (0, 0);
            if GetDisplayConfigBufferSizes(QDC_ALL_PATHS, &mut n, &mut m) != 0 {
                break;
            }
            paths = vec![zeroed::<DISPLAYCONFIG_PATH_INFO>(); n as usize];
            let mut modes = vec![zeroed::<DISPLAYCONFIG_MODE_INFO>(); m as usize];
            let done = QueryDisplayConfig(QDC_ALL_PATHS, &mut n, paths.as_mut_ptr(), &mut m, modes.as_mut_ptr(), null_mut());
            paths.truncate(if done == 0 { n as usize } else { 0 });
            if done != ERROR_INSUFFICIENT_BUFFER {
                break;
            }
        }
        // The list holds every possible pairing of picture and monitor. Take each
        // monitor once, from the pairing in use if there is one.
        let same = |a: &DISPLAYCONFIG_PATH_TARGET_INFO, b: &DISPLAYCONFIG_PATH_TARGET_INFO| {
            (a.adapterId.LowPart, a.adapterId.HighPart, a.id) == (b.adapterId.LowPart, b.adapterId.HighPart, b.id)
        };
        paths.retain(|p| p.targetInfo.targetAvailable != 0);
        paths.sort_by_key(|p| p.flags & DISPLAYCONFIG_PATH_ACTIVE == 0);
        let mut once: Vec<DISPLAYCONFIG_PATH_INFO> = vec![];
        for p in paths {
            if !once.iter().any(|o| same(&o.targetInfo, &p.targetInfo)) {
                once.push(p);
            }
        }
        once.iter()
            .map(|p| {
                let mut source: DISPLAYCONFIG_SOURCE_DEVICE_NAME = zeroed();
                source.header = header::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>(DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, p.sourceInfo.adapterId, p.sourceInfo.id);
                DisplayConfigGetDeviceInfo(&mut source.header);
                let mut target: DISPLAYCONFIG_TARGET_DEVICE_NAME = zeroed();
                target.header = header::<DISPLAYCONFIG_TARGET_DEVICE_NAME>(DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, p.targetInfo.adapterId, p.targetInfo.id);
                DisplayConfigGetDeviceInfo(&mut target.header);
                let port = (p.targetInfo.adapterId, p.targetInfo.id);
                let (hdr, hdr_ready) = hdr(port);
                Target {
                    in_use: p.flags & DISPLAYCONFIG_PATH_ACTIVE != 0,
                    desktop: text(&source.viewGdiDeviceName),
                    path: text(&target.monitorDevicePath),
                    name: text(&target.monitorFriendlyDeviceName).trim().to_string(),
                    technology: target.outputTechnology,
                    hdr,
                    hdr_ready,
                    port,
                }
            })
            .collect()
    }
}

/// The newer colour report, from Windows 11 24H2 on. windows-sys does not have it yet.
#[repr(C)]
struct Color2 {
    header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    flags: u32,
    encoding: i32,
    bits: u32,
    mode: i32,
}
const GET_COLOR_2: DISPLAYCONFIG_DEVICE_INFO_TYPE = 15;
const SET_HDR_STATE: DISPLAYCONFIG_DEVICE_INFO_TYPE = 16;

unsafe fn color2(port: Port) -> Option<Color2> {
    let mut c: Color2 = zeroed();
    c.header = header::<Color2>(GET_COLOR_2, port.0, port.1);
    (DisplayConfigGetDeviceInfo(&mut c.header) == 0).then_some(c)
}

/// Whether HDR is on, and whether it can be changed.
unsafe fn hdr(port: Port) -> (bool, bool) {
    if let Some(c) = color2(port) {
        // Bit 4: the monitor has HDR. Bit 3: a policy forbids it. Mode 2 is HDR.
        return (c.mode == 2, c.flags & 0b1_1000 == 0b1_0000);
    }
    let mut c: DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO = zeroed();
    c.header = header::<DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO>(DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO, port.0, port.1);
    if DisplayConfigGetDeviceInfo(&mut c.header) != 0 {
        return (false, false);
    }
    // Bit 0: possible. Bit 1: on. Bit 2: automatic colour management uses it, not HDR. Bit 3: forbidden.
    let flags = c.Anonymous.value;
    (flags & 0b110 == 0b010, flags & 0b1101 == 0b0001)
}

/// The same switch as in the display settings of Windows.
fn set_hdr(port: Option<Port>, on: bool) -> Result<()> {
    let port = port.ok_or("Windows does not say how this monitor is connected")?;
    unsafe {
        let kind = if color2(port).is_some() { SET_HDR_STATE } else { DISPLAYCONFIG_DEVICE_INFO_SET_ADVANCED_COLOR_STATE };
        // Both take the same shape: the header, then one number.
        let mut c: DISPLAYCONFIG_SET_ADVANCED_COLOR_STATE = zeroed();
        c.header = header::<DISPLAYCONFIG_SET_ADVANCED_COLOR_STATE>(kind, port.0, port.1);
        c.Anonymous.value = on as u32;
        match DisplayConfigSetDeviceInfo(&c.header) {
            0 => Ok(()),
            e => Err(format!("Windows did not change HDR (error {e})")),
        }
    }
}

fn header<T>(kind: DISPLAYCONFIG_DEVICE_INFO_TYPE, adapter: LUID, id: u32) -> DISPLAYCONFIG_DEVICE_INFO_HEADER {
    DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: kind, size: size_of::<T>() as u32, adapterId: adapter, id }
}

fn desktop_monitors() -> Vec<HMONITOR> {
    unsafe extern "system" fn add(monitor: HMONITOR, _: HDC, _: *mut RECT, list: LPARAM) -> BOOL {
        (*(list as *mut Vec<HMONITOR>)).push(monitor);
        1
    }
    let mut list: Vec<HMONITOR> = vec![];
    unsafe { EnumDisplayMonitors(null_mut(), null(), Some(add), &mut list as *mut _ as LPARAM) };
    list
}

/// Its name and its place, see `Info::area`.
fn desktop_name(monitor: HMONITOR) -> Option<(String, [i32; 4])> {
    unsafe {
        let mut info: MONITORINFOEXW = zeroed();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        (GetMonitorInfoW(monitor, &mut info as *mut _ as *mut MONITORINFO) != 0).then(|| {
            let r = info.monitorInfo.rcMonitor;
            (text(&info.szDevice), [r.left, r.top, r.right - r.left, r.bottom - r.top])
        })
    }
}

fn device_paths(desktop: &str) -> Vec<String> {
    const AS_DEVICE_PATH: u32 = 1;
    let name: Vec<u16> = desktop.encode_utf16().chain([0]).collect();
    let mut out = vec![];
    for i in 0.. {
        unsafe {
            let mut device: DISPLAY_DEVICEW = zeroed();
            device.cb = size_of::<DISPLAY_DEVICEW>() as u32;
            if EnumDisplayDevicesW(name.as_ptr(), i, &mut device, AS_DEVICE_PATH) == 0 {
                return out;
            }
            // The same bit means "active" for a monitor.
            if device.StateFlags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP != 0 {
                out.push(text(&device.DeviceID));
            }
        }
    }
    out
}

fn physical(monitor: HMONITOR) -> Vec<HANDLE> {
    unsafe {
        let mut n = 0;
        if GetNumberOfPhysicalMonitorsFromHMONITOR(monitor, &mut n) == 0 {
            return vec![];
        }
        let mut list = vec![zeroed::<PHYSICAL_MONITOR>(); n as usize];
        if GetPhysicalMonitorsFromHMONITOR(monitor, n, list.as_mut_ptr()) == 0 {
            return vec![];
        }
        list.iter().map(|m| m.hPhysicalMonitor).collect()
    }
}

/// The reason for the last failed call.
fn fault() -> Fault {
    let code = unsafe { GetLastError() };
    if code as i32 == ERROR_GRAPHICS_DDCCI_VCP_NOT_SUPPORTED {
        return Fault::Unsupported;
    }
    Fault::Failed(format!("The monitor did not answer (Windows error 0x{code:08X})"))
}

impl Screen for Panel {
    fn info(&self) -> Info {
        self.info.clone()
    }

    fn set_hdr(&mut self, on: bool) -> Result<()> {
        set_hdr(self.port, on)
    }

    fn capabilities(&mut self) -> std::result::Result<String, Fault> {
        unsafe {
            let mut len = 0;
            if GetCapabilitiesStringLength(self.handle, &mut len) == 0 {
                return Err(fault());
            }
            let mut bytes = vec![0u8; len as usize];
            if CapabilitiesRequestAndCapabilitiesReply(self.handle, bytes.as_mut_ptr(), len) == 0 {
                return Err(fault());
            }
            Ok(String::from_utf8_lossy(&bytes).trim_end_matches('\0').to_string())
        }
    }

    fn get(&mut self, feature: Feature) -> std::result::Result<(u16, u16), Fault> {
        let (mut value, mut max) = (0, 0);
        match unsafe { GetVCPFeatureAndVCPFeatureReply(self.handle, feature.code(), null_mut(), &mut value, &mut max) } {
            0 => Err(fault()),
            _ => Ok((value as u16, max as u16)),
        }
    }

    fn set(&mut self, feature: Feature, value: u16) -> std::result::Result<(), Fault> {
        match unsafe { SetVCPFeature(self.handle, feature.code(), value as u32) } {
            0 => Err(fault()),
            _ => Ok(()),
        }
    }
}

/// The panel driver takes the percentages Windows itself uses, without WMI.
struct Laptop {
    info: Info,
    port: Option<Port>,
}

const QUERY_LEVELS: u32 = 0x230494;
const QUERY_BRIGHTNESS: u32 = 0x230498;
const SET_BRIGHTNESS: u32 = 0x23049c;

fn panel(request: u32, input: &[u8], output: &mut [u8]) -> std::result::Result<usize, Fault> {
    unsafe {
        let name: Vec<u16> = r"\\.\LCD".encode_utf16().chain([0]).collect();
        let file = CreateFileW(name.as_ptr(), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, null(), OPEN_EXISTING, 0, null_mut());
        if file == INVALID_HANDLE_VALUE {
            return Err(fault());
        }
        let mut len = 0;
        let ok = DeviceIoControl(file, request, input.as_ptr().cast(), input.len() as u32, output.as_mut_ptr().cast(), output.len() as u32, &mut len, null_mut());
        let result = if ok == 0 { Err(fault()) } else { Ok(len as usize) };
        CloseHandle(file);
        result
    }
}

impl Screen for Laptop {
    fn info(&self) -> Info {
        self.info.clone()
    }

    fn set_hdr(&mut self, on: bool) -> Result<()> {
        set_hdr(self.port, on)
    }

    fn capabilities(&mut self) -> std::result::Result<String, Fault> {
        Err(Fault::Unsupported)
    }

    fn get(&mut self, feature: Feature) -> std::result::Result<(u16, u16), Fault> {
        if feature != Feature::Brightness {
            return Err(Fault::Unsupported);
        }
        // Power source, percent on mains, percent on battery.
        let mut now = [0u8; 3];
        panel(QUERY_BRIGHTNESS, &[], &mut now)?;
        Ok((if now[0] == 2 { now[2] } else { now[1] } as u16, 100))
    }

    fn set(&mut self, feature: Feature, value: u16) -> std::result::Result<(), Fault> {
        if feature != Feature::Brightness {
            return Err(Fault::Unsupported);
        }
        let mut levels = [0u8; 256];
        let n = panel(QUERY_LEVELS, &[], &mut levels)?;
        // Panels take certain steps only.
        let near = levels[..n].iter().copied().min_by_key(|l| (*l as i32 - value as i32).abs()).ok_or(Fault::Unsupported)?;
        const BOTH_POWER_SOURCES: u8 = 3;
        panel(SET_BRIGHTNESS, &[BOTH_POWER_SOURCES, near, near], &mut []).map(|_| ())
    }
}
