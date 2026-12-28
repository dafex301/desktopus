//! Files on disk: imported device definitions, 3D models and backups.
use crate::definition::{self, Definition, Family, Kind};
use crate::families::perihub;
use crate::model::DeviceState;
use crate::monitor::{scenes::Scene, Stored};
use crate::Result;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

// Every file in core/devices, collected by build.rs.
include!(concat!(env!("OUT_DIR"), "/built_in.rs"));

/// The device database that ships with Desktopus.
pub fn built_in() -> Vec<Definition> {
    BUILT_IN.iter().map(|t| serde_json::from_str(t).expect("built-in definition")).collect()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Backup {
    pub file: String,
    pub device: String,
    pub name: String,
    /// Milliseconds since 1970.
    pub saved_at: u64,
    /// Made by itself before a change. Only these are ever cleaned up.
    #[serde(default)]
    pub auto: bool,
    pub state: DeviceState,
}

/// So many automatic backups stay for one device, next to its very first one.
const MOST_AUTO: usize = 30;

/// A 3D model the user added.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct UserModel {
    pub id: String,
    pub text: String,
}

const MOST_MODEL: usize = 200_000;

/// Settings in the data folder itself, and folders with more of them. Backups, pictures and what a device last held are
/// not among them.
const SMALL: [&str; 4] = ["window.json", "sound.json", "theme.txt", "no-battery-alerts.txt"];
const SMALL_FOLDERS: [&str; 4] = ["devices", "models", "monitors", "studio"];
const OWN_SCENES: &str = "monitors/own.scenes.json";
/// Where the settings go that `start_over` puts away.
const RESET: &str = "before-reset";

type Tell = fn(&str);
static NOTES: Mutex<(Option<Tell>, Vec<String>)> = Mutex::new((None, vec![]));

/// For the log. This crate has none, so the program says with `on_note` where these go; until then they wait.
pub fn note(text: impl Into<String>) {
    let text = text.into();
    let tell = {
        let mut notes = NOTES.lock().unwrap_or_else(|e| e.into_inner());
        if notes.0.is_none() && notes.1.len() < 50 {
            notes.1.push(text.clone());
        }
        notes.0
    };
    if let Some(tell) = tell {
        tell(&text);
    }
}

pub fn on_note(tell: Tell) {
    let early = {
        let mut notes = NOTES.lock().unwrap_or_else(|e| e.into_inner());
        notes.0 = Some(tell);
        std::mem::take(&mut notes.1)
    };
    early.iter().for_each(|t| tell(t));
}

pub struct Store {
    home: PathBuf,
}

impl Store {
    pub fn new(home: PathBuf) -> Self {
        Store { home }
    }

    pub fn system() -> Self {
        static HOME: OnceLock<PathBuf> = OnceLock::new();
        let find = || match (Self::elsewhere(), dirs::data_dir()) {
            (Some(own), _) => own,
            (None, Some(d)) => moved_in(&d),
            _ => PathBuf::from("desktopus-data"),
        };
        Store::new(HOME.get_or_init(find).clone())
    }

    /// Another data folder, for tests. The app then also leaves the system's own settings alone.
    pub fn elsewhere() -> Option<PathBuf> {
        // SETEL_HOME is its name from before the app was renamed.
        std::env::var_os("DESKTOPUS_HOME").or_else(|| std::env::var_os("SETEL_HOME")).map(PathBuf::from)
    }

    pub fn home(&self) -> &Path {
        &self.home
    }

    /// Once at the start of the program, before anything reads a setting, and only in the first running copy of it.
    /// Keeps the settings of the version before, and repairs what a crash or a power cut left.
    pub fn prepare(&self, version: &str) {
        self.sweep();
        self.keep_before(version);
        for name in self.small_files().iter().filter(|n| n.ends_with(".json")) {
            let _ = self.small(name, |b| fits(name, b));
        }
    }

    /// Names below the data folder, with `/`.
    fn small_files(&self) -> Vec<String> {
        let own = SMALL.iter().filter(|n| self.home.join(n).is_file()).map(|n| n.to_string());
        let more = SMALL_FOLDERS.iter().flat_map(|f| {
            json_files(&self.home.join(f)).into_iter().filter_map(move |p| Some(format!("{f}/{}", p.file_name()?.to_str()?)))
        });
        own.chain(more).collect()
    }

