//! Finds devices and decides what each one is, using fixed rules only.
use crate::definition::{Connection, ControllerLook, Definition, Kind};
use crate::families::{beken, bitdo, gamesir, perihub, via};
use crate::hid::{Bus, Interface};
use crate::live;
use crate::model::{Battery, Feature};
use crate::Result;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::time::Duration;

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Settings can be read and changed.
    Ready,
    /// Known protocol, unknown model: settings can be read, not changed.
    ReadOnly,
    /// Works once the user imports its key layout.
    NeedsLayout,
    /// Known by name, no settings yet.
    Recognised,
    /// Right receiver, but the device behind it is silent.
    Asleep,
    /// On Bluetooth: Windows tells its battery level, nothing else is available.
    Bluetooth,
    Unknown,
}

#[derive(Clone, Debug, Serialize)]
pub struct Found {
    /// "vid:pid", the handle for every other call.
    pub key: String,
    pub name: String,
    pub vendor: String,
    pub kind: Option<Kind>,
    pub status: Status,
    pub hint: String,
    pub definition: Option<String>,
    pub read_tested: bool,
    pub write_tested: bool,
    pub untried: Vec<Feature>,
    /// For a device file the user added: `Definition::mark`. An agreement to change the device is for this one only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub own: Option<String>,
    pub battery: Option<Battery>,
    /// None when nothing tells a cable from a receiver.
    pub connection: Option<Connection>,
    /// The drawing for a controller that has no device file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub look: Option<ControllerLook>,
}

pub type Groups = BTreeMap<String, Vec<Interface>>;

pub fn groups(bus: &dyn Bus) -> Result<Groups> {
    let mut out = Groups::new();
    for i in bus.list()? {
        out.entry(format!("{:04x}:{:04x}", i.vid, i.pid)).or_default().push(i);
    }
    Ok(out)
}

fn guess_kind(list: &[Interface]) -> Option<Kind> {
    let has = |usage| list.iter().any(|i| i.usage_page == 1 && i.usage == usage);
    match () {
        _ if has(4) || has(5) => Some(Kind::Controller),
        // Receivers for mice often add a keyboard, and the other way round.
        // Interface 0 is the main function on most devices.
        _ if has(2) && !has(6) => Some(Kind::Mouse),
        _ if has(6) => Some(Kind::Keyboard),
        _ => None,
    }
}

pub fn scan(bus: &dyn Bus, defs: &[Definition]) -> Result<Vec<Found>> {
    let mut found = part(bus, defs, true)?;
    found.extend(part(bus, defs, false)?);
    sort(&mut found);
    Ok(found)
}

fn sort(found: &mut [Found]) {
    found.sort_by_key(|f| (f.status == Status::Unknown, f.kind.is_none(), f.name.to_lowercase()));
}

/// `slow`: only the mice that say by themselves what they are, every few seconds. Nothing is sent to them, so this needs no
/// turn on the wire. Otherwise everything else, which answers at once.
pub fn part(bus: &dyn Bus, defs: &[Definition], slow: bool) -> Result<Vec<Found>> {
    let mut found: Vec<Found> = groups(bus)?.iter().filter(|(_, list)| beken::is_family(list) == slow).map(|(key, list)| identify(bus, defs, key, list)).collect();
    if slow {
        drop_idle_receivers(defs, &mut found);
        sort(&mut found);
        return Ok(found);
    }
    for (name, percent) in bus.bluetooth_batteries() {
        let battery = Some(Battery { percent, charging: false });
        if let Some(f) = found.iter_mut().find(|f| f.name == name && f.battery.is_none()) {
            f.battery = battery;
            continue;
        }
        found.push(Found {
            key: format!("bluetooth:{name}"),
            name,
            vendor: String::new(),
            kind: None,
            status: Status::Bluetooth,
            hint: "Connected over Bluetooth, so Desktopus shows its battery only. To change settings, connect it with its cable or USB receiver.".into(),
            definition: None,
            read_tested: false,
            write_tested: false,
            untried: vec![],
            own: None,
            battery,
            connection: Some(Connection::Bluetooth),
            look: None,
        });
    }
    sort(&mut found);
    Ok(found)
}

