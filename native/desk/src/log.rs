//! What happened lately, in a small file on this computer. Nothing is ever sent.
//! `desktopus.log` lies in the folder `log` of the data folder, beside one older file. Names of people, their folders and
//! serial numbers are taken out before a line is written.
use desktopus_core::store::{self, Store};
use std::backtrace::Backtrace;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{LazyLock, Mutex, OnceLock, TryLockError};
use std::thread::ThreadId;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Of each of the two files, in bytes.
const MOST: u64 = 100_000;
const NOW: &str = "desktopus.log";
const OLD: &str = "desktopus.old.log";
/// Is there while the program runs, and after an end nobody planned.
const RUNNING: &str = "running";
/// The panic that ended the program.
const CRASH: &str = "crash.txt";

enum Say { Line(String), Done(SyncSender<()>) }
struct Log { dir: PathBuf, say: SyncSender<Say>, crash: Option<String>, main: ThreadId }
static LOG: OnceLock<Log> = OnceLock::new();
/// Who writes to the file.
static PEN: Mutex<()> = Mutex::new(());

/// Once, on the main thread, after `single::first` and before anything else.
pub fn start() {
    let dir = Store::system().home().join("log");
    let _ = fs::create_dir_all(&dir);
    let unplanned = dir.join(RUNNING).exists();
    // Without a panic it was a power cut, or somebody ended the program.
    let crash = fs::read_to_string(dir.join(CRASH)).ok().filter(|_| unplanned);
    let (say, listen) = sync_channel(500);
    if LOG.set(Log { dir: dir.clone(), say, crash, main: std::thread::current().id() }).is_err() { return; }
    let _ = fs::remove_file(dir.join(CRASH));
    let _ = fs::write(dir.join(RUNNING), "");
    let _ = std::thread::Builder::new().name("log".into()).spawn({ let dir = dir.clone(); move || write(&dir, listen) });
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current();
        let text = clean(&format!("The thread \"{}\" {info}\n{}", thread.name().unwrap_or("without a name"), Backtrace::force_capture()));
        // Other threads end alone, and some jobs are caught on purpose. But no thread survives a panic where Rust cannot unwind.
        let last = info.to_string();
        if thread.id() == log().map_or(thread.id(), |l| l.main) || last.contains("cannot unwind") || last.contains("in a destructor during cleanup") {
            let _ = File::create(dir.join(CRASH)).and_then(|mut f| { f.write_all(cut(&text, 20_000).as_bytes())?; f.sync_all() });
        }
        append(&dir, &line(cut(&text, 20_000)));
        before(info);
    }));
    store::on_note(|t| note(t));
    note(format!("Desktopus {} started, {}", env!("CARGO_PKG_VERSION"), crate::report::system()));
    if unplanned { note(if last_crash().is_some() { "The last run ended with a crash." } else { "The last run did not end by itself." }); }
}
fn log() -> Option<&'static Log> { LOG.get() }

/// The last thing the program does: this was a planned end. Waits a moment for the last lines.
pub fn end() {
    let Some(l) = log() else { return };
    note("Desktopus ended");
    flush();
    let _ = fs::remove_file(l.dir.join(CRASH));
    let _ = fs::remove_file(l.dir.join(RUNNING));
}

/// One line. Returns at once: another thread writes it. Before `start` it is only shown to developers.
pub fn note(text: impl Into<String>) {
    let text = text.into();
    if cfg!(debug_assertions) { let _ = writeln!(std::io::stderr(), "{text}"); }
    // When too much happens at once, lines are lost rather than time.
    if let Some(l) = log() { let _ = l.say.try_send(Say::Line(format!("{} {text}", stamp(seconds())))); }
}

/// The panic that ended the last run, if one did. Not after a power cut, and not when somebody ended the program.
pub fn last_crash() -> Option<String> { log()?.crash.clone() }

/// The newest lines of the log below this data folder, oldest first.
pub fn lines(home: &Path, most: usize) -> Vec<String> {
    flush();
    let read = |name| fs::read(home.join("log").join(name)).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let all = read(OLD) + &read(NOW);
    let all: Vec<&str> = all.lines().collect();
    all[all.len().saturating_sub(most)..].iter().map(|l| l.to_string()).collect()
}

