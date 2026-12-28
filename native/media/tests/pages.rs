//! The pages, on a made-up computer.
mod common;
use common::*;
use kit::page::{Ask, Page};
use kit::preview::Desk;
use kit::{Device, Event, Kind as K, Source};
use pages_media::sound::Sounds;
use pages_media::studio::Studio;
use std::sync::atomic::Ordering::SeqCst;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const OURS: &str = "Include: desktopus.txt\r\n";
fn pick(s: &str) -> Event { Event::Pick(s.into()) }
fn toasts(d: &Desk) -> Vec<String> { d.asks.iter().filter_map(|a| if let Ask::Toast(t) = a { Some(t.clone()) } else { None }).collect() }
fn wait(what: impl Fn() -> bool) { let start = Instant::now(); while !what() { assert!(start.elapsed() < Duration::from_secs(5), "never"); std::thread::sleep(Duration::from_millis(5)); } }
/// Hands over what arrives until `done`.
fn until(d: &mut Desk, p: &mut dyn Page, done: impl Fn(&dyn Page) -> bool) { assert!(d.until(p, 10_000, done), "never"); }

fn speakers(d: &mut Desk, source: &Sounds) -> Box<dyn Page> {
    let list = source.list().unwrap();
    assert_eq!(list.iter().map(|d| (&*d.kind, &*d.name, d.quiet)).collect::<Vec<_>>(), [("speaker", "Example USB Audio", false), ("headset", "Example Headset", true)]);
    let mut p = d.with(false, |cx| source.open(&list[0], cx));
    until(d, &mut *p, |p| !p.items("sound").is_empty() && p.status().is_some() && item(p, "sound", "volume").is_some());
    p
}
/// What is marked as playing on the comparing tab: the note names the levels then.
fn plays(p: &dyn Page) -> bool { item(p, "compare", "listen").is_some_and(|i| i.note.starts_with("Equally loud")) }

#[test]
fn a_comparison_ends_when_the_page_closes_or_the_sound_changes() {
    let (apo, sound) = sound("compare", OURS);
    let (mut d, source) = (desk("compare-desk"), Sounds::new(sound));
    let mut p = speakers(&mut d, &source);
    let file = || std::fs::read_to_string(apo.join("desktopus.txt")).unwrap_or_default();
    d.event(&mut *p, "listen", pick("a"));
    until(&mut d, &mut *p, plays);
    d.event(&mut *p, "bass", Event::Slide(4.0));
    assert!(!plays(&*p));
    until(&mut d, &mut *p, |p| !p.unsaved());
    assert!(file().contains("Fc 100 Hz Gain 4 dB"), "{}", file());
    // Saving a moment before comparing has to come first. Side B is no equalizer.
    d.event(&mut *p, "bass", Event::Slide(5.0));
    d.event(&mut *p, "listen", pick("b"));
    until(&mut d, &mut *p, plays);
    assert!(!file().contains("Filter 1"), "{}", file());
    d.with(false, |cx| p.leave(cx));
    wait(|| !p.unsaved());
    assert!(file().contains("Fc 100 Hz Gain 5 dB"), "{}", file());
    // Without a word it ends as well.
    let mut p = speakers(&mut d, &source);
    d.event(&mut *p, "listen", pick("b"));
    until(&mut d, &mut *p, plays);
    drop(p);
    source.settle();
    assert!(file().contains("Fc 100 Hz Gain 5 dB"));
    assert_eq!(toasts(&d), [""; 0]);
}

