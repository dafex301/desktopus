//! The equalizer for speakers and headphones. Equalizer APO does the work;
//! Desktopus writes desktopus.txt in its config folder and one line in config.txt.
pub mod config;
pub mod curve;
pub mod preset;
#[cfg(windows)]
mod windows;

use crate::{store, Result};
use preset::{Import, Preset};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Attached {
    Yes,
    /// Equalizer APO was never set up for this output, or an update removed it.
    No,
    /// "Audio enhancements" are switched off in Windows, which stops it too.
    EnhancementsOff,
}

#[derive(Clone, Debug, Serialize)]
pub struct Output {
    pub id: String,
    pub name: String,
    pub default: bool,
    pub attached: Attached,
    /// Percent.
    pub volume: Option<f32>,
    pub muted: bool,
}

/// What Desktopus needs from the operating system. A Linux version would start here.
pub trait System: Send {
    /// Equalizer APO's config folder, or None when it is not installed.
    fn config_folder(&self) -> Option<PathBuf>;
    fn outputs(&self) -> Result<Vec<Output>>;
    /// USB ids of what is plugged in, such as "1235:8211". Some makers name every product the same.
    fn usb(&self) -> Vec<String> {
        vec![]
    }
    fn set_volume(&self, id: &str, percent: f32) -> Result<()>;
    fn set_muted(&self, id: &str, muted: bool) -> Result<()>;
}

