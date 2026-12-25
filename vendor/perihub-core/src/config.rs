//! Upstream config.rs reduced to the backup files and the LED map settings, for Desktopus. See VENDORED.md.
//! The folder is Desktopus's own: PeriHub's settings, backups and undo marks are never touched.

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

use crate::error::{Error, Result};

/// The LED maps the user picked. Desktopus has none, so every keyboard uses its family's map.
#[derive(Debug, Clone, Default)]
pub struct AppConfig {
    pub led_map_choices: std::collections::HashMap<String, String>,
    pub user_led_maps: Vec<crate::ledmap::LedMap>,
}

impl AppConfig {
    pub fn load() -> Self {
        Self::default()
    }
}

thread_local! {
    static DIR: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

/// Where the devices opened from this thread keep their backups and undo marks.
pub fn set_config_dir(dir: PathBuf) {
    DIR.with(|d| *d.borrow_mut() = Some(dir));
}

pub fn config_dir() -> PathBuf {
    DIR.with(|d| d.borrow().clone()).unwrap_or_else(|| std::env::temp_dir().join("desktopus-perihub"))
}

/// Atomic write: a temporary file, on the disk before it is renamed, so a crash or a power cut halfway through leaves
/// the old file or the new one, never a truncated one. Only the user can read it (see [`write_private`]).
pub fn write_atomic(path: &Path, content: &[u8]) -> std::io::Result<()> {
    let mut temp = path.as_os_str().to_owned();
    temp.push(".tmp");
    let temp = PathBuf::from(temp);
    write_private(&temp, content)?;
    fs::rename(&temp, path)
}

/// Writes a file and waits until it is on the disk. On Unix only the user can read it: the settings hold the token the
/// games send with their state. (On Windows the user's folder is not open to others.)
fn write_private(path: &Path, content: &[u8]) -> std::io::Result<()> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(path)?;
    // The mode above is for a new file: one left there by an earlier version keeps its own. A file system without
    // permissions refuses this, and the settings are saved all the same.
    #[cfg(unix)]
    let _ = file.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(0o600));
    std::io::Write::write_all(&mut file, content)?;
    file.sync_all()
}

/// Saves a backup before every write to a device's memory.
pub fn write_backup(device: &str, label: &str, files: &[(&str, &[u8])]) -> Result<PathBuf> {
    write_backup_in(&config_dir().join("backups").join(device), label, files)
}

/// [`write_backup`] into the backup folder `root` of a device. A backup is never written over: a second one in the
/// same second (a double click, or app profiles and the page together) gets a folder of its own, `-2`, `-3`…, or the
/// state from before the first write would be lost, and with it what the undo of an experimental change puts back.
pub(crate) fn write_backup_in(root: &Path, label: &str, files: &[(&str, &[u8])]) -> Result<PathBuf> {
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    fs::create_dir_all(root)?;
    let mut n = 1u32;
    let dir = loop {
        let name = if n == 1 { format!("{stamp}-{label}") } else { format!("{stamp}-{label}-{n}") };
        let dir = root.join(name);
        // create_dir, not create_dir_all: it fails when the folder is already there.
        match fs::create_dir(&dir) {
            Ok(()) => break dir,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && n < 1000 => n += 1,
            Err(e) => return Err(e.into()),
        }
    };
    for (name, data) in files {
        let mut file = fs::File::create(dir.join(name))?;
        std::io::Write::write_all(&mut file, data)?;
        // On the disk before anything is sent to the device.
        file.sync_all()?;
    }
    Ok(dir)
}

/// A backup saved by [`write_backup`], identified by its folder name: `<unix seconds>-<label>`, with `-<n>` after it
/// for the second and later backups of the same second.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BackupEntry {
    pub id: String,
    /// Unix time in seconds.
    pub created: u64,
    /// What was about to be written, such as `profile3`, `factory2`, `directory`, `keymap` or `restore`.
    pub label: String,
}

impl BackupEntry {
    fn parse(id: &str) -> Option<Self> {
        let (stamp, label) = id.split_once('-')?;
        let created = stamp.parse().ok()?;
        let valid = !label.is_empty() && label.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
        // The label says what was about to be written: the number that keeps two backups apart is not part of it.
        let label = match label.rsplit_once('-') {
            Some((head, n)) if !head.is_empty() && !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => head,
            _ => label,
        };
        valid.then(|| Self { id: id.to_string(), created, label: label.to_string() })
    }
}

/// The backups of a device, newest first.
pub fn list_backups(device: &str) -> Vec<BackupEntry> {
    list_backups_in(&config_dir().join("backups").join(device))
}

fn list_backups_in(root: &Path) -> Vec<BackupEntry> {
    let Ok(dirs) = fs::read_dir(root) else { return Vec::new() };
    let mut entries: Vec<BackupEntry> = dirs
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| BackupEntry::parse(&e.file_name().to_string_lossy()))
        .collect();
    entries.sort_by(|a, b| b.created.cmp(&a.created).then_with(|| b.id.cmp(&a.id)));
    entries
}

/// Reads one file of a backup. The id must be one that [`list_backups`] returns: it cannot point
/// outside the device's backup folder.
pub fn read_backup_file(device: &str, id: &str, name: &str) -> Result<Vec<u8>> {
    read_backup_file_in(&config_dir().join("backups").join(device), id, name)
}

pub(crate) fn read_backup_file_in(root: &Path, id: &str, name: &str) -> Result<Vec<u8>> {
    if BackupEntry::parse(id).is_none() || name.contains(['/', '\\']) || name.starts_with('.') {
        return Err(Error::Invalid(format!("invalid backup {id:?}")));
    }
    fs::read(root.join(id).join(name)).map_err(|e| Error::Invalid(format!("backup {id}: cannot read {name}: {e}")))
}

