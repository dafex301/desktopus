//! Commands for a terminal, and for an AI assistant that adds a device. The app itself answers them too:
//! `Desktopus scan` prints and ends, without a window.
use crate::{engine::Engine, hid::SystemBus, monitor, sound::{self, Sound}, store::Store, Result};

const HELP: &str = "Desktopus <command>, prints JSON
  guide              how to add a device, step by step, for you or your AI assistant
  guide device-file  every field of a device file
  guide customize    how to get more out of a device that works already
  scan               list connected devices
  read <vid:pid>     read a device's settings
  apply <vid:pid> <changes>  change settings of a device, for example
                     '[{\"type\":\"polling\",\"hz\":1000}]'
                     what nobody has tried yet needs the user's Allow in the app first
  backup <vid:pid>   save its settings to a file
  report <vid:pid>   describe a device so support can be added
  check <file>...    check device files
  import <file>      add a Desktopus or VIA device file
                     add --replace when the user wants it instead of the one they have
  monitors           list monitors and what each one supports, changes nothing
  studio             list cameras and microphones with their settings
  devices            list every device Desktopus knows, also those from PeriHub
  devices --markdown the same list as docs/devices.md
  sound              list outputs and equalizer settings, changes nothing
  sound-import <file>  show what a Peace, AutoEq or Equalizer APO file holds";

/// The words after the program's name when they are meant for here. The app's own start with a dash.
pub fn words() -> Option<Vec<String>> {
    let all: Vec<String> = std::env::args().skip(1).collect();
    all.first().is_some_and(|w| w == "--help" || w.starts_with(|c: char| c.is_ascii_lowercase())).then_some(all)
}

/// Reads only, and turns nothing on.
fn studio(engine: &Engine) -> Result<Vec<serde_json::Value>> {
    use crate::studio::{camera, devices, microphone, Kind};
    let read = |d: &crate::studio::Device| match d.kind {
        Kind::Camera => camera::read(engine.store.home(), &d.key).map(|s| serde_json::json!(s)),
        Kind::Microphone => microphone::read(engine.store.home(), &d.key).map(|s| serde_json::json!(s)),
    };
    let entry = |d| serde_json::json!({ "device": d, "settings": read(d).unwrap_or_else(|e| e.into()) });
    Ok(devices()?.iter().map(entry).collect())
}

/// Does what the words say. Returns what to print.
pub fn run(args: &[String]) -> Result<String> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    // These need no device.
    match args[..] {
        ["help" | "--help"] => return Ok(HELP.into()),
        ["guide"] => return Ok(include_str!("../../docs/ai-guide.md").into()),
        ["guide", "customize"] => return Ok(include_str!("../../docs/ai-customize.md").into()),
        ["guide", "device-file"] => {
            let all = include_str!("../../docs/adding-a-device.md");
            return Ok(all.find("## Device file").map_or(all, |at| &all[at..]).into());
        }
        _ => {}
    }
    let engine = Engine::new(Box::new(SystemBus), Store::system());
    let json = match args[..] {
        ["scan"] => serde_json::to_string_pretty(&engine.scan()?),
        ["read", key] => serde_json::to_string_pretty(&engine.read(key)?),
        ["apply", key, changes] => {
            let changes: Vec<crate::model::Change> = serde_json::from_str(changes).map_err(|e| e.to_string())?;
            // A person says yes in the app. There is no word for it here, so that no script and no assistant can say it for them.
            let found = engine.find(key)?.ok_or("The device is no longer connected")?;
            let agreed = found.definition.as_deref().is_some_and(|id| engine.store.agreed(id, found.own.as_deref()));
            let after = engine.apply_to(key, found.definition.as_deref(), &changes, agreed);
            serde_json::to_string_pretty(&after.map_err(|e| if agreed { e } else { e.replace("Allow untested changes first.", "Ask the user to open the device in Desktopus and press Allow there.") })?)
        }
        ["backup", key] => serde_json::to_string_pretty(&engine.backup(key)?),
        ["report", key] => serde_json::to_string_pretty(&engine.report(key)?),
        ["import", file] | ["import", file, "--replace"] => {
            let text = std::fs::read_to_string(file).map_err(|e| e.to_string())?;
            let clash = engine.store.clash(&crate::definition::import(&text)?);
            if let ([d, ..], 2) = (&clash[..], args.len()) {
                return Err(format!("You already have {} ({}) for this device. Ask the user which one they want. Only if they want this file, add --replace.", d.name, d.id));
            }
            serde_json::to_string_pretty(&engine.store.import_over(&text)?)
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
            let theirs: String = crate::families::perihub::listed().iter().map(|m| format!(",\n  {m}")).collect();
            return Ok(format!("{}{theirs}\n]", own.trim_end_matches(']').trim_end()));
        }
        ["devices", "--markdown"] => return Ok(crate::store::table()),
        ["check", ..] if args.len() > 1 => {
            let (mut good, mut problems) = (vec![], vec![]);
            for file in &args[1..] {
                let result = std::fs::read_to_string(file).map_err(|e| e.to_string()).and_then(|t| crate::definition::check(&t));
                match result {
                    Ok(d) => good.push(format!("{file}: good, {} {}", d.vendor, d.name)),
                    Err(e) => problems.push(format!("{file}: {e}")),
                }
            }
            return if problems.is_empty() { Ok(good.join("\n")) } else { Err(problems.join("\n")) };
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

/// Prints the answer and returns the exit code. Whoever reads it may stop early, which is no reason to crash.
pub fn answer(args: &[String]) -> i32 {
    use std::io::Write;
    match run(args) {
        Ok(text) => { let _ = writeln!(std::io::stdout(), "{}", text.trim_end()); 0 }
        Err(e) => { let _ = writeln!(std::io::stderr(), "{e}"); 1 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn say(words: &[&str]) -> Result<String> { run(&words.iter().map(|w| w.to_string()).collect::<Vec<_>>()) }

    #[test]
    fn the_guide_names_only_commands_that_exist() {
        let help = say(&["help"]).unwrap();
        for guide in [say(&["guide"]).unwrap(), say(&["guide", "customize"]).unwrap()] {
            for line in guide.lines().filter_map(|l| l.strip_prefix("Desktopus ")) {
                let word = line.split(' ').next().unwrap();
                assert!(help.contains(&format!("\n  {word}")), "{word}");
            }
            // Every example is a change that Desktopus understands.
            for (at, _) in guide.match_indices("{\"type\"") {
                let text = &guide[at..=at + guide[at..].find('}').unwrap()];
                serde_json::from_str::<crate::model::Change>(text).unwrap_or_else(|e| panic!("{text}: {e}"));
            }
        }
        assert!(say(&["guide", "device-file"]).unwrap().starts_with("## Device file"));
    }
    #[test]
    fn nobody_can_agree_in_place_of_the_user() {
        assert!(!HELP.contains("untested"));
        assert_eq!(say(&["apply", "1:2", "[]", "--allow-untested"]).unwrap_err(), HELP);
    }
}