#[test]
fn bands_are_edited_and_presets_kept() {
    let (_, sound) = sound("bands", OURS);
    let (mut d, source) = (desk("bands-desk"), Sounds::new(sound));
    let mut p = speakers(&mut d, &source);
    assert_eq!(labels(&*p, "equalizer", "do"), ["Add band"]);
    d.event(&mut *p, "do", pick("more"));
    d.event(&mut *p, "curve", Event::Own("edit".into(), vec![0.0, 440.4, 2.0999]));
    assert_eq!(p.tabs()[0].reset.as_ref().map(|r| r.disabled), Some(false));
    d.event(&mut *p, "exact", Event::Own("gain=99".into(), vec![]));
    d.event(&mut *p, "exact", Event::Own("q=".into(), vec![]));
    d.event(&mut *p, "save", Event::Submit("Mine".into()));
    until(&mut d, &mut *p, |p| labels(p, "presets", "out").len() == 2 && !p.unsaved());
    let kept = |n: usize| source.list().map(|_| ()).and_then(|_| { let s = desktopus_core::sound::Sound::new(None, &std::env::temp_dir().join(format!("pages-media-{}-bands/home", std::process::id()))).state()?; Ok(s.settings.presets[n].clone()) }).unwrap();
    assert_eq!((kept(0).name.as_str(), kept(0).bands[0].freq, kept(0).bands[0].gain, kept(0).bands[0].q), ("Mine", 440.0, 30.0, 1.0));
    // A file under a name that is taken gets a number.
    d.event(&mut *p, "file", Event::File("Mine ParametricEQ.txt".into(), b"Preamp: -2 dB\nFilter 1: ON PK Fc 800 Hz Gain 2 dB Q 1\nGraphicEQ: 20 1; 30 2".to_vec()));
    until(&mut d, &mut *p, |p| item(p, "presets", "skipped").is_some());
    assert_eq!(kept(1).name, "Mine 2");
    d.event(&mut *p, "copy", pick("copy"));
    until(&mut d, &mut *p, |p| labels(p, "presets", "out").last().is_some_and(|l| l == "Delete Mine 3"));
    d.event(&mut *p, "out", pick("delete"));
    until(&mut d, &mut *p, |p| labels(p, "presets", "out").len() == 1 && !p.unsaved());
    assert_eq!(toasts(&d), ["Preset saved.", "Imported Mine 2.", "Imported Mine 3.", "Preset deleted. The sound stays until you choose another one."]);
}

#[test]
fn the_blind_test_finds_the_sound_the_ears_prefer() {
    let (apo, sound) = sound("blind", OURS);
    let (mut d, source) = (desk("blind-desk"), Sounds::new(sound));
    let mut p = speakers(&mut d, &source);
    d.event(&mut *p, "side-0", pick("=Warm"));
    d.event(&mut *p, "blind", pick("start"));
    assert_eq!(p.tabs().iter().map(|t| t.label.clone()).collect::<Vec<_>>(), ["Blind test"]);
    for _ in 0..10 {
        assert!(item(&*p, "compare", "prefer").unwrap().disabled);
        let mut warm = 9;
        for i in ["0", "1"] {
            d.event(&mut *p, "sounds", pick(i));
            until(&mut d, &mut *p, |p| !p.unsaved());
            if std::fs::read_to_string(apo.join("desktopus.txt")).unwrap().contains("Fc 420 Hz") { warm = i.parse().unwrap(); }
        }
        until(&mut d, &mut *p, |p| !item(p, "compare", "prefer").unwrap().disabled);
        d.event(&mut *p, "prefer", pick(&warm.to_string()));
    }
    assert_eq!(labels(&*p, "compare", "after"), ["Use Warm", "Close"]);
    d.event(&mut *p, "after", pick("use"));
    assert!(matches!(item(&*p, "equalizer", "chips").unwrap().kind, K::Segmented { value, .. } if value == "Warm"));
}

#[test]
fn the_volume_sends_few_values_and_goes_back_when_it_fails() {
    let volumes = Arc::new(Mutex::new(vec![]));
    let make = |fails| Sounds::new(desktopus_core::sound::Sound::new(Some(Box::new(Outputs { apo: None, volumes: volumes.clone(), fails })), &folder("volume")));
    let (mut d, source) = (desk("volume-desk"), make(false));
    let mut p = speakers(&mut d, &source);
    // Without Equalizer APO there is only the volume, and the way to get it.
    assert_eq!((p.tabs().len(), p.quick().len()), (1, 1));
    assert_eq!(p.notice("sound").unwrap().action.as_deref(), Some("Open its website"));
    for v in 0..=40 { d.event(&mut *p, "volume", Event::Slide(v.into())); assert_eq!(value(&*p, "sound", "volume"), f64::from(v)); }
    wait(|| !p.unsaved());
    assert_eq!(*volumes.lock().unwrap(), [40.0]);
    let source = make(true);
    let mut p = speakers(&mut d, &source);
    d.event(&mut *p, "volume", Event::Slide(5.0));
    until(&mut d, &mut *p, |p| value(p, "sound", "volume") == 62.0);
    assert_eq!(toasts(&d), ["Windows audio: no"]);
}

