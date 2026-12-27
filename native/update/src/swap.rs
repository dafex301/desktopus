//! Puts the new version in the place of the running one.
use crate::{AFTER, fits, patiently};
use desktopus_core::Result;
use std::ffi::OsString;
use std::fs;
use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};
use std::process::Command;

fn args(hidden: bool) -> &'static [&'static str] { if hidden { &[AFTER, "--hidden"] } else { &[AFTER] } }

/// What stands behind the name of the setup, which is made by Tauri from its NSIS template:
/// /S no window, /UPDATE leaves shortcuts alone, /R starts the program afterwards with what follows /ARGS.
/// /D= is the folder. NSIS wants it last and without quotes, also when it has spaces.
#[cfg(any(windows, test))]
pub fn setup_line(folder: &Path, hidden: bool) -> OsString {
    let mut line = OsString::from(format!("/S /UPDATE /R /ARGS {} /D=", args(hidden).join(" ")));
    // Windows sometimes writes a path with \\?\ in front, which NSIS does not know.
    line.push(folder.to_str().and_then(|f| f.strip_prefix(r"\\?\")).map_or(folder, Path::new));
    line
}

/// The setup closes the program if it still runs, and starts the new one.
#[cfg(windows)]
pub fn setup(file: &Path, program: &Path, hidden: bool) -> Result<()> {
    use std::os::windows::process::CommandExt;
    let folder = program.parent().ok_or("The folder of the program is unknown.")?;
    Command::new(file).raw_arg(setup_line(folder, hidden)).spawn().map(drop).map_err(|e| format!("The setup could not be started: {e}"))
}
#[cfg(not(windows))]
pub fn setup(_: &Path, _: &Path, _: bool) -> Result<()> { Err("Only Windows has a setup.".into()) }

/// The one-file program. Windows lets a running file be renamed, but not replaced.
pub fn program(file: &Path, sha256: &str, program: &Path, hidden: bool) -> Result<()> {
    let new = beside(program, "new");
    let copy = remove(&new).and_then(|_| fs::copy(file, &new)).map_err(|e| format!("The new version could not be put beside the old one: {e}"));
    let done = copy.and_then(|_| if fits(&new, sha256) { Ok(()) } else { Err("The new version was damaged while it was copied.".into()) })
        .and_then(|_| exchange(program, &new, || Command::new(program).args(args(hidden)).spawn().map(drop)));
    if done.is_err() { let _ = remove(&new); }
    done
}

/// The Mac app.
pub fn bundle(file: &Path, app: &Path, hidden: bool) -> Result<()> {
    let folder = beside(app, "new");
    let new = folder.join("Desktopus.app");
    let done = remove(&folder).and_then(|_| unpack(file, &folder)).map_err(|e| format!("The new version could not be unpacked: {e}"))
        .and_then(|_| if new.join("Contents/MacOS/Desktopus").is_file() { Ok(()) } else { Err("The download holds no Desktopus app.".into()) })
        .and_then(|_| exchange(app, &new, || open(app, hidden)));
    let _ = remove(&folder);
    done
}

/// Through the system, so that the new one is an app of its own and not a part of this one. -n, because this one still runs.
fn open(app: &Path, hidden: bool) -> std::io::Result<()> {
    let mut open = Command::new("/usr/bin/open");
    open.arg("-n").arg(app);
    // It does not pass on the environment by itself.
    if let Some(home) = std::env::var_os("DESKTOPUS_HOME") {
        let mut pair = OsString::from("DESKTOPUS_HOME=");
        pair.push(home);
        open.arg("--env").arg(pair);
    }
    let done = open.arg("--args").args(args(hidden)).status()?;
    if done.success() { Ok(()) } else { Err(Error::other(format!("open ended with {done}"))) }
}

/// The old one stays beside it as `.previous` until the new one has started and calls `tidy`.
pub fn exchange(program: &Path, new: &Path, start: impl FnOnce() -> std::io::Result<()>) -> Result<()> {
    let old = beside(program, "previous");
    let mv = |from: &Path, to: &Path| patiently(|| fs::rename(from, to));
    remove(&old).and_then(|_| mv(program, &old)).map_err(|e| format!("The old version could not be moved away: {e}"))?;
    let Err(e) = mv(new, program).and_then(|_| start().inspect_err(|_| { let _ = mv(program, new); })) else { return Ok(()) };
    match mv(&old, program) {
        Ok(()) => Err(format!("The new version could not be started, so the old one is back: {e}")),
        Err(_) => Err(format!("The new version could not be started ({e}). The old one is now called {}", old.display())),
    }
}

/// Removes what an exchange left. The old program has ended, but its file may be busy for a moment longer.
pub fn tidy(program: &Path) {
    for left in ["previous", "new"] { let _ = remove(&beside(program, left)); }
}

/// The ending is no longer .exe or .app, so nobody starts it by accident.
pub fn beside(program: &Path, what: &str) -> PathBuf {
    let mut name = program.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{what}"));
    program.with_file_name(name)
}

fn remove(path: &Path) -> std::io::Result<()> {
    let Ok(kind) = fs::symlink_metadata(path) else { return Ok(()) };
    patiently(|| if kind.is_dir() { fs::remove_dir_all(path) } else { fs::remove_file(path) })
}

/// Only plain files and folders inside Desktopus.app. The app has no links, and through one a file could land elsewhere.
#[cfg(any(target_os = "macos", test))]
pub fn unpack(file: &Path, folder: &Path) -> std::io::Result<()> {
    use std::{io::Read, path::Component};
    let bad = |what: &str, path: &Path| Error::new(ErrorKind::InvalidData, format!("{what}: {}", path.display()));
    fs::create_dir_all(folder)?;
    // Something small can unpack to something huge.
    let mut all = tar::Archive::new(flate2::read::GzDecoder::new(fs::File::open(file)?).take(1 << 30));
    for entry in all.entries()? {
        let mut entry = entry?;
        let (path, kind) = (entry.path()?.into_owned(), entry.header().entry_type());
        let mut names = path.components().filter(|c| *c != Component::CurDir).peekable();
        // Where the Mac's tar puts extra attributes, and "." itself.
        if kind.is_pax_global_extensions() || names.peek().is_none() || path.file_name().is_some_and(|n| n.to_string_lossy().starts_with("._")) { continue; }
        if names.peek() != Some(&Component::Normal("Desktopus.app".as_ref())) || !names.all(|c| matches!(c, Component::Normal(_))) { return Err(bad("a file outside of the app", &path)); }
        if !kind.is_file() && !kind.is_dir() { return Err(bad("a link", &path)); }
        if !entry.unpack_in(folder)? { return Err(bad("a file outside of the app", &path)); }
    }
    Ok(())
}
#[cfg(not(any(target_os = "macos", test)))]
fn unpack(_: &Path, _: &Path) -> std::io::Result<()> { Err(ErrorKind::Unsupported.into()) }
