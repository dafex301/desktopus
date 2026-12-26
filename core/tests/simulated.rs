//! Runs the whole engine against simulated devices built from bytes captured
//! on real hardware. No device is needed.
use desktopus_core::{definition, engine::Engine, hid::*, macros::{Macro, Step}, model::*, scan::Status, store::Store, Result};
use std::sync::{Arc, Mutex};
use std::{collections::BTreeMap, collections::VecDeque, time::Duration};

const DPI: &str = "04 38 01 00 01 3f 20 20 12 25 38 4b bc 8d 00 00 00 00 00 00 00 01 00 00 03 ff 00 00 00 ff 00 00 00 ff ff ff 00 00 ff ff ff 00 ff ff 40 00 ff ff ff 02 0f bc 00 00 00 00";

#[derive(Default)]
struct Sim {
    reports: BTreeMap<u8, Vec<u8>>,
    staged: Option<u8>,
    keymap: Vec<u8>,
    /// VIA macros, all in one piece of memory.
    macros: Vec<u8>,
    /// The real Rainy 75: what was written since the last byte was not zero. It shows only 0xff meanwhile.
    pending: Option<Vec<u8>>,
    /// The mouse's macros by number, as they are read, and which one was asked for.
    plays: BTreeMap<u8, Vec<u8>>,
    parts: Vec<Vec<u8>>,
    asked: usize,
    which: u8,
    /// Brightness, effect, speed, hue, saturation; then what was saved.
    lights: [u8; 5],
    saved_lights: Option<[u8; 5]>,
    /// 8BitDo: the record in memory, the saved one, and the id it reports.
    pad: Vec<u8>,
    pad_saved: Vec<u8>,
    pad_id: u16,
    pad_light: u8,
    /// GameSir: four profiles and the light bank, and which one is in use.
    banks: Vec<Vec<u8>>,
    bank: usize,
    /// Profiles that are not in use stay silent.
    strict: bool,
    busy: usize,
    descriptor: Vec<u8>,
    reports_in: VecDeque<Vec<u8>>,
    replies: VecDeque<Vec<u8>>,
    sent: Vec<Vec<u8>>,
    model: u8,
    silent: bool,
    ignore_writes: bool,
    /// A mouse that keeps the button order it was given.
    plain_order: bool,
}

#[derive(Clone)]
struct Fake(Arc<Mutex<Sim>>, Vec<Interface>);
struct Bluetooth;
impl Bus for Bluetooth {
    fn list(&self) -> Result<Vec<Interface>> {
        Ok(vec![])
    }
    fn open(&self, _: &Interface) -> Result<Box<dyn Channel>> {
        Err("nothing to open".into())
    }
    fn bluetooth_batteries(&self) -> Vec<(String, u8)> {
        vec![("Rainy 75 Pro".into(), 64)]
    }
}

#[test]
fn shows_the_battery_of_a_bluetooth_device() {
    let home = std::env::temp_dir().join(format!("desktopus-test-{}-bt", std::process::id()));
    let f = Engine::new(Box::new(Bluetooth), Store::new(home)).scan().unwrap();
    assert_eq!((f[0].name.as_str(), f[0].status, f[0].battery.as_ref().unwrap().percent), ("Rainy 75 Pro", Status::Bluetooth, 64));
}
struct Chan(Arc<Mutex<Sim>>, u16);

impl Bus for Fake {
    fn list(&self) -> Result<Vec<Interface>> {
        Ok(self.1.clone())
    }
    fn open(&self, i: &Interface) -> Result<Box<dyn Channel>> {
        Ok(Box::new(Chan(self.0.clone(), i.usage_page)))
    }
}

impl Channel for Chan {
    fn pause(&mut self, _: Duration) {}
    fn write(&mut self, d: &[u8]) -> Result<()> {
        let mut s = self.0.lock().unwrap();
        s.sent.push(d.to_vec());
        if s.silent {
            return Ok(());
        }
        if !s.banks.is_empty() {
            return gamesir_answer(&mut s, self.1, d);
        }
        if !s.pad.is_empty() && d[..7] == [0x81, 4, 0x21, 1, 0, 0, 6] {
            let mut r = vec![0u8; 64];
            r[..6].copy_from_slice(&[2, 4, 4, 0, 0x21, 1]);
            r[18..24].copy_from_slice(&[83, 110, 0, 0, 0, 3]);
            s.replies.push_back(r);
            return Ok(());
        }
        if !s.pad.is_empty() {
            assert_eq!((d.len(), d[0], d[1]), (64, 0x81, 4), "only settings commands may be sent");
            let mut r = d.to_vec();
            r[0] = 2;
            r[2..4].copy_from_slice(&[4, 0]);
            r[4..6].copy_from_slice(&d[2..4]);
            let (n, at) = (d[6] as usize, u16::from_le_bytes([d[14], d[15]]) as usize);
            match u16::from_le_bytes([d[2], d[3]]) {
                0x100 => {
                    r[18..20].copy_from_slice(&201u16.to_le_bytes());
                    r[22..24].copy_from_slice(&s.pad_id.to_le_bytes());
                }
                1 | 2 => assert!(at + n <= s.pad.len(), "outside the record"),
                _ => {}
            }
            match u16::from_le_bytes([d[2], d[3]]) {
                2 => r[18..18 + n].copy_from_slice(&s.pad[at..at + n]),
                1 if !s.ignore_writes => s.pad[at..at + n].copy_from_slice(&d[18..18 + n]),
                1 => {}
                0x40 => s.pad_light = d[4],
                0x41 => r[18] = s.pad_light,
                7 => assert!(d[4] == 1 || s.pad_id != 0x600f, "input may only be turned on"),
                0x100 => {}
                6 => s.pad_saved = s.pad.clone(),
                c => panic!("unexpected controller command {c:#x}"),
            }
            s.replies.push_back(r);
            return Ok(());
        }
        assert_eq!(d.len(), 33);
        let mut r = d[1..].to_vec();
        match r[0] {
            0x01 => r[2] = 11,
            0x11 => r[1] = 4,
            0x12 => {
                let (at, n) = (u16::from_be_bytes([r[1], r[2]]) as usize, r[3] as usize);
                r[4..4 + n].copy_from_slice(&s.keymap[at..at + n]);
                // The real Rainy fills in 0xff past the end of a layer.
                let end = (at / 256 + 1) * 256;
                r[4 + n.min(end - at)..4 + n].fill(0xff);
            }
            0x05 => {
                let at = ((r[1] as usize * 8 + r[2] as usize) * 16 + r[3] as usize) * 2;
                if !s.ignore_writes {
                    s.keymap[at..at + 2].copy_from_slice(&d[5..7]);
                }
                // The real Rainy answers single key commands with other bytes.
                r[0] = 1;
            }
            0x08 | 0x07 => {
                assert_eq!(r[1], 3);
                let at = r[2] as usize - 1;
                let n = if at == 3 { 2 } else { 1 };
                if r[0] == 7 && !s.ignore_writes {
                    s.lights[at..at + n].copy_from_slice(&d[4..4 + n]);
                }
                r[3..3 + n].copy_from_slice(&s.lights[at..at + n]);
            }
            0x09 => s.saved_lights = Some(s.lights),
            // As QMK answers a command it does not know.
            0x0c..=0x0f if s.macros.is_empty() => r[0] = 0xff,
            0x0c => r[1] = 16,
            0x0d => r[1..3].copy_from_slice(&(s.macros.len() as u16).to_be_bytes()),
            0x0e | 0x0f => {
                let (at, n) = (u16::from_be_bytes([r[1], r[2]]) as usize, r[3] as usize);
                assert!(n <= 28);
                let last = s.macros.len() - 1;
                if r[0] == 0x0e {
                    r[4..4 + n].copy_from_slice(&s.macros[at..at + n]);
                } else if !s.ignore_writes {
                    if (at, n, r[4]) == (last, 1, 0xff) {
                        s.pending = Some(vec![0xff; last + 1]);
                        s.macros.fill(0xff);
                    } else if let Some(p) = &mut s.pending {
                        p[at..at + n].copy_from_slice(&r[4..4 + n]);
                        if (at, n, r[4]) == (last, 1, 0) {
                            s.macros = s.pending.take().unwrap();
                        }
                    }
                }
            }
            c => panic!("unexpected VIA command {c:#x}"),
        }
        s.replies.push_back(r);
        Ok(())
    }
    fn read(&mut self, _: Duration) -> Result<Vec<u8>> {
        let mut s = self.0.lock().unwrap();
        if self.1 == 1 && !s.descriptor.is_empty() {
            return s.reports_in.pop_front().ok_or("unplugged".into());
        }
        if self.1 == 0x0a && !s.silent {
            return Ok(vec![3, s.model, 0x40, 1, 79]);
        }
        Ok(s.replies.pop_front().unwrap_or_default())
    }
    fn descriptor(&mut self) -> Result<Vec<u8>> {
        Ok(self.0.lock().unwrap().descriptor.clone())
    }
    fn set_feature(&mut self, d: &[u8]) -> Result<()> {
        let mut s = self.0.lock().unwrap();
        if d[0] == 0xa0 {
            assert_eq!(d.len(), 8);
            s.staged = Some(d[1]);
            s.which = d[4];
            s.asked += 1;
        } else if d[0] == 9 {
            assert_eq!((d.len(), d[1], d[3] as usize), (64, 64, s.parts.len()));
            s.sent.push(d.to_vec());
            s.parts.push(d.to_vec());
            if s.parts.len() == 3 {
                let parts = std::mem::take(&mut s.parts);
                let body = [&parts[0][4..], &parts[1][4..], &parts[2][4..10]].concat();
                let sum = |b: &[u8]| b.iter().map(|b| *b as u16).sum::<u16>();
                assert_eq!(parts[2][10..12], sum(&body[..125]).to_be_bytes());
                if !s.ignore_writes {
                    s.plays.insert(d[2], [&[9, 64, d[2]], &body[..], &sum(&body).to_le_bytes()].concat());
                }
            }
        } else {
            assert!([4, 5, 6, 8].contains(&d[0]), "report {:#x} must never be written", d[0]);
            assert_eq!(d.len(), s.reports[&d[0]].len());
            s.sent.push(d.to_vec());
            if !s.ignore_writes {
                let mut d = d.to_vec();
                if d[0] == 8 && !s.plain_order {
                    // Hands the table out in the receiver's own order.
                    let w = d.clone();
                    let order = [0, 1, 2, 3, 6, 7, 99, 5, 8, 9, 10, 11, 12, 13, 14, 15, 17, 16];
                    for (read, write) in order.iter().enumerate() {
                        let slot = if *write == 99 { [0x3c, 0, 0] } else { [w[3 + write * 3], w[4 + write * 3], w[5 + write * 3]] };
                        d[3 + read * 3..6 + read * 3].copy_from_slice(&slot);
                    }
                    let sum: u16 = d[3..57].iter().map(|b| *b as u16).sum();
                    d[57..59].copy_from_slice(&sum.to_be_bytes());
                }
                s.reports.insert(d[0], d);
            }
        }
        Ok(())
    }
    fn get_feature(&mut self, id: u8, len: usize) -> Result<Vec<u8>> {
        let s = self.0.lock().unwrap();
        if id == 0xa0 {
            return Ok(vec![0xa0, 1, 0, 0, 0, 0, 0, 0]);
        }
        assert_eq!(s.staged, Some(id), "read without asking first");
        if id == 9 {
            // A mouse without macros answers with something else.
            return Ok(s.plays.get(&s.which).cloned().unwrap_or(vec![0xff; len]));
        }
        assert_eq!(len, s.reports[&id].len(), "length must be exact");
        Ok(s.reports[&id].clone())
    }
}