fn studio() -> (Arc<Computer>, Studio, Vec<Device>) {
    let c = computer();
    let s = Studio::new(c.clone());
    let list = s.list().unwrap();
    (c, s, list)
}

#[test]
fn a_microphone_page_only_reads_until_something_is_moved() {
    let (c, source, list) = studio();
    let mut d = desk("mic");
    assert_eq!(list.iter().map(|d| (&*d.kind, &*d.name, d.quiet)).collect::<Vec<_>>(), [("webcam", "Demo", false), ("mic", "Mini", false), ("webcam", "OBS Virtual Camera", true), ("mic", "Microphone", false)]);
    let mut p = d.with(true, |cx| source.open(&list[1], cx));
    until(&mut d, &mut *p, |p| p.quick().len() == 1);
    assert_eq!(c.said(), ["devices", "microphone_read"]);
    d.event(&mut *p, "level", Event::Release(60.0));
    d.event(&mut *p, "mute", Event::Toggle(true));
    until(&mut d, &mut *p, |p| !p.unsaved() && p.tabs()[0].reset.as_ref().is_some_and(|r| !r.disabled));
    assert_eq!(c.said().last().unwrap(), "microphone_set 60 true");
    // The gate must close below the point where it opens.
    d.event(&mut *p, "gate", Event::Toggle(true));
    d.event(&mut *p, "gate.close_threshold", Event::Slide(-10.0));
    assert_eq!(value(&*p, "effects", "gate.close_threshold"), value(&*p, "effects", "gate.open_threshold"));
    d.event(&mut *p, "gate.close_threshold", Event::Release(-10.0));
    assert_eq!(d.services.memory.get("effects:microphone:1")["gate"]["close_threshold"], -45.0);
}

#[test]
fn the_microphone_is_on_only_while_it_is_tested() {
    let (c, source, list) = studio();
    let mut d = desk("mic-test");
    let mut p = d.with(false, |cx| source.open(&list[1], cx));
    // The meter only asks the system, one question at a time.
    d.event(&mut *p, "meter", Event::Own("tick".into(), vec![]));
    d.event(&mut *p, "meter", Event::Own("tick".into(), vec![]));
    wait(|| c.said().iter().any(|c| c == "microphone_peak"));
    assert_eq!(c.said().iter().filter(|c| *c == "microphone_peak").count(), 1);
    assert!(!c.microphone_on.load(SeqCst));
    d.event(&mut *p, "test", pick("start"));
    until(&mut d, &mut *p, |p| labels(p, "input", "test") == ["Stop the microphone"]);
    d.event(&mut *p, "listen", Event::Toggle(true));
    wait(|| c.listening.load(SeqCst));
    d.event(&mut *p, "test", pick("stop"));
    wait(|| !c.microphone_on.load(SeqCst));
    // Pulling the plug, minimising and closing the window end it too.
    for how in 0..4 {
        d.event(&mut *p, "test", pick("start"));
        until(&mut d, &mut *p, |p| labels(p, "input", "test") == ["Stop the microphone"]);
        assert!(c.microphone_on.load(SeqCst));
        match how { 0 => c.unplugged.store(true, SeqCst), 1 => d.with(false, |cx| p.hidden(cx)), 2 => source.settle(), _ => d.with(false, |cx| p.leave(cx)) }
        wait(|| !c.microphone_on.load(SeqCst));
        c.unplugged.store(false, SeqCst);
        until(&mut d, &mut *p, |p| labels(p, "input", "test") == ["Test my microphone"]);
    }
}

