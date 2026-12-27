use super::*;
use std::cell::Cell;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A fresh folder for one test, gone at its end.
struct Folder(PathBuf);
impl std::ops::Deref for Folder { type Target = Path; fn deref(&self) -> &Path { &self.0 } }
impl Drop for Folder { fn drop(&mut self) { let _ = patiently(|| fs::remove_dir_all(&self.0)); } }
fn folder(name: &str) -> Folder {
    let dir = std::env::temp_dir().join(format!("desktopus-update-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    Folder(dir)
}

fn answer(status: &str, length: usize, body: &[u8]) -> Vec<u8> {
    [format!("HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n").as_bytes(), body].concat()
}

/// Answers "/latest.json" with the first and everything else with the second. Counts the downloads.
struct Server { base: String, downloads: Arc<AtomicUsize> }
fn serve(latest: Vec<u8>, file: Vec<u8>) -> Server {
    let door = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/", door.local_addr().unwrap());
    let downloads = Arc::new(AtomicUsize::new(0));
    let count = downloads.clone();
    std::thread::spawn(move || for call in door.incoming() {
        let (mut call, mut asked) = (call.unwrap(), vec![]);
        let mut byte = [0];
        while !asked.ends_with(b"\r\n\r\n") && call.read(&mut byte).is_ok_and(|n| n == 1) { asked.push(byte[0]); }
        let first = asked.starts_with(b"GET /latest.json ");
        if !first { count.fetch_add(1, Ordering::SeqCst); }
        let _ = call.write_all(if first { &latest } else { &file });
    });
    Server { base, downloads }
}

fn sum(bytes: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// latest.json of a version with one file for every system.
fn release(version: &str, sha256: &str, size: usize) -> Vec<u8> {
    let files: serde_json::Map<_, _> = ["Desktopus-Setup.exe", "Desktopus.exe", "Desktopus-macOS.tar.gz"].map(|name| (name.to_string(), serde_json::json!({ "size": size, "sha256": sha256 }))).into_iter().collect();
    let text = serde_json::json!({ "version": version, "notes": "Better\r\nand faster", "page": "https://example.org/", "files": files }).to_string();
    answer("200 OK", text.len(), text.as_bytes())
}
fn good(version: &str, file: &[u8]) -> Server { serve(release(version, &sum(file), file.len()), answer("200 OK", file.len(), file)) }

fn place(dir: &Path, how: How, server: &Server) -> Place {
    let program = dir.join("Desktopus.exe");
    if !program.exists() { fs::write(&program, "old").unwrap(); }
    Place { dir: dir.join("update"), program, how, test: Some(server.base.clone()) }
}
fn files(dir: &Path) -> Vec<String> {
    let mut all: Vec<_> = fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    all.sort();
    all
}

#[test]
fn versions_are_compared_as_numbers() {
    for (new, now) in [("0.1.10", "0.1.9"), ("0.2.0", "0.1.99"), ("1.0.0", "0.9.9"), ("0.2.0", "0.2.0-beta.1"), ("0.1.1", "0.1.1-dev")] { assert!(newer(new, now), "{new} {now}"); }
    for (new, now) in [("0.1.9", "0.1.10"), ("0.1.1", "0.1.1"), ("0.3.0-beta", "0.1.0"), ("0.2", "0.1.0"), ("0.2.0.1", "0.1.0"), ("+1.0.0", "0.1.0"), ("..", "0.1.0"), ("0.2.0", "?"), ("0.1.2+9", "0.1.1"), ("0.01.2", "0.1.1"), ("v0.2.0", "0.1.0")] {
        assert!(!newer(new, now), "{new} {now}");
    }
}

#[test]
fn only_a_newer_release_is_news() {
    let place = place(&folder("news"), How::Replace, &good("0.1.10", b"new"));
    let news = place.check("0.1.9").unwrap().unwrap();
    assert_eq!((news.version.as_str(), news.notes.as_str(), news.page.as_str()), ("0.1.10", "Better\nand faster", "https://github.com/dafex301/desktopus/releases/tag/v0.1.10"));
    assert_eq!(place.check("0.1.10"), Ok(None));
    assert_eq!(place.check("0.2.0"), Ok(None), "never back");
}

#[test]
fn problems_with_github_are_said_in_words() {
    let dir = folder("problems");
    let said = |status: &str| place(&dir, How::Replace, &serve(answer(status, 2, b"{}"), vec![])).check("0.1.0");
    for status in ["403 Forbidden", "429 Too Many Requests"] { assert!(said(status).unwrap_err().contains("too often")); }
    assert!(said("500 Oh").unwrap_err().contains("500"));
    assert!(said("200 OK").unwrap_err().contains("could not be read"));
    assert_eq!(said("404 Not Found"), Ok(None), "no release with this file yet");
    let gone = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    let place = Place { test: Some(format!("http://{gone}/")), ..place(&dir, How::Replace, &good("1.0.0", b"")) };
    assert!(place.check("0.1.0").unwrap_err().contains("internet connection"));
}

#[test]
fn a_download_is_checked_and_remembered() {
    let (dir, server) = (folder("download"), good("0.2.0", &[7; 200_000]));
    let place = place(&dir, How::Installer, &server);
    let (news, seen) = (place.check("0.1.0").unwrap().unwrap(), Cell::new(0.0));
    assert_eq!(place.ready("0.1.0"), None);
    let ready = place.fetch(&news, |p| { assert!(p >= seen.get() && p <= 1.0); seen.set(p); }).unwrap();
    assert_eq!((seen.get(), ready.version.as_str()), (1.0, "0.2.0"));
    assert_eq!(files(&place.dir), ["0.2.0-Desktopus-Setup.exe", "state.json"]);
    assert_eq!(place.ready("0.1.0"), Some(ready.clone()));
    assert_eq!(place.ready("0.2.0"), None, "it runs already");
    place.fetch(&news, |_| {}).unwrap();
    assert_eq!(server.downloads.load(Ordering::SeqCst), 1, "what is here is not loaded again");
    // Another kind of copy needs another file.
    assert_eq!(Place { how: How::Replace, ..self::place(&dir, How::Replace, &server) }.ready("0.1.0"), None);

    fs::write(place.file(&ready), "changed later").unwrap();
    assert_eq!(place.ready("0.1.0"), None);
    assert!(place.install(&ready, false).unwrap_err().contains("damaged"));
    fs::write(place.dir.join("state.json"), "{ \"ready\": 3").unwrap();
    assert_eq!((place.ready("0.1.0"), place.failed("0.1.0")), (None, None));
    place.settle("0.1.0");
    assert_eq!(files(&place.dir), ["state.json"]);
    assert!(place.fetch(&news, |_| {}).is_ok(), "a broken note stops nothing");
}

#[test]
fn a_bad_download_leaves_nothing() {
    let dir = folder("bad");
    let try_it = |sha256: &str, size: usize, file: Vec<u8>| {
        let place = place(&dir, How::Replace, &serve(release("0.2.0", sha256, size), file));
        let said = place.fetch(&place.check("0.1.0").unwrap().unwrap(), |_| {}).unwrap_err();
        assert!(!place.dir.exists() || files(&place.dir).is_empty(), "{said}");
        said
    };
    let right = sum(b"new");
    assert!(try_it(&right, 3, answer("200 OK", 3, b"bad")).contains("checksum"));
    for sha256 in ["", "12", &"g".repeat(64)] { assert!(try_it(sha256, 3, answer("200 OK", 3, b"new")).contains("no checksum")); }
    assert!(try_it(&right, 3, answer("200 OK", 3, b"ne")).contains("cut off"));
    assert!(try_it(&right, 3, answer("200 OK", 2, b"ne")).contains("cut off"));
    assert!(try_it(&right, 3, answer("200 OK", 9, b"new, and more")).contains("larger"));
    assert!(try_it(&right, 1 << 40, answer("200 OK", 3, b"new")).contains("size"));
    assert!(try_it(&right, 3, answer("404 Not Found", 0, b"")).contains("not there"));
}

#[test]
fn files_come_only_from_our_releases() {
    let dir = folder("foreign");
    let server = good("0.2.0", b"new");
    let github = Place { test: None, ..place(&dir, How::Replace, &server) };
    assert_eq!(github.address("0.2.0", "Desktopus.exe"), "https://github.com/dafex301/desktopus/releases/download/v0.2.0/Desktopus.exe");
    assert!(web::latest(&format!("{}latest.json", server.base), false).is_err_and(|e| e.contains("https")), "plain http is refused");
    let news = place(&dir, How::Replace, &server).check("0.1.0").unwrap().unwrap();
    for version in ["../x", "0.2.0/../x", "v0.2.0", "0.2.0-beta", "00.2.0"] { assert!(github.fetch(&News { version: version.into(), ..news.clone() }, |_| {}).is_err(), "{version}"); }
    let asset = Some(Asset { name: "../other.exe".into(), ..news.asset.clone().unwrap() });
    assert!(github.fetch(&News { asset, ..news }, |_| {}).is_err());
}

#[test]
fn another_address_needs_another_data_folder() {
    let test = || Some("http://127.0.0.1:9/a/latest.json".to_string());
    assert_eq!(test_folder(true, test()).as_deref(), Some("http://127.0.0.1:9/a/"));
    for (elsewhere, wish) in [(false, test()), (false, None), (true, None)] { assert_eq!(test_folder(elsewhere, wish), None); }
    for url in ["https://example.org/", "http://127.0.0.1:80@example.org/a", "http://127.0.0.1/a", "http://localhost:80/a", "http://127.0.0.1:/a"] { assert_eq!(test_folder(true, Some(url.into())), None, "{url}"); }
}

#[test]
fn a_version_that_did_not_take_waits_for_a_click() {
    let (dir, server) = (folder("failed"), good("0.2.0", b"not a program"));
    let place = place(&dir, How::Installer, &server);
    let ready = place.fetch(&place.check("0.1.0").unwrap().unwrap(), |_| {}).unwrap();
    // The setup ran, but the program starts as the old one.
    place.change(|s| s.tried = Some(Try { version: "0.2.0".into(), program: place.program.to_string_lossy().into() })).unwrap();
    let other = Place { program: dir.join("another.exe"), ..self::place(&dir, How::Installer, &server) };
    other.settle("0.1.0");
    assert_eq!((other.failed("0.1.0"), place.state().tried.is_some()), (None, true), "another copy says nothing about this one");
    place.settle("0.1.0");
    assert_eq!((place.failed("0.1.0").as_deref(), place.ready("0.1.0"), place.ready_again("0.1.0")), (Some("0.2.0"), None, Some(ready)));
    place.settle("0.1.0");
    assert_eq!(place.failed("0.1.0").as_deref(), Some("0.2.0"), "not forgotten at the next start");
    // Somebody installed it by hand.
    place.settle("0.2.0");
    assert_eq!((place.failed("0.1.0"), place.state(), files(&place.dir)), (None, State::default(), vec!["state.json".into()]));
}

#[test]
fn the_setup_gets_its_folder_last_and_without_quotes() {
    assert_eq!(swap::setup_line(Path::new(r"D:\My Apps\Desktopus"), true), r"/S /UPDATE /R /ARGS --after-update --hidden /D=D:\My Apps\Desktopus");
    assert_eq!(swap::setup_line(Path::new(r"\\?\C:\Desktopus"), false), r"/S /UPDATE /R /ARGS --after-update /D=C:\Desktopus");
}

#[test]
fn an_exchange_goes_back_when_a_step_fails() {
    let dir = folder("exchange");
    let (program, new) = (dir.join("Desktopus.exe"), dir.join("Desktopus.exe.new"));
    let read = || fs::read_to_string(&program).unwrap();
    fs::write(&program, "old").unwrap();
    assert!(swap::exchange(&program, &new, || panic!("nothing to start")).unwrap_err().contains("old one is back"));
    assert_eq!((read(), files(&dir).len()), ("old".into(), 1));
    fs::write(&new, "new").unwrap();
    assert!(swap::exchange(&program, &new, || Err(std::io::Error::other("no"))).is_err());
    assert_eq!((read(), files(&dir)), ("old".into(), vec!["Desktopus.exe".into(), "Desktopus.exe.new".into()]));
    fs::write(dir.join("Desktopus.exe.previous"), "older").unwrap();
    swap::exchange(&program, &new, || Ok(())).unwrap();
    assert_eq!((read(), fs::read_to_string(dir.join("Desktopus.exe.previous")).unwrap()), ("new".into(), "old".into()));
    swap::tidy(&program);
    assert_eq!(files(&dir), ["Desktopus.exe"]);
}

/// Not a test by itself: the running program in the next one.
#[test]
fn child() {
    if let Some(ready) = std::env::var_os("UPDATE_TEST") { fs::write(ready, "").unwrap(); std::thread::sleep(Duration::from_secs(60)); }
}

#[cfg(windows)]
#[test]
fn a_running_program_is_exchanged() {
    let dir = folder("running");
    let own = std::env::current_exe().unwrap();
    fs::copy(&own, dir.join("Desktopus.exe")).unwrap();
    let signal = dir.join("runs");
    let mut old = std::process::Command::new(dir.join("Desktopus.exe")).args(["--exact", "tests::child"]).env("UPDATE_TEST", &signal).stdout(std::process::Stdio::null()).spawn().unwrap();
    for _ in 0..200 { if signal.exists() { break; } std::thread::sleep(Duration::from_millis(50)); }

    // Not a program: Windows refuses to start it, and the old one comes back.
    let place = place(&dir, How::Replace, &good("0.2.0", b"not a program"));
    let ready = place.fetch(&place.check("0.1.0").unwrap().unwrap(), |_| {}).unwrap();
    assert!(place.install(&ready, true).unwrap_err().contains("old one is back"));
    assert_eq!((fs::read(&place.program).unwrap() == fs::read(&own).unwrap(), place.failed("0.1.0").as_deref()), (true, Some("0.2.0")));

    // This one starts, and ends at once because it does not know the argument.
    let new = [fs::read(&own).unwrap(), b"newer".to_vec()].concat();
    let place = self::place(&dir, How::Replace, &good("0.3.0", &new));
    let ready = place.fetch(&place.check("0.1.0").unwrap().unwrap(), |_| {}).unwrap();
    place.install(&ready, true).unwrap();
    assert!(fs::read(&place.program).unwrap() == new);
    assert!(old.try_wait().unwrap().is_none(), "the old one still runs");
    old.kill().unwrap();
    old.wait().unwrap();
    assert!(dir.join("Desktopus.exe.previous").exists());
    place.settle("0.3.0");
    assert_eq!((files(&dir), files(&place.dir), place.state()), (vec!["Desktopus.exe".into(), "runs".into(), "update".into()], vec!["state.json".into()], State::default()));
}

#[test]
fn the_new_program_waits_for_the_old() {
    let dir = folder("wait");
    let lock = dir.join("running.lock");
    wait_for(&lock, Duration::from_secs(9)); // Not there: goes on.
    let old = fs::File::create(&lock).unwrap();
    old.lock().unwrap();
    let start = std::time::Instant::now();
    wait_for(&lock, Duration::from_millis(200));
    assert!(start.elapsed() >= Duration::from_millis(200), "not for ever");
    std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(200)); drop(old); });
    wait_for(&lock, Duration::from_secs(9));
    assert!(start.elapsed() < Duration::from_secs(5));
}