    /// What a crash can leave: parts of files that were never finished.
    fn sweep(&self) {
        let old = |p: &Path| fs::metadata(p).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e > Duration::from_secs(3600)));
        for folder in std::iter::once("").chain(SMALL_FOLDERS).chain(["last", "backups"]) {
            for path in fs::read_dir(self.home.join(folder)).into_iter().flatten().flatten().map(|e| e.path()) {
                let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                if name.ends_with(".tmp") && old(&path) {
                    let _ = fs::remove_file(&path);
                } else if folder.is_empty() && name.starts_with("half-") {
                    let _ = fs::remove_dir_all(&path);
                }
            }
        }
    }

    /// Before a new version runs for the first time, the small files are copied to `before-<old version>`.
    fn keep_before(&self, version: &str) {
        let mark = self.home.join("version.txt");
        let old = fs::read_to_string(&mark).unwrap_or_default().trim().to_string();
        if old == version {
            return;
        }
        let files = self.small_files();
        if !files.is_empty() {
            let safe: String = old.chars().filter(|c| c.is_ascii_alphanumeric() || ".+-".contains(*c)).take(40).collect();
            // Versions up to 0.1.1 did not write down which one they are.
            let name = format!("before-{}", if safe.is_empty() || safe == "reset" { "older" } else { &safe });
            let half = self.home.join(format!("half-{name}"));
            let copy = || -> std::io::Result<()> {
                let _ = fs::remove_dir_all(&half);
                for f in &files {
                    fs::create_dir_all(half.join(f).parent().unwrap())?;
                    fs::copy(self.home.join(f), half.join(f))?;
                }
                fs::write(half.join("saved-at.txt"), now().to_string())?;
                let _ = fs::remove_dir_all(self.home.join(&name));
                fs::rename(&half, self.home.join(&name))
            };
            if let Err(e) = copy() {
                // Tried again at the next start, because the mark stays as it is.
                return note(format!("The settings of the version before were not copied: {e}"));
            }
        }
        let folders = fs::read_dir(&self.home).into_iter().flatten().flatten().map(|e| e.path());
        let mut kept: Vec<(u64, PathBuf)> = folders
            .filter(|p| p.is_dir() && p.file_name().is_some_and(|n| n != RESET && n.to_string_lossy().starts_with("before-")))
            .map(|p| (fs::read_to_string(p.join("saved-at.txt")).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0), p))
            .collect();
        kept.sort();
        for (_, old) in kept.iter().rev().skip(2) {
            let _ = fs::remove_dir_all(old);
        }
        if let Err(e) = write_text(&mark, version) {
            note(e);
        }
    }

    /// Reads a small file with care. One that does not fit is renamed to `*.broken`, and its copy in `good`, from the last
    /// time it could be read, takes its place. None when there is nothing. An error means that the file is still there but
    /// out of reach: do not write over it.
    pub fn small(&self, name: &str, fits: impl Fn(&[u8]) -> bool) -> Result<Option<Vec<u8>>> {
        let (path, good) = (self.home.join(name), self.home.join("good").join(name));
        let why = match patient(|| fs::read(&path)) {
            Ok(bytes) if fits(&bytes) => {
                if fs::read(&good).ok().as_ref() != Some(&bytes) {
                    write_bytes(&good, &bytes).unwrap_or_else(note);
                }
                return Ok(Some(bytes));
            }
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Ok(_) => "is damaged".to_string(),
            Err(e) => format!("cannot be read ({e})"),
        };
        let aside = PathBuf::from(format!("{}.broken", path.display()));
        if let Err(e) = patient(|| fs::rename(&path, &aside)) {
            let text = format!("{name} {why}, and could not be set aside: {e}");
            note(&*text);
            return Err(text);
        }
        let last = fs::read(&good).ok().filter(|b| fits(b));
        match &last {
            Some(bytes) => {
                note(format!("{name} {why}. It is kept as {name}.broken, and its last good copy is used."));
                write_bytes(&path, bytes)?;
            }
            None => note(format!("{name} {why}. It is kept as {name}.broken, and Desktopus goes on without it.")),
        }
        Ok(last)
    }

    /// Back to the first start: the settings go to `before-reset`, where one set is kept. What devices held before
    /// Desktopus changed them stays, and so do their backups. `window.json` goes too, so use `Memory::start_over`.
    pub fn start_over(&self) -> Result<()> {
        let (to, old) = (self.home.join(RESET), self.home.join("half-old-reset"));
        let files: Vec<String> = self
            .small_files()
            .into_iter()
            .filter(|n| !n.starts_with("studio/") && (!n.starts_with("monitors/") || n == OWN_SCENES))
            .collect();
        if files.is_empty() {
            return Ok(());
        }
        let _ = fs::remove_dir_all(&old);
        let had = to.exists();
        if had {
            patient(|| fs::rename(&to, &old)).map_err(|e| format!("The settings from the last time could not be moved: {e}"))?;
        }
        let mut moved = vec![];
        let result = files.iter().try_for_each(|f| {
            let target = to.join(f);
            fs::create_dir_all(target.parent().unwrap())?;
            patient(|| fs::rename(self.home.join(f), &target))?;
            moved.push(f);
            Ok::<_, std::io::Error>(())
        });
        if let Err(e) = result {
            // All or nothing. The old set goes back only once nothing of the new one is in its place.
            let back = moved.iter().all(|f| patient(|| fs::rename(to.join(f), self.home.join(f))).is_ok());
            if back {
                let _ = fs::remove_dir_all(&to);
                if had {
                    let _ = fs::rename(&old, &to);
                }
            }
            return Err(format!("Desktopus could not start over: {e}"));
        }
        let _ = fs::remove_dir_all(&old);
        // The same settings again. They must not come back by themselves.
        let _ = fs::remove_dir_all(self.home.join("good"));
        // Which file holds the equalizer's settings from before Desktopus is no choice, it is the way back.
        let sound = fs::read(to.join("sound.json")).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok());
        if let Some(name) = sound.and_then(|s| s.get("backup").filter(|b| b.is_string()).cloned()) {
            write(&self.home.join("sound.json"), &serde_json::json!({ "backup": name }))?;
        }
        Ok(())
    }

    /// The user's own device files, without those that cannot be used.
    pub fn own_definitions(&self) -> Vec<Definition> {
        json_files(&self.home.join("devices")).iter().filter_map(|p| definition::import(&fs::read_to_string(p).ok()?).ok()).collect()
    }

    /// The monitor scenes the user saved.
    pub fn own_scenes(&self) -> Result<Vec<Scene>> {
        match fs::read(self.home.join(OWN_SCENES)) {
            Ok(b) => serde_json::from_slice(&b).map_err(|e| format!("Your scenes cannot be read: {e}")),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(vec![]),
            Err(e) => Err(format!("Your scenes cannot be read: {e}")),
        }
    }

    pub fn save_own_scenes(&self, scenes: &[Scene]) -> Result<()> {
        write(&self.home.join(OWN_SCENES), &scenes)
    }

    /// Imported definitions come first, so they win over built-in ones.
    /// Broken files are skipped and reported.
    pub fn definitions(&self) -> (Vec<Definition>, Vec<String>) {
        let (mut defs, mut problems) = (vec![], vec![]);
        for path in json_files(&self.home.join("devices")) {
            match fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| definition::import(&t)) {
                Ok(d) => defs.push(Definition { own: true, ..d }),
                Err(e) => problems.push(format!("{}: {e}", path.file_name().unwrap_or_default().to_string_lossy())),
            }
        }
        for d in built_in() {
            if !defs.iter().any(|x| x.id == d.id) {
                defs.push(d);
            }
        }
        (defs, problems)
    }

    /// What a device file would take the place of: a file with its id, or one for the same device. Nothing when it is here already.
    pub fn clash(&self, def: &Definition) -> Vec<Definition> {
        let same = |d: &Definition| Definition { support: Default::default(), own: false, ..d.clone() } == *def;
        let known = self.definitions().0;
        if known.iter().any(same) {
            return vec![];
        }
        let theirs = def.matches.iter().filter_map(|m| perihub::definition(&format!("perihub-{}-{}", m.vid.to_lowercase(), m.pid.to_lowercase())));
        known.into_iter().chain(theirs.filter(|d| d.support.read_tested)).filter(|d| d.id == def.id || d.meets(def)).collect()
    }

    /// Adds a device file. Refuses one that would take the place of another: that is for the user to say, see `import_over`.
    pub fn import(&self, text: &str) -> Result<Definition> {
        match &self.clash(&definition::import(text)?)[..] {
            [] => self.import_over(text),
            [d, ..] => Err(format!("You already have {}. Open this file under Add device to choose between the two.", d.name)),
        }
    }

    /// The same after the user agreed. What the user had before is moved to the folder `replaced`.
    pub fn import_over(&self, text: &str) -> Result<Definition> {
        let def = definition::import(text)?;
        for old in self.clash(&def).iter().filter(|d| d.own) {
            let text = serde_json::to_string_pretty(old).map_err(|e| e.to_string())?;
            let aside = self.home.join("replaced");
            fs::create_dir_all(&aside).map_err(|e| e.to_string())?;
            save_new(&aside, &old.id, ".json", &text)?;
            self.remove_definition(&old.id)?;
        }
        // The app already has this very device: a copy would only hide what was tested on it.
        if let Some(own) = built_in().into_iter().find(|d| Definition { support: Default::default(), ..d.clone() } == def) {
            return Ok(own);
        }
        // The id is limited to a-z, 0-9 and dashes, so it is a safe file name.
        write(&self.home.join("devices").join(format!("{}.json", def.id)), &def)?;
        Ok(def)
    }

    /// Takes away a file the user added. What the app itself knows about the device counts again.
    pub fn remove_definition(&self, id: &str) -> Result<()> {
        check_id(id)?;
        // Its file can have another name when the user put it there by hand.
        let named = |p: &PathBuf| fs::read_to_string(p).ok().and_then(|t| definition::import(&t).ok()).is_some_and(|d| d.id == id);
        for path in json_files(&self.home.join("devices")).iter().filter(|p| named(p)) {
            let _ = fs::remove_file(self.home.join("good/devices").join(path.file_name().unwrap_or_default()));
            fs::remove_file(path).map_err(|e| format!("Could not remove {id}: {e}"))?;
        }
        Ok(())
    }

    /// Whether the user pressed Allow in the app for what nobody has tried on this device. `own` is the mark of a file they added.
    pub fn agreed(&self, definition: &str, own: Option<&str>) -> bool {
        let kept = fs::read(self.home.join("window.json")).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok());
        kept.is_some_and(|m| m[format!("untested:{definition}")] == own.unwrap_or("yes"))
    }

    /// The user's own 3D models. Files that could not have been saved here are skipped.
    pub fn models(&self) -> Vec<UserModel> {
        let read = |p: &PathBuf| {
            let id = p.file_stem()?.to_str()?.to_string();
            let small = fs::metadata(p).ok()?.len() <= MOST_MODEL as u64;
            let text = fs::read_to_string(p).ok().filter(|_| small)?;
            check_model(&id, &text).ok().map(|_| UserModel { id, text })
        };
        json_files(&self.home.join("models")).iter().filter_map(read).collect()
    }

    pub fn save_model(&self, id: &str, text: &str) -> Result<()> {
        check_model(id, text)?;
        write_text(&self.home.join("models").join(format!("{id}.json")), text)
    }

    pub fn remove_model(&self, id: &str) -> Result<()> {
        check_id(id)?;
        let _ = fs::remove_file(self.home.join("good/models").join(format!("{id}.json")));
        match fs::remove_file(self.home.join("models").join(format!("{id}.json"))) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("Could not remove {id}: {e}")),
            _ => Ok(()),
        }
    }

    pub fn save_backup(&self, device: &str, name: &str, state: &DeviceState, auto: bool) -> Result<Backup> {
        let mut saved_at = now();
        // Two in the same millisecond must not replace each other.
        let file = |at: u64| format!("{}-{at}.json", device.replace(':', "-"));
        while self.home.join("backups").join(file(saved_at)).exists() {
            saved_at += 1;
        }
        let backup = Backup {
            file: file(saved_at),
            device: device.into(),
            name: name.into(),
            saved_at,
            auto,
            state: state.clone(),
        };
        let dir = self.home.join("backups");
        write(&dir.join(&backup.file), &backup)?;
        // The oldest one shows the device as it came, so it stays whoever made it.
        let mut all = self.backups(device);
        all.retain(|b| b.name == name);
        all.pop();
        for old in all.iter().filter(|b| b.auto).skip(MOST_AUTO) {
            let _ = fs::remove_file(dir.join(&old.file));
        }
        Ok(backup)
    }

    fn last_file(&self, device: &str, name: &str) -> PathBuf {
        let safe = |s: &str| s.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect::<String>();
        self.home.join("last").join(format!("{}-{}.json", safe(device), safe(name)))
    }

    /// What a device held when it was last read, so that its page opens at once.
    pub fn save_last(&self, device: &str, name: &str, state: &DeviceState) -> Result<()> {
        write(&self.last_file(device, name), state)
    }

    pub fn last(&self, device: &str, name: &str) -> Option<DeviceState> {
        serde_json::from_str(&fs::read_to_string(self.last_file(device, name)).ok()?).ok()
    }

    pub fn forget_last(&self, device: &str, name: &str) {
        let _ = fs::remove_file(self.last_file(device, name));
    }

    /// Newest first.
    pub fn backups(&self, device: &str) -> Vec<Backup> {
        let mut list: Vec<Backup> = json_files(&self.home.join("backups"))
            .iter()
            .filter_map(|p| serde_json::from_str(&fs::read_to_string(p).ok()?).ok())
            .filter(|b: &Backup| b.device == device)
            .collect();
        list.sort_by_key(|b| std::cmp::Reverse(b.saved_at));
        list
    }
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// Whether a small file holds what its name promises.
fn fits(name: &str, bytes: &[u8]) -> bool {
    match name {
        "window.json" => serde_json::from_slice::<serde_json::Map<String, serde_json::Value>>(bytes).is_ok(),
        "sound.json" => serde_json::from_slice::<crate::sound::Settings>(bytes).is_ok(),
        OWN_SCENES => serde_json::from_slice::<Vec<Scene>>(bytes).is_ok(),
        _ if name.starts_with("monitors/") => serde_json::from_slice::<Stored>(bytes).is_ok(),
        _ => serde_json::from_slice::<serde_json::Value>(bytes).is_ok(),
    }
}

