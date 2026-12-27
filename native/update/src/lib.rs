//! Finds, checks and installs new versions of the program.
//!
//! The window calls these on threads, because all of them may block. In this order:
//! 1. `main` calls `wait_for_old()` before `single::first`, then `settle(VERSION)` after it.
//! 2. `check` reads `latest.json` of the newest release, `fetch` downloads and compares the file with the checksum in there.
//!    Not the API of GitHub: that one allows only 60 questions an hour for everybody behind one address.
//! 3. `install` starts the exchange. The program must then end at once, because the new one waits for it.
//!
//! One small file remembers what is downloaded and what was tried. A version that did not take is not offered by `ready`
//! again, so that a computer where it cannot work does not try on every start. `ready_again` is for a click.
mod swap;
#[cfg(test)]
mod tests;
mod web;

use desktopus_core::{Result, store::Store};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::Duration;

const RELEASES: &str = "https://github.com/dafex301/desktopus/releases/";
/// The hidden argument of a program that was started by an update.
const AFTER: &str = "--after-update";

/// A release that is newer than this program.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct News {
    pub version: String,
    /// Its entry in CHANGELOG.md: headings and bullets.
    pub notes: String,
    pub page: String,
    /// The file for this copy of the program, if it can update itself and the release has one.
    asset: Option<Asset>,
}

/// One file of a release. Its address is not written anywhere: the program makes it from the version and the name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Asset { name: String, size: u64, sha256: String }

/// A download that fits its checksum.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ready {
    pub version: String,
    pub notes: String,
    pub page: String,
    asset: String,
    sha256: String,
}

/// How this copy of the program can update itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum How {
    /// Windows, installed: the new setup runs without a window.
    Installer,
    /// Windows, one file somewhere: it is exchanged.
    Replace,
    /// macOS: the app is exchanged.
    Bundle,
    /// Not by itself. Show the page of the release.
    Page,
}

pub fn how() -> How { Place::here().how }
/// The newest release, if it is newer than `current`.
pub fn check(current: &str) -> Result<Option<News>> { Place::here().check(current) }
/// Downloads and checks it. `progress` goes from 0 to 1.
pub fn fetch(news: &News, progress: impl Fn(f32)) -> Result<Ready> { Place::here().fetch(news, progress) }
/// A finished download that may be installed without asking.
pub fn ready(current: &str) -> Option<Ready> { Place::here().ready(current) }
/// The same, also when installing it failed before. Only for a deliberate click.
pub fn ready_again(current: &str) -> Option<Ready> { Place::here().ready_again(current) }
/// Starts installing. After `Ok` the program must end at once. After `Err` everything is as before.
/// `hidden`: the new version starts with only its tray icon.
pub fn install(ready: &Ready, hidden: bool) -> Result<()> { Place::here().install(ready, hidden) }
/// Once at the start, before anything else here: notes whether the last attempt worked and removes what is left of it.
pub fn settle(current: &str) { Place::here().settle(current) }
/// The version whose installation did not take.
pub fn failed(current: &str) -> Option<String> { Place::here().failed(current) }

/// First thing in `main`: a program that an update started waits here until the old one has ended. Otherwise it would
/// find the old one running, show that one's window and leave. For all other starts this does nothing.
pub fn wait_for_old() {
    if std::env::args().any(|a| a == AFTER) { wait_for(&data().join("running.lock"), Duration::from_secs(20)); }
}

/// The file `desk::single` keeps locked as long as the program runs. Unlike a process number, nobody else can get it.
fn wait_for(lock: &Path, most: Duration) {
    let Ok(file) = fs::File::options().write(true).open(lock) else { return };
    let start = std::time::Instant::now();
    while matches!(file.try_lock(), Err(fs::TryLockError::WouldBlock)) && start.elapsed() < most { std::thread::sleep(Duration::from_millis(50)); }
}

