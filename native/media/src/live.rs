//! Everything the camera and microphone pages ask the computer for, and the threads that hold a running device.
//! A device is on only between a click and `Hold` going away, and what comes from it is never stored.
use crate::looks::{Painter, Picture, Wish};
use desktopus_core::store::Store;
use desktopus_core::studio::obs::{Applied, Effects, Obs, Status};
use desktopus_core::studio::{self, Device, Kind, Mac, camera, keyboard, look, microphone};
use kit::iced::widget::image::Handle;
use kit::{Post, Result};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::{Duration, Instant};

/// A camera that is on. Dropping it turns it off.
pub trait Pictures {
    /// Waits a moment for the next picture. An error means that the camera is gone.
    fn next(&mut self) -> Result<Option<Picture>>;
}
/// A microphone that is on. Dropping it turns it off.
pub trait Ear {
    /// The loudest sample since the last question, 0 to 1.
    fn peak(&self) -> f32;
    /// Plays the microphone in the speakers.
    fn listen(&mut self, on: bool) -> Result<()>;
    fn gone(&self) -> bool;
}

/// It is a trait so tests can use a simulated one. Everything may take a while: never call it on the window's thread.
pub trait System: Send + Sync {
    fn devices(&self) -> Result<Vec<Device>>;
    fn camera_read(&self, key: &str) -> Result<camera::State>;
    fn camera_set(&self, key: &str, id: &str, value: i32, auto: bool) -> Result<camera::State>;
    fn camera_restore(&self, key: &str) -> Result<camera::State>;
    fn microphone_read(&self, key: &str) -> Result<microphone::State>;
    fn microphone_set(&self, key: &str, level: microphone::Level) -> Result<microphone::State>;
    fn microphone_restore(&self, key: &str) -> Result<microphone::State>;
    fn microphone_peak(&self, key: &str) -> Result<f32>;
    /// The password is used once and not kept.
    fn obs_connect(&self, port: u16, password: &str) -> Result<Status>;
    fn obs_status(&self) -> Result<Status>;
    fn obs_disconnect(&self);
    fn obs_read(&self, kind: Kind, source: &str) -> Result<Applied>;
    /// `lut`: name and text of the LUT the effects need.
    fn obs_apply(&self, kind: Kind, source: &str, effects: &Effects, lut: Option<(String, String)>) -> Result<Applied>;
    fn obs_create_source(&self, kind: Kind, name: &str) -> Result<Status>;
    fn obs_virtual_camera(&self, on: bool) -> Result<Status>;
    /// Whether cameras can be shown on this system.
    fn has_preview(&self) -> bool { true }
    fn open_camera(&self, key: &str) -> Result<Box<dyn Pictures>>;
    /// Whether the system tells how loud a microphone is while another program listens to it.
    fn has_peak(&self) -> bool { true }
    /// The MacBook this is, if it is one, with everything that is built into it on one page.
    fn macbook(&self) -> Option<Mac> { None }
    fn has_light(&self) -> bool { false }
    fn light_read(&self) -> Result<keyboard::State> { Err("This computer has no keyboard light".into()) }
    fn light_set(&self, _: keyboard::Change) -> Result<keyboard::State> { self.light_read() }
    fn light_restore(&self) -> Result<keyboard::State> { self.light_read() }
    fn open_microphone(&self, key: &str) -> Result<Box<dyn Ear>>;
}

pub fn lock<T: ?Sized>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