#[cfg(windows)]
#[test]
fn an_installed_copy_is_told_from_a_single_file() {
    let dir = folder("how");
    let exe = dir.join("Desktopus.exe");
    assert_eq!(how_at(&exe).0, How::Replace);
    fs::write(dir.join("uninstall.exe"), "").unwrap();
    assert_eq!(how_at(&exe).0, How::Installer);
    assert_eq!(how_at(&dir.join("copy.exe")).0, How::Replace);
    fs::write(dir.join(".cargo-lock"), "").unwrap();
    assert_eq!(how_at(&exe).0, How::Page, "a build of a developer");
    assert_eq!(how_at(&dir.join("gone/Desktopus.exe")).0, How::Page, "nothing can be written there");
}

/// A packed app with these paths, and a link when the text starts with "->".
fn packed(file: &Path, entries: &[(&str, &str)]) {
    let mut all = tar::Builder::new(flate2::write::GzEncoder::new(fs::File::create(file).unwrap(), flate2::Compression::fast()));
    for (path, text) in entries {
        let mut head = tar::Header::new_gnu();
        // Not set_path: it refuses the bad ones.
        head.as_mut_bytes()[..path.len()].copy_from_slice(path.as_bytes());
        head.set_mode(0o755);
        match text.strip_prefix("->") {
            Some(to) => { head.set_entry_type(tar::EntryType::Symlink); head.set_link_name(to).unwrap(); head.set_size(0); }
            None => head.set_size(text.len() as u64),
        }
        head.set_cksum();
        all.append(&head, if text.starts_with("->") { &b""[..] } else { text.as_bytes() }).unwrap();
    }
    all.into_inner().unwrap().finish().unwrap();
}