/// The same folder as in `desk::single`.
fn data() -> PathBuf {
    Store::elsewhere().unwrap_or_else(|| dirs::data_local_dir().unwrap_or_else(std::env::temp_dir).join("dev.desktopus.app"))
}

/// What is remembered between starts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct State { ready: Option<Ready>, tried: Option<Try>, failed: Option<Try> }

/// Two copies of the program share the file, so an attempt belongs to one of them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Try { version: String, program: String }

static STATE: Mutex<()> = Mutex::new(());
static FETCH: Mutex<()> = Mutex::new(());
fn hold(m: &'static Mutex<()>) -> MutexGuard<'static, ()> { m.lock().unwrap_or_else(|e| e.into_inner()) }

/// Everything that depends on where the program runs.
struct Place {
    /// For downloads. Only this user can write there.
    dir: PathBuf,
    /// The program file, or the app on macOS.
    program: PathBuf,
    how: How,
    /// A folder on this computer instead of GitHub, for trying it out. Everything lies in there side by side.
    test: Option<String>,
}

impl Place {
    fn here() -> Self {
        static HERE: OnceLock<(How, PathBuf)> = OnceLock::new();
        let (how, program) = HERE.get_or_init(|| std::env::current_exe().map_or((How::Page, PathBuf::new()), |exe| how_at(&exe))).clone();
        let test = test_folder(Store::elsewhere().is_some(), std::env::var("DESKTOPUS_UPDATES").ok());
        Self { dir: data().join("update"), program, how, test }
    }

    fn asset(&self) -> &'static str {
        match self.how {
            How::Installer => "Desktopus-Setup.exe",
            How::Replace => "Desktopus.exe",
            How::Bundle => "Desktopus-macOS.tar.gz",
            How::Page => "",
        }
    }

    fn address(&self, version: &str, name: &str) -> String {
        self.test.as_ref().map_or_else(|| format!("{RELEASES}download/v{version}/{name}"), |folder| format!("{folder}{name}"))
    }

    fn check(&self, current: &str) -> Result<Option<News>> {
        let url = self.test.as_ref().map_or_else(|| format!("{RELEASES}latest/download/latest.json"), |folder| format!("{folder}latest.json"));
        let Some(mut found) = web::latest(&url, self.test.is_some())? else { return Ok(None) };
        if !newer(&found.version, current) { return Ok(None); }
        let clean = |c: &char| *c == '\n' || !c.is_control();
        Ok(Some(News {
            notes: found.notes.chars().filter(clean).take(20_000).collect(),
            page: format!("{RELEASES}tag/v{}", found.version),
            asset: found.files.remove(self.asset()).map(|f| Asset { name: self.asset().into(), size: f.size, sha256: f.sha256 }),
            version: found.version,
        }))
    }

    fn fetch(&self, news: &News, progress: impl Fn(f32)) -> Result<Ready> {
        let _one = hold(&FETCH);
        if self.how == How::Page { return Err("This copy of Desktopus cannot update itself. Download the new version from its page.".into()); }
        let asset = news.asset.as_ref().filter(|a| a.name == self.asset() && plain(&news.version));
        let asset = asset.ok_or("This version has no download for this computer yet.")?;
        let sha256 = asset.sha256.to_ascii_lowercase();
        if sha256.len() != 64 || !sha256.bytes().all(|b| b.is_ascii_hexdigit()) { return Err("There is no checksum for this download, so it was not started.".into()); }
        let ready = Ready { version: news.version.clone(), notes: news.notes.clone(), page: news.page.clone(), asset: asset.name.clone(), sha256 };
        let file = self.file(&ready);
        if !fits(&file, &ready.sha256) {
            private(&self.dir)?;
            let part = self.dir.join("download.part");
            let done = web::download(&self.address(&news.version, &asset.name), asset.size, &part, self.test.is_some(), &progress)
                .and_then(|got| if got == ready.sha256 { Ok(()) } else { Err("The download does not fit its checksum, so it was thrown away.".into()) })
                .and_then(|_| patiently(|| fs::rename(&part, &file)).map_err(|e| format!("The download could not be saved: {e}")));
            if done.is_err() { let _ = fs::remove_file(&part); }
            done?;
        }
        self.change(|s| s.ready = Some(ready.clone()))?;
        self.tidy();
        progress(1.0);
        Ok(ready)
    }

    fn ready(&self, current: &str) -> Option<Ready> {
        let failed = self.failed(current);
        self.ready_again(current).filter(|r| failed.as_ref() != Some(&r.version))
    }

    fn ready_again(&self, current: &str) -> Option<Ready> {
        self.state().ready.filter(|r| r.asset == self.asset() && newer(&r.version, current) && fits(&self.file(r), &r.sha256))
    }

    fn install(&self, ready: &Ready, hidden: bool) -> Result<()> {
        let file = self.file(ready);
        if self.how == How::Page || ready.asset != self.asset() { return Err("This copy of Desktopus cannot update itself.".into()); }
        if !plain(&ready.version) || !fits(&file, &ready.sha256) { return Err("The download is damaged or gone. Download it again.".into()); }
        let this = Try { version: ready.version.clone(), program: self.program.to_string_lossy().into() };
        // Without this note a version that cannot work would be tried on every start.
        self.change(|s| s.tried = Some(this.clone()))?;
        let done = match self.how {
            How::Installer => swap::setup(&file, &self.program, hidden),
            How::Replace => swap::program(&file, &ready.sha256, &self.program, hidden),
            _ => swap::bundle(&file, &self.program, hidden),
        };
        if done.is_err() { let _ = self.change(|s| { s.tried = None; s.failed = Some(this); }); }
        done
    }

    fn settle(&self, current: &str) {
        let mine = |t: &Try| Path::new(&t.program) == self.program;
        let _ = self.change(|s| {
            if let Some(t) = s.tried.take_if(|t| mine(t)) { s.failed = Some(t); }
            s.failed.take_if(|t| mine(t) && !newer(&t.version, current));
            s.ready.take_if(|r| !newer(&r.version, current));
        });
        self.tidy();
        if matches!(self.how, How::Replace | How::Bundle) { swap::tidy(&self.program); }
    }

    fn failed(&self, current: &str) -> Option<String> {
        self.state().failed.filter(|t| Path::new(&t.program) == self.program && newer(&t.version, current)).map(|t| t.version)
    }

    /// The version is digits and dots and the name one of ours, so this never leaves the folder.
    fn file(&self, ready: &Ready) -> PathBuf {
        let (a, b, c, _) = number(&ready.version).unwrap_or_default();
        self.dir.join(format!("{a}.{b}.{c}-{}", self.asset()))
    }

    /// A broken file counts as none.
    fn state(&self) -> State {
        fs::read(self.dir.join("state.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    fn change(&self, f: impl FnOnce(&mut State)) -> Result<()> {
        let _one = hold(&STATE);
        let before = self.state();
        let mut now = before.clone();
        f(&mut now);
        if now == before { return Ok(()); }
        private(&self.dir)?;
        // Written next to it and renamed, so that a crash leaves no half file.
        let (file, temp) = (self.dir.join("state.json"), self.dir.join("state.tmp"));
        fs::write(&temp, serde_json::to_vec_pretty(&now).map_err(|e| e.to_string())?)
            .and_then(|_| patiently(|| fs::rename(&temp, &file)))
            .map_err(|e| format!("The state of the update could not be saved: {e}"))
    }

    /// Old downloads. The setup that just started this program may still be open: then it goes next time.
    fn tidy(&self) {
        let _one = hold(&STATE);
        let keep = self.state().ready.map(|r| self.file(&r));
        for file in fs::read_dir(&self.dir).into_iter().flatten().flatten().map(|e| e.path()) {
            if file.is_file() && !file.ends_with("state.json") && Some(&file) != keep.as_ref() { let _ = fs::remove_file(file); }
        }
    }
}

/// How the program at this path can update itself, and what has to be exchanged for it.
fn how_at(exe: &Path) -> (How, PathBuf) {
    let page = (How::Page, exe.to_path_buf());
    let Some(folder) = exe.parent() else { return page };
    if cfg!(windows) {
        // Built here by a developer, or in a folder for administrators.
        if folder.join(".cargo-lock").exists() || !writable(folder) { return page; }
        let installed = exe.file_name().is_some_and(|n| n.eq_ignore_ascii_case("Desktopus.exe")) && folder.join("uninstall.exe").is_file();
        return (if installed { How::Installer } else { How::Replace }, exe.into());
    }
    if cfg!(target_os = "macos") {
        // macOS runs an app that was not moved out of the downloads from a random read-only place. A disk image is read-only too.
        let moved = exe.components().any(|c| c.as_os_str() == "AppTranslocation");
        let app = exe.ancestors().nth(3).filter(|a| folder.ends_with("Contents/MacOS") && a.extension().is_some_and(|e| e == "app"));
        if let Some(app) = app.filter(|a| !moved && a.parent().is_some_and(writable)) { return (How::Bundle, app.into()); }
    }
    page
}

fn writable(folder: &Path) -> bool {
    let probe = folder.join(format!(".desktopus-{}", std::process::id()));
    fs::File::create(&probe).is_ok() && fs::remove_file(&probe).is_ok()
}

/// GitHub, or a test server on this computer. Without a separate data folder there is no way to name another address.
fn test_folder(elsewhere: bool, wish: Option<String>) -> Option<String> {
    let url = wish.filter(|url| elsewhere && loopback(url))?;
    url.rfind('/').map(|end| url[..=end].into())
}

fn loopback(url: &str) -> bool {
    // Only digits up to the slash: in http://127.0.0.1:80@example.org/ the server is example.org.
    let port = url.strip_prefix("http://127.0.0.1:").and_then(|rest| rest.split_once('/')).map(|(port, _)| port);
    port.is_some_and(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
}

/// The last part is true for a finished version, so 0.2.0-beta comes before 0.2.0.
fn number(version: &str) -> Option<(u64, u64, u64, bool)> {
    let version = version.split('+').next()?;
    let (numbers, last) = version.split_once('-').map_or((version, true), |(n, _)| (n, false));
    let mut parts = numbers.split('.').map(|p| p.bytes().all(|b| b.is_ascii_digit()).then(|| p.parse().ok())?);
    let all = (parts.next()??, parts.next()??, parts.next()??, last);
    parts.next().is_none().then_some(all)
}

/// Exactly like 0.2.0, so that it is safe in an address and a file name.
fn plain(version: &str) -> bool { number(version).is_some_and(|(a, b, c, _)| format!("{a}.{b}.{c}") == version) }

/// Only finished versions count as new. What cannot be read is never newer.
fn newer(version: &str, current: &str) -> bool { plain(version) && number(current).is_some_and(|now| number(version) > Some(now)) }

fn fits(file: &Path, sha256: &str) -> bool { web::sha256(file).is_ok_and(|got| got == sha256) }

fn private(dir: &Path) -> Result<()> {
    let made = fs::create_dir_all(dir);
    #[cfg(unix)]
    let made = made.and_then(|_| fs::set_permissions(dir, std::os::unix::fs::PermissionsExt::from_mode(0o700)));
    made.map_err(|e| format!("The folder for updates could not be made: {e}"))
}

/// A virus scanner often holds a new file for a moment.
fn patiently(f: impl Fn() -> std::io::Result<()>) -> std::io::Result<()> {
    for _ in 0..10 {
        match f() {
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied || e.raw_os_error() == Some(32) => std::thread::sleep(Duration::from_millis(100)),
            done => return done,
        }
    }
    f()
}