/// This computer.
pub struct Real { home: PathBuf, /** Camera and microphone settings, one change at a time. */ device: Mutex<()>, obs: Mutex<Option<Obs>> }
impl Real {
    pub fn new() -> Self { Self { home: Store::system().home().into(), device: Mutex::default(), obs: Mutex::default() } }
    fn obs<T>(&self, job: impl FnOnce(&mut Obs) -> Result<T>) -> Result<T> {
        let mut held = lock(&self.obs);
        let result = job(held.as_mut().ok_or("Connect to OBS first")?);
        if held.as_ref().is_some_and(|o| !o.open) { *held = None; }
        result
    }
}
impl System for Real {
    fn devices(&self) -> Result<Vec<Device>> { let _one = lock(&self.device); studio::devices() }
    fn camera_read(&self, key: &str) -> Result<camera::State> { let _one = lock(&self.device); camera::read(&self.home, key) }
    fn camera_set(&self, key: &str, id: &str, value: i32, auto: bool) -> Result<camera::State> { let _one = lock(&self.device); camera::set(&self.home, key, id, value, auto) }
    fn camera_restore(&self, key: &str) -> Result<camera::State> { let _one = lock(&self.device); camera::put_back(&self.home, key) }
    fn microphone_read(&self, key: &str) -> Result<microphone::State> { let _one = lock(&self.device); microphone::read(&self.home, key) }
    fn microphone_set(&self, key: &str, level: microphone::Level) -> Result<microphone::State> { let _one = lock(&self.device); microphone::set(&self.home, key, level) }
    fn microphone_restore(&self, key: &str) -> Result<microphone::State> { let _one = lock(&self.device); microphone::put_back(&self.home, key) }
    fn microphone_peak(&self, key: &str) -> Result<f32> { microphone::peak(key) }
    fn obs_connect(&self, port: u16, password: &str) -> Result<Status> {
        let mut new = Obs::connect(port, password)?;
        let status = new.status()?;
        *lock(&self.obs) = Some(new);
        Ok(status)
    }
    fn obs_status(&self) -> Result<Status> { self.obs(|o| o.status()) }
    fn obs_disconnect(&self) { *lock(&self.obs) = None; }
    fn obs_read(&self, kind: Kind, source: &str) -> Result<Applied> { self.obs(|o| o.read(kind, source)) }
    fn obs_apply(&self, kind: Kind, source: &str, effects: &Effects, lut: Option<(String, String)>) -> Result<Applied> {
        self.obs(|o| {
            let path = lut.map(|(name, text)| look::save(&self.home, &name, &text)).transpose()?;
            o.apply(kind, source, effects, path.as_deref())
        })
    }
    fn obs_create_source(&self, kind: Kind, name: &str) -> Result<Status> { self.obs(|o| o.create_source(kind, name)) }
    fn obs_virtual_camera(&self, on: bool) -> Result<Status> { self.obs(|o| o.virtual_camera(on)) }
    fn has_peak(&self) -> bool { cfg!(windows) }
    fn macbook(&self) -> Option<Mac> { studio::macbook() }
    fn has_light(&self) -> bool { keyboard::there() }
    fn light_read(&self) -> Result<keyboard::State> { let _one = lock(&self.device); keyboard::read(&self.home) }
    fn light_set(&self, change: keyboard::Change) -> Result<keyboard::State> { let _one = lock(&self.device); keyboard::set(&self.home, change) }
    fn light_restore(&self) -> Result<keyboard::State> { let _one = lock(&self.device); keyboard::put_back(&self.home) }
    fn has_preview(&self) -> bool { cfg!(any(windows, target_os = "macos")) }
    #[cfg(any(windows, target_os = "macos"))]
    fn open_camera(&self, key: &str) -> Result<Box<dyn Pictures>> { Ok(Box::new(crate::camera::Camera::open(&self.path(key)?)?)) }
    #[cfg(not(any(windows, target_os = "macos")))]
    fn open_camera(&self, _: &str) -> Result<Box<dyn Pictures>> { Err("The live picture works on Windows and macOS only for now".into()) }
    fn open_microphone(&self, key: &str) -> Result<Box<dyn Ear>> {
        // Without permission macOS would only give silence.
        #[cfg(target_os = "macos")]
        crate::camera::allow(false)?;
        Ok(Box::new(crate::audio::Microphone::open(&self.path(key)?)?))
    }
}
impl Real {
    /// What the system calls the device. Empty for "whatever is the usual one".
    fn path(&self, key: &str) -> Result<String> { Ok(self.devices()?.into_iter().find(|d| d.key == key).ok_or("The device is no longer connected")?.path) }
}

/// Keeps a device on. Whoever drops it turns the device off, within a twentieth of a second.
pub struct Hold(Arc<AtomicBool>);
impl Drop for Hold { fn drop(&mut self) { self.0.store(true, SeqCst); } }