#[test]
fn the_camera_is_on_only_while_its_picture_is_wanted() {
    let (c, source, list) = studio();
    let mut d = desk("camera");
    let mut p = d.with(false, |cx| source.open(&list[0], cx));
    until(&mut d, &mut *p, |p| item(p, "camera", "own:gain").is_some());
    assert!(!c.camera_on.load(SeqCst) && p.scene().on == Some(false));
    let on = |p: &dyn Page| labels(p, "look", "camera")[0] == "Stop the camera";
    // Off again before it even ran.
    d.event(&mut *p, "camera", pick("start"));
    d.with(false, |cx| p.hidden(cx));
    for how in 0..5 {
        d.event(&mut *p, "camera", pick("start"));
        assert_eq!(labels(&*p, "look", "camera")[0], "Show my camera");
        until(&mut d, &mut *p, on);
        assert_eq!(p.scene().on, Some(true));
        d.event(&mut *p, "contrast", Event::Slide(0.5));
        // Nobody takes the pictures for a while: the camera goes on, but only one waits.
        let before = c.pictures.load(SeqCst);
        wait(|| c.pictures.load(SeqCst) > before + 3);
        match how { 0 => d.event(&mut *p, "camera", pick("stop")), 1 => d.with(false, |cx| p.hidden(cx)), 2 => c.unplugged.store(true, SeqCst), 3 => source.settle(), _ => d.with(false, |cx| p.leave(cx)) }
        wait(|| !c.camera_on.load(SeqCst));
        c.unplugged.store(false, SeqCst);
        until(&mut d, &mut *p, |p| !on(p));
    }
    d.event(&mut *p, "camera", pick("start"));
    until(&mut d, &mut *p, on);
    drop(p);
    wait(|| !c.camera_on.load(SeqCst));
    c.busy.store(true, SeqCst);
    let mut p = d.with(false, |cx| source.open(&list[0], cx));
    d.event(&mut *p, "camera", pick("start"));
    let start = Instant::now();
    while toasts(&d).is_empty() { assert!(start.elapsed().as_secs() < 5); d.until(&mut *p, 50, |_| false); }
    assert_eq!(toasts(&d), ["The camera is busy. Close it in other programs, such as OBS, and try again."]);
    assert_eq!(labels(&*p, "look", "camera")[0], "Show my camera");
}

#[test]
fn a_camera_setting_needs_a_yes_and_is_sent_when_let_go() {
    let (c, source, list) = studio();
    let mut d = desk("camera-set");
    let mut p = d.with(false, |cx| source.open(&list[0], cx));
    until(&mut d, &mut *p, |p| item(p, "camera", "own:gain").is_some());
    assert!(item(&*p, "camera", "own:gain").unwrap().disabled && p.notice("look").is_none() && p.notice("camera").is_some());
    d.event(&mut *p, "own:gain", Event::Release(9.0));
    d.with(false, |cx| p.agree("camera", cx));
    assert!(p.notice("camera").is_none() && !item(&*p, "camera", "own:gain").unwrap().disabled);
    assert!(item(&*p, "camera", "own:white_balance").is_none(), "the camera chooses it");
    d.event(&mut *p, "own:gain", Event::Slide(9.0));
    d.event(&mut *p, "own:gain", Event::Release(10.0));
    d.event(&mut *p, "auto:white_balance", Event::Toggle(false));
    until(&mut d, &mut *p, |p| !p.unsaved() && value(p, "camera", "own:gain") == 10.0 && item(p, "camera", "own:white_balance").is_some());
    assert_eq!(c.said()[1..].iter().filter(|c| c.starts_with("camera_set")).collect::<Vec<_>>(), ["camera_set gain 10 false", "camera_set white_balance 5000 false"]);
    // The sliders of the look with the same names are other ones.
    d.event(&mut *p, "brightness", Event::Slide(0.1));
    assert_eq!((value(&*p, "color", "brightness"), value(&*p, "camera", "own:brightness")), (0.1, 50.0));
}

