//! Access to HID devices. The traits exist so tests can use simulated devices.
use crate::definition::Connection;
use crate::Result;
use std::time::Duration;

#[derive(Clone, Debug, PartialEq)]
pub struct Interface {
    pub path: String,
    pub vid: u16,
    pub pid: u16,
    pub usage_page: u16,
    pub usage: u16,
    pub number: i32,
    pub product: String,
    pub manufacturer: String,
    /// USB or Bluetooth, as the system says. A receiver counts as USB here.
    pub bus: Option<Connection>,
}

pub trait Channel {
    /// Output report, report id first (0 when the device uses none).
    fn write(&mut self, data: &[u8]) -> Result<()>;
    /// One input report, or an empty vector on timeout.
    fn read(&mut self, timeout: Duration) -> Result<Vec<u8>>;
    /// Feature report with exactly these bytes, report id first.
    fn set_feature(&mut self, data: &[u8]) -> Result<()>;
    /// Feature report of exactly `len` bytes, report id included.
    fn get_feature(&mut self, id: u8, len: usize) -> Result<Vec<u8>>;
    /// How the device describes its own reports.
    fn descriptor(&mut self) -> Result<Vec<u8>> {
        Err("This device does not describe its reports".into())
    }
    /// Gives the device time to work. Simulated devices skip it.
    fn pause(&mut self, time: Duration) {
        std::thread::sleep(time);
    }
}

pub trait Bus {
    fn list(&self) -> Result<Vec<Interface>>;
    fn open(&self, interface: &Interface) -> Result<Box<dyn Channel>>;
    /// The same device for PeriHub's drivers, which use hidapi's own calls.
    #[cfg(any(windows, target_os = "linux"))]
    fn open_perihub(&self, _: &Interface) -> Result<Box<dyn crate::families::perihub::Hid>> {
        Err("This device cannot be opened".into())
    }
    /// Name and battery percent of connected Bluetooth devices, as the system knows them.
    fn bluetooth_batteries(&self) -> Vec<(String, u8)> {
        vec![]
    }
}

pub struct SystemBus;

/// macOS shows parts of the Mac itself like devices on a cable: its keyboard and trackpad, the light under the keys ("Keyboard
/// Backlight"), and sensors such as "als-temp", which measures how warm the light sensor is. They have no setting that could be
/// reached here, and nobody should write to them. Apple's keyboards and mice on a cable or on Bluetooth have a real product id.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn inside_a_mac(i: &Interface) -> bool {
    match i.vid {
        0 => i.pid == 0 && i.bus != Some(Connection::Bluetooth),
        0x05ac => i.pid == 0 || i.bus.is_none(),
        _ => false,
    }
}

impl Bus for SystemBus {
    fn list(&self) -> Result<Vec<Interface>> {
        let api = hidapi::HidApi::new().map_err(|e| e.to_string())?;
        #[allow(unused_mut)]
        let mut list: Vec<_> = api
            .device_list()
            .map(|d| Interface {
                path: d.path().to_string_lossy().into_owned(),
                vid: d.vendor_id(),
                pid: d.product_id(),
                usage_page: d.usage_page(),
                usage: d.usage(),
                number: d.interface_number(),
                product: d.product_string().unwrap_or("").trim().to_string(),
                manufacturer: d.manufacturer_string().unwrap_or("").trim().to_string(),
                bus: match d.bus_type() {
                    hidapi::BusType::Usb => Some(Connection::Usb),
                    hidapi::BusType::Bluetooth => Some(Connection::Bluetooth),
                    _ => None,
                },
            })
            .collect();
        #[cfg(target_os = "macos")]
        list.retain(|i| !inside_a_mac(i));
        #[cfg(target_os = "linux")]
        for pad in linux_pads(&std::fs::read_to_string(LINUX_DEVICES).unwrap_or_default()) {
            if !list.iter().any(|i| (i.vid, i.pid) == (pad.vid, pad.pid) && crate::live::is_pad(i)) {
                list.push(pad);
            }
        }
        Ok(list)
    }

    fn open(&self, interface: &Interface) -> Result<Box<dyn Channel>> {
        Ok(Box::new(SystemChannel {
            dev: open_path(interface)?,
            #[cfg(windows)]
            path: interface.path.clone(),
            // 8BitDo controllers only answer while someone reads their buttons.
            // Windows always does; Linux needs this open.
            #[cfg(target_os = "linux")]
            _awake: linux_pads(&std::fs::read_to_string(LINUX_DEVICES).unwrap_or_default())
                .iter()
                .filter(|p| p.vid == 0x2dc8 && (p.vid, p.pid) == (interface.vid, interface.pid))
                .filter_map(|p| std::fs::File::open(&p.path).ok())
                .collect(),
        }))
    }

