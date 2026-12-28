//! Cameras, microphones and the keyboard light on macOS. Listing turns nothing on and asks for no permission.
use super::keyboard::{Glow, Light};
use super::microphone::{Level, Microphone};
use super::{Device, Kind, Mac};
use crate::Result;
use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Sel};
use objc2::sel;
use objc2_av_foundation::{AVCaptureDevice, AVMediaTypeVideo};
use objc2_foundation::{NSBundle, NSData, NSString};
use std::ffi::{c_char, c_void, CString};
use std::ptr::null_mut;

/// Four letters as Apple's sound and device interfaces write them.
const fn code(s: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*s)
}

// ---- which Mac this is ----

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IORegistryEntryFromPath(port: u32, path: *const c_char) -> u32;
    fn IORegistryEntryCreateCFProperty(entry: u32, key: *const NSString, allocator: *const c_void, options: u32) -> *mut NSData;
    fn IOObjectRelease(object: u32) -> i32;
}
unsafe extern "C" {
    fn sysctlbyname(name: *const c_char, old: *mut c_void, len: *mut usize, new: *mut c_void, new_len: usize) -> i32;
}

/// "MacBook Pro (14-inch, Nov 2024)". Macs with an Intel processor do not say it.
fn product_name() -> Option<String> {
    let path = CString::new("IODeviceTree:/product").ok()?;
    let data = unsafe {
        let entry = IORegistryEntryFromPath(0, path.as_ptr());
        if entry == 0 {
            return None;
        }
        let key = NSString::from_str("product-name");
        let data = Retained::from_raw(IORegistryEntryCreateCFProperty(entry, &*key, std::ptr::null(), 0));
        IOObjectRelease(entry);
        data?
    };
    // The registry could hold another type under this name one day.
    if !unsafe { msg_send![&*data, isKindOfClass: AnyClass::get(c"NSData")?] } {
        return None;
    }
    let text = String::from_utf8_lossy(&data.to_vec()).trim_matches('\0').trim().to_string();
    (!text.is_empty()).then_some(text)
}

/// "MacBookPro16,1" or "Mac16,8".
fn model_code() -> String {
    let mut text = [0u8; 64];
    let mut len = text.len();
    let ok = unsafe { sysctlbyname(c"hw.model".as_ptr(), text.as_mut_ptr().cast(), &mut len, null_mut(), 0) } == 0;
    if ok { String::from_utf8_lossy(&text[..len.min(text.len())]).trim_matches('\0').to_string() } else { String::new() }
}

pub fn mac() -> Option<Mac> {
    Mac::from_name(&product_name().unwrap_or_else(model_code))
}

// ---- microphones ----

#[repr(C)]
struct Address {
    selector: u32,
    scope: u32,
    element: u32,
}
#[link(name = "CoreAudio", kind = "framework")]
unsafe extern "C" {
    fn AudioObjectGetPropertyDataSize(id: u32, at: *const Address, qualifier_size: u32, qualifier: *const c_void, size: *mut u32) -> i32;
    fn AudioObjectGetPropertyData(id: u32, at: *const Address, qualifier_size: u32, qualifier: *const c_void, size: *mut u32, data: *mut c_void) -> i32;
    fn AudioObjectSetPropertyData(id: u32, at: *const Address, qualifier_size: u32, qualifier: *const c_void, size: u32, data: *const c_void) -> i32;
    fn AudioObjectIsPropertySettable(id: u32, at: *const Address, settable: *mut u8) -> i32;
}
const SYSTEM: u32 = 1;
const WHOLE: Address = Address { selector: 0, scope: code(b"glob"), element: 0 };
const VOLUME: Address = Address { selector: code(b"volm"), scope: code(b"inpt"), element: 0 };
const MUTE: Address = Address { selector: code(b"mute"), scope: code(b"inpt"), element: 0 };