#[test]
fn a_look_goes_to_obs_and_the_password_nowhere() {
    let (c, source, list) = studio();
    let mut d = desk("obs");
    let mut p = d.with(false, |cx| source.open(&list[0], cx));
    d.event(&mut *p, "looks", pick("cinema"));
    d.event(&mut *p, "sharpness", Event::Slide(0.2));
    d.event(&mut *p, "sharpness", Event::Release(0.2));
    for password in ["no", "secret"] {
        for part in [format!("password={password}"), "port=4 455x".into()] { d.event(&mut *p, "login", Event::Own(part, vec![])); }
        d.event(&mut *p, "login", Event::Submit(String::new()));
        until(&mut d, &mut *p, |p| !p.unsaved());
    }
    assert_eq!(c.said().iter().filter(|c| c.starts_with("obs_connect")).count(), 2);
    assert_eq!((d.services.memory.get("obs-port").as_u64(), &*d.services.memory.get("look:camera:1")["id"].to_string()), (Some(4455), "\"cinema\""));
    assert!(item(&*p, "obs", "apply").is_none(), "two sources, so the user has to choose");
    d.event(&mut *p, "source", pick("Webcam"));
    until(&mut d, &mut *p, |p| !p.unsaved());
    assert_eq!(item(&*p, "obs", "source").unwrap().note, "It has 1 other filter, which Desktopus leaves alone.");
    d.event(&mut *p, "apply", pick("apply"));
    until(&mut d, &mut *p, |p| !p.unsaved());
    assert!(c.said().contains(&"obs_apply Webcam cinema 35938".into()), "{:?}", c.said());
    // Another look, and back to what OBS has.
    d.with(false, |cx| { p.reset("look", cx); p.reset("color", cx); });
    assert_eq!(value(&*p, "color", "sharpness"), 0.0);
    d.event(&mut *p, "change", pick("use"));
    assert_eq!(value(&*p, "color", "sharpness"), 0.2);
    d.event(&mut *p, "virtual", Event::Toggle(true));
    until(&mut d, &mut *p, |p| !p.unsaved());
    // OBS closes: the form comes back.
    *c.obs.lock().unwrap() = None;
    d.event(&mut *p, "apply", pick("apply"));
    until(&mut d, &mut *p, |p| item(p, "obs", "login").is_some() && !p.unsaved());
    assert_eq!(toasts(&d), ["OBS did not accept the password", "OBS has it. Every setting was checked.", "The virtual camera is on.", "The connection to OBS was lost"]);
}

#[test]
fn an_own_look_stays_until_the_program_ends() {
    let (_, source, list) = studio();
    let mut d = desk("cube");
    let mut p = d.with(false, |cx| source.open(&list[0], cx));
    let cube = format!("LUT_3D_SIZE 2\n{}", "1 0 0\n".repeat(8));
    d.event(&mut *p, "file", Event::File("My Red.CUBE".into(), cube.into_bytes()));
    let red = |p: &dyn Page| matches!(item(p, "look", "looks").unwrap().kind, K::Looks { value, .. } if value == "own-my-red");
    until(&mut d, &mut *p, red);
    d.event(&mut *p, "file", Event::File("bad.cube".into(), b"LUT_1D_SIZE 2".to_vec()));
    drop(p);
    assert!(red(&*d.with(false, |cx| source.open(&list[0], cx))));
    // Another start of the program does not know it any more.
    let (_, other, _) = studio();
    assert!(!red(&*d.with(false, |cx| other.open(&list[0], cx))));
}

// ---- pictures to look at ----

