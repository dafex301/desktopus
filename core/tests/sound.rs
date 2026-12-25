//! The equalizer against a made-up copy of Equalizer APO's config folder.
use desktopus_core::sound::{preset, Active, Attached, Output, Sound, System, Tuning};
use desktopus_core::Result;
use std::fs;
use std::path::{Path, PathBuf};

const SPEAKERS: &str = "{0.0.0.00000000}.{11111111-2222-3333-4444-555555555555}";
const PHONES: &str = "{0.0.0.00000000}.{aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee}";

struct Fake(PathBuf);
impl System for Fake {
    fn config_folder(&self) -> Option<PathBuf> {
        self.0.is_dir().then(|| self.0.clone())
    }
    fn outputs(&self) -> Result<Vec<Output>> {
        let make = |id: &str, name: &str, default| Output { id: id.into(), name: name.into(), default, attached: Attached::Yes, volume: Some(50.0), muted: false };
        Ok(vec![make(SPEAKERS, "Speakers", true), make(PHONES, "Headphones", false)])
    }
    fn set_volume(&self, _: &str, _: f32) -> Result<()> {
        Ok(())
    }
    fn set_muted(&self, _: &str, _: bool) -> Result<()> {
        Ok(())
    }
}

/// A fresh APO folder and Desktopus folder. `config` is what config.txt holds.
fn setup(name: &str, config: &str) -> (PathBuf, Sound) {
    let root = std::env::temp_dir().join(format!("desktopus-sound-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let apo = root.join("apo");
    fs::create_dir_all(&apo).unwrap();
    fs::write(apo.join("config.txt"), config).unwrap();
    fs::write(apo.join("peace.txt"), "Preamp: -3 dB\r\n").unwrap();
    fs::write(apo.join("Mine.peace"), "[General]\r\nPreAmp=-2\r\n[Frequencies]\r\nFrequency1=100\r\n[Qualities]\r\nQuality1=1\r\n[Gains]\r\nGain1=2\r\n").unwrap();
    let sound = Sound::new(Some(Box::new(Fake(apo.clone()))), &root.join("home"));
    (apo, sound)
}

fn text(apo: &Path, file: &str) -> String {
    fs::read_to_string(apo.join(file)).unwrap()
}

fn tuning(name: &str) -> Tuning {
    Tuning { on: true, preset: preset::built_in().into_iter().find(|p| p.name == name).unwrap() }
}

#[test]
fn nothing_is_written_before_the_user_agrees() {
    let (apo, sound) = setup("agree", "Include: peace.txt\r\n");
    sound.save(SPEAKERS, tuning("Warm")).unwrap();
    sound.compare(SPEAKERS, None, None, true).unwrap();
    sound.settle().unwrap();
    assert!(!apo.join("desktopus.txt").exists());
    assert_eq!(text(&apo, "config.txt"), "Include: peace.txt\r\n");
    let state = sound.state().unwrap();
    assert_eq!((state.active, state.has_peace, state.can_undo), (Active::Peace, true, false));
    assert_eq!(state.peace_presets, ["Mine"]);
    assert_eq!(sound.import_peace("Mine").unwrap().preset.bands.len(), 1);
    assert!(sound.import_peace("../Mine").is_err());
}

#[test]
fn switching_and_undo() {
    let original = "Include: peace.txt\r\n";
    let (apo, sound) = setup("switch", original);
    sound.save(SPEAKERS, tuning("Bass lift")).unwrap();
    sound.switch(false).unwrap();
    assert_eq!(text(&apo, "config.txt"), "Include: desktopus.txt\r\n# Include: peace.txt\r\n");
    assert_eq!(sound.state().unwrap().active, Active::Desktopus);
    let ours = text(&apo, "desktopus.txt");
    assert!(ours.contains("Device: {11111111-2222-3333-4444-555555555555}\r\nChannel: all\r\nPreamp: -"), "{ours}");
    assert!(ours.ends_with("Device: all\r\nChannel: all\r\n"));

    sound.switch(true).unwrap();
    assert_eq!(sound.state().unwrap().active, Active::Peace);
    sound.switch(false).unwrap();
    assert!(sound.undo().unwrap());
    assert_eq!(text(&apo, "config.txt"), original);
    assert!(!apo.join("desktopus.txt").exists());
    assert_eq!(text(&apo, "peace.txt"), "Preamp: -3 dB\r\n");
    assert!(sound.undo().is_err());
}

/// What the app wrote before it was renamed, moved along with its data folder.
#[test]
fn a_config_from_the_old_name_is_taken_over() {
    let original = "Include: peace.txt\r\n";
    let old = "Include: setel.txt\r\n# Include: peace.txt\r\n";
    for (name, now, exact) in [("same", old.to_string(), true), ("edited", format!("{old}Preamp: -1 dB\r\n"), false)] {
        let before = |step: &str| {
            let (apo, sound) = setup(&format!("old-{name}-{step}"), &now);
            let home = apo.with_file_name("home");
            fs::create_dir_all(home.join("backups")).unwrap();
            fs::write(home.join("sound.json"), "{\"backup\":\"first.txt\"}").unwrap();
            fs::write(home.join("backups/first.txt"), original).unwrap();
            fs::write(home.join("backups/equalizer-apo-config-now.txt"), old).unwrap();
            fs::write(apo.join("setel.txt"), "").unwrap();
            (apo, sound)
        };
        let undone = |apo: &Path, sound: &Sound| {
            assert_eq!(sound.undo().unwrap(), exact);
            assert_eq!(text(apo, "config.txt"), if exact { original.into() } else { format!("{original}Preamp: -1 dB\r\n") });
            assert!(!apo.join("setel.txt").exists() && !apo.join("desktopus.txt").exists());
        };

        let (apo, sound) = before("only-undo");
        assert_eq!(sound.state().unwrap().active, Active::Desktopus);
        assert_eq!(text(&apo, "config.txt"), now, "looking changes nothing");
        undone(&apo, &sound);

        let (apo, sound) = before("save");
        sound.save(SPEAKERS, tuning("Warm")).unwrap();
        assert_eq!(text(&apo, "config.txt"), now.replace("setel", "desktopus"));
        assert!(text(&apo, "desktopus.txt").contains("{11111111-") && !apo.join("setel.txt").exists());
        undone(&apo, &sound);
    }
    // Switching replaces the line as well.
    let (apo, sound) = setup("old-switch", old);
    sound.switch(true).unwrap();
    assert_eq!(text(&apo, "config.txt"), "# Include: desktopus.txt\r\nInclude: peace.txt\r\n");
    assert!(sound.undo().unwrap());
    assert_eq!(text(&apo, "config.txt"), old);
}

#[test]
fn undo_keeps_what_another_program_added() {
    let (apo, sound) = setup("other", "Include: peace.txt\r\n");
    sound.switch(false).unwrap();
    fs::write(apo.join("config.txt"), text(&apo, "config.txt") + "Preamp: -1 dB\r\n").unwrap();
    assert!(sound.state().unwrap().has_more);
    assert!(!sound.undo().unwrap());
    assert_eq!(text(&apo, "config.txt"), "Include: peace.txt\r\nPreamp: -1 dB\r\n");
}

#[test]
fn two_equalizers_at_once_are_noticed() {
    let (_, sound) = setup("both", "Include: peace.txt\r\nInclude: desktopus.txt\r\n");
    assert_eq!(sound.state().unwrap().active, Active::Both);
    sound.switch(false).unwrap();
    assert_eq!(sound.state().unwrap().active, Active::Desktopus);
}

#[test]
fn comparing_matches_the_level_and_leaves_no_trace() {
    let (apo, sound) = setup("compare", "");
    sound.save(PHONES, tuning("Warm")).unwrap();
    sound.save(SPEAKERS, tuning("Movie")).unwrap();
    sound.switch(false).unwrap();
    let before = text(&apo, "desktopus.txt");
    let bass = tuning("Bass lift").preset;
    let [a, b] = sound.compare(SPEAKERS, Some(bass.clone()), None, false).unwrap();
    // The boost needs room, so the plain sound comes down to its loudness.
    assert!(a <= bass.level() + 1e-9 && b < 0.0 && b > a, "{a} {b}");
    let first = text(&apo, "desktopus.txt");
    assert!(first.contains("{aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee}") && first.contains("LSC Fc 90 Hz") && !first.contains("LSC Fc 70 Hz"));
    sound.compare(SPEAKERS, Some(bass), None, true).unwrap();
    assert!(!text(&apo, "desktopus.txt").contains("LSC Fc 90 Hz"));
    sound.settle().unwrap();
    assert_eq!(text(&apo, "desktopus.txt"), before);
}

#[test]
fn presets_and_bad_input() {
    let (_, sound) = setup("presets", "");
    let mut mine = tuning("Warm").preset;
    assert!(sound.keep_preset(mine.clone()).is_err(), "the name of a ready-made preset");
    mine.name = "Desk: evening".into();
    sound.keep_preset(mine.clone()).unwrap();
    sound.keep_preset(mine.clone()).unwrap();
    assert_eq!(sound.state().unwrap().settings.presets.len(), 1);
    let saved = sound.export(&mine).unwrap();
    assert!(saved.path.ends_with("Desk_ evening ParametricEQ.txt"));
    assert_eq!(preset::import("x", &saved.text).unwrap().preset.bands, mine.bands);
    sound.delete_preset(&mine.name).unwrap();
    assert!(sound.state().unwrap().settings.presets.is_empty());

    mine.bands[0].q = f64::NAN;
    assert!(sound.save(SPEAKERS, Tuning { on: true, preset: mine }).is_err());
    assert!(sound.save("all\r\nPreamp: 20 dB", tuning("Flat")).is_err());
    assert!(sound.set_volume(SPEAKERS, 101.0).is_err());
}

#[test]
fn without_equalizer_apo() {
    let (apo, sound) = setup("missing", "");
    fs::remove_dir_all(&apo).unwrap();
    let state = sound.state().unwrap();
    assert!(state.supported && state.folder.is_none());
    assert!(sound.switch(false).is_err());
    let elsewhere = Sound::new(None, &apo);
    assert!(!elsewhere.state().unwrap().supported);
}

/// Against a copy of a real config folder:
/// DESKTOPUS_APO_COPY=<folder> cargo test -p desktopus-core --test sound -- --ignored
#[test]
#[ignore]
fn a_copy_of_a_real_folder() {
    let apo = PathBuf::from(std::env::var("DESKTOPUS_APO_COPY").expect("DESKTOPUS_APO_COPY names the copy"));
    let snapshot = || -> Vec<(PathBuf, Vec<u8>)> {
        let mut all: Vec<_> = fs::read_dir(&apo).unwrap().flatten().map(|e| e.path()).filter(|p| p.is_file()).map(|p| (p.clone(), fs::read(&p).unwrap())).collect();
        all.sort();
        all
    };
    let home = std::env::temp_dir().join(format!("desktopus-sound-real-{}", std::process::id()));
    let sound = Sound::new(Some(Box::new(Fake(apo.clone()))), &home);
    let before = snapshot();
    for name in sound.state().unwrap().peace_presets {
        let got = sound.import_peace(&name).unwrap();
        println!("{name}: {} bands, level {}, skipped {:?}", got.preset.bands.len(), got.preset.level(), got.skipped);
    }
    sound.save(SPEAKERS, tuning("Warm")).unwrap();
    sound.switch(false).unwrap();
    println!("{}\n{}", text(&apo, "config.txt"), text(&apo, "desktopus.txt"));
    sound.switch(true).unwrap();
    sound.switch(false).unwrap();
    assert!(sound.undo().unwrap());
    assert!(snapshot() == before, "every file is as it was");
}
