//! The PeriHub adapter, on simulated devices. No device is needed.
#![cfg(any(windows, target_os = "linux"))]
use perihub_core::hidpp::profile::{ButtonAction, LedEffect, ProfileSettings};
use perihub_core::replay::{Op, Transcript};
use perihub_core::{Error, Rgb};
use serde_json::json;
use desktopus_core::families::perihub::{models, Hid, Level};
use desktopus_core::{engine::Engine, hid::*, model::*, scan::Status, store::Store, Result};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

trait Device: Send {
    fn write(&mut self, _: &[u8]) -> Option<Vec<u8>> {
        panic!("nothing may be written")
    }
    fn set_feature(&mut self, _: &[u8]) {
        panic!("no feature report may be sent")
    }
    fn get_feature(&mut self) -> Vec<u8> {
        panic!("no feature report may be read")
    }
}

struct Node<D>(Arc<Mutex<D>>, Mutex<VecDeque<Vec<u8>>>);

impl<D: Device> Hid for Node<D> {
    fn write(&self, data: &[u8]) -> perihub_core::Result<usize> {
        self.1.lock().unwrap().extend(self.0.lock().unwrap().write(data));
        Ok(data.len())
    }
    fn read_timeout(&self, buf: &mut [u8], _: i32) -> perihub_core::Result<usize> {
        let Some(r) = self.1.lock().unwrap().pop_front() else { return Ok(0) };
        let n = r.len().min(buf.len());
        buf[..n].copy_from_slice(&r[..n]);
        Ok(n)
    }
    fn send_feature(&self, data: &[u8]) -> perihub_core::Result<()> {
        self.0.lock().unwrap().set_feature(data);
        Ok(())
    }
    fn get_feature(&self, buf: &mut [u8]) -> perihub_core::Result<usize> {
        let r = self.0.lock().unwrap().get_feature();
        let n = r.len().min(buf.len());
        buf[..n].copy_from_slice(&r[..n]);
        Ok(n)
    }
    fn report_descriptor(&self, _: &mut [u8]) -> perihub_core::Result<usize> {
        Err(Error::Invalid("no report descriptor".into()))
    }
}

struct Fake<D>(Arc<Mutex<D>>, Vec<Interface>);

impl<D: Device + 'static> Bus for Fake<D> {
    fn list(&self) -> Result<Vec<Interface>> {
        Ok(self.1.clone())
    }
    fn open(&self, _: &Interface) -> Result<Box<dyn Channel>> {
        Err("Desktopus's own families must not open this".into())
    }
    fn open_perihub(&self, _: &Interface) -> Result<Box<dyn Hid>> {
        Ok(Box::new(Node(self.0.clone(), Mutex::default())))
    }
}

fn iface(vid: u16, pid: u16, number: i32, usage_page: u16, usage: u16) -> Interface {
    // Windows gives each usage a path of its own, Linux each interface.
    let path = if cfg!(windows) { format!("path-{number}-{usage_page:x}-{usage}") } else { format!("path-{number}") };
    Interface { path, vid, pid, usage_page, usage, number, product: String::new(), manufacturer: String::new(), bus: None }
}

fn engine<D: Device + 'static>(device: D, list: Vec<Interface>, test: &str) -> (Engine, Arc<Mutex<D>>) {
    let home = std::env::temp_dir().join(format!("desktopus-perihub-{}-{test}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let device = Arc::new(Mutex::new(device));
    (Engine::new(Box::new(Fake(device.clone(), list)), Store::new(home)), device)
}

fn set(id: &str, value: serde_json::Value) -> Change {
    Change::Setting { id: id.into(), value }
}

fn shown<'a>(s: &'a DeviceState, id: &str) -> &'a Setting {
    s.settings.iter().find(|x| x.id == id).unwrap_or_else(|| panic!("{id} is missing"))
}

// ---- A Razer mouse that keeps what it is told ----

#[derive(Default)]
struct Razer {
    dpi: u16,
    rate: u8,
    light: [u8; 2],
    ignore: bool,
    writes: usize,
    answer: Vec<u8>,
}

