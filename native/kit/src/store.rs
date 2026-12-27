//! Small things the window remembers, such as card colours. One JSON file in Desktopus's folder.
use desktopus_core::store::Store;
use serde_json::{Map, Value};
use std::path::PathBuf;
use std::sync::Mutex;

pub struct Memory {
    file: Option<PathBuf>,
    all: Mutex<Map<String, Value>>,
}

impl Memory {
    pub fn system() -> Self {
        let file = Store::system().home().join("window.json");
        let all = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Self { file: Some(file), all: Mutex::new(all) }
    }
    /// Forgets everything at the end, for tests and previews.
    pub fn empty() -> Self {
        Self { file: None, all: Mutex::default() }
    }
    /// `Value::Null` when there is nothing.
    pub fn get(&self, key: &str) -> Value {
        self.all.lock().unwrap().get(key).cloned().unwrap_or(Value::Null)
    }
    /// `Value::Null` removes it.
    pub fn set(&self, key: &str, value: impl Into<Value>) {
        let mut all = self.all.lock().unwrap();
        let value = value.into();
        if all.get(key).unwrap_or(&Value::Null) == &value {
            return;
        }
        if value.is_null() { all.remove(key); } else { all.insert(key.into(), value); }
        if let Some(file) = &self.file {
            // Written next to it and renamed, so that a crash leaves no half file.
            let part = file.with_extension("part");
            let done = std::fs::create_dir_all(file.parent().unwrap())
                .and_then(|_| std::fs::write(&part, serde_json::to_vec_pretty(&*all).unwrap()))
                .and_then(|_| std::fs::rename(&part, file));
            if let Err(e) = done { eprintln!("The window's memory was not saved: {e}"); }
        }
    }
}
