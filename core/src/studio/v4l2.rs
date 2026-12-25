//! Camera settings on Linux, through the kernel's standard video controls.
use super::camera::{Camera, Control};
use super::{Device, Kind};
use crate::Result;
use std::fs::{self, File};
use std::os::fd::AsRawFd;

#[repr(C)]
#[derive(Default)]
struct QueryCtrl {
    id: u32,
    kind: u32,
    name: [u8; 32],
    min: i32,
    max: i32,
    step: i32,
    default: i32,
    flags: u32,
    reserved: [u32; 2],
}

#[repr(C)]
struct Ctrl {
    id: u32,
    value: i32,
}

const fn read_write(number: u32, size: usize) -> u32 {
    3 << 30 | (size as u32) << 16 | (b'V' as u32) << 8 | number
}
const QUERY: u32 = read_write(36, std::mem::size_of::<QueryCtrl>());
const GET: u32 = read_write(27, std::mem::size_of::<Ctrl>());
const SET: u32 = read_write(28, std::mem::size_of::<Ctrl>());
const DISABLED: u32 = 1;

const IMAGE: u32 = 0x0098_0900;
const LENS: u32 = 0x009a_0900;
const EXPOSURE_MODE: u32 = LENS + 1;

/// Id, name, the control, and the control that switches it to automatic (0 for none).
const CONTROLS: &[(&str, &str, u32, u32)] = &[
    ("exposure", "Exposure", LENS + 2, EXPOSURE_MODE),
    ("gain", "Gain", IMAGE + 19, IMAGE + 18),
    ("backlight", "Backlight compensation", IMAGE + 28, 0),
    ("white_balance", "White balance", IMAGE + 26, IMAGE + 12),
    ("brightness", "Brightness", IMAGE, 0),
    ("contrast", "Contrast", IMAGE + 1, 0),
    ("saturation", "Saturation", IMAGE + 2, 0),
    ("hue", "Hue", IMAGE + 3, IMAGE + 25),
    ("sharpness", "Sharpness", IMAGE + 27, 0),
    ("gamma", "Gamma", IMAGE + 16, 0),
    ("focus", "Focus", LENS + 10, LENS + 12),
    ("zoom", "Zoom", LENS + 13, 0),
    ("pan", "Pan", LENS + 8, 0),
    ("tilt", "Tilt", LENS + 9, 0),
    ("iris", "Iris", LENS + 17, 0),
];

pub fn devices() -> Vec<Device> {
    let mut out = vec![];
    for entry in fs::read_dir("/sys/class/video4linux").into_iter().flatten().flatten() {
        let word = |file: &str| fs::read_to_string(entry.path().join(file)).unwrap_or_default().trim().to_string();
        // One camera has several nodes. The first one carries the picture.
        let real = fs::canonicalize(entry.path()).unwrap_or_default().to_string_lossy().into_owned();
        if word("index") == "0" && !real.contains("/devices/virtual/") {
            let path = format!("/dev/{}", entry.file_name().to_string_lossy());
            let mut device = Device::new(Kind::Camera, word("name"), real);
            device.path = path;
            out.push(device);
        }
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out
}

pub fn open(path: &str) -> Result<impl Camera> {
    let file = File::options().read(true).write(true).open(path).map_err(|e| format!("Could not open the camera: {e}"))?;
    Ok(LinuxCamera(file))
}

struct LinuxCamera(File);

impl LinuxCamera {
    fn call<T>(&self, request: u32, data: &mut T) -> Result<()> {
        // The request number carries the size of `data`, so the kernel stays inside it.
        let result = unsafe { libc::ioctl(self.0.as_raw_fd(), request as _, data as *mut T) };
        if result < 0 { Err(format!("The camera refused: {}", std::io::Error::last_os_error())) } else { Ok(()) }
    }

    fn query(&self, id: u32) -> Option<QueryCtrl> {
        let mut q = QueryCtrl { id, ..Default::default() };
        self.call(QUERY, &mut q).ok()?;
        (q.flags & DISABLED == 0).then_some(q)
    }

    fn get(&self, id: u32) -> Result<i32> {
        let mut c = Ctrl { id, value: 0 };
        self.call(GET, &mut c).map(|_| c.value)
    }

    fn put(&self, id: u32, value: i32) -> Result<()> {
        self.call(SET, &mut Ctrl { id, value })
    }
}

impl Camera for LinuxCamera {
    fn controls(&self) -> Result<Vec<Control>> {
        let read = |&(id, name, number, switch): &(&str, &str, u32, u32)| {
            let q = self.query(number)?;
            let mode = if switch == 0 { None } else { self.query(switch).and_then(|_| self.get(switch).ok()) };
            // The exposure mode is a list where 1 means manual.
            let auto = mode.is_some_and(|m| if switch == EXPOSURE_MODE { m != 1 } else { m != 0 });
            Some(Control { id: id.into(), name: name.into(), min: q.min, max: q.max, step: q.step.max(1), default: q.default, value: self.get(number).ok()?, auto, can_auto: mode.is_some(), can_manual: true })
        };
        Ok(CONTROLS.iter().filter_map(read).filter(|c| c.max > c.min).collect())
    }

    fn set(&self, id: &str, value: i32, auto: bool) -> Result<()> {
        let &(_, _, number, switch) = CONTROLS.iter().find(|c| c.0 == id).ok_or("Unknown camera setting")?;
        if switch != 0 && self.query(switch).is_some() {
            if switch != EXPOSURE_MODE {
                self.put(switch, auto.into())?;
            } else if !auto {
                self.put(switch, 1)?;
            } else {
                // USB cameras call it aperture priority (3), others automatic (0).
                self.put(switch, 3).or_else(|_| self.put(switch, 0))?;
            }
        }
        // The value cannot be set while the camera chooses it.
        if auto { Ok(()) } else { self.put(number, value) }
    }
}