/// A virus scanner or a backup program can hold a file for a moment.
fn patient<T>(job: impl Fn() -> std::io::Result<T>) -> std::io::Result<T> {
    for _ in 0..5 {
        match job() {
            // 32 and 33: another program uses the file.
            Err(e) if cfg!(windows) && (e.kind() == ErrorKind::PermissionDenied || matches!(e.raw_os_error(), Some(32 | 33))) => {
                std::thread::sleep(Duration::from_millis(20))
            }
            done => return done,
        }
    }
    job()
}

fn json_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .map(|d| d.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect())
        .unwrap_or_default();
    files.sort();
    files
}

/// Lowercase letters, digits and dashes, so an id is always a safe file name.
fn check_id(id: &str) -> Result<()> {
    let fine = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
    let ok = (1..=80).contains(&id.len()) && id.chars().all(fine);
    if ok { Ok(()) } else { Err("The name of a model has only lowercase letters, digits and dashes".into()) }
}

fn check_model(id: &str, text: &str) -> Result<()> {
    check_id(id)?;
    if text.len() > MOST_MODEL {
        return Err("This model is larger than 200 kB".into());
    }
    serde_json::from_str::<serde_json::Value>(text).map(|_| ()).map_err(|e| format!("This model is not valid JSON: {e}"))
}