/// None where the equalizer does not work yet.
pub fn system() -> Option<Box<dyn System>> {
    #[cfg(windows)]
    return Some(Box::new(windows::Windows));
    #[cfg(not(windows))]
    None
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Tuning {
    pub on: bool,
    pub preset: Preset,
}

/// Saved in sound.json.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub outputs: BTreeMap<String, Tuning>,
    pub presets: Vec<Preset>,
    /// The copy of config.txt from before Desktopus's first change.
    pub backup: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Active {
    Desktopus,
    Peace,
    Both,
    Neither,
}

#[derive(Clone, Debug, Serialize)]
pub struct State {
    pub supported: bool,
    /// Equalizer APO's config folder.
    pub folder: Option<PathBuf>,
    pub active: Active,
    pub has_peace: bool,
    /// config.txt holds more settings, which work on top of this equalizer.
    pub has_more: bool,
    pub can_undo: bool,
    pub outputs: Vec<Output>,
    pub usb: Vec<String>,
    pub settings: Settings,
    pub ready_made: Vec<Preset>,
    pub peace_presets: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Export {
    pub path: String,
    pub text: String,
}

pub struct Sound {
    system: Option<Box<dyn System>>,
    home: PathBuf,
}

/// config.txt as this app left it.
const NOW: &str = "equalizer-apo-config-now.txt";
const NO_APO: &str = "Equalizer APO is not installed";

impl Sound {
    pub fn new(system: Option<Box<dyn System>>, home: &Path) -> Self {
        Sound { system, home: home.into() }
    }

    fn system(&self) -> Result<&dyn System> {
        self.system.as_deref().ok_or_else(|| "The equalizer works on Windows only for now".into())
    }

    fn folder(&self) -> Result<PathBuf> {
        self.system()?.config_folder().ok_or_else(|| NO_APO.into())
    }

    fn settings(&self) -> Result<Settings> {
        let path = self.home.join("sound.json");
        match fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text).map_err(|e| format!("Desktopus cannot read {}: {e}", path.display())),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Settings::default()),
            Err(e) => Err(format!("Desktopus cannot read {}: {e}", path.display())),
        }
    }

    fn save_settings(&self, settings: &Settings) -> Result<()> {
        store::write(&self.home.join("sound.json"), settings)
    }

    pub fn state(&self) -> Result<State> {
        let settings = self.settings()?;
        let folder = self.system.as_ref().and_then(|s| s.config_folder());
        let config = folder.as_ref().map(|f| read(&f.join("config.txt"))).transpose()?.unwrap_or_default();
        let mut peace_presets: Vec<String> = folder
            .iter()
            .filter_map(|f| fs::read_dir(f).ok())
            .flat_map(|d| d.flatten())
            .filter_map(|e| e.file_name().to_str()?.strip_suffix(".peace").map(String::from))
            .collect();
        peace_presets.sort_by_key(|n| n.to_lowercase());
        Ok(State {
            supported: self.system.is_some(),
            active: active(&config),
            has_peace: config::includes(&config, config::PEACE).is_some(),
            has_more: config::has_more(&config),
            can_undo: settings.backup.is_some(),
            outputs: match &self.system {
                Some(s) => s.outputs()?,
                None => vec![],
            },
            usb: self.system.as_ref().map(|s| s.usb()).unwrap_or_default(),
            folder,
            settings,
            ready_made: preset::built_in(),
            peace_presets,
        })
    }

    /// Writes desktopus.txt, but only once the user has switched Desktopus's equalizer on.
    fn write_ours(&self, text: &str) -> Result<()> {
        let folder = self.folder()?;
        let config = read(&folder.join("config.txt"))?;
        if !matches!(active(&config), Active::Desktopus | Active::Both) {
            return Ok(());
        }
        let path = folder.join(config::OURS);
        if read(&path)? != text.as_bytes() {
            put(&path, text.as_bytes())?;
        }
        self.renew(&folder, &config)
    }

    /// Moves a line that the app wrote under its old name over to the new file, which must exist by now.
    fn renew(&self, folder: &Path, config: &[u8]) -> Result<()> {
        let new = config::renew(config);
        if new != config {
            let known = self.backup(NOW)?;
            // Undo may only call the file untouched if it was before this.
            let untouched = read(&known)? == config;
            put(&folder.join("config.txt"), &new)?;
            if untouched {
                put(&known, &new)?;
            }
        }
        let _ = fs::remove_file(folder.join(config::OLD));
        Ok(())
    }

    /// Makes Equalizer APO follow the saved settings again, for example after a comparison.
    pub fn settle(&self) -> Result<()> {
        self.write_ours(&engine_text(&self.settings()?, None))
    }

    pub fn save(&self, output: &str, tuning: Tuning) -> Result<()> {
        guid(output)?;
        tuning.preset.check()?;
        let mut settings = self.settings()?;
        settings.outputs.insert(output.into(), tuning);
        self.save_settings(&settings)?;
        self.write_ours(&engine_text(&settings, None))
    }

    /// Lets only Desktopus's or only Peace's equalizer work. The first time, a copy
    /// of config.txt is kept in Desktopus's own folder.
    pub fn switch(&self, peace: bool) -> Result<()> {
        let folder = self.folder()?;
        let path = folder.join("config.txt");
        let before = read(&path)?;
        let mut settings = self.settings()?;
        let mut after = config::switch(&config::renew(&before), config::PEACE, peace);
        if peace {
            after = config::switch(&after, config::OURS, false);
        } else {
            // First, so that Equalizer APO finds the file when it follows the line.
            put(&folder.join(config::OURS), engine_text(&settings, None).as_bytes())?;
            after = match config::includes(&after, config::OURS) {
                Some(_) => config::switch(&after, config::OURS, true),
                None => config::add_ours(&after),
            };
        }
        if after == before {
            return Ok(());
        }
        if settings.backup.is_none() {
            let now = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e| e.to_string())?.as_millis();
            let name = format!("equalizer-apo-config-{now}.txt");
            put(&self.backup(&name)?, &before)?;
            settings.backup = Some(name);
        }
        // Tells undo whether somebody else changed the file later.
        put(&self.backup(NOW)?, &after)?;
        self.save_settings(&settings)?;
        put(&path, &after)?;
        let _ = fs::remove_file(folder.join(config::OLD));
        Ok(())
    }

    fn backup(&self, name: &str) -> Result<PathBuf> {
        let dir = self.home.join("backups");
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        Ok(dir.join(name))
    }

    /// Puts config.txt back. Returns false when another program had changed the
    /// file too: then only Desktopus's own changes are taken out.
    pub fn undo(&self) -> Result<bool> {
        let path = self.folder()?.join("config.txt");
        let mut settings = self.settings()?;
        let name = settings.backup.take().ok_or("There is nothing to undo")?;
        let original = fs::read(self.backup(&name)?).map_err(|e| format!("Desktopus cannot read its copy of config.txt: {e}"))?;
        let now = read(&path)?;
        let untouched = now == read(&self.backup(NOW)?)?;
        if untouched {
            put(&path, &original)?;
        } else {
            let mut rest = config::remove_ours(&now);
            if let Some(on) = config::includes(&original, config::PEACE) {
                rest = config::switch(&rest, config::PEACE, on);
            }
            put(&path, &rest)?;
        }
        for file in [config::OURS, config::OLD] {
            let _ = fs::remove_file(path.with_file_name(file));
        }
        self.save_settings(&settings)?;
        Ok(untouched)
    }

    /// Plays one of two presets at equal loudness, without saving anything.
    /// None stands for no equalizer. Returns both levels in dB.
    pub fn compare(&self, output: &str, a: Option<Preset>, b: Option<Preset>, second: bool) -> Result<[f64; 2]> {
        guid(output)?;
        let sides = [a.unwrap_or_default(), b.unwrap_or_default()];
        for p in &sides {
            p.check()?;
        }
        let levels = matched(&sides);
        let i = usize::from(second);
        self.write_ours(&engine_text(&self.settings()?, Some((output, &sides[i], levels[i]))))?;
        Ok(levels)
    }

    pub fn keep_preset(&self, mut preset: Preset) -> Result<()> {
        preset.name = preset.name.trim().into();
        preset.check()?;
        if preset.name.is_empty() || preset.name.chars().count() > 60 {
            return Err("Give the preset a name of up to 60 characters".into());
        }
        if preset::built_in().iter().any(|p| p.name.eq_ignore_ascii_case(&preset.name)) {
            return Err(format!("{} is a ready-made preset. Choose another name.", preset.name));
        }
        let mut settings = self.settings()?;
        settings.presets.retain(|p| p.name != preset.name);
        settings.presets.push(preset);
        settings.presets.sort_by_key(|p| p.name.to_lowercase());
        self.save_settings(&settings)
    }

    pub fn delete_preset(&self, name: &str) -> Result<()> {
        let mut settings = self.settings()?;
        settings.presets.retain(|p| p.name != name);
        self.save_settings(&settings)
    }

    /// Only reads Peace's file.
    pub fn import_peace(&self, name: &str) -> Result<Import> {
        if !self.state()?.peace_presets.iter().any(|n| n == name) {
            return Err("That Peace preset is not there any more".into());
        }
        let bytes = read(&self.folder()?.join(format!("{name}.peace")))?;
        preset::import(name, &String::from_utf8_lossy(&bytes))
    }

    pub fn export(&self, preset: &Preset) -> Result<Export> {
        preset.check()?;
        let text = preset.text(preset.level());
        let safe: String = preset.name.chars().map(|c| if c.is_alphanumeric() || " -_".contains(c) { c } else { '_' }).collect();
        let safe = if safe.trim().is_empty() { "Preset" } else { safe.trim() };
        let dir = self.home.join("presets");
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        // The ending keeps names that Windows reserves, such as CON, usable.
        let path = dir.join(format!("{safe} ParametricEQ.txt"));
        put(&path, text.as_bytes())?;
        Ok(Export { path: path.display().to_string(), text })
    }

    pub fn set_volume(&self, output: &str, percent: f32) -> Result<()> {
        if !(0.0..=100.0).contains(&percent) {
            return Err("The volume goes from 0 to 100".into());
        }
        self.system()?.set_volume(output, percent)
    }

    pub fn set_muted(&self, output: &str, muted: bool) -> Result<()> {
        self.system()?.set_muted(output, muted)
    }
}