    #[cfg(any(windows, target_os = "linux"))]
    fn open_perihub(&self, interface: &Interface) -> Result<Box<dyn crate::families::perihub::Hid>> {
        Ok(Box::new(open_path(interface)?))
    }

    #[cfg(windows)]
    fn bluetooth_batteries(&self) -> Vec<(String, u8)> {
        bluetooth::batteries()
    }

    #[cfg(target_os = "linux")]
    fn bluetooth_batteries(&self) -> Vec<(String, u8)> {
        linux_batteries(std::path::Path::new("/sys/class/power_supply"))
    }
}

#[cfg(target_os = "linux")]
const LINUX_DEVICES: &str = "/proc/bus/input/devices";

/// Controllers in Linux's list of input devices. Xbox controllers have their own
/// driver there and never show up as HID devices.
#[cfg(any(target_os = "linux", test))]
fn linux_pads(text: &str) -> Vec<Interface> {
    let device = |block: &str| {
        let line = |start: &str| block.lines().find_map(|l| l.strip_prefix(start));
        let node = line("H: Handlers=")?.split_whitespace().find(|h| h.starts_with("js"))?;
        let id = |name: &str| {
            line("I: ")?.split_whitespace().find_map(|p| p.strip_prefix(name)).and_then(|v| u16::from_str_radix(v, 16).ok())
        };
        let (vid, pid) = (id("Vendor=")?, id("Product=")?);
        (vid != 0).then(|| Interface {
            path: format!("/dev/input/{node}"),
            vid,
            pid,
            usage_page: 1,
            usage: 5,
            number: -1,
            product: line("N: Name=").unwrap_or("").trim_matches('"').trim().into(),
            manufacturer: String::new(),
            bus: match id("Bus=") {
                Some(3) => Some(Connection::Usb),
                Some(5) => Some(Connection::Bluetooth),
                _ => None,
            },
        })
    };
    text.split("\n\n").filter_map(device).collect()
}

fn open_path(interface: &Interface) -> Result<hidapi::HidDevice> {
    // Making one lists every device and asks each for its name, which takes 0.3 s. Opening needs no list.
    static API: std::sync::OnceLock<hidapi::HidApi> = std::sync::OnceLock::new();
    let api = match API.get() {
        Some(api) => api,
        None => {
            let api = hidapi::HidApi::new().map_err(|e| e.to_string())?;
            API.get_or_init(|| api)
        }
    };
    let path = std::ffi::CString::new(interface.path.clone()).map_err(|e| e.to_string())?;
    api.open_path(&path).map_err(|e| format!("Could not open the device: {e}"))
}

struct SystemChannel {
    dev: hidapi::HidDevice,
    #[cfg(windows)]
    path: String,
    #[cfg(target_os = "linux")]
    _awake: Vec<std::fs::File>,
}

impl Channel for SystemChannel {
    fn write(&mut self, data: &[u8]) -> Result<()> {
        self.dev.write(data).map(|_| ()).map_err(|e| e.to_string())
    }

    fn read(&mut self, timeout: Duration) -> Result<Vec<u8>> {
        let mut buf = [0u8; 256];
        let n = self
            .dev
            .read_timeout(&mut buf, timeout.as_millis() as i32)
            .map_err(|e| e.to_string())?;
        Ok(buf[..n].to_vec())
    }

    fn descriptor(&mut self) -> Result<Vec<u8>> {
        let mut buf = vec![0u8; hidapi::MAX_REPORT_DESCRIPTOR_SIZE];
        let n = self.dev.get_report_descriptor(&mut buf).map_err(|e| e.to_string())?;
        buf.truncate(n);
        Ok(buf)
    }

    #[cfg(windows)]
    fn set_feature(&mut self, data: &[u8]) -> Result<()> {
        exact::set(&self.path, data)
    }
    #[cfg(windows)]
    fn get_feature(&mut self, id: u8, len: usize) -> Result<Vec<u8>> {
        exact::get(&self.path, id, len)
    }

    #[cfg(not(windows))]
    fn set_feature(&mut self, data: &[u8]) -> Result<()> {
        self.dev.send_feature_report(data).map_err(|e| e.to_string())
    }
    #[cfg(not(windows))]
    fn get_feature(&mut self, id: u8, len: usize) -> Result<Vec<u8>> {
        let mut buf = vec![0u8; len];
        buf[0] = id;
        let n = self.dev.get_feature_report(&mut buf).map_err(|e| e.to_string())?;
        buf.truncate(n);
        Ok(buf)
    }
}