fn flush() {
    let (done, wait) = sync_channel(1);
    if let Some(l) = log() && l.say.try_send(Say::Done(done)).is_ok() { let _ = wait.recv_timeout(Duration::from_secs(1)); }
}
fn write(dir: &Path, listen: Receiver<Say>) {
    for say in listen {
        match say {
            // The time in front is ours and stays as it is.
            Say::Line(text) => { let (time, text) = text.split_at(text.len().min(20)); append(dir, &format!("{time}{}\n", inside(&clean(cut(text, 4_000))))); }
            Say::Done(done) => { let _ = done.try_send(()); }
        }
    }
}
fn line(text: &str) -> String { format!("{} {}\n", stamp(seconds()), inside(text)) }
/// Further lines are moved in, so that each entry can be told from the next.
fn inside(text: &str) -> String { text.trim_end().replace('\n', "\n    ") }
fn cut(text: &str, most: usize) -> &str { &text[..text.floor_char_boundary(most)] }

/// Never panics: also the panic hook writes with it.
fn append(dir: &Path, text: &str) {
    // The one that panics may hold the pen itself, so nobody waits for ever.
    let mut pen = None;
    for _ in 0..20 {
        match PEN.try_lock() {
            Ok(p) => { pen = Some(p); break; }
            Err(TryLockError::Poisoned(p)) => { pen = Some(p.into_inner()); break; }
            Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(5)),
        }
    }
    let path = dir.join(NOW);
    if pen.is_some() && fs::metadata(&path).is_ok_and(|m| m.len() + text.len() as u64 > MOST) { let _ = fs::rename(&path, dir.join(OLD)); }
    let _ = File::options().create(true).append(true).open(&path).and_then(|mut f| f.write_all(text.as_bytes()));
}