fn macbook() -> (Arc<Computer>, Studio, Vec<Device>) {
    let computer = computer();
    *computer.light.lock().unwrap() = Some(desktopus_core::studio::keyboard::Glow { percent: 28, auto: true, rest: 0 });
    let source = Studio::new(computer.clone());
    let list = source.list().unwrap();
    (computer, source, list)
}
#[test]
fn a_macbook_is_one_device_with_all_that_is_built_in() {
    let (computer, source, list) = macbook();
    assert_eq!(list.iter().map(|d| (&*d.kind, &*d.name, &*d.connection, d.quiet)).collect::<Vec<_>>(), [("laptop", "MacBook Pro", "14-inch", false), ("webcam", "A phone", "Camera", true)]);
    assert_eq!(list[0].model3d.as_deref(), Some("macbook-pro-14"));
    let mut d = desk("macbook");
    let mut p = d.with(false, |cx| source.open(&list[0], cx));
    assert_eq!(p.tabs().iter().map(|t| t.id).collect::<Vec<_>>(), ["keyboard", "camera", "microphone"]);
    until(&mut d, &mut *p, |p| item(p, "keyboard", "light").is_some() && item(p, "microphone", "microphone:level").is_some());
    // Every name is there once on its tab, and nothing leads to a tab that is not there.
    for t in p.tabs() {
        let mut ids = vec![];
        fn all(items: &[kit::Item], ids: &mut Vec<String>) { for i in items { ids.push(i.id.clone()); if let K::Select { items, .. } | K::Fold { items, .. } | K::Switch { items, .. } = &i.kind { all(items, ids); } } }
        all(&p.items(t.id), &mut ids);
        let n = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), n, "{}", t.id);
        assert!(!ids.iter().any(|i| i.ends_with(":go")));
    }
    // Nothing was changed or turned on by looking.
    assert!(!computer.said().iter().any(|c| c.contains("_set")) && !computer.camera_on.load(SeqCst) && !computer.microphone_on.load(SeqCst));
    // The meter does not promise what macOS cannot give.
    d.event(&mut *p, "microphone:meter", pick(""));
    assert_eq!(item(&*p, "microphone", "microphone:meter").unwrap().note, "The microphone is off.");
    assert!(!computer.said().contains(&"microphone_peak".into()));
}
#[test]
fn the_keyboard_light_needs_a_yes_and_goes_back() {
    let (computer, source, list) = macbook();
    let mut d = desk("macbook-light");
    let mut p = d.with(false, |cx| source.open(&list[0], cx));
    until(&mut d, &mut *p, |p| p.notice("keyboard").is_some());
    assert!(p.notice("camera").is_none() && p.quick().iter().all(|i| i.id != "steps"));
    d.event(&mut *p, "light", Event::Release(60.0));
    assert!(!p.unsaved() && item(&*p, "keyboard", "light").unwrap().disabled);
    d.with(false, |cx| p.agree("keyboard", cx));
    assert!(p.notice("keyboard").is_none());
    d.event(&mut *p, "light", Event::Release(60.0));
    d.event(&mut *p, "rest", pick("30"));
    d.event(&mut *p, "auto", Event::Toggle(false));
    until(&mut d, &mut *p, |p| !p.unsaved() && !p.tabs()[0].reset.as_ref().unwrap().disabled);
    let mut said: Vec<String> = computer.said().into_iter().filter(|c| c.starts_with("light_")).collect();
    said.sort();
    assert_eq!(said, ["light_set Auto(false)", "light_set Percent(60)", "light_set Rest(30)"]);
    assert_eq!((value(&*p, "keyboard", "light"), p.scene().level), (60.0, Some(60.0)));
    d.event(&mut *p, "steps", pick("25"));
    until(&mut d, &mut *p, |p| !p.unsaved());
    assert_eq!(computer.light.lock().unwrap().unwrap().percent, 25);
    d.with(false, |cx| p.reset("keyboard", cx));
    until(&mut d, &mut *p, |p| !p.unsaved());
    assert!(computer.said().contains(&"light_restore".into()));
}
#[test]
fn the_pages_inside_a_macbook_get_their_own_mail() {
    let (computer, source, list) = macbook();
    let mut d = desk("macbook-inside");
    let mut p = d.with(false, |cx| source.open(&list[0], cx));
    until(&mut d, &mut *p, |p| item(p, "microphone", "microphone:mute").is_some());
    d.event(&mut *p, "microphone:mute", Event::Toggle(true));
    wait(|| computer.said().contains(&"microphone_set 70 true".into()));
    assert_eq!(p.scene().on, Some(false));
    d.event(&mut *p, "camera:camera", pick("start"));
    until(&mut d, &mut *p, |p| p.scene().on == Some(true));
    d.event(&mut *p, "microphone:test", pick("start"));
    until(&mut d, &mut *p, |p| labels(p, "microphone", "microphone:test") == ["Stop the microphone"]);
    d.with(false, |cx| p.hidden(cx));
    wait(|| !computer.camera_on.load(SeqCst) && !computer.microphone_on.load(SeqCst));
    // A look is chosen and goes again.
    d.event(&mut *p, "camera:looks", pick("noir"));
    assert_eq!(p.tabs()[1].reset.as_ref().map(|r| r.disabled), Some(false));
    d.with(false, |cx| p.reset("camera", cx));
    assert_eq!(p.tabs()[1].reset.as_ref().map(|r| r.disabled), Some(true));
    // In the tray there is nothing of the camera.
    let mut p = d.with(true, |cx| source.open(&list[0], cx));
    until(&mut d, &mut *p, |p| p.quick().iter().any(|i| i.id == "microphone:mute"));
    assert_eq!(p.tabs().len(), 2);
}