#[test]
fn the_mac_app_is_unpacked_only_into_its_folder() {
    let dir = folder("unpack");
    let (file, to) = (dir.join("a.tar.gz"), dir.join("in/new"));
    packed(&file, &[("._Desktopus.app", "x"), ("./Desktopus.app/Contents/MacOS/Desktopus", "program"), ("Desktopus.app/Contents/._Info.plist", "x"), ("Desktopus.app/Contents/Info.plist", "info")]);
    swap::unpack(&file, &to).unwrap();
    assert_eq!(fs::read_to_string(to.join("Desktopus.app/Contents/MacOS/Desktopus")).unwrap(), "program");
    assert_eq!((files(&to), files(&to.join("Desktopus.app/Contents"))), (vec!["Desktopus.app".into()], vec!["Info.plist".into(), "MacOS".into()]));
    for bad in [("../out", "x"), ("Desktopus.app/../../out", "x"), ("/out", "x"), ("Other.app/a", "x"), ("Desktopus.app/link", "->/etc")] {
        packed(&file, &[bad]);
        assert!(swap::unpack(&file, &to).is_err(), "{bad:?}");
        assert_eq!((files(&dir), files(&dir.join("in"))), (vec!["a.tar.gz".into(), "in".into()], vec!["new".into()]));
    }
    // Without the program inside, or cut off, the old app stays.
    let app = dir.join("Desktopus.app");
    fs::create_dir(&app).unwrap();
    packed(&file, &[("Desktopus.app/readme", "x")]);
    assert!(swap::bundle(&file, &app, false).unwrap_err().contains("no Desktopus app"));
    fs::write(&file, &fs::read(&file).unwrap()[..40]).unwrap();
    assert!(swap::bundle(&file, &app, false).unwrap_err().contains("unpacked"));
    assert_eq!(files(&dir), ["Desktopus.app", "a.tar.gz", "in"]);
}