/// The data folder. The app used to be called Setel: the first start copies what that
/// version saved and leaves its folder as it is.
fn moved_in(data: &Path) -> PathBuf {
    let (new, old) = (data.join("Desktopus"), data.join("Setel"));
    if new.exists() || !old.is_dir() {
        return new;
    }
    // Copied under another name first, so a copy that was cut off never counts as done.
    let half = data.join(format!("Desktopus.copy-{}", std::process::id()));
    let _ = fs::remove_dir_all(&half);
    let done = copy_folder(&old, &half).and_then(|_| fs::rename(&half, &new));
    let _ = fs::remove_dir_all(&half);
    // Without a copy, work in the old folder and try again next time.
    if done.is_ok() || new.exists() { new } else { old }
}

fn copy_folder(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let path = entry?.path();
        let target = to.join(path.file_name().unwrap_or_default());
        if path.is_dir() { copy_folder(&path, &target)? } else { fs::copy(&path, &target).map(|_| ())? }
    }
    Ok(())
}

/// Writes a shared device as `<name>.desktopus.json`, or with a number behind it when that is taken.
pub fn save_share(dir: &Path, name: &str, text: &str) -> Result<String> {
    if text.len() > 1_500_000 {
        return Err("This device is too large to share".into());
    }
    let slug: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).take(60).collect();
    let slug = slug.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-");
    save_new(dir, if slug.is_empty() { "device" } else { &slug }, ".desktopus.json", text)
}

