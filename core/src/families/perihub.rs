//! Devices that PeriHub knows (https://github.com/hex-dump/perihub, MIT). Its drivers are in
//! `vendor/perihub-core`; this file translates between them and Desktopus's own model.
//!
//! PeriHub's own rules stay in force: each driver has a list of commands it may send, checks every
//! value, reads a change back and undoes it when it did not take. Desktopus never uses a device it
//! cannot read back: those are shown and not changed.
use crate::definition::{Connection, Definition, Family, Kind, Match, Support, SCHEMA};
use crate::hid::{Bus, Interface};
use crate::keycodes;
use crate::model::*;
use crate::scan::{Found, Status};
use crate::Result;
use perihub_core::apex::{self, keys as apex_keys, Apex3Tkl, KeyBinding};
use perihub_core::corsair::{self, device::CorsairTask, models as corsair_models, BragiDevice};
use perihub_core::g300::{self, FeatureDevice, FeatureSource, G300Button, G300Settings, G300Task};
use perihub_core::hid_descriptor::MAX_DESCRIPTOR;
use perihub_core::hidpp::profile::{ButtonAction, LedEffect, ProfileSettings, SpecialFunction};
use perihub_core::hidpp::receiver::{self, Presence, UnsupportedDevice};
use perihub_core::hidpp::{direct, models as mice, Access, BatteryState, DpiCapabilities, HidppDevice, Transport};
use perihub_core::mouse::{MouseState, MouseTask};
use perihub_core::peripheral::task::{driver, Identity, PeripheralTask};
use perihub_core::peripheral::{self, Effect, KeyAction, Protocol, Settings};
use perihub_core::{config, confirmed, manager, writes, Error, Rgb};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

pub use perihub_core::peripheral::Hid;

type Hub<T> = perihub_core::Result<T>;

const LOGITECH: u16 = 0x046d;
const STEELSERIES: u16 = 0x1038;
const RAW: &str = "perihub";

fn text(e: Error) -> String {
    let e = e.to_string();
    let mut c = e.chars();
    c.next().map(|first| first.to_uppercase().chain(c).collect()).unwrap_or_default()
}

// ---- Which devices ----

