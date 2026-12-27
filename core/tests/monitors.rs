//! Runs the monitor settings against simulated monitors. The capabilities text
//! and the values come from a real AOC 24G4.
use desktopus_core::monitor::{protocol, Fault, Feature, Feature::*, Info, Monitors, Screen, Screens, State, Values};
use desktopus_core::{store::Store, Result};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const AOC: &str = "(prot(monitor)type(LCD)model(24G4)cmds(01 02 03 07 0C E3 F3)vcp(02 04 05 08 0C 10 12 14(01 05 06 08 0B) 16 18 1A 52 60(0F 11 ) 62 86(01 02 05 0B 0C 0D 0E 0F 10 11) 8D AC AE B2 B6 C6 C8 CA CC(01 02 03 04 05 06 07 09 0A 0B 0D 0E 12 14 16 1E) D6(01 04 05) DC(00 0B 0C 0D 0E 0F 10) DF ED FF)mswhql(1)asset_eep(40)mccs_ver(2.2))";

struct Sim {
    info: Info,
    list: Option<&'static str>,
    values: BTreeMap<Feature, (u16, u16)>,
    /// Settings the picture mode holds in place.
    held: Vec<Feature>,
    /// The system says yes and does nothing.
    stuck: bool,
    /// This many answers get lost before one arrives.
    drops: u32,
    silent: bool,
    asked_for_list: u32,
    writes: Vec<(Feature, u16)>,
}

type Shared = Arc<Mutex<Sim>>;
struct Desk(Vec<Shared>);
struct Wire(Shared);

impl Screens for Desk {
    fn list(&self) -> Result<Vec<Box<dyn Screen>>> {
        Ok(self.0.iter().map(|s| Box::new(Wire(s.clone())) as Box<dyn Screen>).collect())
    }
}

impl Sim {
    fn answer(&mut self) -> std::result::Result<(), Fault> {
        if self.silent || self.drops > 0 {
            self.drops = self.drops.saturating_sub(1);
            return Err(Fault::Failed("no answer".into()));
        }
        Ok(())
    }
}

impl Screen for Wire {
    fn set_hdr(&mut self, on: bool) -> Result<()> {
        let mut s = self.0.lock().unwrap();
        if !s.stuck {
            s.info.hdr = on;
        }
        Ok(())
    }
    fn info(&self) -> Info {
        self.0.lock().unwrap().info.clone()
    }
    fn capabilities(&mut self) -> std::result::Result<String, Fault> {
        let mut s = self.0.lock().unwrap();
        s.answer()?;
        s.asked_for_list += 1;
        s.list.map(Into::into).ok_or(Fault::Unsupported)
    }
    fn get(&mut self, feature: Feature) -> std::result::Result<(u16, u16), Fault> {
        let mut s = self.0.lock().unwrap();
        s.answer()?;
        s.values.get(&feature).copied().ok_or(Fault::Unsupported)
    }
    fn set(&mut self, feature: Feature, value: u16) -> std::result::Result<(), Fault> {
        let mut s = self.0.lock().unwrap();
        s.answer()?;
        s.writes.push((feature, value));
        if s.held.contains(&feature) {
            return Ok(());
        }
        s.values.get_mut(&feature).ok_or(Fault::Unsupported)?.0 = value;
        // Like many real monitors: a gain only works in the user preset.
        if Feature::GAINS.contains(&feature) {
            s.values.get_mut(&Preset).unwrap().0 = 11;
        }
        Ok(())
    }
}

fn aoc(key: &str) -> Shared {
    let values = [(Brightness, 100), (Contrast, 50), (Red, 50), (Green, 44), (Blue, 41), (Sharpness, 50), (Volume, 50)];
    let mut values: BTreeMap<_, _> = values.into_iter().map(|(f, v)| (f, (v, 100))).collect();
    values.extend([(Preset, (5, 11)), (Mute, (2, 2)), (Input, (15, 3))]);
    let info = Info { key: key.into(), name: "24G4".into(), maker: "AOC".into(), connection: "DisplayPort".into(), hdr: false, hdr_ready: true, built_in: false, in_use: true, area: None };
    Arc::new(Mutex::new(Sim { info, list: Some(AOC), values, held: vec![], stuck: false, drops: 0, silent: false, asked_for_list: 0, writes: vec![] }))
}