/// Answers as the Cyclone 2 does in the notes of ucon and Deadband.
fn gamesir_answer(s: &mut Sim, page: u16, d: &[u8]) -> Result<()> {
    assert_eq!((d.len(), d[0], page), (64, 0x0f, 0xfff0));
    let mut r = vec![0u8; 64];
    r[0] = 0x10;
    if s.busy > 0 && d[1] != 0xf2 {
        s.busy -= 1;
        r[1..3].copy_from_slice(&[6, 1]);
        s.replies.push_back(r);
        return Ok(());
    }
    // Its input reports share the channel.
    let mut state = vec![0u8; 64];
    (state[0], state[35], state[36]) = (0x12, 1, 64);
    s.replies.push_back(state);
    let bank = if d[2] == 0x20 { 4 } else { (d[2] as usize).wrapping_sub(1) };
    let (at, n) = (u16::from_be_bytes([d[3], d[4]]) as usize, d[5] as usize);
    match d[1] {
        0xf2 => return Ok(()),
        0x09 => r[..18].copy_from_slice(&bytes("10 0a 30 00 33 00 35 00 32 00 30 00 31 00 32 00 31 00")),
        0x0b => r[1..3].copy_from_slice(&[0x0c, s.bank as u8 + 1]),
        0x07 => {
            assert!(bank < 4);
            s.bank = bank;
            r[1] = 6;
        }
        0x04 => {
            assert!(n <= 58 && at + n <= s.banks[bank].len());
            if s.strict && bank < 4 && bank != s.bank {
                return Ok(());
            }
            r[1] = 5;
            r[2..6].copy_from_slice(&d[2..6]);
            r[6..6 + n].copy_from_slice(&s.banks[bank][at..at + n]);
        }
        0x03 => {
            assert!(bank == 4 || bank == s.bank, "only the profile in use takes changes");
            assert!(n <= 58 && at + n <= s.banks[bank].len());
            if !s.ignore_writes {
                s.banks[bank][at..at + n].copy_from_slice(&d[6..6 + n]);
            }
            r[1] = 6;
        }
        c => panic!("unexpected GameSir command {c:#x}"),
    }
    s.replies.push_back(r);
    Ok(())
}