fn audio(result: i32) -> Result<()> {
    if result == 0 { Ok(()) } else { Err("macOS did not answer about this microphone. It may no longer be connected".into()) }
}
fn size(id: u32, at: &Address) -> usize {
    let mut size = 0;
    if unsafe { AudioObjectGetPropertyDataSize(id, at, 0, std::ptr::null(), &mut size) } == 0 { size as usize } else { 0 }
}
fn get<T: Copy + Default>(id: u32, at: &Address) -> Result<T> {
    let (mut value, mut size) = (T::default(), std::mem::size_of::<T>() as u32);
    audio(unsafe { AudioObjectGetPropertyData(id, at, 0, std::ptr::null(), &mut size, (&mut value as *mut T).cast()) })?;
    Ok(value)
}
fn set<T>(id: u32, at: &Address, value: T) -> Result<()> {
    audio(unsafe { AudioObjectSetPropertyData(id, at, 0, std::ptr::null(), std::mem::size_of::<T>() as u32, (&value as *const T).cast()) })
}
fn settable(id: u32, at: &Address) -> bool {
    let mut yes = 0;
    unsafe { AudioObjectIsPropertySettable(id, at, &mut yes) == 0 && yes != 0 }
}
fn text(id: u32, selector: &[u8; 4]) -> Option<String> {
    let (mut value, mut size): (*mut NSString, u32) = (null_mut(), std::mem::size_of::<*mut NSString>() as u32);
    let at = Address { selector: code(selector), ..WHOLE };
    let result = unsafe { AudioObjectGetPropertyData(id, &at, 0, std::ptr::null(), &mut size, (&mut value as *mut *mut NSString).cast()) };
    let value = unsafe { Retained::from_raw(value) };
    (result == 0).then_some(())?;
    Some(value?.to_string())
}
fn inputs() -> Vec<u32> {
    let at = Address { selector: code(b"dev#"), ..WHOLE };
    let mut all = vec![0u32; size(SYSTEM, &at) / 4];
    let mut size_now = (all.len() * 4) as u32;
    if unsafe { AudioObjectGetPropertyData(SYSTEM, &at, 0, std::ptr::null(), &mut size_now, all.as_mut_ptr().cast()) } != 0 {
        return vec![];
    }
    all.truncate(size_now as usize / 4);
    all.retain(|id| size(*id, &Address { selector: code(b"stm#"), scope: code(b"inpt"), element: 0 }) > 0);
    all
}

/// How something is attached. A phone nearby, and what programs add, are not things on the desk.
fn attached(device: &mut Device, transport: u32) {
    device.built_in = transport == code(b"bltn");
    device.quiet = [b"virt", b"grup", b"ccwd", b"ccwl"].map(code).contains(&transport);
}

struct Input(u32);
impl Microphone for Input {
    fn level(&self) -> Result<Level> {
        let volume: f32 = get(self.0, &VOLUME)?;
        Ok(Level { percent: (volume * 100.0).round().clamp(0.0, 100.0) as u8, muted: get::<u32>(self.0, &MUTE)? != 0 })
    }
    fn set_percent(&self, percent: u8) -> Result<()> {
        set(self.0, &VOLUME, f32::from(percent) / 100.0)
    }
    fn set_muted(&self, muted: bool) -> Result<()> {
        set(self.0, &MUTE, u32::from(muted))
    }
    fn peak(&self) -> Result<f32> {
        Err("macOS tells how loud a microphone is only to a program that listens to it".into())
    }
}
pub fn with_microphone<T>(path: &str, job: impl FnOnce(&dyn Microphone) -> Result<T>) -> Result<T> {
    let id = inputs().into_iter().find(|id| text(*id, b"uid ").as_deref() == Some(path)).ok_or("The device is no longer connected")?;
    job(&Input(id))
}

pub fn devices() -> Vec<Device> {
    let mut all = cameras();
    for id in inputs() {
        let (Some(path), Some(name)) = (text(id, b"uid "), text(id, b"lnam")) else { continue };
        let mut d = Device::new(Kind::Microphone, name, path);
        d.hardware = settable(id, &VOLUME) && settable(id, &MUTE);
        attached(&mut d, get(id, &Address { selector: code(b"tran"), ..WHOLE }).unwrap_or(0));
        all.push(d);
    }
    all
}

// ---- cameras ----

fn cameras() -> Vec<Device> {
    let Some(video) = (unsafe { AVMediaTypeVideo }) else { return vec![] };
    // The newer way wants the names of all types, and some of them only exist in newer versions of macOS.
    #[allow(deprecated)]
    let all = unsafe { AVCaptureDevice::devicesWithMediaType(video) };
    all.iter()
        // The view of the desk is another picture of the same camera.
        .filter(|c| !unsafe { c.deviceType() }.to_string().contains("DeskView"))
        .map(|c| unsafe {
            let mut d = Device::new(Kind::Camera, c.localizedName().to_string(), c.uniqueID().to_string());
            // macOS sets exposure, focus and white balance by itself and lets nobody change them on these cameras.
            d.hardware = false;
            attached(&mut d, c.transportType() as u32);
            d.quiet |= c.isContinuityCamera();
            d
        })
        .collect()
}

// ---- the keyboard light ----

