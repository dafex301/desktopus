//! Files on disk: imported device definitions, 3D models and backups.
use crate::definition::{self, Definition, Family, Kind};
use crate::model::DeviceState;
use crate::Result;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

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

    /// Imported definitions come first, so they win over built-in ones.
    /// Broken files are skipped and reported.
    pub fn definitions(&self) -> (Vec<Definition>, Vec<String>) {
        let (mut defs, mut problems) = (vec![], vec![]);
        for path in json_files(&self.home.join("devices")) {
            match fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| definition::import(&t)) {
                Ok(d) => defs.push(d),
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

    pub fn import(&self, text: &str) -> Result<Definition> {
        let def = definition::import(text)?;
        // The app already has this very device: a copy would only hide what was tested on it.
        if let Some(own) = built_in().into_iter().find(|d| Definition { support: Default::default(), ..d.clone() } == def) {
            return Ok(own);
        }
        // The id is limited to a-z, 0-9 and dashes, so it is a safe file name.
        write(&self.home.join("devices").join(format!("{}.json", def.id)), &def)?;
        Ok(def)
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
        match fs::remove_file(self.home.join("models").join(format!("{id}.json"))) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("Could not remove {id}: {e}")),
            _ => Ok(()),
        }
    }

    pub fn save_backup(&self, device: &str, name: &str, state: &DeviceState, auto: bool) -> Result<Backup> {
        let mut saved_at = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e| e.to_string())?.as_millis() as u64;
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
    let slug = if slug.is_empty() { "device".into() } else { slug };
    for n in 1..1000 {
        let file = if n == 1 { format!("{slug}.desktopus.json") } else { format!("{slug}-{n}.desktopus.json") };
        match fs::OpenOptions::new().write(true).create_new(true).open(dir.join(&file)) {
            Ok(mut f) => return std::io::Write::write_all(&mut f, text.as_bytes()).map(|_| file).map_err(|e| e.to_string()),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(format!("Could not save the file: {e}")),
        }
    }
    Err("There are too many files with this name".into())
}

pub(crate) fn write<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    write_text(path, &serde_json::to_string_pretty(value).map_err(|e| e.to_string())?)
}

fn write_text(path: &Path, text: &str) -> Result<()> {
    fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
    // Write next to it and rename, so a crash cannot leave half a file.
    let temp = path.with_extension("tmp");
    fs::write(&temp, text).and_then(|_| fs::rename(&temp, path)).map_err(|e| format!("Could not save {}: {e}", path.display()))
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
        assert!(!store.import(&serde_json::to_string(&other).unwrap()).unwrap().support.read_tested);
        assert!(store.home().join("devices/wobkey-rainy-75.json").exists());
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
}