impl Device for Razer {
    fn set_feature(&mut self, d: &[u8]) {
        let d = &d[1..];
        let mut r = d.to_vec();
        r[0] = 2;
        if d[7] & 0x80 == 0 {
            self.writes += 1;
        }
        let keep = !self.ignore;
        let led = |id: u8| usize::from(id == 1);
        match (d[6], d[7]) {
            (0, 0x81) => r[8..10].copy_from_slice(&[1, 4]),
            (4, 0x85) => {
                r[9..11].copy_from_slice(&self.dpi.to_be_bytes());
                r[11..13].copy_from_slice(&self.dpi.to_be_bytes());
            }
            (4, 5) if keep => self.dpi = u16::from_be_bytes([d[9], d[10]]),
            (0, 0x85) => r[8] = self.rate,
            (0, 5) if keep => self.rate = d[8],
            (3, 0x83) => r[10] = self.light[led(d[9])],
            (3, 3) if keep => self.light[led(d[9])] = d[10],
            (4, 5) | (0, 5) | (3, 3) => {}
            c => panic!("unexpected command {c:x?}"),
        }
        self.answer = [vec![0], r].concat();
    }
    fn get_feature(&mut self) -> Vec<u8> {
        self.answer.clone()
    }
}

fn razer(pid: u16, test: &str) -> (Engine, Arc<Mutex<Razer>>) {
    engine(Razer { dpi: 1800, rate: 1, light: [255, 128], ..Default::default() }, vec![iface(0x1532, pid, 0, 1, 2)], test)
}

#[test]
fn changes_a_supported_mouse_and_restores_it() {
    let key = "1532:0043";
    let (e, sim) = razer(0x43, "razer");
    let f = &e.scan().unwrap()[0];
    assert_eq!((f.vendor.as_str(), f.name.as_str(), f.status), ("Razer", "DeathAdder Chroma", Status::Ready));
    assert!(f.write_tested && f.hint.contains("PeriHub"));
    assert_eq!(e.definition(f.definition.as_ref().unwrap()).unwrap().name, "DeathAdder Chroma");
    let s = e.read(key).unwrap();
    assert_eq!((s.dpi.as_ref().unwrap().stages[0].dpi, s.polling.as_ref().unwrap().hz), (Some(1800), 1000));
    assert_eq!(sim.lock().unwrap().writes, 0, "reading must not change anything");

    let light = "/peripheral/settings/leds/0/brightness";
    let s = e.apply(key, &[Change::DpiStage { index: 0, dpi: 800 }, Change::Polling { hz: 500 }, set(light, json!(40))], false).unwrap();
    assert_eq!((s.dpi.unwrap().stages[0].dpi, s.polling.unwrap().hz), (Some(800), 500));
    assert_eq!(sim.lock().unwrap().light, [102, 128]);

    let first = e.store.backups(key).last().unwrap().file.clone();
    e.restore(key, &first, false).unwrap();
    let sim = sim.lock().unwrap();
    assert_eq!((sim.dpi, sim.rate, sim.light), (1800, 1, [255, 128]));
}

#[test]
fn refuses_wrong_values_and_notices_an_ignored_change() {
    let key = "1532:0043";
    let (e, sim) = razer(0x43, "razer-wrong");
    let light = "/peripheral/settings/leds/0/brightness";
    for c in [
        set(light, json!(101)),
        set(light, json!("40")),
        set("/peripheral/settings/leds/0/color", json!("#ff0000")),
        set("/peripheral/settings", json!({})),
        Change::Polling { hz: 8000 },
        Change::DpiStage { index: 1, dpi: 800 },
        Change::ActiveStage { index: 0 },
    ] {
        assert!(e.apply(key, &[c.clone()], true).is_err(), "{c:?}");
    }
    assert!(e.apply(key, &[Change::DpiStage { index: 0, dpi: 99 }], true).is_err());
    assert_eq!(sim.lock().unwrap().writes, 0);
    sim.lock().unwrap().ignore = true;
    assert!(e.apply(key, &[Change::DpiStage { index: 0, dpi: 800 }], false).is_err());
}