#[derive(Clone, Copy)]
enum Known {
    Peripheral(&'static peripheral::Model),
    /// A Logitech mouse with onboard profiles, on its cable or over Bluetooth.
    Mouse(&'static mice::MouseModel),
    Bluetooth(&'static mice::MouseModel),
    Direct(&'static direct::DirectModel),
    Receiver(u16),
    G300,
    Corsair(&'static corsair_models::CorsairModel),
    CorsairReceiver(u16, &'static str),
    Apex3Tkl,
    /// Named, never opened.
    Apex3,
}

/// What PeriHub says about a model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    /// Tested on real hardware.
    Supported,
    Experimental,
    ReadOnly,
    /// Depends on the memory format the mouse reports.
    ByMemoryFormat,
    /// Not opened: typed keys could come through the same channel, or nothing is known about it.
    Closed,
}

/// These ids belong to Desktopus's own families, whatever PeriHub's tables hold.
fn ours(vid: u16, pid: u16) -> bool {
    matches!(vid, 0x1d57 | 0x2dc8) || (vid == 0x320f && matches!(pid, 0x5055 | 0x5088))
}

fn find(vid: u16, pid: u16) -> Option<Known> {
    if ours(vid, pid) {
        return None;
    }
    if let Some(m) = peripheral::find(vid, pid) {
        return Some(Known::Peripheral(m));
    }
    match vid {
        LOGITECH if pid == g300::PRODUCT_ID => Some(Known::G300),
        LOGITECH if receiver::is_receiver(pid) => Some(Known::Receiver(pid)),
        LOGITECH => mice::find(pid)
            .map(Known::Mouse)
            .or_else(|| mice::find_bluetooth(pid).map(Known::Bluetooth))
            .or_else(|| direct::find(pid).map(Known::Direct)),
        STEELSERIES if pid == manager::APEX_3_TKL => Some(Known::Apex3Tkl),
        STEELSERIES if pid == manager::APEX_3 => Some(Known::Apex3),
        corsair::CORSAIR => corsair_models::find(pid)
            .map(Known::Corsair)
            .or_else(|| corsair_models::RECEIVERS.iter().find(|r| r.0 == pid).map(|r| Known::CorsairReceiver(r.0, r.1))),
        _ => None,
    }
}

fn kind_of(k: peripheral::Kind) -> Kind {
    if k == peripheral::Kind::Mouse { Kind::Mouse } else { Kind::Keyboard }
}

impl Known {
    fn vendor(&self) -> &'static str {
        match self {
            Known::Peripheral(m) => m.brand,
            Known::Corsair(_) | Known::CorsairReceiver(..) => "Corsair",
            Known::Apex3Tkl | Known::Apex3 => "SteelSeries",
            _ => "Logitech",
        }
    }

    fn name(&self) -> &'static str {
        match self {
            Known::Peripheral(m) => m.name,
            Known::Mouse(m) | Known::Bluetooth(m) => m.name,
            Known::Direct(m) => m.name,
            Known::Receiver(pid) => receiver::name(*pid),
            Known::G300 => "G300",
            Known::Corsair(m) => m.name,
            Known::CorsairReceiver(_, name) => name,
            Known::Apex3Tkl => "Apex 3 TKL",
            Known::Apex3 => "Apex 3",
        }
    }

    /// `None` for a receiver: it depends on what is paired with it.
    fn kind(&self) -> Option<Kind> {
        match self {
            Known::Peripheral(m) => Some(kind_of(m.kind)),
            Known::Mouse(_) | Known::Bluetooth(_) | Known::G300 => Some(Kind::Mouse),
            Known::Direct(m) if m.kind == direct::DirectKind::Mouse => Some(Kind::Mouse),
            Known::Corsair(m) if m.kind == corsair_models::Kind::Mouse => Some(Kind::Mouse),
            Known::Receiver(_) | Known::CorsairReceiver(..) => None,
            _ => Some(Kind::Keyboard),
        }
    }

    fn level(&self, linux: bool) -> Level {
        let corsair = |id| {
            if confirmed::usb_confirmed(corsair::CORSAIR, id) {
                Level::Supported
            } else if corsair_models::reads_only(id) {
                Level::ReadOnly
            } else {
                Level::Experimental
            }
        };
        match self {
            Known::Peripheral(m) if linux && !peripheral::opened_on_linux(m) => Level::Closed,
            Known::Peripheral(m) if confirmed::model_confirmed(m.vendor_id, m.product_ids) => Level::Supported,
            Known::Peripheral(m) if driver(m).commands().iter().all(|c| c.effect == Effect::Read) => Level::ReadOnly,
            Known::Peripheral(_) => Level::Experimental,
            Known::Mouse(m) if m.verified => Level::Supported,
            Known::Mouse(_) | Known::Bluetooth(_) => Level::ByMemoryFormat,
            Known::Direct(m) if linux && m.typing => Level::Closed,
            Known::Direct(m) if m.drive => Level::Experimental,
            Known::Direct(_) => Level::ReadOnly,
            Known::Receiver(id) if linux && receiver::closed_on_linux(*id) => Level::Closed,
            Known::Receiver(id) if receiver::reads_only(*id) => Level::ReadOnly,
            Known::Receiver(_) => Level::Experimental,
            Known::G300 | Known::Apex3Tkl => Level::Supported,
            Known::Corsair(m) => corsair(m.product_id),
            Known::CorsairReceiver(id, _) => corsair(*id),
            Known::Apex3 => Level::Closed,
        }
    }

    /// Desktopus can change something on it: its settings can be read, backed up and checked.
    fn changes(&self, linux: bool) -> bool {
        if matches!(self.level(linux), Level::ReadOnly | Level::Closed) {
            return false;
        }
        match self {
            // The driver of a confirmed model can still be one that only reads.
            Known::Peripheral(m) => {
                let d = driver(m);
                d.readable() && d.commands().iter().any(|c| c.effect != Effect::Read)
            }
            // Only lights that last while a program holds them, and that cannot be read.
            Known::Corsair(_) | Known::CorsairReceiver(..) | Known::Direct(_) => false,
            _ => true,
        }
    }
}

const LINUX: bool = cfg!(target_os = "linux");

/// Two of the same model: nothing here tells which one a channel belongs to.
fn twins(list: &[Interface]) -> bool {
    let twice = |same: &dyn Fn(&Interface, &Interface) -> bool| list.iter().enumerate().any(|(i, a)| list[i + 1..].iter().any(|b| same(a, b)));
    if LINUX {
        return twice(&|a, b| a.number == b.number && a.path != b.path);
    }
    // \\?\HID#VID_046D&PID_C08B&MI_01&Col02#<one per unit>#{...}
    twice(&|a, b| match (a.path.split('#').nth(1), b.path.split('#').nth(1)) {
        (Some(x), Some(y)) => a.path != b.path && x.eq_ignore_ascii_case(y),
        _ => false,
    })
}

/// Fills in what PeriHub knows about the device. `false`: PeriHub does not know it.
pub fn identify(bus: &dyn Bus, list: &[Interface], f: &mut Found) -> bool {
    let (vid, pid) = (list[0].vid, list[0].pid);
    let Some(known) = find(vid, pid) else { return false };
    // A VIA keyboard that PeriHub would not change is better off with its VIA file.
    if crate::families::via::interface(list).is_some() && !known.changes(LINUX) {
        return false;
    }
    f.vendor = known.vendor().into();
    f.name = known.name().into();
    f.kind = known.kind().or(f.kind);
    f.definition = Some(format!("perihub-{vid:04x}-{pid:04x}"));
    let connection = match known {
        Known::Receiver(_) | Known::CorsairReceiver(..) => Some(Connection::Receiver),
        Known::Peripheral(m) if matches!(m.protocol, peripheral::Protocol::SinowealthReceiver) => Some(Connection::Receiver),
        Known::Bluetooth(_) => Some(Connection::Bluetooth),
        // PeriHub lists the ids on a cable and on a receiver together.
        Known::Peripheral(_) => None,
        _ => Some(Connection::Usb),
    };
    f.connection = crate::scan::known_connection(list, connection).or(f.connection);
    f.status = Status::Recognised;
    let level = known.level(LINUX);
    if level == Level::Closed {
        f.hint = match known {
            Known::Apex3 => "PeriHub knows this keyboard by name only.".into(),
            _ => "Desktopus does not open it on Linux, because what you type could come through the same channel.".into(),
        };
        return true;
    }
    if twins(list) {
        f.hint = "Two of the same device are connected. Unplug one, so that Desktopus changes the right one.".into();
        return true;
    }
    let mut changes = known.changes(LINUX);
    let mut supported = level == Level::Supported;
    if matches!(known, Known::Receiver(_) | Known::CorsairReceiver(..)) {
        match behind(bus, list, known) {
            Ok(b) => {
                f.name = b.name;
                f.kind = b.kind;
                f.battery = b.battery;
                f.definition = Some(format!("perihub-{vid:04x}-{pid:04x}-{:04x}", b.id));
                changes = b.changes;
                supported &= b.changes;
            }
            Err(e) => {
                f.status = Status::Asleep;
                f.hint = e;
                return true;
            }
        }
    }
    f.status = if changes { Status::Ready } else { Status::ReadOnly };
    f.read_tested = supported;
    f.write_tested = supported && changes;
    f.hint = match (level, changes) {
        (Level::Supported, true) => "Support comes from PeriHub, where someone tested it on the real device.",
        (Level::ByMemoryFormat, _) => "Support comes from PeriHub. What can be changed depends on the memory of the mouse.",
        (Level::ReadOnly, _) => "Support comes from PeriHub, which only reads this model.",
        (_, true) => "Support comes from PeriHub, where it counts as experimental.",
        (_, false) => "Support comes from PeriHub. Desktopus only reads it, because it cannot read back what it would change.",
    }
    .into();
    if let (Known::Peripheral(m), true) = (known, changes) {
        let d = driver(m);
        if !d.can_save() && !d.changes_stay() {
            f.hint += " Changes last until you unplug it.";
        }
    }
    true
}

/// The definition the rest of Desktopus sees for one of these devices.
pub fn definition(id: &str) -> Option<Definition> {
    let mut parts = id.strip_prefix("perihub-")?.split('-');
    let mut hex = || u16::from_str_radix(parts.next()?, 16).ok();
    let (vid, pid) = (hex()?, hex()?);
    let known = find(vid, pid)?;
    let supported = known.level(LINUX) == Level::Supported;
    Some(Definition {
        model3d: None,
        schema: SCHEMA,
        id: id.into(),
        name: known.name().into(),
        vendor: known.vendor().into(),
        kind: known.kind().unwrap_or(Kind::Mouse),
        family: Family::Perihub,
        matches: vec![Match { vid: format!("{vid:04x}"), pid: format!("{pid:04x}"), model_byte: None, reported_id: None, shared_id: false, connection: None }],
        support: Support { read_tested: supported, write_tested: supported && known.changes(LINUX), untried: vec![] },
        keyboard: None,
        mouse_buttons: vec![],
        controller: None,
        notes: String::new(),
        credits: vec!["PeriHub, https://github.com/hex-dump/perihub".into()],
        own: false,
    })
}

// ---- The list of models ----

#[derive(Clone, Serialize)]
pub struct Listed {
    pub vendor: &'static str,
    pub name: &'static str,
    /// `None` for a receiver.
    pub kind: Option<Kind>,
    pub ids: Vec<String>,
    pub windows: Level,
    pub linux: Level,
    /// Desktopus can change something on it, on at least one of the two.
    pub changes: bool,
    pub from: &'static str,
}

/// Every model Desktopus takes from PeriHub.
pub fn models() -> Vec<Listed> {
    let mut all: Vec<(Known, Vec<(u16, u16)>)> = vec![];
    for m in peripheral::models() {
        all.push((Known::Peripheral(m), m.product_ids.iter().map(|p| (m.vendor_id, *p)).collect()));
    }
    for m in mice::MODELS {
        let mut ids: Vec<u16> = vec![m.product_id];
        ids.extend(m.wireless_id.filter(|id| *id != m.product_id));
        ids.extend(m.bluetooth_id);
        all.push((Known::Mouse(m), ids.into_iter().map(|p| (LOGITECH, p)).collect()));
    }
    all.extend(direct::DIRECT.iter().map(|m| (Known::Direct(m), vec![(LOGITECH, m.product_id)])));
    all.extend(receiver::RECEIVERS.iter().map(|p| (Known::Receiver(*p), vec![(LOGITECH, *p)])));
    all.push((Known::G300, vec![(LOGITECH, g300::PRODUCT_ID)]));
    all.extend(corsair_models::MODELS.iter().map(|m| (Known::Corsair(m), vec![(corsair::CORSAIR, m.product_id)])));
    all.extend(corsair_models::RECEIVERS.iter().map(|r| (Known::CorsairReceiver(r.0, r.1), vec![(corsair::CORSAIR, r.0)])));
    all.push((Known::Apex3Tkl, vec![(STEELSERIES, manager::APEX_3_TKL)]));
    all.push((Known::Apex3, vec![(STEELSERIES, manager::APEX_3)]));
    let mut out: Vec<Listed> = all
        .into_iter()
        .filter_map(|(k, ids)| {
            let ids: Vec<String> = ids.into_iter().filter(|(v, p)| !ours(*v, *p)).map(|(v, p)| format!("{v:04x}:{p:04x}")).collect();
            (!ids.is_empty()).then(|| Listed {
                vendor: k.vendor(),
                name: k.name(),
                kind: k.kind(),
                ids,
                windows: k.level(false),
                linux: k.level(true),
                changes: k.changes(false) || k.changes(true),
                from: "PeriHub",
            })
        })
        .collect();
    out.sort_by_key(|l| (l.vendor.to_lowercase(), l.name.to_lowercase(), l.ids.clone()));
    out
}

pub fn listed() -> Vec<Value> {
    models().into_iter().map(|m| json!(m)).collect()
}

/// The second half of docs/devices.md.
pub fn table() -> String {
    let all = models();
    let mut out = String::from(
        "\n# From PeriHub\n\nThese models come from [PeriHub](https://github.com/hex-dump/perihub), and so do the levels:\n\n\
         - **supported**: someone tested it on the real device.\n\
         - **experimental**: built from documentation. Desktopus asks before the first change.\n\
         - **by memory**: a Logitech mouse whose memory format decides. Desktopus asks before the first change.\n\
         - **read only**: nothing is changed.\n\
         - **closed**: not opened. On Linux, what you type could come through the same channel.\n\n\
         \"Changes\" says whether Desktopus can change anything on it. It leaves out devices that cannot report their settings.\n\n",
    );
    let word = |l: Level| match l {
        Level::Supported => "supported",
        Level::Experimental => "experimental",
        Level::ReadOnly => "read only",
        Level::ByMemoryFormat => "by memory",
        Level::Closed => "closed",
    };
    out += "| Models | Supported | Experimental | By memory | Read only | Closed | Changes in Desktopus |\n|---|---|---|---|---|---|---|\n";
    for (os, linux) in [("Windows", false), ("Linux", true)] {
        let level = |m: &Listed| if linux { m.linux } else { m.windows };
        let n = |l: Level| all.iter().filter(|m| level(m) == l).count();
        let changes = all.iter().filter(|m| m.changes && !matches!(level(m), Level::Closed | Level::ReadOnly)).count();
        out += &format!(
            "| {os} | {} | {} | {} | {} | {} | {changes} of {} |\n",
            n(Level::Supported), n(Level::Experimental), n(Level::ByMemoryFormat), n(Level::ReadOnly), n(Level::Closed), all.len()
        );
    }
    out += "\n| Device | Kind | USB ids | Windows | Linux | Changes |\n|---|---|---|---|---|---|\n";
    for m in all {
        let kind = m.kind.map_or("receiver".into(), |k| format!("{k:?}").to_lowercase());
        let ids: Vec<String> = m.ids.iter().map(|i| format!("`{i}`")).collect();
        out += &format!(
            "| {} {} | {kind} | {} | {} | {} | {} |\n",
            m.vendor, m.name, ids.join(", "), word(m.windows), word(m.linux), if m.changes { "yes" } else { "no" }
        );
    }
    out
}

// ---- Opening ----

/// The same channel for the drivers that ask for another trait.
struct Wire(Box<dyn Hid>);

impl Transport for Wire {
    fn write(&self, data: &[u8]) -> Hub<()> {
        self.0.write(data).map(|_| ())
    }
    fn read_timeout(&self, buf: &mut [u8], millis: i32) -> Hub<usize> {
        self.0.read_timeout(buf, millis)
    }
}

impl Hid for Wire {
    fn write(&self, data: &[u8]) -> Hub<usize> {
        self.0.write(data)
    }
    fn read_timeout(&self, buf: &mut [u8], millis: i32) -> Hub<usize> {
        self.0.read_timeout(buf, millis)
    }
    fn send_feature(&self, data: &[u8]) -> Hub<()> {
        self.0.send_feature(data)
    }
    fn get_feature(&self, buf: &mut [u8]) -> Hub<usize> {
        self.0.get_feature(buf)
    }
}

impl FeatureSource for Wire {
    fn get_feature(&self, buf: &mut [u8]) -> Hub<usize> {
        self.0.get_feature(buf)
    }
}

impl FeatureDevice for Wire {
    fn send_feature(&self, data: &[u8]) -> Hub<()> {
        self.0.send_feature(data)
    }
}

/// Held while a device is open. PeriHub has one switch for all devices that refuses every change;
/// it is on at all times except while Desktopus applies a change.
struct Turn(#[allow(dead_code)] MutexGuard<'static, ()>);

impl Turn {
    fn take(write: bool, home: &Path) -> Self {
        static BUSY: Mutex<()> = Mutex::new(());
        let turn = Turn(BUSY.lock().unwrap_or_else(PoisonError::into_inner));
        config::set_config_dir(home.join("perihub"));
        writes::set_read_only(!write);
        turn
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        writes::set_read_only(true);
    }
}

fn pick(list: &[Interface], wanted: impl Fn(&Interface) -> bool) -> Option<&Interface> {
    list.iter().find(|i| wanted(i))
}

const NO_CHANNEL: &str = "Its settings channel was not found. Unplug it and plug it in again.";

fn wire(bus: &dyn Bus, i: Option<&Interface>) -> Result<Wire> {
    Ok(Wire(bus.open_perihub(i.ok_or(NO_CHANNEL)?)?))
}

/// The channel a driver uses and, where it needs one, the second channel. The rules are those of PeriHub's manager.
type Channels = (Box<dyn Hid>, Option<Box<dyn Hid>>);

fn channels(bus: &dyn Bus, list: &[Interface], model: &peripheral::Model) -> Result<Channels> {
    use Protocol::*;
    let legacy = matches!(model.protocol, CorsairLegacy(_) | CorsairLegacyMouse(_));
    let by_usage = |i: &Interface| model.usage_page == Some(i.usage_page) && (!legacy || model.interface == Some(i.number));
    let by_number = |i: &Interface| model.interface == Some(i.number);
    let private = |i: &Interface| i.usage_page >= 0xff00;
    let mut main = pick(list, |i| private(i) && by_usage(i))
        .or_else(|| pick(list, by_usage))
        .or_else(|| pick(list, |i| private(i) && by_number(i)))
        .or_else(|| pick(list, by_number))
        .ok_or(NO_CHANNEL)?;
    let same = |usage: u16, page: u16| pick(list, |i| i.number == main.number && i.usage_page == page && i.usage == usage);
    let second;
    match model.protocol {
        LogitechHidpp10(_) => {
            second = same(1, 0xff00);
            main = same(2, 0xff00).unwrap_or(main);
        }
        LogitechG213 | LogitechProKda => {
            let of = |long: bool| {
                pick(list, |i| {
                    i.number == main.number
                        && match model.protocol {
                            LogitechG213 => long && peripheral::logitech_g213::is_command_collection(i.usage_page, i.usage),
                            _ => peripheral::logitech_pro_kda::is_collection(i.usage_page, i.usage, long),
                        }
                })
            };
            second = of(false);
            main = of(true).ok_or(NO_CHANNEL)?;
        }
        CorsairLegacyMouse(_) => {
            second = pick(list, |i| i.number == 0 && ((i.usage_page, i.usage) == (0xffc2, 3) || (LINUX && i.usage_page == 1)));
        }
        _ => second = None,
    }
    if model.kind == peripheral::Kind::Keyboard && peripheral::node_carries_typing(&main.path) {
        return Err("Desktopus does not open this keyboard, because what you type comes through the same channel".into());
    }
    let open = |i: &Interface| bus.open_perihub(i);
    // Windows gives each of these channels the same numbers, so the report descriptor tells them apart.
    let siblings = || -> Vec<(Box<dyn Hid>, Vec<u8>)> {
        list.iter()
            .filter(|i| i.usage_page == main.usage_page && i.number == main.number)
            .filter_map(|i| {
                let dev = open(i).ok()?;
                let mut buf = vec![0u8; MAX_DESCRIPTOR];
                let n = dev.report_descriptor(&mut buf).unwrap_or(0);
                buf.truncate(n);
                Some((dev, buf))
            })
            .collect()
    };
    let blocks = match model.protocol {
        Sinowealth(_) => Some(peripheral::sinowealth::CONFIG_REPORTS),
        SinowealthReceiver => Some(peripheral::sinowealth_receiver::BLOCK_REPORTS),
        _ => None,
    };
    if let (Some(blocks), false) = (blocks, LINUX) {
        let mut opened: Vec<Option<Box<dyn Hid>>> = vec![];
        let mut roles = vec![];
        for (dev, descriptor) in siblings() {
            roles.push(peripheral::sinowealth::collection_reports(&descriptor, blocks));
            opened.push(Some(dev));
        }
        let (commands, block) = peripheral::sinowealth::pick_collections(&roles).ok_or(NO_CHANNEL)?;
        let block = block.and_then(|i| opened[i].take());
        return Ok((opened[commands].take().ok_or(NO_CHANNEL)?, block));
    }
    if matches!(model.protocol, SinowealthKeyboard) {
        let lights = |d: &(_, Vec<u8>)| peripheral::sinowealth_keyboard::has_lighting_report(&d.1);
        let dev = siblings().into_iter().find(lights).ok_or(NO_CHANNEL)?;
        return Ok((dev.0, None));
    }
    let second = second.filter(|i| i.path != main.path).map(open).transpose()?;
    Ok((open(main)?, second))
}

/// The two halves of a Logitech receiver's settings channel. Linux has one node for both.
fn receiver_ends(list: &[Interface], pid: u16) -> (Option<&Interface>, Option<&Interface>) {
    let whole = |i: &Interface| i.usage_page == 0 && i.number == i32::from(receiver::hidpp_interface(pid));
    let half = |usage| pick(list, move |i| (i.usage_page == 0xff00 && i.usage == usage) || whole(i));
    let long = half(2);
    (long, half(1).filter(|s| Some(&s.path) != long.map(|l| &l.path)))
}

/// The first device behind a Logitech receiver that is awake.
fn open_behind(bus: &dyn Bus, list: &[Interface], pid: u16) -> Result<(HidppDevice, u8)> {
    let (long, short) = receiver_ends(list, pid);
    let slot = {
        let long = wire(bus, long)?;
        let short = short.map(|s| wire(bus, Some(s))).transpose()?;
        let (channel, other): (&dyn Transport, Option<&dyn Transport>) = match &short {
            Some(s) => (s, Some(&long)),
            None => (&long, None),
        };
        let (mut online, mut asleep, mut silent) = (None, false, 0);
        for slot in receiver::SLOTS {
            match receiver::ping_answer(channel, other, slot).map_err(text)?.0 {
                Some(Presence::Online) => {
                    online = Some(slot);
                    break;
                }
                Some(Presence::Asleep) => asleep = true,
                Some(Presence::Empty) => {}
                None => silent += 1,
            }
            if silent == 2 {
                break;
            }
        }
        online.ok_or(if asleep {
            "Move the mouse or press a key to wake it up, then scan again."
        } else {
            "Nothing that Desktopus can read answers behind this receiver. Wake the device up, then scan again."
        })?
    };
    let short = short.map(|s| wire(bus, Some(s))).transpose()?.map(|s| Box::new(s) as Box<dyn Transport>);
    Ok((HidppDevice::behind_receiver(wire(bus, long)?, short, slot, true).map_err(text)?, slot))
}

fn receiver_mouse(dev: &mut HidppDevice, pid: u16) -> Result<Option<&'static mice::MouseModel>> {
    let id = match dev.wireless_id() {
        Err(Error::Unreachable) => return Err(text(Error::Unreachable)),
        id => id.ok().flatten(),
    };
    Ok(id.and_then(mice::find_wireless).filter(|_| !receiver::reads_only(pid)))
}

fn open_corsair_behind(bus: &dyn Bus, list: &[Interface], pid: u16) -> Result<CorsairTask> {
    let mut dev = BragiDevice::new(wire(bus, corsair_channel(list))?, corsair::PACKET);
    for channel in dev.connected_channels().map_err(text)? {
        dev.set_channel(channel);
        let Ok(id) = dev.product_id() else { continue };
        if let Some(m) = corsair_models::behind_own_receiver(pid).or_else(|| corsair_models::find(id)) {
            return CorsairTask::open_behind(dev, m, pid, channel).map_err(text);
        }
    }
    Err("Nothing that Desktopus can read answers behind this receiver. Wake the device up, then scan again.".into())
}

fn corsair_channel(list: &[Interface]) -> Option<&Interface> {
    let control = |i: &Interface| i.number == corsair::CONTROL_INTERFACE;
    pick(list, |i| control(i) && i.usage_page >= 0xff00).or_else(|| pick(list, control))
}

struct Behind {
    name: String,
    kind: Option<Kind>,
    id: u16,
    changes: bool,
    battery: Option<Battery>,
}

fn behind(bus: &dyn Bus, list: &[Interface], known: Known) -> Result<Behind> {
    let _turn = Turn::take(false, &std::env::temp_dir());
    match known {
        Known::CorsairReceiver(pid, _) => {
            let info = open_corsair_behind(bus, list, pid)?.info();
            let mouse = info.kind == corsair_models::Kind::Mouse;
            Ok(Behind {
                name: info.model,
                kind: Some(if mouse { Kind::Mouse } else { Kind::Keyboard }),
                id: info.product_id,
                changes: false,
                battery: info.battery.map(|percent| Battery { percent, charging: false }),
            })
        }
        Known::Receiver(pid) => {
            let (mut dev, _) = open_behind(bus, list, pid)?;
            let battery = hidpp_battery(&mut dev);
            if let Some(m) = receiver_mouse(&mut dev, pid)? {
                return Ok(Behind { name: m.name.into(), kind: Some(Kind::Mouse), id: m.wireless_id.unwrap_or(0), changes: true, battery });
            }
            let mouse = dev.device_type().ok().map(|t| t == 3);
            Ok(Behind {
                name: dev.device_name().unwrap_or_else(|_| receiver::name(pid).into()),
                kind: mouse.map(|m| if m { Kind::Mouse } else { Kind::Keyboard }),
                id: dev.wireless_id().ok().flatten().unwrap_or(0),
                changes: !receiver::reads_only(pid) && sensor_only(&mut dev),
                battery,
            })
        }
        _ => Err(NO_CHANNEL.into()),
    }
}

/// PeriHub's rule for changing the DPI by itself: the mouse has it, and no onboard profiles that would undo it.
fn sensor_only(dev: &mut HidppDevice) -> bool {
    use perihub_core::hidpp::feature::*;
    dev.has_feature(ADJUSTABLE_DPI) && !dev.has_feature(ONBOARD_PROFILES)
}

fn hidpp_battery(dev: &mut HidppDevice) -> Option<Battery> {
    let b = dev.battery().ok().flatten()?;
    Some(Battery { percent: b.percent, charging: b.state != BatteryState::Discharging })
}

enum Session {
    Peripheral(Box<PeripheralTask>),
    Mouse(Box<MouseTask>),
    /// Known only by the features it lists.
    Hidpp(Box<HidppDevice>, Box<UnsupportedDevice>),
    G300(Box<G300Task>),
    Corsair(Box<CorsairTask>),
    Apex(Apex3Tkl),
}

struct Open {
    // Dropped before the turn ends.
    session: Session,
    /// It needs the user's consent, whatever the scan said.
    untested: bool,
    _turn: Turn,
}

fn open(bus: &dyn Bus, list: &[Interface], home: &Path, write: bool) -> Result<Open> {
    let first = list.first().ok_or("The device is no longer connected")?;
    let known = find(first.vid, first.pid).ok_or("PeriHub does not know this device")?;
    let level = known.level(LINUX);
    if level == Level::Closed || twins(list) || (write && level == Level::ReadOnly) {
        return Err("Desktopus does not change settings on this device".into());
    }
    let turn = Turn::take(write, home);
    let mouse = |dev: Hub<HidppDevice>, model| -> Result<Session> {
        let task = dev.map_err(text).and_then(|d| MouseTask::open(d, model, true).map_err(|e| text(e.into())))?;
        Ok(Session::Mouse(Box::new(task)))
    };
    let session = match known {
        Known::Peripheral(m) => {
            let (main, second) = channels(bus, list, m)?;
            let task = PeripheralTask::open(main, second, m, Identity::of(m, first.pid), write).map_err(text)?;
            Session::Peripheral(Box::new(task))
        }
        Known::Mouse(m) => {
            let long = pick(list, |i| (i.usage_page == 0xff00 && i.usage == 2) || (i.usage_page == 0 && i.number == 1));
            mouse(HidppDevice::new(wire(bus, long)?, m.device_index, true), m)?
        }
        Known::Bluetooth(m) => {
            let node = pick(list, |i| (i.usage_page, i.usage) == (0xff43, 0x0202)).or(list.first().filter(|_| LINUX));
            mouse(HidppDevice::over_bluetooth(wire(bus, node)?, true), m)?
        }
        Known::Receiver(pid) => {
            let (mut dev, slot) = open_behind(bus, list, pid)?;
            match receiver_mouse(&mut dev, pid)? {
                Some(m) => mouse(Ok(dev), m)?,
                None => {
                    let mut found = UnsupportedDevice::read(&mut dev, slot).map_err(text)?;
                    found.read_only = receiver::reads_only(pid);
                    Session::Hidpp(Box::new(dev), Box::new(found))
                }
            }
        }
        Known::Direct(m) => {
            let typed = |i: &Interface| (LINUX && m.typing) || list.iter().any(|k| k.path == i.path && (k.usage_page, k.usage) == (1, 6));
            let node = |i: &Interface| i.number == m.interface && (direct::hidpp_collection(i.usage_page) || (m.bluetooth && !m.typing && LINUX));
            let mut nodes: Vec<&Interface> = list.iter().filter(|i| node(i) && !typed(i)).collect();
            nodes.sort_by_key(|i| direct::try_order(i.usage_page, i.usage));
            let mut answers = vec![];
            let found = nodes.into_iter().find_map(|i| {
                let mut again = || {
                    let dev = bus.open_perihub(i).map_err(Error::Invalid)?;
                    Ok(Box::new(Wire(dev)) as Box<dyn Transport>)
                };
                direct::connect(&mut again, m.name, m.bluetooth, &mut answers)
            });
            let (mut dev, index) = found.ok_or("The device did not answer")?;
            let mut found = UnsupportedDevice::read(&mut dev, index).map_err(text)?;
            found.read_only = true;
            Session::Hidpp(Box::new(dev), Box::new(found))
        }
        Known::G300 => {
            let channel = pick(list, |i| i.number == g300::INTERFACE && i.usage_page == g300::USAGE_PAGE)
                .or_else(|| pick(list, |i| i.number == g300::INTERFACE));
            let dev = wire(bus, channel)?;
            let task = if write { G300Task::open(dev, None) } else { G300Task::open_read_only(dev) };
            Session::G300(Box::new(task.map_err(text)?))
        }
        Known::Corsair(m) => {
            let dev = BragiDevice::new(wire(bus, corsair_channel(list))?, m.packet);
            Session::Corsair(Box::new(CorsairTask::open(dev, m).map_err(text)?))
        }
        Known::CorsairReceiver(pid, _) => Session::Corsair(Box::new(open_corsair_behind(bus, list, pid)?)),
        Known::Apex3Tkl => {
            let channel = pick(list, |i| i.number == 1 && ((i.usage_page, i.usage) == (0xffc0, 1) || i.usage_page == 0));
            Session::Apex(Apex3Tkl::new(wire(bus, channel)?))
        }
        Known::Apex3 => return Err("Desktopus cannot read this device yet".into()),
    };
    let untested = match &session {
        Session::Mouse(t) => t.info.experimental || !t.info.verified,
        Session::Hidpp(..) => true,
        _ => level != Level::Supported,
    };
    Ok(Open { session, untested, _turn: turn })
}

// ---- Settings ----

/// What a device holds, in PeriHub's own form. A backup stores it, and a setting's id is a JSON pointer into it.
#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Saved {
    Peripheral { profile: Option<u8>, settings: Settings },
    Mouse { profiles: Vec<ProfileSettings> },
    G300 { profiles: Vec<G300Settings> },
    Apex { brightness: u8, layers: [apex::Layer; 2] },
    Sensor { dpi: [u16; 1] },
    /// Nothing Desktopus could put back.
    Nothing,
}

/// Where the DPI and polling panels write: pointers into [`Saved`].
#[derive(Default)]
struct Paths {
    dpi: Option<String>,
    polling: Option<(String, Vec<(u16, Value)>)>,
}

struct View {
    state: DeviceState,
    saved: Saved,
    paths: Paths,
}

fn setting(id: impl Into<String>, group: &str, name: impl Into<String>, value: Value, kind: SettingKind) -> Setting {
    let shown = value.as_str().map(str::to_string).unwrap_or_else(|| value.to_string());
    Setting { id: id.into(), group: group.into(), name: name.into(), value, shown, kind }
}

fn note(group: &str, name: impl Into<String>, value: impl Into<String>) -> Setting {
    let name = name.into();
    setting(format!("{group}/{name}"), group, name, Value::String(value.into()), SettingKind::Text)
}

impl View {
    fn new(saved: Saved) -> Self {
        View { state: DeviceState::default(), saved, paths: Paths::default() }
    }

    /// A setting picked from the list `list`, which must be there already.
    fn choice(&mut self, id: String, group: &str, name: impl Into<String>, value: Value, list: &str, shown: Option<String>) {
        let known = self.state.choices.get(list).and_then(|l| l.iter().find(|c| c.value == value)).map(|c| c.name.clone());
        let mut s = setting(id, group, name, value, SettingKind::Choice { list: list.into() });
        s.shown = known.or(shown).unwrap_or(s.shown);
        self.state.settings.push(s);
    }

    fn list(&mut self, name: &str, items: Vec<(Value, String)>) {
        self.state.choices.insert(name.into(), items.into_iter().map(|(value, name)| Choice { value, name }).collect());
    }
}

fn dpi_stages(levels: &[u16], active: usize, min: u16, max: u16) -> Option<Dpi> {
    let stages = levels.iter().map(|d| DpiStage { dpi: Some(*d), enabled: true, color: String::new() }).collect();
    (!levels.is_empty()).then_some(Dpi { stages, active: active.min(levels.len() - 1), min, max })
}

fn span(levels: &[u16]) -> (u16, u16) {
    (levels.iter().min().copied().unwrap_or(0), levels.iter().max().copied().unwrap_or(0))
}

fn key_name(usage: u8) -> String {
    match usage {
        0 => "Nothing".into(),
        0x53 => "Num Lock".into(),
        0x54..=0x63 => format!("Keypad {}", ["/", "*", "-", "+", "Enter", "1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "."][usage as usize - 0x54]),
        0x64 => "Extra key next to left Shift".into(),
        _ => keycodes::all()
            .into_iter()
            .find(|k| k.code == u16::from(usage) && usage > 1 && !(0xa8..=0xae).contains(&usage))
            .map_or(format!("Key {usage:02x}"), |k| k.name),
    }
}

const MEDIA: [(u16, &str); 7] =
    [(0xcd, "Play or pause"), (0xb5, "Next"), (0xb6, "Previous"), (0xb7, "Stop"), (0xe2, "Mute"), (0xe9, "Volume up"), (0xea, "Volume down")];

fn media_name(usage: u16) -> String {
    MEDIA.iter().find(|m| m.0 == usage).map_or(format!("Media {usage:04x}"), |m| m.1.into())
}

fn shortcut_name(modifiers: u8, key: u8) -> String {
    let mut parts: Vec<String> = (0..8).filter(|b| modifiers & (1 << b) != 0).map(|b| key_name(0xe0 + b)).collect();
    if key != 0 || parts.is_empty() {
        parts.push(key_name(key));
    }
    parts.join("+")
}

fn key_action_name(a: &KeyAction) -> String {
    match a {
        KeyAction::Key { usage } => key_name(*usage),
        KeyAction::Modifier { bit } => shortcut_name(*bit, 0),
        KeyAction::Media { usage } => media_name(*usage),
        KeyAction::Fn => "Fn".into(),
        KeyAction::Other { bytes } => format!("Unknown ({})", peripheral::hex(bytes)),
    }
}

fn mouse_button(n: u8) -> String {
    ["Left click", "Right click", "Middle click", "Back", "Forward"].get(usize::from(n).wrapping_sub(1)).map_or(format!("Button {n}"), |s| s.to_string())
}

fn view(open: &mut Open) -> Result<View> {
    match &mut open.session {
        Session::Peripheral(t) => Ok(peripheral_view(&t.info)),
        Session::Mouse(t) => {
            let state = t.state().map_err(text)?;
            let battery = t.live().ok().and_then(|l| l.battery);
            let mut v = mouse_view(&t.info, state);
            v.state.battery = battery.map(|b| Battery { percent: b.percent, charging: b.state != BatteryState::Discharging });
            Ok(v)
        }
        Session::Hidpp(dev, found) => hidpp_view(dev, found),
        Session::G300(t) => Ok(g300_view(&t.info().map_err(text)?)),
        Session::Corsair(t) => Ok(corsair_view(&t.info())),
        Session::Apex(k) => apex_view(k),
    }
}

fn peripheral_view(info: &peripheral::PeripheralInfo) -> View {
    let (s, limits) = (&info.settings, &info.limits);
    let mut v = View::new(Saved::Peripheral { profile: info.active_profile, settings: s.clone() });
    let at = |path: String| format!("/peripheral/settings/{path}");
    v.state.firmware = info.firmware.clone();
    v.state.battery = info.battery.map(|b| Battery { percent: b.level, charging: b.charging });
    let (min, max) = limits.dpi.map_or(span(&s.dpi_levels), |d| (d.min, d.max));
    v.state.dpi = dpi_stages(&s.dpi_levels, usize::from(info.active_dpi.unwrap_or(1)).saturating_sub(1), min, max);
    v.state.polling = s.polling_hz.map(|hz| Polling { hz, options: limits.polling_hz.clone() });
    match limits.dpi {
        Some(_) => v.paths.dpi = Some(at("dpi_levels".into())),
        None => v.state.locked.push(Feature::Dpi),
    }
    if limits.polling_hz.is_empty() {
        v.state.locked.push(Feature::Polling);
    } else {
        v.paths.polling = Some((at("polling_hz".into()), limits.polling_hz.iter().map(|hz| (*hz, json!(hz))).collect()));
    }
    if let Some(problem) = &info.problem {
        v.state.settings.push(note("Device", "Not changed", problem.clone()));
    }
    if let Some(p) = info.active_profile {
        v.state.settings.push(note("Device", "Profile in use", p.to_string()));
    }
    for (id, value) in &s.options {
        if let Some(c) = limits.options.iter().find(|c| c.id == id) {
            v.list(id, c.values.iter().map(|(n, l)| (json!(n), l.clone())).collect());
            v.choice(at(format!("options/{id}")), "Options", c.label, json!(value), id, None);
        }
    }
    for (i, led) in s.leds.iter().enumerate() {
        let Some(l) = limits.leds.get(i) else { continue };
        if !l.modes.is_empty() {
            let list = format!("led {i}");
            v.list(&list, l.modes.iter().map(|(n, name)| (json!(n), name.to_string())).collect());
            v.choice(at(format!("leds/{i}/mode")), "Lighting", format!("{}: mode", l.name), json!(led.mode), &list, None);
        }
        if let (Some(step), Some(now)) = (l.brightness_step, led.brightness) {
            let kind = SettingKind::Number { min: 0, max: 100, step: step.into() };
            v.state.settings.push(setting(at(format!("leds/{i}/brightness")), "Lighting", format!("{}: brightness", l.name), json!(now), kind));
        }
        if l.color {
            v.state.settings.push(setting(at(format!("leds/{i}/color")), "Lighting", format!("{}: color", l.name), json!(led.color), SettingKind::Color));
        }
    }
    if let Some(k) = &limits.keys {
        v.list("keys", k.actions.iter().map(|a| (json!(a), key_action_name(a))).collect());
        for (i, now) in s.keys.iter().enumerate() {
            let Some(Some(factory)) = k.factory.get(i) else { continue };
            if now.changeable() {
                v.choice(at(format!("keys/{i}")), "Keys", key_action_name(factory), json!(now), "keys", Some(key_action_name(now)));
            }
        }
    }
    if let Some(k) = &limits.key_colors {
        for (i, color) in s.key_colors.iter().enumerate() {
            let name = k.keys.get(i).and_then(|k| k.as_ref()).map_or(format!("Light {}", i + 1), key_action_name);
            v.state.settings.push(setting(at(format!("key_colors/{i}")), "Key colors", name, json!(color), SettingKind::Color));
        }
    }
    v.state.settings.extend(info.buttons.iter().map(|b| note("Buttons", b.name.clone(), b.action.clone())));
    v.state.settings.extend(info.details.iter().map(|(name, value)| note("Device", name.clone(), value.clone())));
    v
}

fn action_name(a: &ButtonAction) -> String {
    match a {
        ButtonAction::Mouse { button } => mouse_button(*button),
        ButtonAction::Key { modifiers, key } => shortcut_name(*modifiers, *key),
        ButtonAction::Consumer { usage } => media_name(*usage),
        ButtonAction::Disabled => "Nothing".into(),
        ButtonAction::Macro { .. } => "Macro".into(),
        ButtonAction::Special { function } => {
            let all = specials(true, true);
            all.iter().find(|s| s.0 == *function).map_or_else(|| json!(function).as_str().unwrap_or("").replace('_', " "), |s| s.1.into())
        }
        ButtonAction::Raw { bytes } => format!("Unknown ({})", peripheral::hex(bytes)),
    }
}

fn specials(dpi_shift: bool, gshift: bool) -> Vec<(SpecialFunction, &'static str)> {
    use SpecialFunction::*;
    let mut all = vec![
        (DpiUp, "DPI up"),
        (DpiDown, "DPI down"),
        (DpiCycle, "Next DPI level"),
        (DpiDefault, "Starting DPI level"),
        (ProfileNext, "Next profile"),
        (ProfilePrev, "Previous profile"),
        (ProfileCycle, "Cycle through profiles"),
        (TiltLeft, "Scroll left"),
        (TiltRight, "Scroll right"),
    ];
    if dpi_shift {
        all.push((DpiShift, "Hold for the slow DPI level"));
    }
    if gshift {
        all.push((GShift, "Hold for the second set of buttons"));
    }
    all
}

fn effect_name(e: &LedEffect) -> &'static str {
    match e {
        LedEffect::Off => "Off",
        LedEffect::Fixed { .. } => "One color",
        LedEffect::Breathing { .. } => "Breathing",
        LedEffect::Cycle { .. } => "All colors in turn",
        LedEffect::Raw { .. } => "Another effect",
    }
}

fn hz_of(ms: u8) -> u16 {
    if ms == 0 { 0 } else { 1000 / u16::from(ms) }
}

fn mouse_view(info: &perihub_core::mouse::MouseInfo, now: MouseState) -> View {
    let mut v = View::new(Saved::Mouse { profiles: now.profiles.iter().map(|p| p.settings.clone()).collect() });
    v.state.firmware = info.firmware.first().map(|f| f.label());
    if info.host_mode {
        v.state.settings.push(note("Device", "In use by another program", "Close Logitech's software, so that the mouse uses its own profiles."));
    }
    if !info.writable {
        v.state.locked = vec![Feature::Dpi, Feature::Polling];
        v.state.settings.push(note("Device", "Not changed", "PeriHub cannot write the memory format of this mouse on this connection."));
    }
    let actions: Vec<ButtonAction> = (1..=5)
        .map(|button| ButtonAction::Mouse { button })
        .chain(specials(info.onboard.has_dpi_shift, info.onboard.has_gshift).into_iter().map(|(function, _)| ButtonAction::Special { function }))
        .chain(MEDIA.iter().map(|m| ButtonAction::Consumer { usage: m.0 }))
        .chain([ButtonAction::Disabled])
        .collect();
    v.list("actions", actions.iter().map(|a| (json!(a), action_name(a))).collect());
    v.list("rates", info.report_rates_ms.iter().filter(|ms| **ms > 0).map(|ms| (json!(ms), format!("{} Hz", hz_of(*ms)))).collect());
    let active = usize::from(now.active_profile).wrapping_sub(1);
    for (i, p) in now.profiles.iter().enumerate() {
        let s = &p.settings;
        let at = |path: String| format!("/mouse/profiles/{i}/{path}");
        let group = format!("Profile {}{}", p.number, if i == active { ", in use" } else if p.enabled { "" } else { ", switched off" });
        if i == active {
            v.state.dpi = dpi_stages(&s.dpi_levels, now.active_dpi_index.into(), info.dpi.min, info.dpi.max);
            let hz = s.report_rate_hz.unwrap_or_else(|| hz_of(s.report_rate_ms));
            v.state.polling = Some(Polling { hz, options: info.report_rates_ms.iter().map(|ms| hz_of(*ms)).filter(|hz| *hz > 0).collect() });
            if info.writable {
                v.paths.dpi = Some(at("dpi_levels".into()));
                let rates = info.report_rates_ms.iter().map(|ms| (hz_of(*ms), json!(ms))).collect();
                v.paths.polling = Some((at("report_rate_ms".into()), rates));
            }
        }
        if !info.writable {
            let names: Vec<String> = s.dpi_levels.iter().map(u16::to_string).collect();
            v.state.settings.push(note(&group, "DPI levels", names.join(", ")));
            for (n, b) in s.buttons.iter().enumerate() {
                v.state.settings.push(note(&group, format!("Button {}", n + 1), action_name(b)));
            }
            continue;
        }
        if i != active {
            v.choice(at("report_rate_ms".into()), &group, "Polling rate", json!(s.report_rate_ms), "rates", None);
            for (n, dpi) in s.dpi_levels.iter().enumerate() {
                let kind = SettingKind::Number { min: info.dpi.min.into(), max: info.dpi.max.into(), step: info.dpi.step.max(1).into() };
                v.state.settings.push(setting(at(format!("dpi_levels/{n}")), &group, format!("DPI level {}", n + 1), json!(dpi), kind));
            }
        }
        let levels = format!("levels {}", s.dpi_levels.len());
        v.list(&levels, (0..s.dpi_levels.len()).map(|n| (json!(n), format!("Level {}", n + 1))).collect());
        v.choice(at("default_dpi_index".into()), &group, "Starting DPI level", json!(s.default_dpi_index), &levels, None);
        if info.onboard.has_dpi_shift {
            v.choice(at("shift_dpi_index".into()), &group, "Slow DPI level", json!(s.shift_dpi_index), &levels, None);
        }
        let sets = [("buttons", "Button", &s.buttons), ("gshift_buttons", "Second set, button", &s.gshift_buttons)];
        for (path, name, set) in sets.into_iter().take(if info.onboard.has_gshift { 2 } else { 1 }) {
            for (n, b) in set.iter().enumerate() {
                let mut one = setting(at(format!("{path}/{n}")), &group, format!("{name} {}", n + 1), json!(b), SettingKind::Button { list: "actions".into() });
                one.shown = action_name(b);
                v.state.settings.push(one);
            }
        }
        for z in &info.led_zones {
            let Some((slot, led)) = z.slot.and_then(|slot| Some((slot, s.leds.get(usize::from(slot))?))) else { continue };
            let name = if z.location == 2 { "Logo light".into() } else { format!("Light {}", z.index + 1) };
            let color = match led {
                LedEffect::Fixed { color } | LedEffect::Breathing { color, .. } => Some(*color),
                _ => None,
            };
            let fill = color.unwrap_or(Rgb::WHITE);
            let effects = [
                (0, LedEffect::Off),
                (1, LedEffect::Fixed { color: fill }),
                (0x0a, LedEffect::Breathing { color: fill, period_ms: 5000, brightness: 100 }),
                (3, LedEffect::Cycle { period_ms: 5000, brightness: 100 }),
            ];
            let list = format!("profile {i} light {slot}");
            v.list(&list, effects.iter().filter(|(id, _)| z.effects.contains(id)).map(|(_, e)| (json!(e), effect_name(e).into())).collect());
            v.choice(at(format!("leds/{slot}")), &group, format!("{name}: effect"), json!(led), &list, Some(effect_name(led).into()));
            if let Some(c) = color {
                v.state.settings.push(setting(at(format!("leds/{slot}/color")), &group, format!("{name}: color"), json!(c), SettingKind::Color));
            }
        }
    }
    v
}

fn hidpp_view(dev: &mut HidppDevice, found: &UnsupportedDevice) -> Result<View> {
    let mut v = View::new(Saved::Nothing);
    v.state.firmware = found.firmware.first().cloned();
    v.state.battery = hidpp_battery(dev);
    v.state.locked = vec![Feature::Dpi];
    if let Some(caps) = &found.dpi {
        let now = dev.current_dpi().map_err(text)?;
        v.state.dpi = dpi_stages(&[now], 0, caps.min, caps.max);
        if !found.read_only && found.onboard.is_none() {
            v.state.locked.clear();
            v.saved = Saved::Sensor { dpi: [now] };
            v.paths.dpi = Some("/sensor/dpi".into());
        }
    }
    Ok(v)
}

fn g300_button_name(b: &G300Button) -> String {
    match b {
        G300Button::None => "Nothing".into(),
        G300Button::Mouse { button } => mouse_button(*button),
        G300Button::DpiUp => "DPI up".into(),
        G300Button::DpiDown => "DPI down".into(),
        G300Button::DpiCycle => "Next DPI level".into(),
        G300Button::ProfileCycle => "Cycle through profiles".into(),
        G300Button::DpiShift => "Hold for the slow DPI level".into(),
        G300Button::DpiDefault => "Starting DPI level".into(),
        G300Button::Key { modifiers, key } => shortcut_name(*modifiers, *key),
        G300Button::Unknown { code, .. } => format!("Unknown ({code:02x})"),
    }
}

fn g300_view(info: &g300::G300Info) -> View {
    let mut v = View::new(Saved::G300 { profiles: info.profiles.iter().map(|p| p.settings()).collect() });
    use G300Button::*;
    let actions = (1..=5).map(|button| Mouse { button }).chain([DpiUp, DpiDown, DpiCycle, DpiDefault, DpiShift, ProfileCycle, None]);
    v.list("actions", actions.map(|a| (json!(a), g300_button_name(&a))).collect());
    let colours = ["Off", "Red", "Green", "Yellow", "Blue", "Magenta", "Cyan", "White"];
    let on = |n: usize, bit: usize| if n & bit != 0 { 255 } else { 0 };
    v.list("colours", colours.iter().enumerate().map(|(n, name)| (json!(Rgb::new(on(n, 1), on(n, 2), on(n, 4))), name.to_string())).collect());
    let rates = [125u16, 250, 500, 1000];
    v.list("rates", rates.iter().map(|hz| (json!(hz), format!("{hz} Hz"))).collect());
    v.list("levels", (0..4).map(|n| (json!(n), format!("Level {}", n + 1))).collect());
    let active = usize::from(info.active_profile).wrapping_sub(1);
    for (i, p) in info.profiles.iter().enumerate() {
        let s = p.settings();
        let at = |path: String| format!("/g300/profiles/{i}/{path}");
        let group = format!("Profile {}{}", p.number, if i == active { ", in use" } else { "" });
        if i == active {
            v.state.dpi = dpi_stages(&s.dpi_levels, info.active_level.into(), 250, 2500);
            v.state.polling = Some(Polling { hz: s.report_rate_hz, options: rates.to_vec() });
            v.paths.dpi = Some(at("dpi_levels".into()));
            v.paths.polling = Some((at("report_rate_hz".into()), rates.iter().map(|hz| (*hz, json!(hz))).collect()));
        } else {
            v.choice(at("report_rate_hz".into()), &group, "Polling rate", json!(s.report_rate_hz), "rates", Option::None);
            for (n, dpi) in s.dpi_levels.iter().enumerate() {
                let kind = SettingKind::Number { min: 250, max: 2500, step: 250 };
                v.state.settings.push(setting(at(format!("dpi_levels/{n}")), &group, format!("DPI level {}", n + 1), json!(dpi), kind));
            }
        }
        v.choice(at("default_level".into()), &group, "Starting DPI level", json!(s.default_level), "levels", Option::None);
        v.choice(at("color".into()), &group, "Light", json!(s.color), "colours", Option::None);
        // The left and right buttons are fixed.
        for (n, b) in s.buttons.iter().enumerate().skip(2) {
            let mut one = setting(at(format!("buttons/{n}")), &group, format!("Button {}", n + 1), json!(b), SettingKind::Button { list: "actions".into() });
            one.shown = g300_button_name(b);
            v.state.settings.push(one);
        }
    }
    v
}

fn corsair_view(info: &corsair::device::CorsairInfo) -> View {
    let mut v = View::new(Saved::Nothing);
    v.state.firmware = info.firmware.clone();
    v.state.battery = info.battery.map(|percent| Battery { percent, charging: false });
    v.state.dpi = info.dpi.and_then(|d| dpi_stages(&[d], 0, d, d));
    v.state.polling = info.polling_hz.map(|hz| Polling { hz, options: vec![] });
    v.state.locked = vec![Feature::Dpi, Feature::Polling];
    if info.mode == Some(corsair::MODE_SOFTWARE) {
        v.state.settings.push(note("Device", "In use by another program", "Its own settings are not active now."));
    }
    v
}

fn apex_view(k: &Apex3Tkl) -> Result<View> {
    let brightness = k.brightness().map_err(text)?;
    let layers = [k.read_layer(0).map_err(text)?, k.read_layer(1).map_err(text)?];
    let mut v = View::new(Saved::Apex { brightness, layers: layers.clone() });
    v.state.firmware = k.firmware_version().ok();
    let kind = SettingKind::Number { min: 0, max: apex::MAX_BRIGHTNESS.into(), step: 1 };
    v.state.settings.push(setting("/apex/brightness", "Lighting", "Brightness, until you unplug it", json!(brightness), kind));
    v.list("keys", apex_keys::TARGET_KEYS.iter().map(|k| (json!(KeyBinding::Key { usage: k.usage }), key_name(k.usage))).collect());
    for (n, layer) in layers.iter().enumerate() {
        let group = ["Keys", "Keys held with the SteelSeries key"][n];
        for (source, now) in layer.iter().filter(|(s, _)| apex_keys::is_remappable_source(**s)) {
            let shown = match now {
                KeyBinding::None => "Same as without it".into(),
                KeyBinding::Function { .. } => "Function of the keyboard".into(),
                _ => "Unknown".to_string(),
            };
            v.choice(format!("/apex/layers/{n}/{source}"), group, key_name(*source), json!(now), "keys", Some(shown));
        }
    }
    Ok(v)
}

// ---- Changing ----

fn allowed(state: &DeviceState, id: &str, value: &Value) -> Result<()> {
    let s = state.settings.iter().find(|s| s.id == id).ok_or("This device has no such setting")?;
    let listed = |list: &str| state.choices.get(list).is_some_and(|l| l.iter().any(|c| c.value == *value));
    let ok = match &s.kind {
        SettingKind::Text => return Err(format!("{} cannot be changed", s.name)),
        SettingKind::Color => value.as_str().is_some_and(|c| c.len() == 7 && c.starts_with('#') && Rgb::from_hex(c).is_some()),
        SettingKind::Number { min, max, step } => value.as_u64().is_some_and(|n| n >= u64::from(*min) && n <= u64::from(*max) && (n - u64::from(*min)) % u64::from(*step) == 0),
        SettingKind::Choice { list } => listed(list),
        SettingKind::Button { list } => listed(list) || is_shortcut(value),
    };
    if ok { Ok(()) } else { Err(format!("{}: this value is not possible", s.name)) }
}

fn is_shortcut(value: &Value) -> bool {
    let number = |k: &str| value[k].as_u64();
    match (value["type"].as_str(), value.as_object().map(|o| o.len()), number("modifiers"), number("key")) {
        (Some("key"), Some(3), Some(m), Some(k)) => m <= 255 && ((k == 0 && m != 0) || (0x04..=0x65).contains(&k)),
        _ => false,
    }
}

/// What the device should hold after the changes. `None` for a change that goes to the device directly.
fn plan(view: &View, changes: &[Change]) -> Result<(Saved, Option<usize>)> {
    let mut json = serde_json::to_value(&view.saved).map_err(|e| e.to_string())?;
    let mut active = None;
    let mut put = |id: &str, value: Value| -> Result<()> {
        *json.pointer_mut(id).ok_or("This device has no such setting")? = value;
        Ok(())
    };
    for change in changes {
        match change {
            Change::DpiStage { index, dpi } => {
                let path = view.paths.dpi.as_ref().ok_or("The DPI of this device cannot be changed")?;
                put(&format!("{path}/{index}"), json!(dpi))?;
            }
            Change::Polling { hz } => {
                let (path, rates) = view.paths.polling.as_ref().ok_or("The polling rate of this device cannot be changed")?;
                let value = rates.iter().find(|r| r.0 == *hz).ok_or(format!("{hz} Hz is not available"))?;
                put(path, value.1.clone())?;
            }
            Change::ActiveStage { index } if matches!(view.saved, Saved::Mouse { .. }) && view.paths.dpi.is_some() => {
                if view.state.dpi.as_ref().is_none_or(|d| *index >= d.stages.len()) {
                    return Err("This mouse has no such DPI level".into());
                }
                active = Some(*index);
            }
            Change::ActiveStage { .. } => return Err("Choose the DPI level with the button on the mouse".into()),
            Change::Setting { id, value } => {
                allowed(&view.state, id, value)?;
                put(id, value.clone())?;
            }
            _ => return Err("This device has no such setting".into()),
        }
    }
    let wanted: Saved = serde_json::from_value(json).map_err(|e| e.to_string())?;
    if let (Saved::Mouse { profiles: old }, Saved::Mouse { profiles: new }) = (&view.saved, &wanted) {
        let left = |p: &ProfileSettings| p.buttons.contains(&ButtonAction::Mouse { button: 1 });
        if old.iter().zip(new).any(|(old, new)| old != new && !left(new)) {
            return Err("One button must stay the left click, or you could not click any more".into());
        }
    }
    Ok((wanted, active))
}

const LATE: &str = "The change was undone, because the device took too long to confirm it";

/// Sends only what differs. PeriHub reads each change back before it is kept.
fn send(session: &mut Session, now: &Saved, wanted: &Saved) -> Result<()> {
    if now == wanted {
        return Ok(());
    }
    match (session, now, wanted) {
        (Session::Peripheral(t), Saved::Peripheral { profile, .. }, Saved::Peripheral { profile: theirs, settings }) => {
            if profile != theirs {
                let theirs = theirs.map_or("another one".into(), |p| p.to_string());
                return Err(format!("These settings belong to profile {theirs}. Switch the device to it first."));
            }
            let save = t.info.can_save;
            t.change(settings, save, *profile).map_err(text)?;
            if t.keep_changes() { Ok(()) } else { Err(LATE.into()) }
        }
        (Session::Mouse(t), Saved::Mouse { profiles: old }, Saved::Mouse { profiles: new }) => {
            if old.len() != new.len() {
                return Err("This backup has another number of profiles".into());
            }
            for (i, (_, settings)) in old.iter().zip(new).enumerate().filter(|(_, (old, new))| old != new) {
                t.save_profile(i as u8 + 1, settings).map_err(text)?;
                if !t.keep_changes() {
                    return Err(LATE.into());
                }
            }
            Ok(())
        }
        (Session::G300(t), Saved::G300 { profiles: old }, Saved::G300 { profiles: new }) => {
            for (i, (_, settings)) in old.iter().zip(new).enumerate().filter(|(_, (old, new))| old != new) {
                t.save(i as u8 + 1, settings).map_err(text)?;
                if !t.keep_changes() {
                    return Err(LATE.into());
                }
            }
            Ok(())
        }
        (Session::Hidpp(dev, found), Saved::Sensor { .. }, Saved::Sensor { dpi: [dpi] }) => {
            let caps = found.dpi.as_ref().ok_or("The DPI of this device cannot be changed")?;
            if !accepts(caps, *dpi) {
                return Err(format!("This mouse takes {} to {} DPI", caps.min, caps.max));
            }
            dev.grant(Access::Ram);
            dev.set_sensor_dpi(0, *dpi).map_err(text)?;
            if dev.current_dpi().map_err(text)? == *dpi { Ok(()) } else { Err("The mouse kept its old DPI".into()) }
        }
        (Session::Apex(k), Saved::Apex { brightness: old, layers: now }, Saved::Apex { brightness, layers }) => {
            let mut changes = vec![];
            for (n, layer) in layers.iter().enumerate() {
                changes.extend(layer.iter().filter(|(source, b)| now[n].get(source) != Some(b)).map(|(source, b)| (n as u8, *source, *b)));
            }
            if !changes.is_empty() {
                k.apply_changes(&changes).map_err(text)?;
            }
            if old != brightness {
                k.set_brightness(*brightness).map_err(text)?;
                if k.brightness().map_err(text)? != *brightness {
                    return Err("The keyboard kept its old brightness".into());
                }
            }
            Ok(())
        }
        _ => Err("This backup does not fit this device".into()),
    }
}

fn accepts(caps: &DpiCapabilities, dpi: u16) -> bool {
    if caps.step == 0 {
        return caps.list.contains(&dpi);
    }
    (caps.min..=caps.max).contains(&dpi) && (dpi - caps.min) % caps.step == 0
}

/// Desktopus's state, with what a backup needs.
fn state(view: View) -> Result<DeviceState> {
    let mut state = view.state;
    if view.saved != Saved::Nothing {
        state.raw.insert(RAW.into(), serde_json::to_string(&view.saved).map_err(|e| e.to_string())?);
    }
    Ok(state)
}

pub fn read(bus: &dyn Bus, list: &[Interface], home: &Path) -> Result<DeviceState> {
    let mut open = open(bus, list, home, false)?;
    state(view(&mut open)?)
}

fn open_to_change(bus: &dyn Bus, list: &[Interface], home: &Path, accept_untested: bool) -> Result<Open> {
    let open = open(bus, list, home, true)?;
    if open.untested && !accept_untested {
        return Err("Nobody has tested changing this device yet. Allow untested changes first.".into());
    }
    Ok(open)
}

/// Checks the changes against a device opened only to read, so a refused change sends nothing.
pub fn check(bus: &dyn Bus, list: &[Interface], home: &Path, changes: &[Change], accept_untested: bool) -> Result<()> {
    let mut open = open(bus, list, home, false)?;
    if open.untested && !accept_untested {
        return Err("Nobody has tested changing this device yet. Allow untested changes first.".into());
    }
    plan(&view(&mut open)?, changes).map(|_| ())
}

pub fn apply(bus: &dyn Bus, list: &[Interface], home: &Path, changes: &[Change], accept_untested: bool) -> Result<()> {
    let mut open = open_to_change(bus, list, home, accept_untested)?;
    let now = view(&mut open)?;
    let (wanted, active) = plan(&now, changes)?;
    send(&mut open.session, &now.saved, &wanted)?;
    if let (Some(index), Session::Mouse(t)) = (active, &mut open.session) {
        t.set_active_dpi_index(index as u8).map_err(text)?;
        if usize::from(t.live().map_err(text)?.active_dpi_index) != index {
            return Err("The mouse kept its old DPI level".into());
        }
    }
    Ok(())
}

pub fn restore(bus: &dyn Bus, list: &[Interface], home: &Path, saved: &DeviceState, accept_untested: bool) -> Result<()> {
    let wanted: Saved = saved.raw.get(RAW).and_then(|t| serde_json::from_str(t).ok()).ok_or("This backup is damaged")?;
    let mut open = open_to_change(bus, list, home, accept_untested)?;
    let now = view(&mut open)?;
    send(&mut open.session, &now.saved, &wanted)
}
