//! Draws the 3D pictures on its own thread, so that the window never waits for them.
use kit::Device;
use bytes::Bytes;
use kit::page::Scene;
use scene::{Angle, Live, Look, Spot};
use soft::{Rect, Room, enlarge};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Where a picture of a card goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Place { Home, Add, Tray }
#[derive(Clone)]
pub struct Card {
    pub place: Place, pub look: Look, pub device: Device, pub w: usize, pub h: usize, /** Pixels the words under the model take. */ pub foot: f32,
    /// Away from its rest, while the pointer is on it.
    pub turn: [f32; 2],
    pub ground: [u8; 3], /** The colour behind the round corners. */ pub page: [u8; 3], pub radius: f32,
    /// Grey and pale: not connected.
    pub away: bool,
}
#[derive(Clone, Debug)]
pub enum Aim { View(&'static str), Part(String), Pose([f32; 2]) }
/// One picture of the big view. All in real pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame { pub ms: f32, pub w: usize, pub h: usize, /** Where it goes in the window. */ pub at: [f32; 2], /** The box of the model, in this picture. */ pub rect: [f32; 4], pub radius: f32, pub ground: [u8; 3], pub parts: Vec<String>, pub away: bool, /** The size of a point. */ pub q: f32 }
pub enum Job {
    Card(Box<Card>),
    /// Another model on the big view: from the right (1), the left (-1), or the same device (0).
    Enter { look: Box<Look>, device: Box<Device>, way: f32, turn: [f32; 2] },
    Aim(Aim),
    /// By how much to turn, from where it stood when the pointer went down.
    Drag([f32; 2]), Grab,
    /// How much nearer, and the point that stays where it is, from the middle of the model's box.
    Zoom(f32, [f32; 2]),
    Dress(Box<Scene>, [u8; 3]),
    Shake,
    Frame(Frame),
    /// What is under this point of the last picture. True: a click.
    Pick([f32; 2], bool),
    Leave,
    /// Forgets built models: their files changed.
    Fresh,
}
pub enum Got {
    Card { place: Place, id: String, w: usize, h: usize, pixels: Bytes },
    Stage { frame: Frame, pixels: Bytes, moving: bool, spots: Vec<Option<Spot>> },
    /// Names of the parts the model on the big view has.
    Parts(Vec<String>),
    Pick(Option<Option<String>>, bool),
    /// A picture that was asked for does not come.
    Missed,
    /// A model cannot be built. True: that of the big view.
    Problem(String, bool),
}

/// Pixels that go back to the pool after the window has shown them, so that large pieces of memory are not asked for again and again.
pub struct Lent { pixels: Pixels, pool: Pool }
type Pool = Arc<Mutex<Vec<Pixels>>>;
#[cfg(not(target_os = "macos"))]
type Pixels = Vec<u32>;
/// macOS keeps freed memory with the program, a hundred megabytes after a device was opened. A piece of its own goes back at once.
#[cfg(target_os = "macos")]
#[derive(Default)]
struct Pixels { room: Option<memmap2::MmapMut>, len: usize }
#[cfg(target_os = "macos")]
impl Pixels {
    fn with_capacity(size: usize) -> Self { Self { room: Some(memmap2::MmapMut::map_anon(size.max(1) * 4).expect("memory for a picture")), len: 0 } }
    fn capacity(&self) -> usize { self.room.as_ref().map_or(0, |r| r.len() / 4) }
    fn resize(&mut self, size: usize, _: u32) { if self.capacity() < size { *self = Self::with_capacity(size); } self.len = size; }
}
#[cfg(target_os = "macos")]
impl std::ops::Deref for Pixels { type Target = [u32]; fn deref(&self) -> &[u32] { self.room.as_ref().map_or(&[], |r| &bytemuck::cast_slice(r)[..self.len]) } }
#[cfg(target_os = "macos")]
impl std::ops::DerefMut for Pixels { fn deref_mut(&mut self) -> &mut [u32] { let len = self.len; self.room.as_mut().map_or(&mut [], |r| &mut bytemuck::cast_slice_mut(r)[..len]) } }
impl AsRef<[u8]> for Lent { fn as_ref(&self) -> &[u8] { bytemuck::cast_slice(&self.pixels[..]) } }
impl Drop for Lent { fn drop(&mut self) { if let Ok(mut p) = self.pool.lock() && p.len() < 4 { p.push(std::mem::take(&mut self.pixels)); } } }
fn lend(pool: &Pool, size: usize) -> Lent {
    let mut p = pool.lock().unwrap();
    // The smallest one that is large enough, but not a far too large one.
    let best = p.iter().enumerate().filter(|(_, v)| v.capacity() >= size && v.capacity() < size * 2 + 4096).min_by_key(|(_, v)| v.capacity()).map(|(i, _)| i);
    let mut pixels = match best { Some(i) => p.swap_remove(i), None => { p.pop(); Pixels::with_capacity(size) } };
    drop(p);
    pixels.resize(size, 0);
    Lent { pixels, pool: pool.clone() }
}

/// Goes towards `to`, fast first and slower near the end.
pub fn towards(now: f32, to: f32, ms: f32, speed: f32) -> f32 { if (to - now).abs() < 0.001 { to } else { now + (to - now) * (1.0 - (-ms / speed).exp()) } }

struct Stage { key: String, /** azimuth, polar, over, zoom, pan x, pan y */ at: [f32; 6], to: [f32; 6], grab: [f32; 2], shake: f32, dress: (Scene, [u8; 3]), shot: Option<scene::Shot> }
struct Crew { models: HashMap<String, Live>, stage: Option<Stage>, room: Room, small: Vec<u8>, pool: Pool, /** Part of the full size that this computer manages while something moves. */ q: f32, out: Out, cache: Option<PathBuf> }

struct Out(Sender<Got>, Box<dyn Fn() + Send>);
impl Out { fn send(&self, got: Got) -> Result<(), ()> { let r = self.0.send(got).map_err(|_| ()); (self.1)(); r } }
pub struct Artist { jobs: Sender<Job>, pub got: Receiver<Got> }
impl Artist {
    /// `cache`: a folder for pictures of cards at rest. `wake` is called when something waits in `got`.
    pub fn new(cache: Option<PathBuf>, wake: impl Fn() + Send + 'static) -> Self {
        let (jobs, todo) = channel();
        let (tx, got) = channel();
        let out = Out(tx, Box::new(wake));
        let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
        let threads = rayon::ThreadPoolBuilder::new().num_threads((cores * 3 / 8).max(1)).start_handler(|_| desk::drawing()).build().expect("threads");
        std::thread::spawn(move || threads.install(move || {
            let mut crew = Crew { models: HashMap::new(), stage: None, room: Room::default(), small: vec![], pool: Pool::default(), q: 1.0, out, cache };
            loop {
                match todo.recv_timeout(Duration::from_secs(if crew.models.is_empty() { 3600 } else { 20 })) {
                    Ok(job) => if !crew.work(job) { return; },
                    // Nothing moves any more: the memory goes back.
                    Err(RecvTimeoutError::Timeout) => { let keep = crew.stage.as_ref().map(|s| s.key.clone()); crew.models.retain(|k, _| Some(k) == keep.as_ref()); crew.pool.lock().unwrap().clear(); crew.room = Room::default(); crew.small = vec![]; desk::tidy(); }
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
        }));
        Self { jobs, got }
    }
    pub fn send(&self, job: Job) { let _ = self.jobs.send(job); }
}

impl Crew {
    fn model(&mut self, look: &Look, device: &Device, big: bool) -> Option<&mut Live> {
        if !self.models.contains_key(&look.key) {
            // The grid needs each model once. Only the last few stay for the pointer.
            if self.models.len() > 3 { let keep = self.stage.as_ref().map(|s| s.key.clone()); self.models.retain(|k, _| Some(k) == keep.as_ref()); }
            match Live::build(look, device) {
                Ok(m) => { self.models.insert(look.key.clone(), m); }
                Err(e) => { let _ = self.out.send(Got::Problem(format!("The 3D model of {} cannot be shown: {e}", device.name), big)); return None; }
            }
        }
        self.models.get_mut(&look.key)
    }
    /// False when nobody listens any more.
    fn work(&mut self, job: Job) -> bool {
        match job {
            Job::Card(c) => return self.card(*c),
            Job::Enter { look, device, way, turn } => {
                let old = self.stage.take();
                let Some(m) = self.model(&look, &device, true) else { return true };
                let (home, parts) = (m.home(), m.parts());
                let to = [home.azimuth, home.polar, home.over, 1.0, 0.0, 0.0];
                let mut at = to;
                if way == 0.0 && let Some(old) = &old { at = old.at; } else { at[0] += turn[0] - way * 0.7; at[1] += turn[1]; }
                let to = if way == 0.0 && let Some(old) = &old { old.to } else { to };
                self.stage = Some(Stage { key: look.key, at, to, grab: [0.0; 2], shake: 0.0, dress: old.map_or_else(Default::default, |o| if way == 0.0 { o.dress } else { Default::default() }), shot: None });
                self.dress(f32::INFINITY);
                return self.out.send(Got::Parts(parts)).is_ok();
            }
            Job::Dress(scene, accent) => { if let Some(s) = &mut self.stage { s.dress = (*scene, accent); } self.dress(0.0); }
            Job::Aim(aim) => if let Some(s) = &mut self.stage && let Some(m) = self.models.get(&s.key) {
                let a = match aim { Aim::View(v) => Some(m.view(v)), Aim::Part(p) => m.face(&p), Aim::Pose([azimuth, polar]) => Some(Angle { azimuth, polar, over: 0.0 }) };
                if let Some(a) = a {
                    // The short way round.
                    let turn = std::f32::consts::TAU;
                    s.to = [a.azimuth + ((s.at[0] - a.azimuth) / turn).round() * turn, a.polar, a.over, 1.0, 0.0, 0.0];
                }
            },
            Job::Grab => if let Some(s) = &mut self.stage { s.grab = [s.to[0], s.to[1]]; },
            Job::Drag([x, y]) => if let Some(s) = &mut self.stage { s.to[0] = s.grab[0] + x; s.to[1] = (s.grab[1] + y).clamp(0.04, 1.5); },
            Job::Zoom(more, [x, y]) => if let Some(s) = &mut self.stage {
                let zoom = (s.to[3] * more).clamp(0.8, 4.0);
                let by = zoom / s.to[3];
                for (n, c) in [(4, x), (5, y)] { s.to[n] = if zoom <= 1.0 { 0.0 } else { c - (c - s.to[n]) * by }; }
                s.to[3] = zoom;
            },
            Job::Shake => if let Some(s) = &mut self.stage { s.shake = 420.0; },
            Job::Pick([x, y], click) => if let Some(s) = &self.stage && let Some(shot) = &s.shot && let Some(m) = self.models.get(&s.key) { return self.out.send(Got::Pick(m.pick(shot, x, y), click)).is_ok(); },
            Job::Frame(f) => return self.frame(f),
            Job::Leave => self.stage = None,
            Job::Fresh => { self.models.clear(); }
        }
        true
    }
    fn dress(&mut self, ms: f32) {
        if let Some(s) = &self.stage && let Some(m) = self.models.get_mut(&s.key) { m.dress(&s.dress.0, s.dress.1); if ms > 0.0 { m.advance(ms); } }
    }
    fn frame(&mut self, f: Frame) -> bool {
        let start = Instant::now();
        let Some(s) = &mut self.stage else { return self.out.send(Got::Missed).is_ok() };
        let Some(m) = self.models.get_mut(&s.key) else { return self.out.send(Got::Missed).is_ok() };
        let mut moving = m.advance(f.ms);
        for (n, speed) in [110.0, 110.0, 130.0, 70.0, 70.0, 70.0].into_iter().enumerate() { s.at[n] = towards(s.at[n], s.to[n], f.ms, speed); moving |= s.at[n] != s.to[n]; }
        s.shake = (s.shake - f.ms).max(0.0);
        moving |= s.shake > 0.0;
        let shift = (s.shake / 9.0).sin() * 0.035 * (s.shake / 420.0) * f.rect[3];
        let mut shot = scene::Shot { w: f.w, h: f.h, rect: Rect { x: f.rect[0] + shift, y: f.rect[1], w: f.rect[2], h: f.rect[3] }, angle: Angle { azimuth: s.at[0], polar: s.at[1], over: s.at[2] }, zoom: s.at[3], pan: [s.at[4] * f.q, s.at[5] * f.q] };
        let spots = m.spots(&shot, &f.parts);
        s.shot = Some(shot);
        let mut lent = lend(&self.pool, f.w * f.h);
        let pixels: &mut [u8] = bytemuck::cast_slice_mut(&mut lent.pixels[..]);
        let k = if moving { self.q } else { 1.0 };
        if k > 0.95 { m.draw(&mut self.room, &shot, f.ground, pixels); } else {
            let (w, h) = ((f.w as f32 * k) as usize, (f.h as f32 * k) as usize);
            let (kx, ky) = (w as f32 / f.w as f32, h as f32 / f.h as f32);
            self.small.resize(w * h * 4, 0);
            let r = shot.rect;
            shot = scene::Shot { w, h, rect: Rect { x: r.x * kx, y: r.y * ky, w: r.w * kx, h: r.h * ky }, pan: [shot.pan[0] * kx, shot.pan[1] * ky], ..shot };
            m.draw(&mut self.room, &shot, f.ground, &mut self.small);
            enlarge(&self.small, (w, h), pixels, (f.w, f.h));
        }
        let work = start.elapsed().as_secs_f32() * 1000.0;
        // Aim for pictures that take eight milliseconds, and change slowly so that nobody sees it.
        if moving { self.q = (self.q * (8.0 / work.max(0.1)).sqrt().clamp(0.9, 1.03)).clamp(0.5, 1.0); }
        if f.away { pale(pixels, f.ground, 0.45); }
        if f.radius > 0.5 { round(pixels, f.w, f.h, f.radius, None); }
        self.out.send(Got::Stage { frame: f, pixels: Bytes::from_owner(lent), moving, spots }).is_ok()
    }
    fn card(&mut self, c: Card) -> bool {
        let rest = c.turn == [0.0; 2];
        // One picture serves light and dark only when the ground is the same, so that is part of its name.
        let name = format!("{} {}x{} {:?} {} {}", c.look.key, c.w, c.h, c.ground, c.foot, scene::LOOKS);
        let file = self.cache.as_ref().filter(|_| rest).map(|d| d.join(format!("{:016x}.png", hash(&name))));
        let mut lent = lend(&self.pool, c.w * c.h);
        let pixels: &mut [u8] = bytemuck::cast_slice_mut(&mut lent.pixels[..]);
        if !file.as_ref().is_some_and(|f| read(f, c.w, c.h, pixels).is_some()) {
            let dressed = self.stage.as_ref().is_some_and(|s| s.key == c.look.key);
            if self.model(&c.look, &c.device, false).is_none() { return self.out.send(Got::Missed).is_ok(); }
            let m = self.models.get_mut(&c.look.key).unwrap();
            if dressed { m.dress(&Scene::default(), [0; 3]); m.advance(f32::INFINITY); }
            let home = m.home();
            let shot = scene::Shot { w: c.w, h: c.h, rect: Rect { x: 0.0, y: (c.h as f32 * 0.016).round(), w: c.w as f32, h: c.h as f32 - c.foot }, angle: Angle { azimuth: home.azimuth + c.turn[0], polar: home.polar + c.turn[1], over: home.over }, zoom: 1.0, pan: [0.0; 2] };
            m.draw(&mut self.room, &shot, c.ground, pixels);
            if dressed { self.dress(f32::INFINITY); }
            if let Some(f) = file { let _ = write(&f, c.w, c.h, pixels); }
        }
        if c.away { pale(pixels, c.ground, 0.4); }
        round(pixels, c.w, c.h, c.radius, Some(c.page));
        self.out.send(Got::Card { place: c.place, id: c.device.id, w: c.w, h: c.h, pixels: Bytes::from_owner(lent) }).is_ok()
    }
}

/// Names of files must be the same after a restart.
fn hash(s: &str) -> u64 { s.bytes().fold(0xcbf29ce484222325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100000001b3)) }
fn swap(px: &mut [u8]) { for p in px.chunks_exact_mut(4) { p.swap(0, 2); } }
fn read(file: &PathBuf, w: usize, h: usize, px: &mut [u8]) -> Option<()> {
    let mut r = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(file).ok()?)).read_info().ok()?;
    let i = r.info();
    if (i.width as usize, i.height as usize, i.color_type) != (w, h, png::ColorType::Rgba) { return None; }
    r.next_frame(px).ok()?;
    swap(px);
    Some(())
}
fn write(file: &PathBuf, w: usize, h: usize, px: &mut [u8]) -> Option<()> {
    let dir = file.parent()?;
    std::fs::create_dir_all(dir).ok()?;
    // Pictures of old sizes and colours would pile up.
    if std::fs::read_dir(dir).ok()?.count() > 200 { for f in std::fs::read_dir(dir).ok()?.flatten() { if f.path().extension().is_some_and(|e| e == "png") { let _ = std::fs::remove_file(f.path()); } } }
    let part = file.with_extension("part");
    let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(&part).ok()?), w as u32, h as u32);
    e.set_color(png::ColorType::Rgba);
    e.set_compression(png::Compression::Fast);
    swap(px);
    let done = e.write_header().and_then(|mut w| w.write_image_data(px));
    swap(px);
    done.ok()?;
    std::fs::rename(part, file).ok()
}