#[test]
fn an_experimental_mouse_asks_first() {
    let key = "1532:0054";
    let (e, sim) = razer(0x54, "razer-consent");
    let f = &e.scan().unwrap()[0];
    assert_eq!((f.status, f.write_tested), (Status::Ready, false));
    let change = [Change::DpiStage { index: 0, dpi: 800 }];
    assert!(e.apply(key, &change, false).unwrap_err().contains("Nobody has tested"));
    assert_eq!((sim.lock().unwrap().writes, e.store.backups(key).len()), (0, 0));
    e.apply(key, &change, true).unwrap();
    assert_eq!(sim.lock().unwrap().dpi, 800);
    let file = e.store.backups(key)[0].file.clone();
    assert!(e.restore(key, &file, false).is_err());
    e.restore(key, &file, true).unwrap();
    assert_eq!(sim.lock().unwrap().dpi, 1800);
}

// ---- Devices answering from PeriHub's transcripts ----

/// Answers reads from a transcript. The profile memory of a Logitech mouse can also be written.
struct Recorded {
    answers: HashMap<Vec<u8>, Vec<u8>>,
    /// Index of the onboard profiles feature.
    profiles: u8,
    sectors: HashMap<u8, Vec<u8>>,
    writing: Option<(u8, Vec<u8>)>,
    active_dpi: u8,
    writes: usize,
}

/// Short and long reports of the same request are the same here.
fn bare(d: &[u8]) -> Vec<u8> {
    let end = d.iter().rposition(|b| *b != 0).map_or(0, |i| i + 1);
    d[1..end.max(4)].to_vec()
}

fn recorded(json: &str) -> Recorded {
    let t = Transcript::from_json(json).unwrap();
    let mut answers = HashMap::new();
    let mut request = vec![];
    for e in &t.events {
        match e.op {
            Op::Write => request = e.bytes().unwrap(),
            Op::Read => drop(answers.entry(bare(&request)).or_insert(e.bytes().unwrap())),
            _ => {}
        }
    }
    Recorded { answers, profiles: 0xff, sectors: HashMap::new(), writing: None, active_dpi: 0, writes: 0 }
}