/// All devices that are on, so that the window can turn them off when it closes.
#[derive(Default)]
pub struct Running { all: Mutex<Vec<Weak<AtomicBool>>>, /** One camera and one microphone at a time: a new one waits until the last is off. */ camera: Mutex<()>, microphone: Mutex<()> }
impl Running {
    fn hold(&self) -> (Hold, Arc<AtomicBool>) {
        let off = Arc::new(AtomicBool::new(false));
        let mut all = lock(&self.all);
        all.retain(|w| w.strong_count() > 0);
        all.push(Arc::downgrade(&off));
        (Hold(off.clone()), off)
    }
    pub fn stop(&self) { for off in lock(&self.all).iter().filter_map(Weak::upgrade) { off.store(true, SeqCst); } }
}

/// What the threads tell their page, with the number of the start it belongs to.
#[derive(Debug)]
pub enum News { /** On, or why not. */ On(Result<()>), /** `Watch::newest` holds a picture. */ Picture, /** Playing in the speakers did not work. */ Deaf(String), /** Off, because it was unplugged or the window closed. */ Off }
pub struct Turn(pub u32, pub News);

pub struct Watch { pub wish: Mutex<Wish>, pub newest: Mutex<Option<Handle>> }
/// Turns the camera on. The page shows `Watch::newest` after each `News::Picture`, so pictures never pile up.
pub fn watch(system: Arc<dyn System>, running: Arc<Running>, key: String, screen: Arc<Watch>, post: Post, turn: u32) -> Hold {
    let (hold, off) = running.hold();
    std::thread::spawn(move || {
        let _one = lock(&running.camera);
        if off.load(SeqCst) { return; }
        let tell = |news| post.send(Turn(turn, news));
        let mut camera = match system.open_camera(&key) { Ok(c) => c, Err(e) => return tell(News::On(Err(e))) };
        let (start, mut painter, mut first) = (Instant::now(), Painter::default(), true);
        while !off.load(SeqCst) {
            match camera.next() {
                Ok(Some(p)) => {
                    // A busy camera only says so when it should give its first picture.
                    if std::mem::take(&mut first) { tell(News::On(Ok(()))); }
                    let wish = lock(&screen.wish).clone();
                    let picture = painter.paint(&p, &wish);
                    if lock(&screen.newest).replace(picture).is_none() { tell(News::Picture); }
                }
                Ok(None) if first && start.elapsed() > Duration::from_secs(10) => return tell(News::On(Err("The camera sends no picture".into()))),
                Ok(None) => {}
                Err(e) => return tell(if first { News::On(Err(e)) } else { News::Off }),
            }
        }
        drop(camera);
        tell(News::Off);
    });
    hold
}

/// The microphone's level as the bits of an `f32`, and whether the user wants to hear it.
#[derive(Default)]
pub struct Heard { peak: AtomicU32, pub listen: AtomicBool }
impl Heard { pub fn peak(&self) -> f32 { f32::from_bits(self.peak.load(SeqCst)) } }
pub fn hear(system: Arc<dyn System>, running: Arc<Running>, key: String, heard: Arc<Heard>, post: Post, turn: u32) -> Hold {
    let (hold, off) = running.hold();
    std::thread::spawn(move || {
        let _one = lock(&running.microphone);
        if off.load(SeqCst) { return; }
        let tell = |news| post.send(Turn(turn, news));
        let mut ear = match system.open_microphone(&key) { Ok(e) => e, Err(e) => return tell(News::On(Err(e))) };
        tell(News::On(Ok(())));
        let (mut listening, mut before) = (false, 0.0);
        while !off.load(SeqCst) && !ear.gone() {
            // Over the last 40 ms, the time between two looks at the meter.
            let now = ear.peak();
            heard.peak.store(now.max(before).to_bits(), SeqCst);
            before = now;
            let wanted = heard.listen.load(SeqCst);
            if wanted != listening {
                listening = wanted;
                if let Err(e) = ear.listen(wanted) { listening = false; heard.listen.store(false, SeqCst); tell(News::Deaf(e)); }
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        drop(ear);
        tell(News::Off);
    });
    hold
}