fn draw(p: &dyn Page, tab: &str, name: &str, high: f32) {
    for (dark, end, color) in [(false, "light", "#57AEB8"), (true, "dark", "#A48BDB")] {
        kit::preview::save(std::path::Path::new(&format!("D:/Project/desktopus-work/shots/pages-media/{name}-{end}.png")), kit::preview::panel(p, tab, &Default::default(), color, dark, high));
    }
}
#[test]
fn every_tab_is_drawn() {
    if !std::path::Path::new("D:/Project/desktopus-work").exists() { return; }
    let (_, sound) = sound("draw", OURS);
    let (mut d, source) = (desk("draw-desk"), Sounds::new(sound));
    let mut p = speakers(&mut d, &source);
    d.event(&mut *p, "chips", pick("Movie"));
    d.event(&mut *p, "curve", Event::Own("pick".into(), vec![2.0]));
    d.event(&mut *p, "save", Event::Submit("My desk".into()));
    until(&mut d, &mut *p, |p| !p.unsaved() && labels(p, "presets", "out").len() == 2);
    draw(&*p, "equalizer", "equalizer", 1000.0);
    draw(&*p, "presets", "presets", 1050.0);
    d.event(&mut *p, "listen", pick("a"));
    until(&mut d, &mut *p, plays);
    draw(&*p, "compare", "compare", 640.0);
    draw(&*p, "sound", "sound", 420.0);
    d.event(&mut *p, "blind", pick("start"));
    draw(&*p, "compare", "blind", 640.0);
    for _ in 0..10 {
        for i in ["0", "1"] { d.event(&mut *p, "sounds", pick(i)); until(&mut d, &mut *p, |p| !p.unsaved()); }
        until(&mut d, &mut *p, |p| !item(p, "compare", "prefer").unwrap().disabled);
        d.event(&mut *p, "prefer", pick("0"));
    }
    draw(&*p, "compare", "result", 420.0);

    let (_, source, list) = studio();
    let mut p = d.with(false, |cx| source.open(&list[0], cx));
    d.event(&mut *p, "looks", pick("cinema"));
    d.until(&mut *p, 1500, |_| false);
    draw(&*p, "look", "look", 1250.0);
    draw(&*p, "color", "color", 900.0);
    draw(&*p, "camera", "camera", 950.0);
    draw(&*p, "obs", "obs-login", 420.0);
    d.event(&mut *p, "login", Event::Submit(String::new()));
    until(&mut d, &mut *p, |p| !p.unsaved());
    d.event(&mut *p, "source", pick("Webcam"));
    until(&mut d, &mut *p, |p| !p.unsaved());
    draw(&*p, "obs", "obs", 640.0);
    let mut p = d.with(false, |cx| source.open(&list[1], cx));
    d.event(&mut *p, "test", pick("start"));
    until(&mut d, &mut *p, |p| labels(p, "input", "test") == ["Stop the microphone"] && item(p, "input", "level").is_some());
    d.until(&mut *p, 100, |_| false);
    d.event(&mut *p, "meter", Event::Own("tick".into(), vec![]));
    d.event(&mut *p, "presets", pick("podcast"));
    draw(&*p, "input", "input", 560.0);
    draw(&*p, "effects", "effects", 1500.0);
}