fn active(config: &[u8]) -> Active {
    match (config::includes_ours(config) == Some(true), config::includes(config, config::PEACE) == Some(true)) {
        (true, true) => Active::Both,
        (true, false) => Active::Desktopus,
        (false, true) => Active::Peace,
        (false, false) => Active::Neither,
    }
}

/// Levels at which both sound equally loud and neither clips. The quieter one
/// stays, the louder one comes down.
pub fn matched(sides: &[Preset; 2]) -> [f64; 2] {
    let loud = sides.each_ref().map(|p| curve::loudness(&p.filters()));
    let goal = (loud[0] + sides[0].level()).min(loud[1] + sides[1].level());
    loud.map(|l| goal - l)
}

/// The "{...}" at the end of an output's id. Equalizer APO finds the output by it.
fn guid(output: &str) -> Result<&str> {
    let part = output.rfind('{').map(|i| &output[i..]).unwrap_or_default();
    let ok = part.len() == 38 && part.ends_with('}') && part[1..37].bytes().all(|b| b.is_ascii_hexdigit() || b == b'-');
    if ok { Ok(part) } else { Err("Desktopus does not know this output".into()) }
}

/// desktopus.txt. `instead` replaces what one output has saved.
fn engine_text(settings: &Settings, instead: Option<(&str, &Preset, f64)>) -> String {
    let mut out = String::from("# Written by Desktopus. Changes made here are replaced.\r\n");
    let mut add = |output: &str, preset: &Preset, level: f64| {
        if let Ok(guid) = guid(output) {
            out += &format!("Device: {guid}\r\nChannel: all\r\n{}", preset.text(level));
        }
    };
    for (id, t) in &settings.outputs {
        if t.on && instead.is_none_or(|(other, ..)| other != id) {
            add(id, &t.preset, t.preset.level());
        }
    }
    if let Some((id, preset, level)) = instead {
        add(id, preset, level);
    }
    // Lines after the include in config.txt must not be limited to one output.
    out + "Device: all\r\nChannel: all\r\n"
}

/// A missing file counts as empty.
fn read(path: &Path) -> Result<Vec<u8>> {
    match fs::read(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(vec![]),
        other => other.map_err(|e| format!("Desktopus cannot read {}: {e}", path.display())),
    }
}

fn put(path: &Path, bytes: &[u8]) -> Result<()> {
    fs::write(path, bytes).map_err(|e| {
        if e.kind() == ErrorKind::PermissionDenied {
            format!("Windows does not let Desktopus write {}. This folder needs administrator rights here, so Desktopus stopped.", path.display())
        } else {
            format!("Desktopus could not write {}: {e}", path.display())
        }
    })
}