/// A mouse on its cable leaves its receiver silent. That is one mouse, not two.
fn drop_idle_receivers(defs: &[Definition], found: &mut Vec<Found>) {
    let ids = |key: &str| key.split_once(':').and_then(|(v, p)| Some((u16::from_str_radix(v, 16).ok()?, u16::from_str_radix(p, 16).ok()?)));
    let wired: Vec<&Definition> = found
        .iter()
        .filter(|f| f.status == Status::Ready && f.connection == Some(Connection::Usb))
        .filter_map(|f| defs.iter().find(|d| Some(&d.id) == f.definition.as_ref()))
        .collect();
    found.retain(|f| {
        let idle = f.status == Status::Asleep && f.connection == Some(Connection::Receiver);
        !(idle && ids(&f.key).is_some_and(|(v, p)| wired.iter().any(|d| d.matches.iter().any(|m| m.is(v, p)))))
    });
}

/// The system knows Bluetooth. What a device file says about a cable needs the system's word too.
pub(crate) fn known_connection(list: &[Interface], known: Option<Connection>) -> Option<Connection> {
    let on = |c| list.iter().any(|i| i.bus == Some(c));
    match known {
        _ if on(Connection::Bluetooth) => Some(Connection::Bluetooth),
        Some(Connection::Usb) if !on(Connection::Usb) => None,
        known => known,
    }
}

/// What is certain before the device itself was asked.
fn connection(defs: &[Definition], list: &[Interface]) -> Option<Connection> {
    let first = &list[0];
    let mut said = defs.iter().flat_map(|d| &d.matches).filter(|m| m.is(first.vid, first.pid)).map(|m| m.connection);
    // The same id can stand for a cable and for a receiver.
    let known = said.next().filter(|c| said.all(|x| x == *c)).flatten();
    let named = || list.iter().any(|i| ["2.4g", "receiver", "dongle"].iter().any(|w| i.product.to_lowercase().contains(w)));
    known_connection(list, known.or_else(|| named().then_some(Connection::Receiver)))
}

