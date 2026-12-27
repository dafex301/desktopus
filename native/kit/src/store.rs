//! Small things the window remembers, such as card colours. One JSON file in Desktopus's folder.
use desktopus_core::Result;
use desktopus_core::store::{Store, note, write_text};
use serde_json::{Map, Value};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

const FILE: &str = "window.json";
/// Goes up when a key changes its meaning, so that a version from before can tell. Files without it are 1.
const FORMAT: u64 = 1;

pub struct Memory {
    file: Option<PathBuf>,
    all: Mutex<Map<String, Value>>,
}

impl Memory {
    pub fn system() -> Self { Self::of(&Store::system()) }
    /// What `store` holds. A damaged file is set aside, and its last good copy is used.
    pub fn of(store: &Store) -> Self {
        let read = |b: &[u8]| serde_json::from_slice::<Map<String, Value>>(b);
        let bytes = match store.small(FILE, |b| read(b).is_ok()) {
            Ok(b) => b.unwrap_or_default(),
            // It is still there, perhaps in good order. Better to forget what is new than to write over it.
            Err(_) => { note("The window's memory is not saved this time."); return Self::empty(); }
        };
        let all = read(&bytes).unwrap_or_default();
        let format = |m: &Map<String, Value>| m.get("format").and_then(Value::as_u64).unwrap_or(1);
        if format(&all) > FORMAT {
            // A newer version wrote this. Keys this one does not know stay in it, but keep a copy as it was, once.
            let copy = store.home().join(format!("{FILE}.newer"));
            let had = std::fs::read(&copy).ok().and_then(|b| read(&b).ok()).map(|m| format(&m));
            if had != Some(format(&all)) { write_text(&copy, &String::from_utf8_lossy(&bytes)).unwrap_or_else(note); }
        }
        Self { file: Some(store.home().join(FILE)), all: Mutex::new(all) }
    }
    /// Forgets everything at the end, for tests and previews.
    pub fn empty() -> Self { Self { file: None, all: Mutex::default() } }
    fn all(&self) -> MutexGuard<'_, Map<String, Value>> { self.all.lock().unwrap_or_else(|e| e.into_inner()) }
    /// `Value::Null` when there is nothing.
    pub fn get(&self, key: &str) -> Value { self.all().get(key).cloned().unwrap_or(Value::Null) }
    /// Everything there is, by key.
    pub fn everything(&self) -> Map<String, Value> { self.all().clone() }
    /// `Value::Null` removes it.
    pub fn set(&self, key: &str, value: impl Into<Value>) { self.set_all([(key.to_string(), value.into())]); }
    /// Several at once, saved once.
    pub fn set_all(&self, values: impl IntoIterator<Item = (String, Value)>) {
        let mut all = self.all();
        let mut news = false;
        for (key, value) in values {
            if all.get(&key).unwrap_or(&Value::Null) == &value { continue; }
            if value.is_null() { all.remove(&key); } else { all.insert(key, value); }
            news = true;
        }
        let Some(file) = self.file.as_ref().filter(|_| news) else { return };
        // The number of a newer version stays: its keys are still in there.
        if all.get("format").and_then(Value::as_u64).is_none() { all.insert("format".into(), FORMAT.into()); }
        if let Err(e) = write_text(file, &format!("{:#}", Value::Object(all.clone()))) { note(format!("The window's memory was not saved. {e}")); }
    }
    /// Back to the first start: `Store::start_over`, and nothing that is still in here can bring the old settings back.
    pub fn start_over(&self, store: &Store) -> Result<()> {
        let mut all = self.all();
        store.start_over()?;
        all.clear();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::fs;

    fn store(name: &str) -> Store {
        let dir = std::env::temp_dir().join(format!("desktopus-memory-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Store::new(dir)
    }
    fn on_disk(s: &Store, name: &str) -> Value { fs::read(s.home().join(name)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }

    #[test]
    fn a_file_from_before_is_read_as_it_is() {
        let s = store("before");
        fs::write(s.home().join(FILE), r#"{"theme":"dark","unknown":{"a":[1,2.5]}}"#).unwrap();
        let m = Memory::of(&s);
        assert_eq!(m.get("theme"), "dark");
        m.set("theme", "dark");
        assert_eq!(on_disk(&s, FILE), json!({ "theme": "dark", "unknown": { "a": [1, 2.5] } }), "nothing new, nothing written");
        m.set("theme", Value::Null);
        assert_eq!(on_disk(&s, FILE), json!({ "format": 1, "unknown": { "a": [1, 2.5] } }));
        assert_eq!(Memory::of(&s).get("unknown"), json!({ "a": [1, 2.5] }));
    }
    #[test]
    fn a_file_from_a_newer_version_survives() {
        let s = store("newer");
        let newer = json!({ "format": 7, "theme": { "new": true }, "later": 1 });
        fs::write(s.home().join(FILE), newer.to_string()).unwrap();
        for theme in ["dark", "light"] { Memory::of(&s).set("theme", theme); }
        assert_eq!(on_disk(&s, FILE), json!({ "format": 7, "theme": "light", "later": 1 }));
        assert_eq!(on_disk(&s, "window.json.newer"), newer, "as it was before this version changed it");
    }
    #[test]
    fn a_damaged_file_costs_at_most_one_session() {
        let s = store("damaged");
        Memory::of(&s).set("theme", "dark");
        assert_eq!(Memory::of(&s).get("theme"), "dark");
        for bad in ["", "{\"theme\": \"li", "[1]"] {
            fs::write(s.home().join(FILE), bad).unwrap();
            assert_eq!(Memory::of(&s).get("theme"), "dark");
            assert_eq!(fs::read_to_string(s.home().join("window.json.broken")).unwrap(), bad);
        }
    }
    #[test]
    fn starting_over_forgets_also_what_is_in_memory() {
        let s = store("over");
        let m = Memory::of(&s);
        m.set("theme", "dark");
        m.start_over(&s).unwrap();
        assert!(m.get("theme").is_null() && !s.home().join(FILE).exists());
        m.set("lastDevice", "a");
        assert_eq!(on_disk(&s, FILE), json!({ "format": 1, "lastDevice": "a" }));
        assert_eq!(on_disk(&s, "before-reset/window.json")["theme"], "dark");
    }
}