impl Device for Recorded {
    fn write(&mut self, d: &[u8]) -> Option<Vec<u8>> {
        let mut r = d.to_vec();
        r.resize(20, 0);
        if d[2] != self.profiles {
            if self.profiles != 0xff && !self.answers.contains_key(&bare(d)) {
                match (d[2], d[3] >> 4) {
                    // A feature the recording did not ask for: the mouse does not have it.
                    (0, 0) => r[4..].fill(0),
                    // The DPI in use now.
                    (0x12, 2) => r[4..].copy_from_slice(&[0, 6, 0x40, 6, 0x40, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
                    _ => panic!("no answer for {d:x?}"),
                }
                return Some(r);
            }
            return self.answers.get(&bare(d)).cloned();
        }
        let (function, p) = (d[3] >> 4, r[4..].to_vec());
        match function {
            5 => {
                let at = usize::from(u16::from_be_bytes([p[2], p[3]]));
                match (p[0], self.sectors.get(&p[1])) {
                    (0, Some(sector)) => r[4..].copy_from_slice(&sector[at..at + 16]),
                    (0, None) if p[1] > 0 => r[4..].fill(0xff),
                    _ => return self.answers.get(&bare(d)).cloned(),
                }
            }
            0x0b => r[4] = self.active_dpi,
            6 => self.writing = Some((p[1], vec![])),
            7 => self.writing.as_mut().unwrap().1.extend(p),
            8 => {
                let (n, mut data) = self.writing.take().unwrap();
                assert!((1..=5).contains(&n), "only a profile may be written");
                data.truncate(255);
                self.sectors.insert(n, data);
            }
            0x0c => self.active_dpi = p[0],
            // The profile in use, loaded again after a save.
            3 => {}
            _ => return self.answers.get(&bare(d)).cloned(),
        }
        if matches!(function, 3 | 6 | 7 | 8 | 0x0c) {
            self.writes += 1;
        }
        Some(r)
    }
}

const G502X: &str = include_str!("perihub/logitech-g502-x.json");

fn g502x(test: &str) -> (Engine, Arc<Mutex<Recorded>>) {
    let mut sim = recorded(G502X);
    sim.profiles = 0x14;
    let mut buttons: Vec<ButtonAction> = (1..=5).map(|button| ButtonAction::Mouse { button }).collect();
    buttons.resize(11, ButtonAction::Disabled);
    let profile = ProfileSettings {
        report_rate_ms: 1,
        dpi_levels: vec![800, 1600, 3200],
        default_dpi_index: 1,
        shift_dpi_index: 0,
        buttons,
        gshift_buttons: vec![ButtonAction::Disabled; 11],
        leds: vec![LedEffect::Fixed { color: Rgb::new(1, 2, 3) }; 2],
        report_rate_hz: None,
    };
    for n in 1..=5 {
        let mut sector = vec![0xff; 255];
        profile.apply(&mut sector).unwrap();
        sim.sectors.insert(n, sector);
    }
    engine(sim, vec![iface(0x046d, 0xc099, 1, 0xff00, 1), iface(0x046d, 0xc099, 1, 0xff00, 2)], test)
}

#[test]
fn changes_the_profiles_of_a_logitech_mouse_and_restores_them() {
    let key = "046d:c099";
    let (e, sim) = g502x("g502x");
    let f = &e.scan().unwrap()[0];
    assert_eq!((f.name.contains("G502 X"), f.status, f.write_tested), (true, Status::Ready, false));
    assert!(f.hint.contains("memory"));
    let before = sim.lock().unwrap().sectors.clone();
    let s = e.read(key).unwrap();
    assert_eq!(s.dpi.as_ref().unwrap().stages.iter().map(|d| d.dpi.unwrap()).collect::<Vec<_>>(), [800, 1600, 3200]);
    assert_eq!(shown(&s, "/mouse/profiles/0/buttons/2").shown, "Middle click");
    assert_eq!(sim.lock().unwrap().writes, 0);

    let copy = json!({"type": "key", "modifiers": 1, "key": 6});
    let s = e
        .apply(key, &[Change::DpiStage { index: 0, dpi: 1200 }, Change::Polling { hz: 500 }, Change::ActiveStage { index: 2 },
            set("/mouse/profiles/0/buttons/3", copy.clone()), set("/mouse/profiles/1/dpi_levels/0", json!(400))], true)
        .unwrap();
    let dpi = s.dpi.as_ref().unwrap();
    assert_eq!((dpi.stages[0].dpi, dpi.active, s.polling.as_ref().unwrap().hz), (Some(1200), 2, 500));
    assert_eq!(shown(&s, "/mouse/profiles/0/buttons/3").shown, "Ctrl+C");
    assert_eq!(shown(&s, "/mouse/profiles/1/dpi_levels/0").value, json!(400));
    {
        let sim = sim.lock().unwrap();
        assert!((3..=5).all(|n| sim.sectors[&n] == before[&n]), "other profiles stay as they were");
    }

    let sent = sim.lock().unwrap().writes;
    assert!(e.apply(key, &[Change::Polling { hz: 1000 }], false).is_err(), "it asks first");
    for c in [
        set("/mouse/profiles/0/buttons/0", json!({"type": "disabled"})),
        set("/mouse/profiles/0/buttons/3", json!({"type": "raw", "bytes": [1, 2, 3, 4]})),
        set("/mouse/profiles/0/buttons/3", json!({"type": "key", "modifiers": 0, "key": 1})),
        Change::DpiStage { index: 3, dpi: 800 },
        Change::ActiveStage { index: 3 },
    ] {
        assert!(e.apply(key, &[c.clone()], true).is_err(), "{c:?}");
    }
    assert_eq!(sim.lock().unwrap().writes, sent, "a refused change sends nothing");

    let first = e.store.backups(key).last().unwrap().file.clone();
    e.restore(key, &first, true).unwrap();
    assert!(sim.lock().unwrap().sectors == before);
}

#[test]
fn names_the_mouse_behind_a_receiver() {
    let sim = recorded(include_str!("perihub/logitech-g903-hero-receiver.json"));
    let (e, sim) = engine(sim, vec![iface(0x046d, 0xc539, 2, 0xff00, 1), iface(0x046d, 0xc539, 2, 0xff00, 2)], "receiver");
    let f = &e.scan().unwrap()[0];
    assert_eq!((f.name.contains("G903"), f.status), (true, Status::Ready), "{f:?}");
    assert!(!f.write_tested, "PeriHub counts every mouse behind a receiver as experimental");
    assert_eq!(sim.lock().unwrap().writes, 0);
}

#[test]
fn a_corsair_mouse_is_only_read() {
    let key = "1b1c:1b93";
    let sim = recorded(include_str!("perihub/corsair-katar-pro.json"));
    let (e, _) = engine(sim, vec![iface(0x1b1c, 0x1b93, 1, 0xff42, 1)], "corsair");
    let f = &e.scan().unwrap()[0];
    assert_eq!((f.status, f.write_tested), (Status::ReadOnly, false));
    assert!(e.read(key).unwrap().dpi.is_some());
    assert!(e.apply(key, &[Change::DpiStage { index: 0, dpi: 800 }], true).is_err());
}

// ---- Which devices ----

/// Any use of it fails the test.
struct Untouched;
impl Device for Untouched {}

#[test]
fn a_device_that_cannot_be_read_back_is_not_changed() {
    let (e, _) = engine(Untouched, vec![iface(0x1038, 0x1702, 0, 0xffc0, 1)], "blind");
    let f = &e.scan().unwrap()[0];
    assert_eq!((f.vendor.as_str(), f.status), ("SteelSeries", Status::ReadOnly));
    assert!(e.apply("1038:1702", &[Change::DpiStage { index: 0, dpi: 800 }], true).is_err());
}

#[test]
fn never_takes_a_device_that_desktopus_supports_itself() {
    let own = [(0x1d57, 0xfa60), (0x1d57, 0x212b), (0x1d57, 0xfa55), (0x320f, 0x5055), (0x320f, 0x5088), (0x2dc8, 0x3106)];
    for (vid, pid) in own {
        let (e, _) = engine(Untouched, vec![iface(vid, pid, 1, 0xff00, 1)], "own");
        let f = &e.scan().unwrap()[0];
        assert!(!f.definition.as_deref().unwrap_or("").starts_with("perihub"), "{f:?}");
    }
    let ids: Vec<String> = models().into_iter().flat_map(|m| m.ids).collect();
    assert!(own.iter().all(|(v, p)| !ids.contains(&format!("{v:04x}:{p:04x}"))));
}

#[test]
fn two_of_the_same_device_are_left_alone() {
    let unit = |n: u8| Interface { path: format!(r"\\?\HID#VID_1532&PID_0043&MI_00#{n}#x"), ..iface(0x1532, 0x43, 0, 1, 2) };
    let (e, _) = engine(Untouched, vec![unit(1), unit(2)], "twins");
    assert_eq!(e.scan().unwrap()[0].status, Status::Recognised);
    assert!(e.read("1532:0043").is_err());
}

#[test]
fn closed_models_are_never_opened() {
    let (e, _) = engine(Untouched, vec![iface(0x1038, 0x161a, 1, 0xffc0, 1)], "closed");
    assert_eq!(e.scan().unwrap()[0].status, Status::Recognised);
    assert!(e.read("1038:161a").is_err());
    assert!(models().iter().any(|m| m.linux == Level::Closed && m.windows != Level::Closed));
}