fn bytes(s: &str) -> Vec<u8> {
    let s: String = s.split_whitespace().collect();
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

fn iface(vid: u16, pid: u16, usage_page: u16, usage: u16) -> Interface {
    Interface { path: format!("secret-path-{usage_page}"), vid, pid, usage_page, usage, number: 0, product: "2.4G Wireless Device".into(), manufacturer: String::new(), bus: None }
}

fn engine(sim: Sim, list: Vec<Interface>, test: &str) -> (Engine, Arc<Mutex<Sim>>) {
    let home = std::env::temp_dir().join(format!("desktopus-test-{}-{test}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let sim = Arc::new(Mutex::new(sim));
    let mut e = Engine::new(Box::new(Fake(sim.clone(), list)), Store::new(home));
    // Tests swap devices faster than a hand can.
    e.trust = std::time::Duration::ZERO;
    (e, sim)
}

fn mouse(model: u8, test: &str) -> (Engine, Arc<Mutex<Sim>>) {
    let reports = [DPI, "0b08010d00830105", "06090101fe00000000", "05 0f 01 00 03 a8 00 ff 00 01 04 01 af 00 00",
        "08 3b 01 02 00 00 03 00 00 04 00 00 0d 00 00 05 00 00 06 00 00 3c 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 0a 00 00 09 00 00 00 70"]
        .iter().map(|t| { let b = bytes(t); (b[0], b) }).collect();
    engine(Sim { reports, model, ..Default::default() }, vec![iface(0x1d57, 0xfa60, 1, 2), iface(0x1d57, 0xfa60, 10, 0), iface(0x1d57, 0xfa60, 11, 0)], test)
}

fn keyboard(pid: u16, test: &str) -> (Engine, Arc<Mutex<Sim>>) {
    let mut keymap = vec![0; 8 * 16 * 4 * 2];
    keymap[1] = 0x29;
    keymap[3] = 0x3a;
    for layer in 1..4 {
        keymap[layer * 256 + 1] = 0x29;
    }
    engine(Sim { keymap, lights: [3, 4, 0, 7, 0], ..Default::default() }, vec![iface(0x320f, pid, 1, 6), iface(0x320f, pid, 0xff60, 0x61)], test)
}

const MOUSE: &str = "1d57:fa60";

#[test]
fn reads_the_captured_mouse() {
    let (e, sim) = mouse(13, "read");
    let f = &e.scan().unwrap()[0];
    assert_eq!((f.name.as_str(), f.status), ("Ignix F7", Status::Ready));
    let s = e.read(MOUSE).unwrap();
    let dpi = s.dpi.unwrap();
    let values: Vec<_> = dpi.stages[..6].iter().map(|s| s.dpi.unwrap()).collect();
    assert_eq!(values, [800, 1600, 2400, 3200, 8000, 24000]);
    assert_eq!((dpi.active, s.polling.unwrap().hz, s.battery.unwrap().percent), (2, 1000, 79));
    assert_eq!(s.firmware.as_deref(), Some("1.13"));
    assert_eq!(s.buttons[3].action, "Next DPI stage");
    assert!(sim.lock().unwrap().sent.is_empty(), "reading must not write");
}

#[test]
fn changes_only_the_bytes_it_means_to_and_restores_them() {
    let (e, sim) = mouse(13, "write");
    let original = bytes(DPI);
    let changes = [Change::DpiStage { index: 0, dpi: 1000 }, Change::ActiveStage { index: 0 }, Change::Polling { hz: 500 }];
    let s = e.apply(MOUSE, &changes, true).unwrap();
    assert_eq!(s.dpi.unwrap().stages[0].dpi, Some(1000));
    assert_eq!(s.polling.unwrap().hz, 500);
    let now = sim.lock().unwrap().reports[&4].clone();
    let changed: Vec<usize> = (0..56).filter(|i| now[*i] != original[*i]).collect();
    assert_eq!(changed, [8, 24, 51]);

    let backups = e.store.backups(MOUSE);
    assert_eq!(backups.len(), 1);
    e.restore(MOUSE, &backups[0].file, true).unwrap();
    let sim = sim.lock().unwrap();
    assert_eq!(sim.reports[&4], original);
    assert_eq!(sim.reports[&6], bytes("06090101fe00000000"));
}

#[test]
fn one_backup_covers_many_small_changes() {
    let (mut e, _) = mouse(13, "backups");
    let hz = |e: &Engine, hz| {
        // Two backups in the same millisecond would share a name.
        std::thread::sleep(std::time::Duration::from_millis(2));
        e.apply(MOUSE, &[Change::Polling { hz }], true).unwrap()
    };
    hz(&e, 500);
    hz(&e, 250);
    hz(&e, 1000);
    let kept = e.store.backups(MOUSE);
    assert_eq!((kept.len(), kept[0].auto, kept[0].state.polling.as_ref().unwrap().hz), (1, true, 1000));
    // What the user saves counts as the newest one, and is never cleaned up.
    let own = e.backup(MOUSE).unwrap();
    hz(&e, 500);
    assert_eq!(e.store.backups(MOUSE).len(), 2);

    e.backup_every = std::time::Duration::ZERO;
    for i in 0..40 {
        hz(&e, if i % 2 == 0 { 250 } else { 500 });
    }
    let left = e.store.backups(MOUSE);
    assert_eq!(left.len(), 32);
    assert_eq!((&left[31].file, &left[30].file), (&kept[0].file, &own.file));

    // Another run saves one again before its first change.
    let (mut again, _) = mouse(13, "backups-again");
    again.store = Store::new(e.store.home().to_path_buf());
    again.apply(MOUSE, &[Change::Polling { hz: 500 }], true).unwrap();
    assert!(again.store.backups(MOUSE)[0].saved_at > left[0].saved_at);
}

#[test]
fn another_mouse_on_the_same_receiver_gets_nothing() {
    let (e, sim) = mouse(13, "swapped");
    let f7 = Some("vortexseries-ignix-f7");
    let change = |hz| [Change::Polling { hz }];
    e.apply_to(MOUSE, f7, &change(500), true).unwrap();
    let file = e.store.backups(MOUSE)[0].file.clone();
    let refused = |why: &str| {
        let (sent, reports, kept) = { let s = sim.lock().unwrap(); (s.sent.len(), s.reports.clone(), e.store.backups(MOUSE).len()) };
        for expected in [f7, Some("another")] {
            assert_eq!(e.apply_to(MOUSE, expected, &change(250), true).unwrap_err(), why);
            assert_eq!(e.restore_to(MOUSE, expected, &file, true).unwrap_err(), why);
        }
        let s = sim.lock().unwrap();
        assert_eq!((s.sent.len(), &s.reports, e.store.backups(MOUSE).len()), (sent, &reports, kept));
    };
    // A model without a definition, then one that has another.
    sim.lock().unwrap().model = 77;
    refused("Another device is connected here now");
    let mut other = e.definition("vortexseries-ignix-f7").unwrap();
    other.id = "test-mouse".into();
    other.matches[0].model_byte = Some(77);
    e.store.import(&serde_json::to_string(&other).unwrap()).unwrap();
    refused("Another device is connected here now");
    e.apply_to(MOUSE, Some("test-mouse"), &change(250), true).unwrap();
    sim.lock().unwrap().model = 13;
    e.restore_to(MOUSE, f7, &file, true).unwrap();
}

#[test]
fn says_how_a_device_is_connected_only_when_that_is_certain() {
    use definition::Connection::*;
    let of = |vid, pid, bus, product: &str| {
        let i = Interface { bus, product: product.into(), ..iface(vid, pid, 1, 2) };
        engine(Sim::default(), vec![i], "connection").0.scan().unwrap()[0].connection
    };
    assert_eq!(of(0x054c, 0x0ce6, Some(Usb), ""), Some(Usb));
    assert_eq!(of(0x054c, 0x0ce6, Some(Bluetooth), ""), Some(Bluetooth));
    assert_eq!(of(0x054c, 0x0ce6, None, ""), None);
    assert_eq!(of(0x054c, 0x0ba0, Some(Usb), ""), Some(Receiver));
    // A USB plug can be a receiver, unless it says so.
    assert_eq!(of(0x1234, 1, Some(Usb), "Some Mouse"), None);
    assert_eq!(of(0x1234, 1, Some(Usb), "2.4G Wireless Device"), Some(Receiver));
    assert_eq!(of(0x1234, 1, Some(Bluetooth), ""), Some(Bluetooth));
    // One id, on the cable and behind the receiver.
    assert_eq!(of(0x2dc8, 0x310b, Some(Usb), ""), None);
    let (e, _) = mouse(13, "connection-mouse");
    assert_eq!(serde_json::to_value(&e.scan().unwrap()[0]).unwrap()["connection"], "2.4 GHz receiver");
}

#[test]
fn changes_mouse_buttons_sleep_and_stage_colours_and_restores_them() {
    let (e, sim) = mouse(13, "buttons");
    let old = e.read(MOUSE).unwrap();
    assert_eq!(old.power, Some(Power { sleep_seconds: 30, debounce_ms: 8 }));
    let side = |code, modifier, key| Change::Button { slot: 4, code, modifier, key };
    // Not tried on a real mouse yet, so it needs permission; polling does not.
    assert!(e.apply(MOUSE, &[side(0x18, 0, 0)], false).unwrap_err().contains("Nobody has tested"));
    let changes = [
        side(0x11, 1, 6), // Ctrl + C
        Change::Power(Power { sleep_seconds: 300, debounce_ms: 4 }),
        Change::StageColor { index: 2, color: "#102030".into() },
        Change::StageEnabled { index: 5, enabled: false },
    ];
    let s = e.apply(MOUSE, &changes, true).unwrap();
    assert_eq!((s.buttons[4].code, s.buttons[4].modifier, s.buttons[4].key), (0x11, 1, 6));
    assert_eq!(s.buttons.iter().zip(&old.buttons).filter(|(a, b)| a != b).count(), 1);
    assert_eq!(s.power, Some(Power { sleep_seconds: 300, debounce_ms: 4 }));
    let dpi = s.dpi.unwrap();
    assert_eq!((dpi.stages[2].color.as_str(), dpi.stages[5].enabled), ("#102030", false));

    let first = e.store.backups(MOUSE).pop().unwrap();
    assert_eq!(e.restore(MOUSE, &first.file, true).unwrap(), old);

    for bad in [
        Change::Button { slot: 0, code: 3, modifier: 0, key: 0 }, // no left click left
        Change::Button { slot: 6, code: 3, modifier: 0, key: 0 }, // the wireless switch
        side(0x12, 0, 1),
        side(0x11, 1, 0),
        side(0x05, 1, 0),
        Change::Power(Power { sleep_seconds: 0, debounce_ms: 8 }),
        Change::Power(Power { sleep_seconds: 45, debounce_ms: 8 }),
        Change::StageEnabled { index: 2, enabled: false }, // in use
        Change::StageColor { index: 0, color: "#12".into() },
    ] {
        assert!(e.apply(MOUSE, &[bad.clone()], true).is_err(), "{bad:?}");
    }

    // A mouse with another button order gets its old buttons back.
    let before = sim.lock().unwrap().reports[&8].clone();
    sim.lock().unwrap().plain_order = true;
    assert!(e.apply(MOUSE, &[side(0x18, 0, 0)], true).unwrap_err().contains("put the old buttons back"));
    assert_eq!(sim.lock().unwrap().reports[&8], before);
}

#[test]
fn refuses_writes_that_are_not_safe() {
    let (e, sim) = mouse(13, "refuse");
    let ok = [Change::Polling { hz: 500 }];
    // One bad change blocks the whole batch.
    for bad in [Change::DpiStage { index: 0, dpi: 24_000 }, Change::ActiveStage { index: 7 }, Change::Polling { hz: 8000 }] {
        assert!(e.apply(MOUSE, &[ok[0].clone(), bad], true).is_err());
    }
    assert!(sim.lock().unwrap().sent.is_empty());

    let (e, sim) = keyboard(0x9999, "untested");
    e.store.import(VIA_FILE).unwrap();
    let key = Change::Key { layer: 0, row: 0, col: 0, code: 4 };
    assert!(e.apply("320f:9999", &[key], false).unwrap_err().contains("Nobody has tested"));
    assert!(sim.lock().unwrap().sent.is_empty());

    let (e, sim) = mouse(99, "unknown-model");
    assert_eq!(e.scan().unwrap()[0].status, Status::ReadOnly);
    assert!(e.read(MOUSE).is_ok());
    assert!(e.apply(MOUSE, &ok, true).is_err());
    assert!(sim.lock().unwrap().sent.is_empty());
}

#[test]
fn notices_when_a_device_ignores_a_change() {
    let (e, sim) = mouse(13, "ignored");
    sim.lock().unwrap().ignore_writes = true;
    assert!(e.apply(MOUSE, &[Change::Polling { hz: 500 }], true).unwrap_err().contains("kept its old"));
    let (e, sim) = keyboard(0x5088, "ignored-key");
    sim.lock().unwrap().ignore_writes = true;
    let key = Change::Key { layer: 0, row: 0, col: 0, code: 4 };
    assert!(e.apply("320f:5088", &[key], true).unwrap_err().contains("kept its old"));
}

#[test]
fn sleeping_devices_say_how_to_wake_them() {
    let (e, sim) = mouse(13, "asleep");
    sim.lock().unwrap().silent = true;
    assert_eq!(e.scan().unwrap()[0].status, Status::Asleep);
    assert!(e.read(MOUSE).unwrap_err().contains("wake"));
    let (e, sim) = keyboard(0x5088, "asleep-key");
    sim.lock().unwrap().silent = true;
    assert!(e.read("320f:5088").unwrap_err().contains("wake"));
}

#[test]
fn remaps_a_key_and_restores_it() {
    let (e, sim) = keyboard(0x5088, "keys");
    let k = e.read("320f:5088").unwrap().keymap.unwrap();
    assert_eq!((k.layers.len(), k.layers[0][0], k.layers[0][1]), (4, 0x29, 0x3a));
    assert!(k.layers.iter().all(|l| l[0] == 0x29 && !l.contains(&0xffff)));
    let s = e.apply("320f:5088", &[Change::Key { layer: 1, row: 7, col: 15, code: 0x5221 }], true).unwrap();
    assert_eq!(s.keymap.unwrap().layers[1][127], 0x5221);
    let file = e.store.backups("320f:5088")[0].file.clone();
    let s = e.restore("320f:5088", &file, true).unwrap();
    assert_eq!(s.keymap.unwrap().layers[1][127], 0);
    let allowed = [0x01, 0x05, 0x08, 0x0c, 0x11, 0x12];
    assert!(sim.lock().unwrap().sent.iter().all(|p| allowed.contains(&p[1])));
}

#[test]
fn changes_lighting_saves_it_and_restores_it() {
    let (e, sim) = keyboard(0x5088, "lights");
    let old = e.read("320f:5088").unwrap().lighting.unwrap();
    assert_eq!(old, Lighting { effect: 4, brightness: 3, speed: 0, hue: 7, saturation: 0 });
    let new = Lighting { effect: 1, brightness: 9, speed: 4, hue: 200, saturation: 255 };
    let s = e.apply("320f:5088", &[Change::Lighting(new)], true).unwrap();
    assert_eq!(s.lighting, Some(new));
    assert_eq!(sim.lock().unwrap().saved_lights, Some([9, 1, 4, 200, 255]));
    for bad in [Lighting { effect: 19, ..new }, Lighting { brightness: 10, ..new }, Lighting { speed: 5, ..new }] {
        assert!(e.apply("320f:5088", &[Change::Lighting(bad)], true).is_err());
    }
    let first = e.store.backups("320f:5088").pop().unwrap();
    assert_eq!(e.restore("320f:5088", &first.file, true).unwrap().lighting, Some(old));
    assert_eq!(sim.lock().unwrap().saved_lights, Some([3, 4, 0, 7, 0]));
}

/// How many times the mouse was asked for a report. It stops moving for a moment each time.
fn asked(sim: &Arc<Mutex<Sim>>) -> usize {
    std::mem::take(&mut sim.lock().unwrap().asked)
}

#[test]
fn a_known_mouse_is_left_alone() {
    let (e, sim) = mouse(13, "gentle");
    let first = e.read_gently(MOUSE).unwrap();
    assert_eq!(asked(&sim), 5);
    assert_eq!(e.read_gently(MOUSE).unwrap(), first);
    assert_eq!(asked(&sim), 0, "opening its page again asks for nothing");

    // Also after a restart of the app. A change reads its own part before and after, and nothing else.
    let again = Engine::new(Box::new(Fake(sim.clone(), vec![iface(0x1d57, 0xfa60, 1, 2), iface(0x1d57, 0xfa60, 10, 0), iface(0x1d57, 0xfa60, 11, 0)])), Store::new(e.store.home().to_path_buf()));
    assert_eq!(again.read_gently(MOUSE).unwrap(), first);
    assert_eq!(again.last(MOUSE, "vortexseries-ignix-f7").unwrap().dpi, first.dpi);
    let s = again.apply(MOUSE, &[Change::Polling { hz: 500 }], true).unwrap();
    assert_eq!((s.polling.as_ref().unwrap().hz, asked(&sim)), (500, 2));
    assert_eq!(again.read(MOUSE).unwrap(), s, "what is remembered is what the mouse holds");

    // The mouse's own DPI button moved to another stage since then.
    {
        let sim = &mut *sim.lock().unwrap();
        let d = sim.reports.get_mut(&4).unwrap();
        d[24] = 1;
        let check = d[3..50].iter().map(|b| *b as u16).sum::<u16>().to_be_bytes();
        d[50..52].copy_from_slice(&check);
    }
    let s = again.apply(MOUSE, &[Change::DpiStage { index: 0, dpi: 850 }], true).unwrap();
    assert_eq!(s.dpi.unwrap().active, 0, "the change is built on what the mouse holds now");

    // A failed change leaves nothing to trust.
    sim.lock().unwrap().ignore_writes = true;
    assert!(again.apply(MOUSE, &[Change::Polling { hz: 250 }], true).is_err());
    asked(&sim);
    assert_eq!(again.read_gently(MOUSE).unwrap().polling.unwrap().hz, 500);
    assert_eq!(asked(&sim), 5);
}

#[test]
fn light_follows_a_slider_and_is_stored_once() {
    let (e, sim) = keyboard(0x5088, "preview");
    let old = e.read("320f:5088").unwrap().lighting.unwrap();
    let light = |brightness| Lighting { brightness, ..old };
    e.apply("320f:5088", &[Change::LightingPreview(light(1))], true).unwrap();
    assert_eq!(e.store.backups("320f:5088")[0].state.lighting, Some(old));
    sim.lock().unwrap().sent.clear();
    let s = e.apply("320f:5088", &[Change::LightingPreview(light(2))], true).unwrap();
    assert_eq!(s.lighting, Some(light(2)));
    {
        let sim = &mut *sim.lock().unwrap();
        assert!(sim.sent.len() <= 5, "one change and one look at the light: {}", sim.sent.len());
        assert!(sim.saved_lights.is_none(), "a preview is not stored");
        // A Fn key on the keyboard changes the light behind the app's back.
        sim.lights[1] = 0;
    }
    let s = e.apply("320f:5088", &[Change::Lighting(light(2))], true).unwrap();
    let sim = sim.lock().unwrap();
    assert_eq!((s.lighting, sim.saved_lights), (Some(light(2)), Some(sim.lights)));
}

fn play(key: u8) -> Macro {
    Macro { steps: vec![Step::Down { key: 0xe0 }, Step::Wait { ms: 20 }, Step::Down { key }, Step::Wait { ms: 20 }, Step::Up { key }, Step::Wait { ms: 20 }, Step::Up { key: 0xe0 }, Step::Wait { ms: 10 }], times: 1, ..Default::default() }
}

#[test]
fn stores_keyboard_macros_and_restores_them() {
    let (e, sim) = keyboard(0x5088, "macros");
    assert!(e.load_macros("320f:5088").is_err(), "a keyboard without macros shows none");
    assert!(e.apply("320f:5088", &[Change::Macro { index: 0, value: play(6) }], true).is_err());

    let mut old = b"hello\0\0\x01\x01\x04\0".to_vec();
    old.resize(100, 0);
    sim.lock().unwrap().macros = old.clone();
    assert!(e.read("320f:5088").unwrap().macros_unread);
    let m = e.load_macros("320f:5088").unwrap().macros.unwrap();
    assert_eq!((m.slots.len(), &m.slots[0].steps[..]), (16, &[Step::Text { text: "hello".into() }][..]));
    sim.lock().unwrap().sent.clear();

    let new = Macro { times: 0, ..play(6) };
    let s = e.apply("320f:5088", &[Change::Macro { index: 1, value: new.clone() }, Change::Key { layer: 0, row: 0, col: 3, code: 0x7701 }], true).unwrap();
    let after = s.macros.unwrap();
    let first = e.store.backups("320f:5088").remove(0);
    assert_eq!((&after.slots[0], &after.slots[1], &after.slots[2]), (&m.slots[0], &new, &m.slots[2]), "the others stay");
    assert_eq!(s.keymap.unwrap().layers[0][3], 0x7701);
    {
        let sim = sim.lock().unwrap();
        let writes: Vec<_> = sim.sent.iter().filter(|p| p[1] == 0x0f).collect();
        assert_eq!((&writes[0][2..6], &writes.last().unwrap()[2..6]), (&[0, 99, 1, 0xff][..], &[0, 99, 1, 0][..]), "locked first, opened last");
        assert!(sim.sent.iter().all(|p| p[1] != 0x10 && p[1] != 0x06 && p[1] != 0x0b), "no reset command");
    }
    let too_long = Macro { steps: vec![Step::Text { text: "x".repeat(100) }], ..Default::default() };
    assert!(e.apply("320f:5088", &[Change::Macro { index: 2, value: too_long }], true).unwrap_err().contains("room"));

    e.restore("320f:5088", &first.file, true).unwrap();
    assert_eq!(sim.lock().unwrap().macros, old);

    sim.lock().unwrap().ignore_writes = true;
    assert!(e.apply("320f:5088", &[Change::Macro { index: 1, value: new }], true).unwrap_err().contains("kept"));
}

#[test]
fn stores_mouse_macros_and_restores_them() {
    let (e, sim) = mouse(13, "macros-mouse");
    let s = e.read(MOUSE).unwrap();
    assert!(s.macros.is_none() && s.macros_unread && s.actions.iter().all(|a| a.name != "Macro"));
    assert!(e.load_macros(MOUSE).unwrap_err().contains("leaves them alone"));
    let bind = Change::Button { slot: 5, code: 0x12, modifier: 0, key: 2 };
    for change in [bind.clone(), Change::Macro { index: 1, value: play(6) }] {
        assert!(e.apply(MOUSE, &[change], true).unwrap_err().contains("Read the macros"));
    }
    assert!(sim.lock().unwrap().sent.is_empty(), "what cannot be read is never written");

    let empty: BTreeMap<u8, Vec<u8>> = (1..=3).map(|n| (n, [&[9, 64, n][..], &[0; 128]].concat())).collect();
    sim.lock().unwrap().plays = empty.clone();
    e.load_macros(MOUSE).unwrap();
    let s = e.apply(MOUSE, &[Change::Macro { index: 1, value: play(6) }, bind], true).unwrap();
    assert_eq!(s.macros.unwrap().slots, [Macro::default(), play(6), Macro::default()]);
    let b = s.buttons.iter().find(|b| b.slot == 5).unwrap();
    assert_eq!((b.action.as_str(), b.key), ("Macro", 2));
    assert!(e.apply(MOUSE, &[Change::Button { slot: 5, code: 0x12, modifier: 0, key: 4 }], true).is_err());
    assert!(e.apply(MOUSE, &[Change::Macro { index: 3, value: play(6) }], true).is_err());

    let before = e.store.backups(MOUSE).into_iter().find(|b| b.state.macros.as_ref().is_some_and(|m| m.slots[1].steps.is_empty()));
    e.restore(MOUSE, &before.unwrap().file, true).unwrap();
    assert_eq!(sim.lock().unwrap().plays, empty);

    // The real Ignix F7, where nobody ever made a macro.
    sim.lock().unwrap().plays = (1..=3).map(|n| (n, [&[9, 131, n][..], &[0xff; 128]].concat())).collect();
    assert_eq!(e.load_macros(MOUSE).unwrap().macros.unwrap().slots, vec![Macro::default(); 3]);
    let s = e.apply(MOUSE, &[Change::Macro { index: 2, value: play(6) }], true).unwrap();
    assert_eq!(s.macros.unwrap().slots, [Macro::default(), Macro::default(), play(6)]);
    e.restore(MOUSE, &e.store.backups(MOUSE)[0].file, true).unwrap();
    let sim = sim.lock().unwrap();
    assert!(sim.plays[&1][3..].iter().all(|b| *b == 0xff), "what nobody touched stays as it was");
    assert!(sim.plays[&3][3..].iter().all(|b| *b == 0), "and the other is empty");
}

const PAD: &str = "2dc8:310b";

/// The record as read from a real pad that never had a profile.
fn pad(id: u16, test: &str) -> (Engine, Arc<Mutex<Sim>>) {
    let mut record = vec![0xff; 0xad0];
    record[16..20].copy_from_slice(&[3, 0, 6, 0]);
    engine(Sim { pad: record.clone(), pad_saved: record, pad_id: id, pad_light: 3, ..Default::default() }, vec![iface(0x2dc8, 0x310b, 1, 5), iface(0x2dc8, 0x310b, 0xff7a, 1)], test)
}

#[test]
fn creates_a_controller_profile_and_removes_it_again() {
    let (e, sim) = pad(0x600f, "pad");
    assert_eq!(e.scan().unwrap()[0].status, Status::Ready);
    let blank = sim.lock().unwrap().pad.clone();
    let s = e.read(PAD).unwrap();
    let c = s.controller.unwrap();
    assert_eq!((s.firmware.as_deref(), c.active, c.profiles[0].clone()), (Some("2.01"), None, Profile::default()));

    assert_eq!(e.active_profile(PAD), Ok(None));
    sim.lock().unwrap().pad[18] = 1;
    assert_eq!(e.active_profile(PAD), Ok(Some(1)));
    sim.lock().unwrap().pad[18] = 6;

    // Only a dead zone: the buttons section must stay untouched.
    let sticks = Some(Range { left: [10, 128], right: [12, 120] });
    let mut profile = Profile { enabled: true, sticks, ..Default::default() };
    let change = |index, profile: &Profile| [Change::Profile { index, profile: profile.clone() }];
    let gyro = Gyro { left: false, button: 0x4000, toggle: false, sensitivity: 10, dead_zone: 40 };
    let untried = Profile { gyro: Some(gyro), ..profile.clone() };
    assert!(e.apply(PAD, &change(0, &untried), false).unwrap_err().contains("Nobody has tested"));
    let c = e.apply(PAD, &change(0, &profile), true).unwrap().controller.unwrap();
    assert_eq!(c.profiles[0], profile);
    {
        let sim = sim.lock().unwrap();
        assert_eq!(sim.pad, sim.pad_saved);
        assert_eq!(sim.pad[152..160], [0x11, 0x09, 0x20, 0x20, 10, 128, 12, 120]);
        let touched: Vec<usize> = (0..0xad0).filter(|i| sim.pad[*i] != blank[*i]).collect();
        assert!(touched.iter().all(|i| *i < 4 || (20..52).contains(i) || (152..160).contains(i)));
    }

    let mut buttons = c.usual_buttons.clone();
    buttons[18] = 0x2000;
    profile = Profile { buttons: Some(buttons), triggers: Some(Range { left: [0, 128], right: [0, 255] }), vibration: Some([50, 100]), options: Some(0x10), ..profile };
    let c = e.apply(PAD, &change(0, &profile), true).unwrap().controller.unwrap();
    assert_eq!(c.profiles[0], profile);
    // Motion control lies at the end of the record. Lights are outside it.
    let gyro = Gyro { left: false, button: 0x4000, toggle: true, sensitivity: 7, dead_zone: 40 };
    profile.gyro = Some(gyro);
    let c = e.apply(PAD, &[change(0, &profile)[0].clone(), Change::Light { code: 5 }], true).unwrap().controller.unwrap();
    assert_eq!((c.profiles[0].clone(), c.light), (profile.clone(), Some(5)));
    assert_eq!(sim.lock().unwrap().pad[2732..2744], [0x11, 0x09, 0x20, 0x20, 0, 0x40, 0, 0, 2, 7, 40, 1]);
    assert!(e.apply(PAD, &[Change::Light { code: 9 }], true).is_err());
    let bad = Profile { gyro: Some(Gyro { sensitivity: 11, ..gyro }), ..profile.clone() };
    assert!(e.apply(PAD, &change(0, &bad), true).is_err());

    // Turning a part off keeps the rest.
    profile.buttons = None;
    let c = e.apply(PAD, &change(0, &profile), true).unwrap().controller.unwrap();
    assert_eq!(c.profiles[0], profile);

    let first = e.store.backups(PAD).pop().unwrap();
    e.restore(PAD, &first.file, true).unwrap();
    let sim = sim.lock().unwrap();
    assert_eq!((sim.pad_saved == blank, sim.pad_light), (true, 3));
}

#[test]
fn refuses_impossible_controller_settings_and_other_products() {
    let (e, sim) = pad(0x600f, "pad-bad");
    let on = Profile { enabled: true, ..Default::default() };
    for bad in [
        Profile { buttons: Some(vec![0; 21]), ..on.clone() },
        Profile { buttons: Some(vec![0x40000; 22]), ..on.clone() },
        Profile { sticks: Some(Range { left: [0, 129], right: [0, 128] }), ..on.clone() },
        Profile { triggers: Some(Range { left: [9, 9], right: [0, 255] }), ..on.clone() },
        Profile { vibration: Some([101, 0]), ..on.clone() },
        Profile { options: Some(0x8000), ..on.clone() },
    ] {
        assert!(e.apply(PAD, &[Change::Profile { index: 0, profile: bad }], true).is_err());
    }
    assert!(e.apply(PAD, &[Change::Profile { index: 3, profile: on.clone() }], true).is_err());
    assert!(sim.lock().unwrap().sent.iter().all(|p| p[2] != 1 && p[2] != 6));
    sim.lock().unwrap().ignore_writes = true;
    assert!(e.apply(PAD, &[Change::Profile { index: 0, profile: on }], true).unwrap_err().contains("kept some"));

    let (e, _) = pad(0x6011, "pad-receiver");
    let f = &e.scan().unwrap()[0];
    assert_eq!((f.name.as_str(), f.status), ("Ultimate 2 Bluetooth", Status::Recognised));
    assert!(f.hint.contains("cable") && e.read(PAD).is_err());
    // Another product with this USB id only gets the live view.
    let (e, _) = pad(0x6099, "pad-other");
    let f = &e.scan().unwrap()[0];
    assert_eq!((f.status, f.definition.as_deref(), f.look.is_some()), (Status::Recognised, None, true));
    assert!(e.read(PAD).is_err());
}

/// The Ultimate 2 Wireless: the blank record of a real one (8bitdo-ultimate2-linux, MIT).
fn wireless(pid: u16, page: u16, id: u16, test: &str) -> (Engine, Arc<Mutex<Sim>>) {
    let mut record = vec![0xff; 1592];
    record[16..20].copy_from_slice(&[3, 0, 3, 0]);
    engine(Sim { pad: record.clone(), pad_saved: record, pad_id: id, pad_light: 2, ..Default::default() }, vec![iface(0x2dc8, pid, 1, 5), iface(0x2dc8, pid, page, 1)], test)
}

#[test]
fn sets_up_the_ultimate_2_wireless_on_cable_and_receiver() {
    for (pid, page, id) in [(0x310b, 0xff7a, 0x6012), (0x6013, 0xffa0, 0x6013)] {
        let key = format!("2dc8:{pid:04x}");
        let (e, sim) = wireless(pid, page, id, &format!("wireless-{pid:04x}"));
        let f = &e.scan().unwrap()[0];
        assert_eq!((f.name.as_str(), f.status, f.write_tested), ("Ultimate 2 Wireless", Status::Ready, false));
        assert_eq!(f.battery.as_ref().map(|b| b.percent), (pid == 0x6013).then_some(83));
        let blank = sim.lock().unwrap().pad.clone();
        let c = e.read(&key).unwrap().controller.unwrap();
        assert_eq!((c.active, c.usual_buttons[0], c.button_names[6].as_str()), (None, 0x2000, "LT"));

        let mut buttons = c.usual_buttons.clone();
        buttons[19] = 0x1000;
        let gyro = Gyro { left: true, button: 0x8000, toggle: false, sensitivity: 5, dead_zone: 40 };
        let profile = Profile { enabled: true, buttons: Some(buttons), vibration: Some([0, 100]), gyro: Some(gyro), ..Default::default() };
        let change = [Change::Profile { index: 2, profile: profile.clone() }];
        assert!(e.apply(&key, &change, false).unwrap_err().contains("Nobody has tested"));
        let c = e.apply(&key, &change, true).unwrap().controller.unwrap();
        assert_eq!(c.profiles[2], profile);
        {
            let sim = sim.lock().unwrap();
            assert_eq!(sim.pad, sim.pad_saved);
            // Offsets from the record table in the same project's PROTOCOL.md.
            assert_eq!(sim.pad[1196..1208], [0x11, 0x09, 0x20, 0x20, 0, 0x80, 0, 0, 1, 5, 40, 2]);
            let parts = [8..12, 84..116, 140..152, 408..500, 1196..1208];
            assert!((0..1592).filter(|i| sim.pad[*i] != blank[*i]).all(|i| parts.iter().any(|p| p.contains(&i))));
            // Button presses pause while writing and always come back.
            let switches: Vec<u8> = sim.sent.iter().filter(|p| p[2..4] == [7, 0]).map(|p| p[4]).collect();
            assert!(switches.contains(&0) && switches.last() == Some(&1));
        }
        let first = e.store.backups(&key).pop().unwrap();
        e.restore(&key, &first.file, true).unwrap();
        assert_eq!(sim.lock().unwrap().pad_saved, blank);
    }
    // In its DirectInput mode it has no settings channel.
    let (e, _) = engine(Sim::default(), vec![iface(0x2dc8, 0x6012, 1, 5)], "wireless-dinput");
    let f = &e.scan().unwrap()[0];
    assert_eq!((f.name.as_str(), f.status), ("Ultimate 2 Wireless", Status::Recognised));
}

const CYCLONE: &str = "3537:1053";

/// A new Cyclone 2: the bytes its official app writes to reset a profile, from Deadband (MIT).
fn cyclone(test: &str) -> (Engine, Arc<Mutex<Sim>>) {
    let mut p = vec![0u8; 680];
    p[0x20..0x24].copy_from_slice(&[75; 4]);
    p[0x2e] = 2;
    let motion = bytes("ff 02 01 0a 64 00 64 01 00 64 00 00 2b 40 71 80 b8 bf ff ff 01 00 00 32 32 01");
    p[0x267..0x281].copy_from_slice(&motion);
    p[0x288..0x2a1].copy_from_slice(&motion[..25]);
    p[0x2a1] = 2;
    let trigger = bytes("01 05 5f 00 64 00 00 00 00 00 00 0a 5a 01 00 64 00 00 39 40 80 80 c6 bf ff ff");
    p[0x1f0..0x20a].copy_from_slice(&trigger);
    p[0x20c..0x226].copy_from_slice(&trigger);
    let stick = bytes("01 00 01 0a 64 00 64 01 00 64 00 00 2b 40 71 80 b8 bf ff ff 01 00 00 32 32 01");
    p[0x226..0x240].copy_from_slice(&stick);
    p[0x246..0x260].copy_from_slice(&stick);
    p[0x25f] = 2;
    let banks = vec![p.clone(), p.clone(), p.clone(), p, vec![0; 635]];
    // Two settings channels, as on its cable.
    let list = vec![iface(0x3537, 0x1053, 1, 5), iface(0x3537, 0x1053, 0xfff0, 1), iface(0x3537, 0x1053, 0xfff0, 2)];
    engine(Sim { banks, bank: 0, ..Default::default() }, list, test)
}

#[test]
fn reads_and_changes_the_gamesir_cyclone_2() {
    let (e, sim) = cyclone("cyclone");
    let f = &e.scan().unwrap()[0];
    assert_eq!((f.name.as_str(), f.status, f.write_tested), ("Cyclone 2", Status::Ready, false));
    assert!(sim.lock().unwrap().sent.is_empty(), "scanning needs no questions");
    sim.lock().unwrap().busy = 2;
    let old = e.read(CYCLONE).unwrap();
    assert_eq!((old.firmware.as_deref(), old.polling.as_ref().unwrap().hz), (Some("3.5.2"), 1000));
    assert_eq!(old.battery, Some(Battery { percent: 64, charging: true }));
    let c = old.controller.clone().unwrap();
    let range = |a, b| Some(Range { left: [a, b], right: [a, b] });
    let factory = Profile { enabled: true, sticks: range(10, 100), triggers: range(5, 95), vibration: Some([75, 75]), options: Some(0), curves: Some([0, 0]), ..Default::default() };
    assert_eq!((c.active, c.profiles.len(), c.profiles[3].clone()), (Some(0), 4, factory.clone()));

    let blank = sim.lock().unwrap().banks.clone();
    let mut buttons = c.usual_buttons.clone();
    (buttons[0], buttons[6], buttons[19]) = (10, 255, 9);
    let new = Profile {
        buttons: Some(buttons),
        sticks: Some(Range { left: [3, 100], right: [10, 100] }),
        triggers: None,
        vibration: Some([0, 100]),
        options: Some(0x8),
        curves: Some([1, 0]),
        ..factory
    };
    let changes = [Change::Profile { index: 2, profile: new.clone() }, Change::Polling { hz: 500 }, Change::Light { code: 2 }];
    assert!(e.apply(CYCLONE, &changes, false).unwrap_err().contains("Nobody has tested"));
    assert!(sim.lock().unwrap().sent.iter().all(|p| ![3, 7].contains(&p[1])));
    let s = e.apply(CYCLONE, &changes, true).unwrap();
    let c = s.controller.unwrap();
    assert_eq!((c.profiles[2].clone(), c.active, c.light, s.polling.unwrap().hz), (new, Some(0), Some(2), 500));
    {
        let sim = sim.lock().unwrap();
        let changed = |b: usize| (0..sim.banks[b].len()).filter(|i| sim.banks[b][*i] != blank[b][*i]).collect::<Vec<_>>();
        assert_eq!((changed(0), changed(1), changed(3), changed(4)), (vec![0x2e], vec![], vec![], vec![0]));
        // L4 presses A, A presses B, LT does nothing.
        assert_eq!((&sim.banks[2][0xb2..0xb4], &sim.banks[2][0x7a..0x7c], &sim.banks[2][0x1f5..0x1f7]), (&[1, 9][..], &[1, 10][..], &[1, 255][..]));
        assert_eq!(sim.banks[2][0x22d..0x23a], bytes("01 01 64 00 00 5e 17 b0 4f e8 a1 ff ff"));
        assert_eq!(sim.banks[2][0x24d..0x25a], blank[2][0x24d..0x25a], "the right stick keeps its curve");
    }
    let first = e.store.backups(CYCLONE).pop().unwrap();
    assert_eq!(e.restore(CYCLONE, &first.file, true).unwrap(), old);
    assert_eq!(sim.lock().unwrap().banks, blank);
}

#[test]
fn stays_careful_with_the_gamesir_cyclone_2() {
    let (e, sim) = cyclone("cyclone-bad");
    let c = e.read(CYCLONE).unwrap().controller.unwrap();
    let ok = c.profiles[0].clone();
    let mut home = c.usual_buttons.clone();
    home[13] = 9;
    for bad in [
        Profile { enabled: false, ..ok.clone() },
        Profile { buttons: Some(home), ..ok.clone() },
        Profile { buttons: Some(vec![77; 20]), ..ok.clone() },
        Profile { sticks: Some(Range { left: [5, 101], right: [0, 100] }), ..ok.clone() },
        Profile { options: Some(0x80), ..ok.clone() },
        Profile { curves: Some([3, 0]), ..ok.clone() },
        Profile { vibration: Some([0, 101]), ..ok.clone() },
    ] {
        assert!(e.apply(CYCLONE, &[Change::Profile { index: 0, profile: bad.clone() }], true).is_err(), "{bad:?}");
    }
    assert!(e.apply(CYCLONE, &[Change::Light { code: 4 }], true).is_err());
    assert!(sim.lock().unwrap().sent.iter().all(|p| ![3, 7].contains(&p[1])));

    // Firmware that only talks about the profile in use.
    sim.lock().unwrap().strict = true;
    let c = e.read(CYCLONE).unwrap().controller.unwrap();
    assert_eq!((c.profiles[0].enabled, c.profiles[1].enabled), (true, false));
    let soft = Profile { vibration: Some([10, 10]), ..ok };
    assert!(e.apply(CYCLONE, &[Change::Profile { index: 1, profile: soft.clone() }], true).unwrap_err().contains("Switch the controller"));
    e.apply(CYCLONE, &[Change::Profile { index: 0, profile: soft.clone() }], true).unwrap();
    sim.lock().unwrap().strict = false;

    sim.lock().unwrap().ignore_writes = true;
    assert!(e.apply(CYCLONE, &[Change::Profile { index: 1, profile: soft }], true).unwrap_err().contains("kept some"));
    assert_eq!(sim.lock().unwrap().bank, 0, "back on the profile that was in use");

    sim.lock().unwrap().silent = true;
    assert!(e.read(CYCLONE).unwrap_err().contains("wake"));
}

#[test]
fn shows_any_controller_live() {
    let descriptor = bytes("0501 0905 a101 0930 0931 0932 0935 1500 26ff00 7508 9504 8102 0509 1901 290c 1500 2501 7501 950c 8102 9504 8103 c0");
    let reports_in = ["80 80 80 80 00 00", "80 80 80 80 02 00", "80 80 80 80 02 00", "80 80 80 80 00 00"].map(bytes);
    let sim = Sim { descriptor, reports_in: reports_in.into(), ..Default::default() };
    let (e, sim) = engine(sim, vec![iface(0x0079, 0x0006, 1, 4)], "live");
    let f = &e.scan().unwrap()[0];
    assert_eq!((f.status, f.look.map(|l| l.labels)), (Status::Recognised, Some(definition::Labels::Xbox)));
    assert!(f.hint.contains("Live view only") && e.read("0079:0006").is_err());
    let (e, _) = engine(Sim::default(), vec![iface(0x054c, 0x0ce6, 1, 5)], "live-sony");
    let f = &e.scan().unwrap()[0];
    assert_eq!((f.name.as_str(), f.status), ("DualSense", Status::Recognised));

    if cfg!(target_os = "linux") {
        return; // Linux asks the system instead.
    }
    let seen = std::cell::RefCell::new(vec![]);
    let bus = Fake(sim.clone(), vec![iface(0x0079, 0x0006, 1, 4)]);
    let end = std::cell::Cell::new(false);
    desktopus_core::live::watch(&bus, "0079:0006", || !end.get(), |input| {
        end.set(input.is_none());
        seen.borrow_mut().push(input.map(|i| i.held));
    });
    assert_eq!(*seen.borrow(), [Some(vec![]), Some(vec!["A"]), Some(vec![]), None]);
    assert!(sim.lock().unwrap().sent.is_empty(), "watching only listens");
}

const VIA_FILE: &str = r#"{"name":"My Board","vendorId":"0x320F","productId":"0x9999","matrix":{"rows":8,"cols":16},
 "layouts":{"keymap":[["0,0",{"x":0.5,"w":2},"0,1"],[{"y":0.25},"1,0\n\n\n0,1","1,1\n\n\n0,0"]]}}"#;

#[test]
fn an_unknown_via_keyboard_works_after_importing_its_file() {
    let (e, _) = keyboard(0x9999, "import");
    let f = &e.scan().unwrap()[0];
    assert_eq!(f.status, Status::NeedsLayout);
    assert!(f.hint.contains("VIA 11"));
    let def = e.store.import(VIA_FILE).unwrap();
    let keys = def.keyboard.unwrap().keys;
    assert_eq!((keys[1].x, keys[1].w, keys.len()), (1.5, 2.0, 3));
    assert_eq!((keys[2].row, keys[2].col, keys[2].y), (1, 1, 1.25));
    assert_eq!(e.scan().unwrap()[0].status, Status::Ready);
    assert!(e.read("320f:9999").is_ok());
}

#[test]
fn imports_are_checked_and_never_count_as_tested() {
    let good = include_str!("../devices/vortexseries-ignix-f7.json");
    let support = definition::import(good).unwrap().support;
    assert!(!support.read_tested && !support.write_tested);
    for (from, to) in [
        ("\"vortexseries-ignix-f7\"", "\"../../evil\""),
        ("\"fa60\"", "\"xyz\""),
        ("\"schema\": 1", "\"schema\": 2"),
        ("\"beken-1d57\"", "\"run-command\""),
        ("\"notes\"", "\"exec\""),
    ] {
        assert!(definition::import(&good.replacen(from, to, 1)).is_err(), "{to}");
    }
    let rainy = include_str!("../devices/wobkey-rainy-75.json");
    assert_eq!(definition::import(rainy).unwrap().keyboard.unwrap().special_keys[9].name, "Show battery");
    assert!(definition::import(&rainy.replace("\"7f09\"", "\"7c00\"")).is_err(), "bootloader key");
    assert!(definition::import("[]").is_err());
    assert!(definition::import(&VIA_FILE.replace("0,1\"]", "99,1\"]")).is_err());
}

#[test]
fn built_in_definitions_are_valid_and_reports_hold_no_paths() {
    let (e, _) = mouse(13, "report");
    let (defs, problems) = e.store.definitions();
    assert!(problems.is_empty());
    for d in &defs {
        d.validate().unwrap();
    }
    assert_eq!(defs.iter().find(|d| d.id == "wobkey-rainy-75").unwrap().keyboard.as_ref().unwrap().keys.len(), 81);
    assert!(!e.report(MOUSE).unwrap().to_string().contains("secret-path"));
}

#[test]
fn the_device_database_is_tidy() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut ids = vec![];
    for f in std::fs::read_dir(dir.join("devices")).unwrap() {
        let path = f.unwrap().path();
        let d = definition::check(&std::fs::read_to_string(&path).unwrap()).unwrap_or_else(|e| panic!("{path:?}: {e}"));
        assert_eq!(path.file_stem().unwrap().to_str(), Some(d.id.as_str()), "the file name must be the id");
        ids.extend(d.matches.iter().map(|m| (m.vid.clone(), m.pid.clone(), m.model_byte, m.reported_id.clone())));
    }
    let all = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), all, "two devices claim the same USB id");
    let doc = std::fs::read_to_string(dir.join("../docs/devices.md")).unwrap().replace("\r\n", "\n");
    let table = desktopus_core::store::table();
    // macOS has no PeriHub, and so only the first part.
    let same = if cfg!(target_os = "macos") { doc.starts_with(table.trim()) } else { doc.trim() == table.trim() };
    assert!(same, "run: cargo run -p desktopus-core -- devices --markdown > docs/devices.md");
}
