//! Simulated devices, cut down from core/tests/simulated.rs and core/tests/perihub.rs. Nothing here opens a real one.
#[cfg(any(windows, target_os = "linux"))]
use desktopus_core::families::perihub::Hid;
use desktopus_core::hid::{Bus, Channel, Interface};
use desktopus_core::{Result, engine::Engine, store::Store};
use kit::{Services, store::Memory};
use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Default)]
pub struct Sim {
    reports: BTreeMap<u8, Vec<u8>>,
    staged: u8,
    keymap: Vec<u8>,
    macros: Vec<u8>,
    pending: Option<Vec<u8>>,
    pub lights: [u8; 5],
    /// How often the light was stored.
    pub stored: usize,
    pad: Vec<u8>,
    descriptor: Vec<u8>,
    pub moves: VecDeque<Vec<u8>>,
    replies: VecDeque<Vec<u8>>,
    pub writes: usize,
    pub model: u8,
    pub silent: bool,
    pub ignore: bool,
    /// Time each write takes.
    pub slow: u64,
    /// A Razer mouse for PeriHub: DPI, polling code, two brightnesses, and its last answer.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    pub razer: (u16, u8, [u8; 2], Vec<u8>),
}
#[derive(Clone)]
struct Fake(Arc<Mutex<Sim>>, Vec<Interface>);
struct Chan(Arc<Mutex<Sim>>, u16);

impl Bus for Fake {
    fn list(&self) -> Result<Vec<Interface>> { Ok(self.1.clone()) }
    fn open(&self, i: &Interface) -> Result<Box<dyn Channel>> { Ok(Box::new(Chan(self.0.clone(), i.usage_page))) }
    #[cfg(any(windows, target_os = "linux"))]
    fn open_perihub(&self, _: &Interface) -> Result<Box<dyn Hid>> { Ok(Box::new(Node(self.0.clone()))) }
}
impl Channel for Chan {
    fn pause(&mut self, _: Duration) {}
    fn write(&mut self, d: &[u8]) -> Result<()> {
        let mut s = self.0.lock().unwrap();
        if s.silent { return Ok(()); }
        if !s.pad.is_empty() {
            let mut r = d.to_vec();
            (r[0], r[2], r[3], r[4], r[5]) = (2, 4, 0, d[2], d[3]);
            let (n, at) = (d[6] as usize, u16::from_le_bytes([d[14], d[15]]) as usize);
            match u16::from_le_bytes([d[2], d[3]]) {
                0x100 => { r[18..20].copy_from_slice(&201u16.to_le_bytes()); r[22..24].copy_from_slice(&0x600fu16.to_le_bytes()); }
                2 => r[18..18 + n].copy_from_slice(&s.pad[at..at + n]),
                1 => { s.writes += 1; s.pad[at..at + n].copy_from_slice(&d[18..18 + n]); }
                0x41 => r[18] = 3,
                _ => {}
            }
            s.replies.push_back(r);
            return Ok(());
        }
        let mut r = d[1..].to_vec();
        match r[0] {
            0x01 => r[2] = 11,
            0x11 => r[1] = 4,
            0x12 => { let (at, n) = (u16::from_be_bytes([r[1], r[2]]) as usize, r[3] as usize); r[4..4 + n].copy_from_slice(&s.keymap[at..at + n]); }
            0x05 => { let at = ((r[1] as usize * 8 + r[2] as usize) * 16 + r[3] as usize) * 2; s.writes += 1; s.keymap[at..at + 2].copy_from_slice(&d[5..7]); r[0] = 1; }
            0x08 | 0x07 => {
                let at = r[2] as usize - 1;
                let n = if at == 3 { 2 } else { 1 };
                if r[0] == 7 { s.lights[at..at + n].copy_from_slice(&d[4..4 + n]); }
                r[3..3 + n].copy_from_slice(&s.lights[at..at + n]);
            }
            0x09 => s.stored += 1,
            0x0c => r[1] = 16,
            0x0d => r[1..3].copy_from_slice(&(s.macros.len() as u16).to_be_bytes()),
            0x0e | 0x0f => {
                let (at, n) = (u16::from_be_bytes([r[1], r[2]]) as usize, r[3] as usize);
                let last = s.macros.len() - 1;
                if r[0] == 0x0e { r[4..4 + n].copy_from_slice(&s.macros[at..at + n]); }
                else if (at, n, r[4]) == (last, 1, 0xff) { s.pending = Some(vec![0xff; last + 1]); s.macros.fill(0xff); }
                else if let Some(p) = &mut s.pending { p[at..at + n].copy_from_slice(&r[4..4 + n]); if (at, n, r[4]) == (last, 1, 0) { s.macros = s.pending.take().unwrap(); } }
            }
            c => panic!("unexpected command {c:#x}"),
        }
        s.replies.push_back(r);
        Ok(())
    }
    fn read(&mut self, wait: Duration) -> Result<Vec<u8>> {
        let mut s = self.0.lock().unwrap();
        if self.1 == 1 && !s.descriptor.is_empty() {
            let next = s.moves.pop_front();
            drop(s);
            if next.is_none() { std::thread::sleep(wait); }
            return Ok(next.unwrap_or_default());
        }
        if self.1 == 0x0a && !s.silent { return Ok(vec![3, s.model, 0x40, 1, 79]); }
        Ok(s.replies.pop_front().unwrap_or_default())
    }
    fn descriptor(&mut self) -> Result<Vec<u8>> { Ok(self.0.lock().unwrap().descriptor.clone()) }
    fn set_feature(&mut self, d: &[u8]) -> Result<()> {
        if d[0] == 0xa0 { self.0.lock().unwrap().staged = d[1]; return Ok(()); }
        let slow = self.0.lock().unwrap().slow;
        std::thread::sleep(Duration::from_millis(slow));
        let mut s = self.0.lock().unwrap();
        s.writes += 1;
        if !s.ignore { s.reports.insert(d[0], d.to_vec()); }
        Ok(())
    }
    fn get_feature(&mut self, id: u8, _: usize) -> Result<Vec<u8>> {
        let s = self.0.lock().unwrap();
        Ok(if id == 0xa0 { vec![0xa0, 1, 0, 0, 0, 0, 0, 0] } else { assert_eq!(s.staged, id); s.reports[&id].clone() })
    }
}