/// A new file `<name><ending>`, or with a number behind the name when that is taken. Returns what it is called.
pub fn save_new(dir: &Path, name: &str, ending: &str, text: &str) -> Result<String> {
    for n in 1..1000 {
        let file = if n == 1 { format!("{name}{ending}") } else { format!("{name}-{n}{ending}") };
        let path = dir.join(&file);
        match fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut f) => {
                return f.write_all(text.as_bytes()).and_then(|_| f.sync_all()).map(|_| file).map_err(|e| {
                    // Half a file helps nobody. It is ours, because it was just made.
                    drop(f);
                    let _ = fs::remove_file(&path);
                    format!("Could not save the file: {e}")
                })
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(e) => return Err(format!("Could not save the file: {e}")),
        }
    }
    Err("There are too many files with this name".into())
}

pub(crate) fn write<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    write_text(path, &serde_json::to_string_pretty(value).map_err(|e| e.to_string())?)
}

/// The file is either the old one or the new one, whatever happens in between.
pub fn write_text(path: &Path, text: &str) -> Result<()> {
    write_bytes(path, text.as_bytes())
}

fn write_bytes(path: &Path, bytes: &[u8]) -> Result<()> {
    static TURN: AtomicU64 = AtomicU64::new(0);
    fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
    // An own name each time: two threads, or two programs, may save the same file at once.
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let temp = path.with_file_name(format!("{name}.{}-{}.tmp", std::process::id(), TURN.fetch_add(1, Ordering::Relaxed)));
    // On the disk before the rename, or a power cut leaves the new name with nothing in it.
    let put = || fs::File::create(&temp).and_then(|mut f| f.write_all(bytes).and_then(|_| f.sync_all()));
    put().and_then(|_| patient(|| fs::rename(&temp, path))).map_err(|e| {
        let _ = fs::remove_file(&temp);
        format!("Could not save {}: {e}", path.display())
    })
}