/// Apple's own client for the light under the keys, the one Control Center uses. It is not documented, so it can change or
/// go with any update of macOS: everything is looked up while the program runs, and without it there is no such control.
struct Keys {
    client: Retained<AnyObject>,
    id: u64,
}
impl Keys {
    fn find() -> Option<Self> {
        let place = NSString::from_str("/System/Library/PrivateFrameworks/CoreBrightness.framework");
        let class = unsafe {
            if !NSBundle::bundleWithPath(&place)?.load() {
                return None;
            }
            AnyClass::get(c"KeyboardBrightnessClient")?
        };
        // Name, what it takes and what it gives. One that changed is as good as gone.
        let known: [(Sel, &str); 9] = [
            (sel!(copyKeyboardBacklightIDs), "@@:"),
            (sel!(isKeyboardBuiltIn:), "B@:Q"),
            (sel!(brightnessForKeyboard:), "f@:Q"),
            (sel!(setBrightness:forKeyboard:), "B@:fQ"),
            (sel!(isAutoBrightnessEnabledForKeyboard:), "B@:Q"),
            (sel!(enableAutoBrightness:forKeyboard:), "B@:BQ"),
            (sel!(idleDimTimeForKeyboard:), "d@:Q"),
            (sel!(setIdleDimTime:forKeyboard:), "B@:dQ"),
            (sel!(isBacklightSuppressedOnKeyboard:), "B@:Q"),
        ];
        for (name, shape) in known {
            let method = class.instance_method(name)?;
            let mut own = method.return_type().to_string_lossy().into_owned();
            for i in 0..method.arguments_count() {
                own += &method.argument_type(i)?.to_string_lossy();
            }
            // BOOL is a char on Macs with an Intel processor.
            if own.replace('c', "B") != shape {
                return None;
            }
        }
        unsafe {
            let client: Option<Retained<AnyObject>> = msg_send![class, new];
            let client = client?;
            let ids: Option<Retained<objc2_foundation::NSArray<objc2_foundation::NSNumber>>> = msg_send![&*client, copyKeyboardBacklightIDs];
            let id = ids?.iter().map(|n| n.as_u64()).find(|id| msg_send![&*client, isKeyboardBuiltIn: *id])?;
            Some(Self { client, id })
        }
    }
}
fn took(ok: bool) -> Result<()> {
    if ok { Ok(()) } else { Err("macOS did not take the change to the keyboard light".into()) }
}
impl Light for Keys {
    fn now(&self) -> Result<Glow> {
        let (c, id) = (&*self.client, self.id);
        unsafe {
            let level: f32 = msg_send![c, brightnessForKeyboard: id];
            let rest: f64 = msg_send![c, idleDimTimeForKeyboard: id];
            let auto: bool = msg_send![c, isAutoBrightnessEnabledForKeyboard: id];
            Ok(Glow { percent: (level * 100.0).round().clamp(0.0, 100.0) as u8, auto, rest: rest.round().max(0.0) as u32 })
        }
    }
    fn bright_room(&self) -> bool {
        unsafe { msg_send![&*self.client, isBacklightSuppressedOnKeyboard: self.id] }
    }
    fn set_percent(&self, percent: u8) -> Result<()> {
        took(unsafe { msg_send![&*self.client, setBrightness: f32::from(percent) / 100.0, forKeyboard: self.id] })
    }
    fn set_auto(&self, on: bool) -> Result<()> {
        took(unsafe { msg_send![&*self.client, enableAutoBrightness: on, forKeyboard: self.id] })
    }
    fn set_rest(&self, seconds: u32) -> Result<()> {
        took(unsafe { msg_send![&*self.client, setIdleDimTime: f64::from(seconds), forKeyboard: self.id] })
    }
}
pub fn has_light() -> bool {
    Keys::find().is_some()
}
pub fn with_light<T>(job: impl FnOnce(&dyn Light) -> Result<T>) -> Result<T> {
    job(&Keys::find().ok_or("This version of macOS has no keyboard light that Desktopus can reach")?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_phone_nearby_and_what_programs_add_are_quiet() {
        let of = |t: &[u8; 4]| {
            let mut d = Device::new(Kind::Microphone, "M".into(), "m".into());
            attached(&mut d, code(t));
            (d.built_in, d.quiet)
        };
        assert_eq!([b"bltn", b"usb ", b"virt", b"grup", b"ccwd"].map(of), [(true, false), (false, false), (false, true), (false, true), (false, true)]);
    }
    /// Reads this Mac and changes nothing. A computer in the cloud has none of these, which is fine too.
    #[test]
    fn this_mac_can_be_read() {
        assert!(!model_code().is_empty());
        for d in devices() {
            assert!(!d.name.is_empty() && !d.path.is_empty());
            if d.kind == Kind::Microphone && d.hardware {
                assert!(with_microphone(&d.path, |m| m.level()).unwrap().percent <= 100);
            }
        }
        if has_light() {
            assert!(with_light(|l| l.now()).unwrap().percent <= 100);
        }
    }
}