/// Feature transfers with the exact report length. hidapi pads them to the
/// longest report of the collection, and some mouse receivers stall on that.
#[cfg(windows)]
mod exact {
    use crate::Result;
    use windows_sys::Win32::Devices::HumanInterfaceDevice::HidD_SetFeature;
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
    use windows_sys::Win32::System::IO::DeviceIoControl;

    const IOCTL_HID_GET_FEATURE: u32 = 0x000B_0192;
    const GENERIC_READ_WRITE: u32 = 0xC000_0000;

    struct Handle(HANDLE);
    impl Drop for Handle {
        fn drop(&mut self) {
            unsafe { CloseHandle(self.0) };
        }
    }

    fn open(path: &str) -> Result<Handle> {
        let wide: Vec<u16> = path.encode_utf16().chain([0]).collect();
        let handle = unsafe {
            CreateFileW(
                wide.as_ptr(),
                GENERIC_READ_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                std::ptr::null(),
                OPEN_EXISTING,
                0,
                std::ptr::null_mut(),
            )
        };
        if handle == INVALID_HANDLE_VALUE {
            return Err(format!("Could not open the device (Windows error {})", unsafe { GetLastError() }));
        }
        Ok(Handle(handle))
    }

    pub fn set(path: &str, data: &[u8]) -> Result<()> {
        let handle = open(path)?;
        let ok = unsafe { HidD_SetFeature(handle.0, data.as_ptr().cast(), data.len() as u32) };
        if ok == 0 {
            return Err(format!("The device refused the report (Windows error {})", unsafe { GetLastError() }));
        }
        Ok(())
    }

    pub fn get(path: &str, id: u8, len: usize) -> Result<Vec<u8>> {
        let handle = open(path)?;
        let mut buf = vec![0u8; len];
        buf[0] = id;
        let mut got = 0u32;
        let ok = unsafe {
            DeviceIoControl(
                handle.0,
                IOCTL_HID_GET_FEATURE,
                buf.as_ptr().cast(),
                len as u32,
                buf.as_mut_ptr().cast(),
                len as u32,
                &mut got,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            return Err(format!("The device did not answer (Windows error {})", unsafe { GetLastError() }));
        }
        Ok(buf)
    }
}

/// USB ids of everything plugged in, as "vvvv:pppp". Asks Windows only.
#[cfg(windows)]
pub fn plugged_in() -> Vec<String> {
    let mut out: Vec<String> = bluetooth::present().iter().filter_map(|id| usb_id(&String::from_utf16_lossy(id))).collect();
    out.sort();
    out.dedup();
    out
}

/// "USB\\VID_1235&PID_8211\\..." gives "1235:8211". The rest may hold a serial number, so it stays here.
#[cfg(windows)]
fn usb_id(id: &str) -> Option<String> {
    let (vid, rest) = id.strip_prefix("USB\\VID_")?.split_at_checked(4)?;
    let pid = rest.strip_prefix("&PID_")?.get(..4)?;
    Some(format!("{vid}:{pid}").to_lowercase())
}

/// Battery levels Windows already collected from Bluetooth devices. Asks Windows
/// only; nothing is sent to a device.
#[cfg(windows)]
mod bluetooth {
    use windows_sys::core::GUID;
    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::*;
    use windows_sys::Win32::Devices::Properties::DEVPROPKEY;