pub fn identify(bus: &dyn Bus, defs: &[Definition], key: &str, list: &[Interface]) -> Found {
    let first = &list[0];
    let mut f = Found {
        key: key.into(),
        name: list.iter().map(|i| i.product.as_str()).find(|p| !p.is_empty()).unwrap_or("Unnamed device").into(),
        vendor: list.iter().map(|i| i.manufacturer.as_str()).find(|m| !m.is_empty() && !m.starts_with('(')).unwrap_or("").into(),
        kind: guess_kind(list),
        status: Status::Unknown,
        hint: String::new(),
        definition: None,
        read_tested: false,
        write_tested: false,
        untried: vec![],
        own: None,
        battery: None,
        connection: connection(defs, list),
        look: None,
    };

    let mut model = None;
    let is_beken = beken::is_family(list);
    if is_beken {
        f.kind = Some(Kind::Mouse);
        match beken::listen(bus, list, Duration::from_secs(5)) {
            Ok(Some(s)) => {
                model = Some(s.model);
                f.battery = Some(s.battery);
            }
            _ => {
                f.status = Status::Asleep;
                f.hint = "Move the mouse to wake it up, then scan again.".into();
                return f;
            }
        }
    }

    let mut reported = None;
    if bitdo::interface(list).is_some() {
        f.kind = Some(Kind::Controller);
        match bitdo::open(bus, list).and_then(|mut ch| bitdo::reported_id(&mut *ch)) {
            Ok(id) => reported = Some(id),
            Err(e) => {
                f.status = Status::Asleep;
                f.hint = e;
                return f;
            }
        }
        if reported == Some(bitdo::RECEIVER) {
            // The receiver answers for itself, so ask for the controller behind it.
            match bitdo::open(bus, list).ok().and_then(|mut ch| bitdo::battery(&mut *ch)) {
                Some(percent) => f.battery = Some(Battery { percent, charging: false }),
                None => {
                    f.status = Status::Asleep;
                    f.hint = "The receiver is connected but its controller is off. Press Home to wake it up, then scan again.".into();
                    return f;
                }
            }
        }
    }

    if let Some((def, m)) = defs.iter().find_map(|d| Some((d, d.find_match(first.vid, first.pid, model, reported)?))) {
        f.name = def.name.clone();
        f.connection = known_connection(list, m.connection).or(f.connection);
        f.vendor = def.vendor.clone();
        f.kind = Some(def.kind);
        f.definition = Some(def.id.clone());
        f.read_tested = def.support.read_tested;
        f.write_tested = def.support.write_tested;
        f.untried = def.support.untried.clone();
        f.own = def.own.then(|| def.mark());
        f.hint = def.notes.clone();
        if m.shared_id {
            f.hint = format!("{} Other products use the same USB id, so check that the name is right.", f.hint).trim().into();
        }
        use crate::definition::Family::*;
        let usable = match def.family {
            Beken1d57 => is_beken,
            Via => via::interface(list).is_some(),
            Bitdo | BitdoWireless => {
                bitdo::model(def.family).is_some_and(|m| reported.is_some_and(|id| m.ids.contains(&id)))
            }
            Gamesir => gamesir::interfaces(list).next().is_some(),
            Perihub | DetectOnly => false,
        };
        if def.family == DetectOnly && def.kind == Kind::Controller {
            f.hint = format!("{} {}", live::HINT, def.notes).trim().into();
        }
        if matches!(def.family, BitdoWireless | Gamesir) && !usable {
            f.hint = "In this mode the controller only sends its buttons and sticks, shown below. To change settings, switch it to its PC (XInput) mode.".into();
        }
        if def.family == Bitdo && !usable {
            f.hint = "Connected over 2.4 GHz. The buttons and sticks below work. To change settings, connect the controller with a USB cable; a charging dock does not count.".into();
        }
        f.status = if usable { Status::Ready } else { Status::Recognised };
        return f;
    }

    if !is_beken && reported.is_none() && perihub::identify(bus, list, &mut f) {
        return f;
    }

    if model.is_none() && via::interface(list).is_none() && list.iter().any(live::is_pad) {
        f.kind = Some(Kind::Controller);
        f.status = Status::Recognised;
        f.look = Some(live::look(first.vid));
        f.hint = format!("{} Desktopus guesses the drawing from the maker, so it can look a little different from yours.", live::HINT);
        return f;
    }

    if let Some(model) = model {
        f.name = format!("Mouse model {model}");
        f.status = Status::ReadOnly;
        f.hint = "Desktopus knows this kind of mouse but not this model, so it only reads settings.".into();
    } else if via::interface(list).is_some() {
        let answer = via::open(bus, list).and_then(|mut ch| via::version(&mut *ch, 1));
        f.kind = Some(Kind::Keyboard);
        f.status = Status::NeedsLayout;
        f.hint = match answer {
            Ok(v) => format!("This keyboard supports VIA {v}. Import its VIA JSON file to change keys."),
            Err(_) => "This keyboard seems to support VIA but did not answer. Import its VIA JSON file to try it.".into(),
        };
    } else if first.vid == 0x046d && list.iter().any(|i| matches!(i.usage_page, 0xff00 | 0xff43)) {
        f.hint = "Uses Logitech HID++, but Desktopus does not know this model. OpenLogi may work with it.".into();
    } else if list.iter().any(|i| i.usage_page >= 0xff00) {
        f.hint = "Has a private settings channel that Desktopus does not know yet. Save a device report to get it added.".into();
    }
    f
}

/// What a contributor needs to add a device. Leaves out serial numbers and
/// system paths.
pub fn report(found: &Found, list: &[Interface]) -> Value {
    json!({
        "desktopus_report": 1,
        "usb_id": found.key,
        "product": list.iter().map(|i| &i.product).find(|p| !p.is_empty()),
        "manufacturer": list.iter().map(|i| &i.manufacturer).find(|p| !p.is_empty()),
        "identified_as": found.name,
        "status": found.status,
        "hint": found.hint,
        "interfaces": list.iter().map(|i| json!({
            "number": i.number,
            "usage_page": format!("{:04x}", i.usage_page),
            "usage": format!("{:04x}", i.usage),
        })).collect::<Vec<_>>(),
    })
}