#[cfg(any(windows, target_os = "linux"))]
struct Node(Arc<Mutex<Sim>>);
#[cfg(any(windows, target_os = "linux"))]
impl Hid for Node {
    fn write(&self, _: &[u8]) -> perihub_core::Result<usize> { panic!("nothing may be written") }
    fn read_timeout(&self, _: &mut [u8], _: i32) -> perihub_core::Result<usize> { Ok(0) }
    fn send_feature(&self, d: &[u8]) -> perihub_core::Result<()> {
        let mut s = self.0.lock().unwrap();
        let d = &d[1..];
        let mut r = d.to_vec();
        r[0] = 2;
        if d[7] & 0x80 == 0 { s.writes += 1; }
        match (d[6], d[7]) {
            (0, 0x81) => r[8..10].copy_from_slice(&[1, 4]),
            (4, 0x85) => { let v = s.razer.0.to_be_bytes(); r[9..11].copy_from_slice(&v); r[11..13].copy_from_slice(&v); }
            (4, 5) => s.razer.0 = u16::from_be_bytes([d[9], d[10]]),
            (0, 0x85) => r[8] = s.razer.1,
            (0, 5) => s.razer.1 = d[8],
            (3, 0x83) => r[10] = s.razer.2[usize::from(d[9] == 1)],
            (3, 3) => s.razer.2[usize::from(d[9] == 1)] = d[10],
            c => panic!("unexpected command {c:x?}"),
        }
        s.razer.3 = [vec![0], r].concat();
        Ok(())
    }
    fn get_feature(&self, buf: &mut [u8]) -> perihub_core::Result<usize> {
        let r = self.0.lock().unwrap().razer.3.clone();
        let n = r.len().min(buf.len());
        buf[..n].copy_from_slice(&r[..n]);
        Ok(n)
    }
    fn report_descriptor(&self, _: &mut [u8]) -> perihub_core::Result<usize> { Err(perihub_core::Error::Invalid("none".into())) }
}