    const BATTERY: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x104EA319_6EE2_4701_BD47_8DDBF425BBE5), pid: 2 };
    const CONNECTED: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x83DA6326_97A6_4088_9453_A1923F573B29), pid: 15 };
    const FRIENDLY_NAME: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0xA45C254E_DF1C_4EFD_8020_67D146A850E0), pid: 14 };

    fn property(node: u32, key: &DEVPROPKEY) -> Option<Vec<u8>> {
        let (mut buf, mut size, mut kind) = ([0u8; 512], 512u32, 0u32);
        let r = unsafe { CM_Get_DevNode_PropertyW(node, key, &mut kind, buf.as_mut_ptr(), &mut size, 0) };
        (r == CR_SUCCESS).then(|| buf[..size as usize].to_vec())
    }

    /// What Windows calls every device that is here now.
    pub fn present() -> Vec<Vec<u16>> {
        const PRESENT: u32 = CM_GETIDLIST_FILTER_PRESENT;
        let mut len = 0u32;
        if unsafe { CM_Get_Device_ID_List_SizeW(&mut len, std::ptr::null(), PRESENT) } != CR_SUCCESS {
            return vec![];
        }
        let mut ids = vec![0u16; len as usize];
        if unsafe { CM_Get_Device_ID_ListW(std::ptr::null(), ids.as_mut_ptr(), len, PRESENT) } != CR_SUCCESS {
            return vec![];
        }
        ids.split(|c| *c == 0).filter(|id| !id.is_empty()).map(|id| id.to_vec()).collect()
    }

    pub fn batteries() -> Vec<(String, u8)> {
        let mut out: Vec<(String, u8)> = vec![];
        for id in present().iter().filter(|id| String::from_utf16_lossy(id).starts_with("BTH")) {
            let wide: Vec<u16> = id.iter().copied().chain([0]).collect();
            let mut node = 0u32;
            if unsafe { CM_Locate_DevNodeW(&mut node, wide.as_ptr(), 0) } != CR_SUCCESS {
                continue;
            }
            let Some(percent) = property(node, &BATTERY).and_then(|b| b.first().copied()).filter(|p| *p <= 100) else { continue };
            // Windows keeps the last level of a device that is switched off.
            if property(node, &CONNECTED).and_then(|b| b.first().copied()) == Some(0) {
                continue;
            }
            let name = property(node, &FRIENDLY_NAME).unwrap_or_default();
            let name: Vec<u16> = name.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).take_while(|c| *c != 0).collect();
            let name = String::from_utf16_lossy(&name).trim().to_string();
            if !name.is_empty() && !out.iter().any(|(n, _)| *n == name) {
                out.push((name, percent));
            }
        }
        out
    }
}

/// Battery levels Linux collected from peripherals. The laptop's own battery has no "Device" scope.
#[cfg(target_os = "linux")]
fn linux_batteries(folder: &std::path::Path) -> Vec<(String, u8)> {
    let Ok(list) = std::fs::read_dir(folder) else { return vec![] };
    list.flatten()
        .filter_map(|entry| {
            let get = |file| std::fs::read_to_string(entry.path().join(file)).ok().map(|t| t.trim().to_string());
            let percent = get("capacity")?.parse().ok().filter(|p| *p <= 100)?;
            (get("scope")? == "Device").then_some((get("model_name")?, percent))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn what_is_inside_a_mac_is_no_device_on_the_desk() {
        use crate::definition::Connection::{self, Bluetooth, Usb};
        let of = |vid, pid, bus: Option<Connection>| super::inside_a_mac(&super::Interface { path: String::new(), vid, pid, usage_page: 1, usage: 6, number: -1, product: String::new(), manufacturer: String::new(), bus });
        // The keyboard and trackpad, "cma", "als-temp" and the keyboard's light.
        assert!(of(0, 0, None) && of(0x05ac, 0x8104, None) && of(0x05ac, 0, Some(Usb)));
        // Apple's keyboard on a cable and on Bluetooth, another keyboard, and one that does not say what it is.
        assert!(!of(0x05ac, 0x029c, Some(Usb)) && !of(0x05ac, 0x029c, Some(Bluetooth)) && !of(0x320f, 0x5055, None) && !of(0, 0, Some(Bluetooth)));
    }
    #[test]
    fn finds_controllers_in_the_linux_device_list() {
        let text = "I: Bus=0011 Vendor=0001 Product=0001 Version=ab41\nN: Name=\"AT Translated Set 2 keyboard\"\nH: Handlers=sysrq kbd event3 leds \n\n\
                    I: Bus=0003 Vendor=045e Product=028e Version=0114\nN: Name=\"Microsoft X-Box 360 pad\"\nS: Sysfs=/devices/x\nH: Handlers=event20 js0 \n";
        let pads = super::linux_pads(text);
        assert_eq!(pads.len(), 1);
        assert_eq!((pads[0].vid, pads[0].pid), (0x045e, 0x028e));
        assert_eq!((pads[0].product.as_str(), pads[0].path.as_str()), ("Microsoft X-Box 360 pad", "/dev/input/js0"));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_lists_peripherals_but_not_the_laptop() {
        let folder = std::env::temp_dir().join(format!("desktopus-power-{}", std::process::id()));
        for (name, files) in [
            ("mouse", vec![("scope", "Device\n"), ("capacity", "64\n"), ("model_name", "Demo Mouse\n")]),
            ("BAT0", vec![("capacity", "90\n"), ("model_name", "Laptop\n")]),
        ] {
            std::fs::create_dir_all(folder.join(name)).unwrap();
            for (file, text) in files {
                std::fs::write(folder.join(name).join(file), text).unwrap();
            }
        }
        let found = super::linux_batteries(&folder);
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(found, [("Demo Mouse".to_string(), 64)]);
    }
}