fn monitors(name: &str, sims: &[Shared]) -> Monitors {
    let home = std::env::temp_dir().join(format!("desktopus-test-{}-monitor-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let mut m = Monitors::new(Box::new(Desk(sims.to_vec())), &Store::new(home));
    m.pause = Duration::ZERO;
    m
}

fn value(state: &State, feature: Feature) -> u16 {
    state.setting(feature).unwrap().value
}

#[test]
fn hdr_turns_on_and_off_without_touching_the_monitor() {
    let (a, b) = (aoc("a"), aoc("b"));
    b.lock().unwrap().info.hdr_ready = false;
    let m = monitors("hdr", &[a.clone(), b.clone()]);
    assert_eq!(m.set_hdr("a", true).unwrap().iter().map(|i| i.hdr).collect::<Vec<_>>(), [true, false]);
    assert!(!m.set_hdr("a", false).unwrap()[0].hdr);
    assert!(m.set_hdr("b", true).unwrap_err().contains("no HDR"));
    assert!(m.set_hdr("c", true).is_err());
    a.lock().unwrap().stuck = true;
    assert!(m.set_hdr("a", true).unwrap_err().contains("did not turn on"));
    a.lock().unwrap().info.in_use = false;
    assert!(m.set_hdr("a", true).is_err());
    assert!(a.lock().unwrap().writes.is_empty());
}

#[test]
fn reads_what_the_monitor_lists_and_writes_nothing() {
    let sim = aoc("a");
    let m = monitors("read", &[sim.clone()]);
    let state = m.read("a").unwrap();
    assert_eq!(state.settings.len(), 10);
    assert_eq!(state.saved_at, None);
    let names: Vec<_> = state.setting(Input).unwrap().options.iter().map(|o| o.name.as_str()).collect();
    assert_eq!(names, ["DisplayPort 1", "HDMI 1"]);
    assert_eq!(state.setting(Preset).unwrap().options.len(), 5);
    m.read("a").unwrap();
    let sim = sim.lock().unwrap();
    assert!(sim.writes.is_empty());
    assert_eq!(sim.asked_for_list, 1, "the slow list is asked for once");
}

#[test]
fn understands_untidy_capabilities() {
    let caps = protocol::parse_capabilities("(vcpname(10(x)) VCP (10 12 14(050B)1618 60(11 12(01) 0F)");
    assert_eq!(caps.codes.keys().copied().collect::<Vec<_>>(), [0x10, 0x12, 0x14, 0x16, 0x18, 0x60]);
    assert_eq!((&caps.codes[&0x14][..], &caps.codes[&0x60][..]), (&[5, 11][..], &[17, 18, 15][..]));
    assert!(protocol::parse_capabilities("nothing here").codes.is_empty());
}

#[test]
fn only_harmless_codes_exist() {
    let codes: Vec<u8> = Feature::ALL.iter().map(|f| f.code()).collect();
    assert_eq!(codes, [0x14, 0x10, 0x12, 0x16, 0x18, 0x1a, 0x87, 0x62, 0x8d, 0x60]);
}

#[test]
fn saves_the_originals_once_and_restores_them() {
    let sim = aoc("a");
    let m = monitors("restore", &[sim.clone()]);
    assert_eq!(m.set("a", Brightness, 30).unwrap().value, 30);
    m.set("a", Brightness, 60).unwrap();
    m.set("a", Blue, 30).unwrap();
    assert_eq!(value(&m.read("a").unwrap(), Preset), 11, "the simulated monitor moved to its user preset");
    let done = m.restore("a").unwrap();
    assert!(done.blocked.is_empty());
    for (feature, before) in [(Brightness, 100), (Blue, 41), (Preset, 5), (Input, 15)] {
        assert_eq!(value(&done.state, feature), before);
    }
    assert!(done.state.saved_at.is_some());
}

#[test]
fn a_first_choice_the_monitor_does_not_list_can_be_put_back() {
    let sim = aoc("a");
    sim.lock().unwrap().values.insert(Preset, (2, 11));
    let m = monitors("unlisted", &[sim]);
    m.set("a", Preset, 5).unwrap();
    assert!(m.set("a", Preset, 7).is_err(), "neither listed nor the first one");
    assert_eq!(m.set("a", Preset, 2).unwrap().value, 2);
}

#[test]
fn survives_lost_answers_but_not_silence() {
    let sim = aoc("a");
    let m = monitors("lost", &[sim.clone()]);
    sim.lock().unwrap().drops = 2;
    assert!(m.read("a").is_ok());
    sim.lock().unwrap().silent = true;
    assert!(m.read("a").unwrap_err().contains("DDC/CI"));
    assert!(m.set("a", Brightness, 10).is_err());
}

#[test]
fn says_when_the_picture_mode_holds_a_setting() {
    let sim = aoc("a");
    sim.lock().unwrap().held = vec![Contrast];
    let m = monitors("held", &[sim]);
    let kept = m.set("a", Contrast, 70).unwrap();
    assert_eq!((kept.value, kept.blocked), (50, true));
    let done = m.apply("a", &Values::from([(Brightness, 40), (Contrast, 70)])).unwrap();
    assert_eq!(done.blocked, [Contrast]);
    assert_eq!(value(&done.state, Brightness), 40);
}

#[test]
fn refuses_values_that_could_hurt() {
    let sim = aoc("a");
    let m = monitors("refuse", &[sim.clone()]);
    assert!(m.set("a", Contrast, 0).is_err(), "black screen");
    assert!(m.set("a", Brightness, 101).is_err());
    assert!(m.set("a", Preset, 7).is_err(), "not in the monitor's list");
    assert!(m.set("a", Input, 17).is_err(), "needs the question first");
    m.apply("a", &Values::from([(Input, 17)])).unwrap();
    assert!(sim.lock().unwrap().writes.is_empty());
}

#[test]
fn scenes_follow_the_range_and_the_users_own_white() {
    let sim = aoc("a");
    sim.lock().unwrap().values.insert(Brightness, (200, 200));
    let m = monitors("scenes", &[sim]);
    let night = m.apply_scene("a", "Night").unwrap().state;
    assert_eq!([Brightness, Red, Green, Blue].map(|f| value(&night, f)), [30, 50, 38, 28]);
    let day = m.apply_scene("a", "Day").unwrap().state;
    assert_eq!([Brightness, Red, Green, Blue, Preset].map(|f| value(&day, f)), [160, 50, 44, 41, 5]);

    m.set("a", Brightness, 50).unwrap();
    assert!(m.save_scene("a", "night").is_err());
    assert_eq!(m.save_scene("a", " Late work ").unwrap().last().unwrap().name, "Late work");
    m.apply_scene("a", "Gaming").unwrap();
    assert_eq!(value(&m.apply_scene("a", "Late work").unwrap().state, Brightness), 50);
    assert_eq!(m.remove_scene("Late work").unwrap().len(), 5);
}

#[test]
fn scenes_work_after_the_user_changes_the_colours() {
    let sim = aoc("a");
    let m = monitors("balance", &[sim]);
    m.set("a", Blue, 60).unwrap();
    m.apply_scene("a", "Night").unwrap();
    let day = m.apply_scene("a", "Day").unwrap().state;
    assert_eq!((value(&day, Blue), value(&day, Preset)), (60, 11));
}

#[test]
fn brightness_everywhere_skips_monitors_it_cannot_reach() {
    let sims = [aoc("a"), aoc("a"), aoc("b"), aoc("c")];
    sims[1].lock().unwrap().values.insert(Brightness, (10, 50));
    sims[2].lock().unwrap().silent = true;
    sims[3].lock().unwrap().info.in_use = false;
    let m = monitors("all", &sims);
    assert!(m.read("c").unwrap_err().contains("connected, but"));
    let _ = m.read("b");
    let all = m.brightness_everywhere(50).unwrap();
    assert_eq!(all.iter().map(|r| (r.key.as_str(), r.outcome.as_ref().map(|o| o.value))).collect::<Vec<_>>(), [("a", Some(50)), ("a-2", Some(25)), ("b", None)]);
}

#[test]
fn the_input_goes_back_unless_the_user_keeps_it() {
    let sim = aoc("a");
    let input = || sim.lock().unwrap().values[&Input].0;
    let m = monitors("input", &[sim.clone()]);
    assert!(m.switch_input("a", 16).is_err(), "not in the monitor's list");
    let id = m.switch_input("a", 17).unwrap();
    assert_eq!(input(), 17);
    assert!(m.switch_input("a", 15).is_err(), "one at a time");
    // A monitor can be unreachable for a while after switching.
    sim.lock().unwrap().silent = true;
    assert!(m.undo_input(id).is_err());
    sim.lock().unwrap().silent = false;
    assert!(m.undo_input(id).unwrap());
    assert_eq!(input(), 15);
    assert!(!m.keep_input(id), "too late");

    let id = m.switch_input("a", 17).unwrap();
    assert_eq!(m.waiting_input(), Some(id));
    assert!(m.keep_input(id));
    assert!(!m.undo_input(id).unwrap());
    assert_eq!(input(), 17);
}

#[test]
fn a_monitor_without_a_list_still_shows_its_ranges() {
    let sim = aoc("a");
    {
        let mut s = sim.lock().unwrap();
        s.list = None;
        s.values.retain(|f, _| matches!(f, Brightness | Contrast));
        s.values.insert(Volume, (0, 0));
    }
    let state = monitors("bare", &[sim]).read("a").unwrap();
    assert_eq!(state.settings.iter().map(|s| s.feature).collect::<Vec<_>>(), [Brightness, Contrast]);
}

#[test]
fn builds_and_reads_messages() {
    // The example in the DDC/CI standard: ask for brightness.
    assert_eq!(protocol::request(&[0x01, 0x10]), [0x51, 0x82, 0x01, 0x10, 0xac]);
    let mut answer = vec![0x6e, 0x88, 0x02, 0x00, 0x10, 0x00, 0x00, 0x64, 0x00, 0x32];
    answer.push(answer.iter().fold(0x50, |a, b| a ^ b));
    let data = protocol::reply(&answer).unwrap();
    assert_eq!(protocol::value(data, 0x10), Ok(Some((50, 100))));
    assert!(protocol::value(data, 0x12).is_err());
    assert_eq!(protocol::value(&[2, 1, 0x12, 0, 0, 0, 0, 0], 0x12), Ok(None));
    assert!(protocol::reply(&answer[..9]).is_err());
    answer[9] = 0x33;
    assert!(protocol::reply(&answer).is_err());
}

#[test]
fn reads_the_name_from_an_edid() {
    let mut edid = vec![0u8; 128];
    edid[..12].copy_from_slice(&[0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0, 0x05, 0xe3, 0x42, 0xb4]);
    assert_eq!(protocol::edid_name(&edid).unwrap(), "AOCB442");
    edid[72..77].copy_from_slice(&[0, 0, 0, 0xfc, 0]);
    edid[77..85].copy_from_slice(b"U27G4XM\n");
    assert_eq!(protocol::edid_name(&edid).unwrap(), "U27G4XM");
    assert_eq!(protocol::edid_name(&edid[..64]), None);
    assert_eq!([protocol::brand("AOC2703"), protocol::brand("dela0b1"), protocol::brand("???"), protocol::brand("")], ["AOC", "Dell", "", ""]);
}