fn bytes(s: &str) -> Vec<u8> {
    let s: String = s.split_whitespace().collect();
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}
fn iface(vid: u16, pid: u16, usage_page: u16, usage: u16) -> Interface {
    Interface { path: format!("path-{usage_page}"), vid, pid, usage_page, usage, number: 0, product: "2.4G Wireless Device".into(), manufacturer: String::new(), bus: None }
}
fn services(sim: Sim, list: Vec<Interface>) -> (Arc<Services>, Arc<Mutex<Sim>>) {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let home = std::env::temp_dir().join(format!("pages-hid-{}-{}", std::process::id(), COUNT.fetch_add(1, Ordering::SeqCst)));
    let _ = std::fs::remove_dir_all(&home);
    let sim = Arc::new(Mutex::new(sim));
    let mut e = Engine::new(Box::new(Fake(sim.clone(), list)), Store::new(home));
    // Tests swap devices faster than a hand can.
    e.trust = Duration::ZERO;
    (Services::new(e, Memory::empty()), sim)
}
/// The Ignix F7, from bytes of a real one.
pub fn mouse() -> (Arc<Services>, Arc<Mutex<Sim>>) {
    let reports = ["04 38 01 00 01 3f 20 20 12 25 38 4b bc 8d 00 00 00 00 00 00 00 01 00 00 03 ff 00 00 00 ff 00 00 00 ff ff ff 00 00 ff ff ff 00 ff ff 40 00 ff ff ff 02 0f bc 00 00 00 00", "0b08010d00830105", "06090101fe00000000",
        "05 0f 01 00 03 a8 00 ff 00 01 04 01 af 00 00", "08 3b 01 02 00 00 03 00 00 04 00 00 0d 00 00 05 00 00 06 00 00 3c 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 0a 00 00 09 00 00 00 70"].map(|t| { let b = bytes(t); (b[0], b) }).into();
    services(Sim { reports, model: 13, ..Default::default() }, vec![iface(0x1d57, 0xfa60, 1, 2), iface(0x1d57, 0xfa60, 10, 0), iface(0x1d57, 0xfa60, 11, 0)])
}
/// A Rainy 75 with 100 bytes for macros.
pub fn keyboard() -> (Arc<Services>, Arc<Mutex<Sim>>) {
    let mut keymap = vec![0; 8 * 16 * 4 * 2];
    (keymap[1], keymap[3]) = (0x29, 0x3a);
    for layer in 1..4 { keymap[layer * 256 + 1] = 1; }
    let mut macros = b"hello\0\0".to_vec();
    macros.resize(100, 0);
    services(Sim { keymap, macros, lights: [3, 6, 2, 7, 255], ..Default::default() }, vec![iface(0x320f, 0x5088, 1, 6), iface(0x320f, 0x5088, 0xff60, 0x61)])
}
/// An 8BitDo Ultimate 2 Bluetooth that never had a profile.
pub fn pad() -> (Arc<Services>, Arc<Mutex<Sim>>) {
    let mut pad = vec![0xff; 0xad0];
    pad[16..20].copy_from_slice(&[3, 0, 6, 0]);
    services(Sim { pad, ..Default::default() }, vec![iface(0x2dc8, 0x310b, 0xff7a, 1), iface(0x2dc8, 0x310b, 1, 5)])
}
/// A controller nobody knows, which only shows its buttons.
pub fn plain_pad() -> (Arc<Services>, Arc<Mutex<Sim>>) {
    let descriptor = bytes("0501 0905 a101 0930 0931 0932 0935 1500 26ff00 7508 9504 8102 0509 1901 290c 1500 2501 7501 950c 8102 9504 8103 c0");
    services(Sim { descriptor, ..Default::default() }, vec![iface(0x0079, 0x0006, 1, 4)])
}
/// A DeathAdder Chroma, which PeriHub's drivers know.
#[cfg(any(windows, target_os = "linux"))]
pub fn razer() -> (Arc<Services>, Arc<Mutex<Sim>>) { services(Sim { razer: (1800, 1, [255, 128], vec![]), ..Default::default() }, vec![iface(0x1532, 0x0043, 1, 2)]) }
/// No devices at all.
pub fn nothing() -> Arc<Services> { services(Sim::default(), vec![]).0 }