/// Grey, and mostly the ground.
fn pale(px: &mut [u8], ground: [u8; 3], a: f32) {
    let g = [ground[2], ground[1], ground[0]].map(f32::from);
    for p in px.chunks_exact_mut(4) {
        let l = 0.0722 * f32::from(p[0]) + 0.7152 * f32::from(p[1]) + 0.2126 * f32::from(p[2]);
        let of = 0.0722 * g[0] + 0.7152 * g[1] + 0.2126 * g[2];
        for i in 0..3 { p[i] = (g[i] + (l - of) * a).clamp(0.0, 255.0) as u8; }
    }
}
/// Cuts round corners, with a soft edge.
fn round(px: &mut [u8], w: usize, h: usize, r: f32, page: Option<[u8; 3]>) {
    let n = (r.ceil() as usize).min(w / 2).min(h / 2);
    for y in 0..n { for x in 0..n {
        let (dx, dy) = (r - x as f32 - 0.5, r - y as f32 - 0.5);
        let a = (r - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0);
        if a >= 1.0 || dx < 0.0 || dy < 0.0 { continue; }
        for (x, y) in [(x, y), (w - 1 - x, y), (x, h - 1 - y), (w - 1 - x, h - 1 - y)] {
            let p = &mut px[(y * w + x) * 4..][..4];
            for i in 0..3 { p[i] = (f32::from(p[i]) * a + page.map_or(0.0, |c| f32::from(c[2 - i])) * (1.0 - a) + 0.5) as u8; }
            if page.is_none() { p[3] = (a * 255.0 + 0.5) as u8; }
        }
    } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_picture_comes_back_from_its_file() {
        let file = std::env::temp_dir().join(format!("desktopus-{}/a.png", std::process::id()));
        let mut px: Vec<u8> = (0..4 * 6).map(|i| if i % 4 == 3 { 255 } else { i as u8 }).collect();
        let was = px.clone();
        write(&file, 3, 2, &mut px).unwrap();
        assert_eq!(px, was);
        px.fill(0);
        assert!(read(&file, 2, 2, &mut px).is_none());
        read(&file, 3, 2, &mut px).unwrap();
        assert_eq!(px, was);
        std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }
    #[test]
    fn pictures_of_any_size_come_from_the_pool() {
        let pool = Pool::default();
        for size in [12, 4000, 0, 90, 4000] {
            let mut l = lend(&pool, size);
            assert_eq!(l.pixels.len(), size);
            l.pixels.fill(7);
            assert_eq!(l.as_ref().len(), size * 4);
        }
        assert!((1..=4).contains(&pool.lock().unwrap().len()));
    }
    #[test]
    fn a_device_that_is_away_is_grey_and_the_ground_stays() {
        let mut px = [30, 20, 10, 255, 0, 0, 255, 255];
        pale(&mut px, [10, 20, 30], 0.4);
        assert_eq!(px[..3], [30, 20, 10]);
        assert!(px[4..7].iter().all(|v| *v > 10 && *v < 60));
    }
}
