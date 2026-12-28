use desktopus_core::{engine::Engine, hid::SystemBus, monitor, sound::{self, Sound}, store::Store, Result};

const HELP: &str = "desktopus <command>, prints JSON
  scan               list connected devices
  read <vid:pid>     read a device's settings
  apply <vid:pid> <changes>  change settings of a tested device, for example
                     '[{\"type\":\"polling\",\"hz\":1000}]'
                     add --allow-untested for a device nobody has tried yet
  backup <vid:pid>   save its settings to a file
  report <vid:pid>   describe a device so support can be added
  import <file>      add a Desktopus or VIA device file
  monitors           list monitors and what each one supports, changes nothing
  studio             list cameras and microphones with their settings
  devices            list every device Desktopus knows, also those from PeriHub
  sound              list outputs and equalizer settings, changes nothing
  sound-import <file>  show what a Peace, AutoEq or Equalizer APO file holds
  devices --markdown the same list as docs/devices.md
  check <file>...    check device files before sharing them";

/// Reads only, and turns nothing on.
fn studio(engine: &Engine) -> Result<Vec<serde_json::Value>> {
    use desktopus_core::studio::{camera, devices, keyboard, microphone, Kind};
    let read = |d: &desktopus_core::studio::Device| match d.kind {
        Kind::Camera => camera::read(engine.store.home(), &d.key).map(|s| serde_json::json!(s)),
        Kind::Microphone => microphone::read(engine.store.home(), &d.key).map(|s| serde_json::json!(s)),
    };
    let entry = |d| serde_json::json!({ "device": d, "settings": read(d).unwrap_or_else(|e| e.into()) });
    let light = keyboard::there().then(|| serde_json::json!({ "device": { "name": "Keyboard light" }, "settings": keyboard::read(engine.store.home()).map_or_else(|e| e.into(), |s| serde_json::json!(s)) }));
    Ok(devices()?.iter().map(entry).chain(light).collect())
}

fn run() -> Result<String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let engine = Engine::new(Box::new(SystemBus), Store::system());
    let json = match args[..] {
        ["scan"] => serde_json::to_string_pretty(&engine.scan()?),
        ["read", key] => serde_json::to_string_pretty(&engine.read(key)?),
        ["apply", key, changes] | ["apply", key, changes, "--allow-untested"] => {
            let changes: Vec<desktopus_core::model::Change> = serde_json::from_str(changes).map_err(|e| e.to_string())?;
            serde_json::to_string_pretty(&engine.apply(key, &changes, args.len() == 4)?)
        }
        ["backup", key] => serde_json::to_string_pretty(&engine.backup(key)?),
        ["report", key] => serde_json::to_string_pretty(&engine.report(key)?),
        ["import", file] => {
            let text = std::fs::read_to_string(file).map_err(|e| e.to_string())?;
            serde_json::to_string_pretty(&engine.store.import(&text)?)
        }
        ["monitors"] => serde_json::to_string_pretty(&monitors()?),
        ["sound"] => serde_json::to_string_pretty(&Sound::new(sound::system(), engine.store.home()).state()?),
        ["sound-import", file] => {
            let bytes = std::fs::read(file).map_err(|e| e.to_string())?;
            serde_json::to_string_pretty(&sound::preset::import("Imported", &String::from_utf8_lossy(&bytes))?)
        }
        ["studio"] => serde_json::to_string_pretty(&studio(&engine)?),
        ["devices"] => {
            // Desktopus's own files in full, then one line for each model that PeriHub brings.
            let own = serde_json::to_string_pretty(&engine.store.definitions().0).map_err(|e| e.to_string())?;
            let theirs: String = desktopus_core::families::perihub::listed().iter().map(|m| format!(",\n  {m}")).collect();
            return Ok(format!("{}{theirs}\n]", own.trim_end_matches(']').trim_end()));
        }
        ["devices", "--markdown"] => return Ok(desktopus_core::store::table()),
        ["check", ..] if args.len() > 1 => {
            let mut problems = vec![];
            for file in &args[1..] {
                let result = std::fs::read_to_string(file).map_err(|e| e.to_string()).and_then(|t| desktopus_core::definition::check(&t));
                match result {
                    Ok(d) => println!("{file}: good, {} {}", d.vendor, d.name),
                    Err(e) => problems.push(format!("{file}: {e}")),
                }
            }
            return if problems.is_empty() { Ok(String::new()) } else { Err(problems.join("\n")) };
        }
        _ => return Err(HELP.into()),
    };
    json.map_err(|e| e.to_string())
}

/// Asks every monitor for its settings. Only reads.
fn monitors() -> Result<Vec<serde_json::Value>> {
    let all = monitor::Monitors::new(Box::new(monitor::SystemScreens), &Store::system());
    Ok(all.list()?.into_iter().map(|info| {
        let (state, problem) = match all.read(&info.key) {
            Ok(s) => (Some(s), None),
            Err(e) => (None, Some(e)),
        };
        let listed = all.capabilities(&info.key).unwrap_or_else(|e| e);
        serde_json::json!({ "monitor": info, "state": state, "problem": problem, "capabilities": listed })
    }).collect())
}

fn main() {
    match run() {
        Ok(text) => println!("{}", text.trim_end()),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}