/// docs/devices.md. A test keeps the file equal to this.
pub fn table() -> String {
    let mut defs = built_in();
    defs.sort_by_key(|d| (format!("{:?}", d.kind), d.vendor.to_lowercase(), d.name.to_lowercase()));
    let mut out = String::from(
        "# Known devices\n\nMade from the files in `core/devices`. Update it with:\n\n```powershell\ncargo run -p desktopus-core -- devices --markdown > docs/devices.md\n```\n\n\
         | Device | Kind | USB ids | Reading | Changing | Not tried yet |\n|---|---|---|---|---|---|\n",
    );
    for d in defs {
        let ids: Vec<String> = d.matches.iter().map(|m| format!("`{}:{}`", m.vid, m.pid)).collect();
        let mut ids = ids;
        ids.dedup();
        let word = |v| serde_json::to_value(v).unwrap().as_str().unwrap().replace('_', " ");
        let untried: Vec<String> = d.support.untried.iter().map(word).collect();
        let live_only = d.family == Family::DetectOnly && d.kind == Kind::Controller;
        let yes = |t| match t {
            _ if live_only => "Live view only",
            true => "Tested",
            false => "Untested",
        };
        let kind = format!("{:?}", d.kind).to_lowercase();
        out += &format!(
            "| [{} {}](../core/devices/{}.json) | {kind} | {} | {} | {} | {} |\n",
            d.vendor, d.name, d.id, ids.join(", "), yes(d.support.read_tested), yes(d.support.write_tested), untried.join(", ")
        );
    }
    out + &crate::families::perihub::table()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("desktopus-store-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_first_start_copies_the_old_folder_once() {
        let data = folder("moved");
        assert_eq!(moved_in(&data), data.join("Desktopus"));
        assert!(!data.join("Desktopus").exists(), "nothing to move, nothing made");

        for (file, text) in [("sound.json", "{}"), ("backups/a.json", "1"), ("backups/mouse/2/sector.bin", "2"), ("devices/x.json", "3")] {
            let path = data.join("Setel").join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        assert_eq!(moved_in(&data), data.join("Desktopus"));
        for home in ["Setel", "Desktopus"] {
            assert_eq!(fs::read_to_string(data.join(home).join("backups/mouse/2/sector.bin")).unwrap(), "2");
            assert_eq!(fs::read_to_string(data.join(home).join("sound.json")).unwrap(), "{}");
        }
        assert_eq!(fs::read_dir(&data).unwrap().count(), 2, "no half copy is left");

        // Later starts never look at the old folder again.
        fs::write(data.join("Setel/sound.json"), "old").unwrap();
        fs::remove_file(data.join("Desktopus/devices/x.json")).unwrap();
        moved_in(&data);
        assert_eq!(fs::read_to_string(data.join("Desktopus/sound.json")).unwrap(), "{}");
        assert!(!data.join("Desktopus/devices/x.json").exists());
    }

    #[test]
    fn a_failed_copy_keeps_using_the_old_folder() {
        let data = folder("failed");
        fs::create_dir_all(data.join("Setel")).unwrap();
        fs::write(data.join("Setel/sound.json"), "{}").unwrap();
        // A file in the way of the copy.
        fs::write(data.join(format!("Desktopus.copy-{}", std::process::id())), "").unwrap();
        assert_eq!(moved_in(&data), data.join("Setel"));
        assert!(!data.join("Desktopus").exists());
    }

    #[test]
    fn a_shared_device_never_replaces_a_file() {
        let dir = folder("share");
        fs::create_dir_all(&dir).unwrap();
        assert_eq!(save_share(&dir, "../My Mouse (2)", "a").unwrap(), "my-mouse-2.desktopus.json");
        assert_eq!(save_share(&dir, "My Mouse 2", "b").unwrap(), "my-mouse-2-2.desktopus.json");
        assert_eq!(save_share(&dir, "...", "c").unwrap(), "device.desktopus.json");
        assert_eq!(fs::read_to_string(dir.join("my-mouse-2.desktopus.json")).unwrap(), "a");
    }

    #[test]
    fn a_built_in_device_from_a_file_stays_tested() {
        let store = Store::new(folder("same"));
        let own = built_in().into_iter().find(|d| d.id == "wobkey-rainy-75").unwrap();
        let got = store.import(&serde_json::to_string(&own).unwrap()).unwrap();
        assert_eq!(got.support, own.support);
        assert!(!store.home().join("devices").exists());
        let mut other = own.clone();
        other.name = "Another".into();
        assert!(!store.import_over(&serde_json::to_string(&other).unwrap()).unwrap().support.read_tested);
        assert!(store.home().join("devices/wobkey-rainy-75.json").exists());
    }

    #[test]
    fn a_file_takes_no_place_without_a_yes() {
        let store = Store::new(folder("clash"));
        let text = |d: &Definition| serde_json::to_string(d).unwrap();
        let rainy = built_in().into_iter().find(|d| d.id == "wobkey-rainy-75").unwrap();
        let same_id = Definition { name: "Faster".into(), ..rainy.clone() };
        let same_device = Definition { id: "other".into(), name: "Other".into(), ..rainy.clone() };
        for d in [&same_id, &same_device] {
            assert!(store.import(&text(d)).unwrap_err().contains("already have"), "{}", d.id);
        }
        assert!(store.own_definitions().is_empty());
        store.import_over(&text(&same_device)).unwrap();
        store.import(&text(&same_device)).expect("the same file again changes nothing");
        // The one before is kept aside, and only one of them counts.
        store.import_over(&text(&same_id)).unwrap();
        assert_eq!(store.own_definitions().iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["Faster"]);
        assert!(store.home().join("replaced/other.json").exists());
        store.remove_definition("wobkey-rainy-75").unwrap();
        let now = store.definitions().0.into_iter().find(|d| d.id == "wobkey-rainy-75").unwrap();
        assert_eq!(now, rainy, "back to what the app knows");
        assert!(store.remove_definition("../window").is_err());
        // One nobody else is meant by comes in as before.
        let mut free = Definition { id: "free".into(), ..rainy };
        for m in &mut free.matches { m.vid = "fff1".into(); }
        store.import(&text(&free)).unwrap();
    }

    #[test]
    fn a_file_says_only_plain_text_and_only_what_one_product_needs() {
        let good = serde_json::to_value(built_in().into_iter().find(|d| d.id == "wobkey-rainy-75").unwrap()).unwrap();
        definition::import(&good.to_string()).unwrap();
        let bad = |at: &str, v: serde_json::Value| {
            let mut d = good.clone();
            *d.pointer_mut(at).unwrap_or_else(|| panic!("{at}")) = v;
            definition::import(&d.to_string()).expect_err(at)
        };
        for text in ["a\nb", "a\u{1b}[2J", "a\u{202e}b", "a\u{200b}b", "<img>", "a|b", "`x`", "see https://example.com"] {
            for at in ["/name", "/vendor", "/notes", "/keyboard/special_keys/0/name", "/keyboard/lighting/hint", "/keyboard/lighting/effects/0"] {
                assert!(bad(at, text.into()).contains("plain text"), "{at} {text:?}");
            }
        }
        assert!(bad("/credits", vec!["javascript://x"].into()).contains("plain text"));
        assert!(bad("/notes", "x".repeat(401).into()).contains("400"));
        assert!(bad("/match", vec![good["match"][0].clone(); 41].into()).contains("40"));
        assert!(bad("/keyboard/keys", vec![good["keyboard"]["keys"][0].clone(); 2049].into()).contains("more keys"));
    }

    #[test]
    fn an_agreement_is_for_one_file_only() {
        let store = Store::new(folder("agreed"));
        let d = built_in().into_iter().find(|d| d.id == "wobkey-rainy-75").unwrap();
        let mark = d.mark();
        assert!(!store.agreed(&d.id, None));
        put(store.home(), "window.json", "{\"untested:wobkey-rainy-75\": \"yes\"}");
        assert!(store.agreed(&d.id, None) && !store.agreed(&d.id, Some(&mark)));
        put(store.home(), "window.json", &format!("{{\"untested:wobkey-rainy-75\": \"{mark}\"}}"));
        assert!(!store.agreed(&d.id, None) && store.agreed(&d.id, Some(&mark)));
        assert_eq!(Definition { name: "New".into(), ..d.clone() }.mark(), mark, "a name is no reason to ask again");
        assert_ne!(Definition { family: Family::DetectOnly, ..d }.mark(), mark);
    }

    #[test]
    fn models_are_checked_saved_and_removed() {
        let store = Store::new(folder("models"));
        assert!(store.models().is_empty());
        store.save_model("my-mouse-2", "{\"a\": 1}").unwrap();
        store.save_model("my-mouse-2", "{\"a\": 2}").unwrap();
        assert_eq!(store.models(), [UserModel { id: "my-mouse-2".into(), text: "{\"a\": 2}".into() }]);
        let large = format!("\"{}\"", "x".repeat(MOST_MODEL));
        for (id, text) in [("../x", "{}"), ("", "{}"), ("Mouse", "{}"), ("a.b", "{}"), ("a", "{"), ("a", large.as_str())] {
            assert!(store.save_model(id, text).is_err(), "{id}");
        }
        fs::write(store.home().join("models/broken.json"), "{").unwrap();
        fs::write(store.home().join("models/Not mine.json"), "{}").unwrap();
        assert_eq!(store.models().len(), 1);
        assert!(store.remove_model("../models/my-mouse-2").is_err());
        store.remove_model("my-mouse-2").unwrap();
        store.remove_model("my-mouse-2").unwrap();
        assert!(store.models().is_empty());
    }

    fn put(home: &Path, name: &str, text: &str) {
        fs::create_dir_all(home.join(name).parent().unwrap()).unwrap();
        fs::write(home.join(name), text).unwrap();
    }
    fn get(home: &Path, name: &str) -> String {
        fs::read_to_string(home.join(name)).unwrap_or_else(|_| "nothing".into())
    }
    fn names(home: &Path, start: &str) -> Vec<String> {
        let mut all: Vec<String> = fs::read_dir(home).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).filter(|n| n.starts_with(start)).collect();
        all.sort();
        all
    }

    #[test]
    fn a_damaged_file_gives_way_to_its_last_good_copy() {
        let store = Store::new(folder("damaged"));
        let home = store.home();
        put(home, "window.json", "{\"theme\": \"dark\"}");
        put(home, "monitors/A.json", "{\"name\":\"A\",\"saved_at\":1,\"values\":{},\"balance\":{}}");
        put(home, OWN_SCENES, "[]");
        store.prepare("1.0.0");
        for (name, bad) in [("window.json", "{\"theme\": \"da"), ("monitors/A.json", "{}"), (OWN_SCENES, "\0\0\0\0")] {
            let good = get(home, name);
            put(home, name, bad);
            store.prepare("1.0.0");
            assert_eq!((get(home, name), get(home, &format!("{name}.broken"))), (good, bad.to_string()));
        }
    }

    #[test]
    fn a_damaged_file_without_a_copy_is_set_aside_and_one_is_kept() {
        let store = Store::new(folder("aside"));
        for bad in ["", "[1", "[2"] {
            put(store.home(), "sound.json", bad);
            store.prepare("1.0.0");
            assert_eq!((get(store.home(), "sound.json"), get(store.home(), "sound.json.broken")), ("nothing".into(), bad.to_string()));
        }
        assert_eq!(names(store.home(), "sound"), ["sound.json.broken"]);
    }

    #[test]
    fn a_file_the_user_removed_does_not_come_back() {
        let store = Store::new(folder("gone"));
        put(store.home(), "window.json", "{}");
        store.save_model("mine", "{}").unwrap();
        store.prepare("1.0.0");
        fs::remove_file(store.home().join("window.json")).unwrap();
        store.remove_model("mine").unwrap();
        store.prepare("1.0.0");
        assert!(!store.home().join("window.json").exists() && store.models().is_empty());
        assert!(!store.home().join("good/models/mine.json").exists());
    }

    #[test]
    fn a_new_version_keeps_the_settings_of_the_last_two() {
        let store = Store::new(folder("versions"));
        let home = store.home();
        store.prepare("0.0.1");
        assert!(names(home, "before-").is_empty(), "nothing to keep at the first start");
        fs::remove_file(home.join("version.txt")).unwrap();
        put(home, "pictures/a.png", "large");
        put(home, "backups/a.json", "{}");
        put(home, "devices/a.json", "{}");
        put(home, "before-reset/window.json", "{}");
        for (n, version) in ["0.1.2", "0.1.2", "0.1.3", "0.2.0", "0.1.3"].iter().enumerate() {
            put(home, "window.json", &format!("{{\"n\": {n}}}"));
            store.prepare(version);
            std::thread::sleep(Duration::from_millis(3));
        }
        // From 0.2.0 back to 0.1.3: what the newer version had is safe.
        assert_eq!(names(home, "before-"), ["before-0.1.3", "before-0.2.0", "before-reset"]);
        assert_eq!(get(home, "before-0.2.0/window.json"), "{\"n\": 4}");
        assert_eq!(get(home, "before-0.1.3/devices/a.json"), "{}");
        assert!(!home.join("before-0.2.0/pictures").exists() && !home.join("before-0.2.0/backups").exists());
        assert_eq!(get(home, "version.txt"), "0.1.3");
        assert!(names(home, "half-").is_empty());
    }

    #[test]
    fn saving_from_many_threads_never_leaves_half_a_file() {
        let store = Store::new(folder("threads"));
        let path = store.home().join("window.json");
        std::thread::scope(|s| {
            for n in 0..6 {
                let path = &path;
                s.spawn(move || for _ in 0..8 { write_text(path, &format!("[{}]", vec![n.to_string(); 3000].join(","))).unwrap() });
            }
            for _ in 0..40 {
                if let Ok(t) = fs::read_to_string(&path) { serde_json::from_str::<Vec<u32>>(&t).unwrap(); }
            }
        });
        assert_eq!(names(store.home(), ""), ["window.json"]);
    }

    #[test]
    fn starting_over_moves_the_settings_and_keeps_the_way_back() {
        let store = Store::new(folder("over"));
        let home = store.home();
        let kept = ["backups/a.json", "studio/camera-1.json", "monitors/A.json", "last/a.json"];
        let gone = ["window.json", "devices/a.json", "models/a.json", OWN_SCENES, "no-battery-alerts.txt"];
        for turn in ["1", "2"] {
            for name in kept.iter().chain(&gone) { put(home, name, turn); }
            put(home, "sound.json", "{\"outputs\":{},\"presets\":[],\"backup\":\"equalizer.txt\"}");
            put(home, "good/window.json", turn);
            store.start_over().unwrap();
            for name in kept { assert_eq!(get(home, name), turn, "{name}"); }
            for name in gone { assert_eq!((get(home, name), get(home, &format!("before-reset/{name}"))), ("nothing".into(), turn.to_string()), "{name}"); }
            assert_eq!(serde_json::from_str::<serde_json::Value>(&get(home, "sound.json")).unwrap(), serde_json::json!({ "backup": "equalizer.txt" }));
            assert!(!home.join("good").exists() && names(home, "half-").is_empty());
        }
    }
}
