//! The log as the program uses it. Every start is a process of its own, with its own data folder.
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("desktopus-log-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}
/// Starts "the program", which writes what it knows about the run before to `said`.
fn run(home: &PathBuf, does: &str) -> String {
    let _ = Command::new(std::env::current_exe().unwrap()).args(["--exact", "child", "--test-threads", "1"]).env("DESKTOPUS_HOME", home).env("DESK_LOG_TEST", does).stdout(Stdio::null()).stderr(Stdio::null()).status().unwrap();
    fs::read_to_string(home.join("said")).unwrap()
}

/// Not a test by itself: the program that ends in different ways in the next ones.
#[test]
fn child() {
    let Ok(does) = std::env::var("DESK_LOG_TEST") else { return };
    let home = PathBuf::from(std::env::var_os("DESKTOPUS_HOME").unwrap());
    desktopus_core::store::note("Said before the start");
    desk::log::start();
    fs::write(home.join("said"), desk::log::last_crash().unwrap_or_default()).unwrap();
    let elsewhere = || std::thread::spawn(|| { let _ = std::panic::catch_unwind(|| panic!("caught on purpose")); panic!("alone") }).join();
    match &*does {
        "ends" => { let _ = elsewhere(); desk::log::note("An ordinary line"); desk::log::end(); }
        "crashes" => panic!("the end of {}", dirs::home_dir().unwrap().join("secret.txt").display()),
        // Like a power cut: nothing more is said. The panics were none that end the program.
        "is ended" => { let _ = elsewhere(); std::process::abort(); }
        other => panic!("{other}"),
    }
}

#[test]
fn only_a_crash_is_called_a_crash() {
    let home = folder("crash");
    assert_eq!(run(&home, "ends"), "");
    assert_eq!(run(&home, "is ended"), "", "it had ended well");
    assert_eq!(run(&home, "crashes"), "", "a power cut is no crash");
    let said = run(&home, "ends");
    assert!(said.contains("the end of ~") && said.contains("tests") && said.contains("log.rs:"), "{said}");
    assert_eq!(run(&home, "ends"), "", "told once");
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn the_log_tells_what_happened_and_nothing_personal() {
    let home = folder("tells");
    for does in ["ends", "crashes", "is ended", "ends"] { run(&home, does); }
    let text = fs::read_to_string(home.join("log/desktopus.log")).unwrap();
    for part in ["Said before the start", &format!("Desktopus {} started, ", env!("CARGO_PKG_VERSION")), "An ordinary line", "caught on purpose", "alone", "the end of ~", "ended with a crash", "did not end by itself", "Desktopus ended"] {
        assert!(text.contains(part), "{part} is missing in {text}");
    }
    let own = dirs::home_dir().unwrap().display().to_string().to_lowercase();
    assert!(!text.to_lowercase().contains(&own), "{text}");
    let _ = fs::remove_dir_all(&home);
}