fn seconds() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
/// "2026-12-27 10:28:05Z", in UTC: the same for whoever reads it, and it does not tell where the user lives.
fn stamp(seconds: u64) -> String {
    let (days, s) = (seconds / 86_400, seconds % 86_400);
    // Counted in years that start in March, so that a leap day is the last one.
    let z = days + 719_468;
    let (era, doe) = (z / 146_097, z % 146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let m = (5 * doy + 2) / 153;
    let (day, month) = (doy - (153 * m + 2) / 5 + 1, if m < 10 { m + 3 } else { m - 9 });
    format!("{:04}-{month:02}-{day:02} {:02}:{:02}:{:02}Z", yoe + era * 400 + u64::from(month <= 2), s / 3600, s / 60 % 60, s % 60)
}

// ---- nothing personal ----

/// The user of this computer: the home folder, and words that are names.
struct Who { home: String, names: Vec<String> }
static WHO: LazyLock<Who> = LazyLock::new(|| {
    let home = dirs::home_dir().unwrap_or_default();
    let names = ["USERNAME", "USER", "LOGNAME", "COMPUTERNAME"].iter().filter_map(|k| std::env::var(k).ok()).chain(home.file_name().map(|n| n.to_string_lossy().into_owned()));
    Who { home: home.to_string_lossy().into_owned(), names: names.collect() }
});

/// Without the user's name, folders, and numbers that belong to one single device.
pub fn clean(text: &str) -> String { numbers(&WHO.people(text)) }
/// Only without the user's name and folders. For names of products, which often look like serial numbers.
pub fn people(text: &str) -> String { WHO.people(text) }
/// Whether a device is named after somebody, such as "Anna's AirPods".
pub fn personal(name: &str) -> bool { ["'s ", "\u{2019}s "].iter().any(|s| name.contains(s)) || people(name) != name }

impl Who {
    fn people(&self, text: &str) -> String {
        let mut out = text.to_string();
        if self.home.len() > 3 {
            for home in [self.home.clone(), self.home.replace('\\', "/"), self.home.replace('\\', "\\\\")] { out = swap(&out, &home, "~", false); }
        }
        // Folders of other users, and paths from the computer that built the program.
        for (before, end) in [("\\users\\", '\\'), ("\\users\\\\", '\\'), ("/users/", '/'), ("/home/", '/')] {
            let mut at = 0;
            while let Some(i) = out[at..].to_ascii_lowercase().find(before) {
                let from = at + i + before.len();
                let to = out[from..].find([end, '\n', '"']).map_or(out.len(), |n| from + n);
                if to > from { out.replace_range(from..to, "(user)"); }
                at = from;
            }
        }
        // Very short ones are part of too many other words.
        for name in self.names.iter().filter(|n| n.chars().count() >= 3) { out = swap(&out, name, "(user)", true); }
        out
    }
}
/// Upper and lower case are the same. `word`: not in the middle of another one.
fn swap(text: &str, what: &str, with: &str, word: bool) -> String {
    let (low, what) = (text.to_ascii_lowercase(), what.to_ascii_lowercase());
    let (mut out, mut done) = (String::new(), 0);
    for (i, _) in low.match_indices(&what) {
        let end = i + what.len();
        let joined = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
        if joined(text[end..].chars().next()) || (word && joined(text[..i].chars().next_back())) { continue; }
        out += &text[done..i];
        out += with;
        done = end;
    }
    out + &text[done..]
}
/// Paths of devices hold their serial numbers. Else it is long words of letters and digits, and addresses such as aa:bb:cc:dd:ee:ff.
fn numbers(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if ["\\\\?\\", "\\\\.\\", "\\\\\\\\?\\\\"].iter().any(|p| rest.starts_with(p)) {
            out += "(device)";
            rest = &rest[rest.find(|c: char| c.is_whitespace() || c == '"').unwrap_or(rest.len())..];
            continue;
        }
        if !c.is_ascii_alphanumeric() { out.push(c); rest = &rest[c.len_utf8()..]; continue; }
        let end = |more: &[char]| rest.find(|c: char| !c.is_ascii_alphanumeric() && !more.contains(&c)).unwrap_or(rest.len());
        let long = &rest[..end(&[':', '-'])];
        let parts: Vec<&str> = long.split([':', '-']).collect();
        let hex = |p: &&str| p.bytes().all(|b| b.is_ascii_hexdigit());
        let address = parts.len() == 6 && parts.iter().all(|p| p.len() == 2 && hex(p));
        let guid = parts.iter().map(|p| p.len()).eq([8, 4, 4, 4, 12]) && parts.iter().all(hex);
        let run = if address || guid { long } else { &rest[..end(&[])] };
        let digits = run.bytes().filter(u8::is_ascii_digit).count();
        // 0x... is a place in memory.
        let number = !run.starts_with("0x") && ((digits == run.len() && digits >= 8) || (run.len() >= 10 && digits >= 3));
        out += if address || guid || number { "(id)" } else { run };
        rest = &rest[run.len()..];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_are_right() {
        assert_eq!(["1970-01-01 00:00:00Z", "2000-02-29 23:59:59Z", "2024-12-31 00:00:00Z", "2026-03-01 12:30:05Z"], [0, 951_868_799, 1_735_603_200, 1_772_368_205].map(stamp));
    }
    #[test]
    fn nothing_personal_is_written() {
        let who = Who { home: "C:\\Users\\Anna K".into(), names: vec!["Anna K".into(), "ANNAS-PC".into(), "PC".into()] };
        let clean = |t: &str| numbers(&who.people(t));
        for (text, want) in [
            ("Could not save C:\\Users\\Anna K\\AppData\\Desktopus\\window.json: no", "Could not save ~\\AppData\\Desktopus\\window.json: no"),
            ("at c:/users/anna k/x.rs:3:4", "at ~/x.rs:3:4"),
            ("Os { path: \"C:\\\\Users\\\\Anna K\\\\a\" }", "Os { path: \"~\\\\a\" }"),
            ("C:\\Users\\Bob\\.cargo\\a.rs, /home/bob/a.rs, /Users/bob/a.rs", "C:\\Users\\(user)\\.cargo\\a.rs, /home/(user)/a.rs, /Users/(user)/a.rs"),
            ("anna k on Annas-pc uses a PC", "(user) on (user) uses a PC"),
            ("open \\\\?\\hid#vid_1d57&pid_fa60#7&2c0&0000#{4d1e55b2} failed", "open (device) failed"),
            ("AA:bb:cc:01:02:03 and {4d1e55b2-f16f-11cf-88cb-001111000030}", "(id) and {(id)}"),
            ("serial 2042FF510A9, 0123456789", "serial (id), (id)"),
            ("1d57:fa60 at 0x7ff6abcd12345678, S2721DGF, Windows 26300, 0.1.1 é", "1d57:fa60 at 0x7ff6abcd12345678, S2721DGF, Windows 26300, 0.1.1 é"),
        ] { assert_eq!(clean(text), want); }
        assert!(personal("Anna\u{2019}s AirPods") && personal("Bob's Mouse") && !personal("Ignix F7"));
    }
    #[test]
    fn the_files_stay_small() {
        let dir = std::env::temp_dir().join(format!("desktopus-log-{}-small", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("log")).unwrap();
        std::thread::scope(|s| for n in 0..4 { let dir = &dir; s.spawn(move || for i in 0..75 { append(&dir.join("log"), &line(&format!("{n}.{i} {}", "x".repeat(1000)))); }); });
        let sizes: Vec<u64> = [NOW, OLD].iter().map(|f| fs::metadata(dir.join("log").join(f)).unwrap().len()).collect();
        assert!(sizes.iter().all(|s| *s <= MOST) && sizes[1] > MOST - 2000, "{sizes:?}");
        let last = lines(&dir, 5);
        assert!(last.len() == 5 && last.iter().all(|l| l.len() > 1000 && l.as_bytes()[19] == b'Z'));
        assert_eq!(fs::read_dir(dir.join("log")).unwrap().count(), 2);
        let _ = fs::remove_dir_all(&dir);
    }
}