// ---- on a real computer, only by hand ----

/// Reads what is built into this MacBook, changes nothing and draws its tabs into the folder `SHOTS`.
#[test]
#[ignore = "needs a MacBook: SHOTS=<folder> cargo test -p pages-media --test pages real_macbook -- --ignored --nocapture"]
fn real_macbook() {
    let source = Studio::system();
    let list = source.list().unwrap();
    let mac = list.iter().find(|d| d.kind == "laptop").expect("no MacBook");
    let mut d = desk("real-macbook");
    let mut p = d.with(false, |cx| source.open(mac, cx));
    until(&mut d, &mut *p, |p| item(p, "keyboard", "light").is_some() && item(p, "microphone", "microphone:level").is_some());
    d.until(&mut *p, 800, |_| false);
    println!("{}, {}: light {}%, input {}%", mac.name, mac.connection, value(&*p, "keyboard", "light"), value(&*p, "microphone", "microphone:level"));
    let Ok(folder) = std::env::var("SHOTS") else { return };
    for t in p.tabs() { kit::preview::save(&std::path::Path::new(&folder).join(format!("macbook-{}.png", t.id)), kit::preview::panel(&*p, t.id, &Default::default(), "#A48BDB", true, if t.id == "camera" { 1250.0 } else { 640.0 })); }
}

/// Turns the first camera on for three seconds. Its light has to go on, and off again at the end.
#[test]
#[ignore = "turns the real camera on: cargo test -p pages-media --test pages real_camera -- --ignored --nocapture"]
fn real_camera() {
    use pages_media::live::{Real, System};
    let real = Real::new();
    let key = real.devices().unwrap().into_iter().find(|d| d.kind == desktopus_core::studio::Kind::Camera).expect("a camera").key;
    let mut camera = real.open_camera(&key).unwrap();
    let (start, mut count, mut light) = (Instant::now(), 0, 0);
    while start.elapsed() < Duration::from_secs(3) { if let Some(p) = camera.next().unwrap() { count += 1; light = p.0[p.0.len() / 2] & 255; } }
    drop(camera);
    println!("{count} pictures in 3 seconds, blue in the middle of the last one: {light}");
    assert!((15..=100).contains(&count));
}
/// Turns the first microphone on for five seconds and prints how loud it is. Speak into it. Nothing is played.
#[test]
#[ignore = "turns the real microphone on: cargo test -p pages-media --test pages real_microphone -- --ignored --nocapture"]
fn real_microphone() {
    use pages_media::live::{Real, System};
    let real = Real::new();
    let key = real.devices().unwrap().into_iter().find(|d| d.kind == desktopus_core::studio::Kind::Microphone).expect("a microphone").key;
    let ear = real.open_microphone(&key).unwrap();
    let mut most = 0f32;
    for _ in 0..50 { std::thread::sleep(Duration::from_millis(100)); let p = ear.peak(); most = most.max(p); println!("{p:.3}"); }
    assert!(!ear.gone() && most > 0.0);
}
/// Plays the microphone in the speakers for five seconds. Put on headphones first.
#[test]
#[ignore = "plays sound: cargo test -p pages-media --test pages real_listening -- --ignored --nocapture"]
fn real_listening() {
    use pages_media::live::{Real, System};
    let real = Real::new();
    let key = real.devices().unwrap().into_iter().find(|d| d.kind == desktopus_core::studio::Kind::Microphone).expect("a microphone").key;
    let mut ear = real.open_microphone(&key).unwrap();
    ear.listen(true).unwrap();
    std::thread::sleep(Duration::from_secs(5));
    ear.listen(false).unwrap();
}
