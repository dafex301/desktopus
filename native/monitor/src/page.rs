//! One open monitor.
use crate::guide::{self, Before, ROOMS, Step, percent, whites};
use crate::picture::{Picture, TESTS};
use crate::view::{self, Button, Card, Last, Over};
use crate::{All, Waiting, about};
use desktopus_core::monitor::{Applied, Feature::{self, *}, Info, Monitors, Outcome, Setting, State, Values, scenes::Scene as Look};
use kit::item::{Kind, LookCard, action, choices};
use kit::page::{Full, Mail, Notice, Page};
use kit::{Cx, Event, Item, Result, Scene, Tab};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const HONEST: &str = "A measuring device is more exact, and doing this by eye cannot make a certified color profile.";
fn name(f: Feature) -> &'static str {
    match f { Brightness => "Brightness", Contrast => "Contrast", Sharpness => "Sharpness", Preset => "Color preset", Red => "Red", Green => "Green", Blue => "Blue", Volume => "Volume", Mute => "Mute", Input => "Input" }
}
/// The item of a setting has this id.
fn id(f: Feature) -> &'static str {
    match f { Brightness => "brightness", Contrast => "contrast", Sharpness => "sharpness", Preset => "preset", Red => "red", Green => "green", Blue => "blue", Volume => "volume", Mute => "mute", Input => "input" }
}
fn feature(of: &str) -> Option<Feature> { Feature::ALL.into_iter().find(|f| id(*f) == of) }
fn reads(s: &Setting, v: u16) -> String {
    s.options.iter().find(|o| o.value == v).map_or_else(|| if s.feature.is_choice() { s.feature.value_name(v) } else { format!("{}%", percent(&Setting { value: v, ..s.clone() })) }, |o| o.name.clone())
}

/// What to do after a change of several settings at once.
pub enum Then { Scene(String), Compare, Own, Restore, /** Put everything back. */ Back, /** From the guide: nothing more. */ Go }
pub enum Got {
    Read(u64, Result<(State, Vec<Look>)>),
    Again(Result<State>),
    Set(Feature, u64, Result<(Outcome, Vec<String>)>),
    Many(Then, Result<Applied>),
    Hdr(bool, Result<()>),
    /// The name to select, or the one that was removed.
    Saved(String, Result<Vec<Look>>), Removed(String, Result<Vec<Look>>),
    Switched(Result<()>), Kept(bool, String), InputOver(Option<String>),
    Word(String),
    Other(String, Result<State>),
    /// Read it again: the answer to this visit may be better now.
    Retry(u64), /** The same, without a word if it fails. */ Look(u64),
    Tick, Fade(u64),
}

pub enum Open {
    Guide { step: Step, /** The near-white patches instead of the near-black ones. */ light: bool, room: &'static str, name: String, word: String, /** The values when this step began. */ entered: Values, others: Vec<(Info, Option<State>)>, /** The user picked a preset, so the gains that follow are its own. */ picked: bool },
    Test { at: usize, hint: f32, turn: u64 },
}

pub struct Monitor {
    all: Arc<All>,
    me: u64,
    info: Info,
    state: Option<State>,
    problem: String,
    scenes: Vec<Look>,
    /// The one picked last, until something else changes.
    scene: String,
    /// A change of several settings at once.
    busy: bool,
    /// The user's own values while the earlier ones show.
    comparing: Option<Values>,
    /// The input that waits for "Switch".
    asking: Option<u16>,
    visit: u64,
    blocked: BTreeSet<Feature>,
    /// What the monitor confirmed last.
    accepted: Values,
    /// The newest write of each setting that has no answer yet.
    pending: BTreeMap<Feature, u64>,
    writes: u64,
    ticking: bool,
    /// HDR was switched and the monitor has not answered since.
    dark: bool,
    pub open: Option<Open>,
    before: Before,
    last: Last,
}
impl Drop for Monitor {
    fn drop(&mut self) {
        self.all.lock().pages.remove(&self.me);
        // Do not leave the monitor on the earlier look.
        if self.comparing.is_some() { self.all.give_back(&self.info.key); }
    }
}

impl Monitor {
    pub fn new(all: Arc<All>, info: Info, cx: &mut Cx) -> Self {
        let me = { let mut s = all.lock(); s.next += 1; let me = s.next; s.pages.insert(me, cx.post.clone()); me };
        let before = serde_json::from_value(all.services.memory.get(&format!("calibrate:{}", info.key))).unwrap_or_default();
        let mut p = Self { all, me, info, state: None, problem: String::new(), scenes: vec![], scene: String::new(), busy: false, comparing: None, asking: None, visit: 0, blocked: Default::default(), accepted: Values::new(),
            pending: BTreeMap::new(), writes: 0, ticking: false, dark: false, open: None, before, last: Last::default() };
        p.read(cx);
        p.tick(cx);
        p
    }
    fn info(&self) -> Info { self.all.info(&self.info.key).unwrap_or_else(|| self.info.clone()) }
    fn waiting(&self) -> Option<Waiting> { self.all.lock().waiting.clone().filter(|w| w.key == self.info.key) }
    fn get(&self, f: Feature) -> Option<&Setting> { self.state.as_ref()?.setting(f) }
    fn get_mut(&mut self, f: Feature) -> Option<&mut Setting> { self.state.as_mut()?.settings.iter_mut().find(|s| s.feature == f) }
    /// Everything but the input, which only changes after a question.
    fn values(&self) -> Values { self.state.iter().flat_map(|s| &s.settings).filter(|s| s.feature != Input).map(|s| (s.feature, s.value)).collect() }
    fn locked(&self) -> bool { self.busy || self.dark || self.comparing.is_some() }
    /// In HDR many monitors decide this themselves. AOC is known to, others show it by keeping their value.
    fn held(&self, f: Feature) -> bool {
        self.info().hdr && (self.blocked.contains(&f) || self.info().maker == "AOC" && (matches!(f, Brightness | Contrast | Preset) || Feature::GAINS.contains(&f)))
    }
    fn together(&self) -> bool { self.all.services.memory.get("monitors:together") == true }
    /// One sentence for the user: on the card while the guide covers the window.
    fn say(&mut self, cx: &mut Cx, words: String) { match &mut self.open { Some(Open::Guide { word, .. }) => *word = words, _ => cx.toast(words) } }

    /// In its turn on this monitor. The answer comes to `receive`.
    fn job(&self, cx: &Cx, work: impl FnOnce(&Arc<All>, &str) -> Got + Send + 'static) {
        let (all, key, post) = (self.all.clone(), self.info.key.clone(), cx.post.clone());
        self.all.queue(&key).run(move || post.send(work(&all, &key)));
    }
    fn read(&mut self, cx: &mut Cx) {
        self.visit += 1;
        self.problem.clear();
        let visit = self.visit;
        self.ask(visit, cx);
    }
    fn ask(&self, visit: u64, cx: &Cx) { self.job(cx, move |all, key| Got::Read(visit, all.monitors.read(key).map(|s| (s, all.monitors.scenes())))); }
    /// A preset brings its own gains, a gain can change the preset, and after an error only the monitor knows.
    fn reread(&mut self, cx: &Cx) {
        let (all, key, post) = (self.all.clone(), self.info.key.clone(), cx.post.clone());
        self.all.queue(&key).put((self.me, None), move || post.send(Got::Again(all.monitors.read(&key))));
    }
    /// Shows a new value at once and sends it soon.
    fn change(&mut self, f: Feature, value: u16, cx: &Cx) {
        if self.locked() || self.held(f) || self.get(f).is_none_or(|s| s.value == value) { return; }
        let guided = self.open.is_some();
        if guided { self.protect(); }
        if let Some(Open::Guide { picked, .. }) = &mut self.open && (f == Preset || Feature::GAINS.contains(&f)) { *picked = f == Preset; }
        let s = self.get_mut(f).unwrap();
        s.value = value;
        let share = percent(s) as u8;
        // The guide is about this monitor alone.
        let share = (f == Brightness && !guided && self.together()).then_some(share);
        self.scene.clear();
        self.writes += 1;
        let write = self.writes;
        self.pending.insert(f, write);
        let (all, key, post) = (self.all.clone(), self.info.key.clone(), cx.post.clone());
        self.all.queue(&key).put((self.me, Some(f)), move || post.send(Got::Set(f, write, all.set(&key, f, value, share))));
    }
    /// For changes that touch several settings at once.
    fn many(&mut self, cx: &Cx, then: Then, work: impl FnOnce(&Monitors, &str) -> Result<Applied> + Send + 'static) -> bool {
        if self.busy { return false; }
        self.all.queue(&self.info.key).clear(self.me);
        self.pending.clear();
        self.busy = true;
        self.job(cx, move |all, key| { let got = work(&all.monitors, key); if matches!(then, Then::Own) && got.is_ok() { all.lock().owed.remove(key); } Got::Many(then, got) });
        true
    }
    /// The switch of the system, so the monitor's own menu is not needed.
    fn turn_hdr(&mut self, on: bool, cx: &Cx) {
        if self.locked() { return; }
        self.busy = true;
        self.job(cx, move |all, key| Got::Hdr(on, all.turn_hdr(key, on)));
    }
    fn pick_scene(&mut self, name: String, cx: &Cx) {
        if self.locked() || self.held(Brightness) { return; }
        self.many(cx, Then::Scene(name.clone()), move |m, key| m.apply_scene(key, &name));
    }
    fn compare(&mut self, cx: &Cx) {
        if self.busy { return; }
        if let Some(own) = self.comparing.clone() {
            self.many(cx, Then::Own, move |m, key| m.apply(key, &own));
        } else {
            let key = self.info.key.clone();
            let (own, start) = (self.values(), self.start());
            // Kept from the start, so leaving halfway also brings the user's values back.
            self.all.lock().owed.insert(key, own.clone());
            self.comparing = Some(own);
            self.many(cx, Then::Compare, move |m, key| m.apply(key, &start));
        }
    }
    fn start(&self) -> Values { self.all.lock().before.get(&self.info.key).cloned().unwrap_or_default() }
    fn save_scene(&mut self, name: String, cx: &Cx) { self.job(cx, move |all, key| Got::Saved(name.trim().into(), all.monitors.save_scene(key, &name))); }
    /// The clock while a new input waits.
    fn tick(&mut self, cx: &Cx) {
        if !self.ticking && self.waiting().is_some() { self.ticking = true; cx.after(Duration::from_millis(100), Got::Tick); }
    }

    // ---- items ----
    fn why(&self, f: Feature) -> String {
        let Some(s) = self.get(f).filter(|_| self.blocked.contains(&f) && !self.known(f)) else { return String::new() };
        let reason = if self.info().hdr { "HDR is on, and most monitors lock this in HDR." }
            else if Feature::GAINS.contains(&f) && self.get(Preset).is_some() { "Many monitors only take this with a user color preset." }
            else { "Its picture mode locks this. Choose another mode, often called Standard or User, with the buttons on the monitor." };
        format!("The monitor kept {}. {reason}", reads(s, s.value))
    }
    /// The notice on top already says why.
    fn known(&self, f: Feature) -> bool { self.info().maker == "AOC" && self.held(f) }
    fn slider(&self, f: Feature) -> Option<Item> {
        let s = self.get(f)?;
        let max = s.max as f64;
        Some(Item::slider(id(f), name(f), s.value as f64, s.min as f64..=max, 1.0).show(move |v| format!("{}%", (v / max * 100.0).round())).note(self.why(f)).disabled(self.locked() || self.held(f)))
    }
    /// A few short names fit on buttons. Longer lists get a menu.
    fn pick(&self, s: &Setting, value: u16) -> Item {
        let list = choices(s.options.iter().map(|o| (o.value.to_string(), o.name.clone())));
        let make = if list.len() > 3 || list.iter().any(|o| o.label.chars().count() > 14) { Item::select } else { Item::segmented };
        make(id(s.feature).to_string(), name(s.feature).to_string(), value.to_string(), list).disabled(self.locked() || self.held(s.feature))
    }
    fn hdr(&self) -> Option<Item> {
        let i = self.info();
        i.hdr_ready.then(|| Item::toggle("hdr", "HDR", i.hdr).disabled(self.locked()).note(if i.hdr { "For HDR games and films. Off gives you back brightness, contrast and color." } else { "" }))
    }
    fn picture(&self) -> [Item; 2] {
        let start = self.start();
        let same = start.iter().all(|(f, v)| self.get(*f).is_some_and(|s| s.value == *v));
        let on = self.comparing.is_some();
        [view::landscape(|f| self.get(f).map(|s| s.value as f32 / s.max.max(1) as f32), |f| self.get(f).map(|s| s.value), |f| start.get(&f).copied()),
            Item::actions("compare", "", vec![action("compare", if on { "Back to your changes" } else { "Show before" }).pressed(on).disabled(self.busy || (!on && same))])]
    }
    fn picture_tab(&self) -> Vec<Item> {
        let mut out: Vec<Item> = self.picture().into();
        out.extend(self.hdr());
        let cards = self.scenes.iter().map(|s| LookCard { id: s.name.clone(), label: s.name.clone(), note: s.why.clone(), picture: Some(view::shown(s)), ..Default::default() }).collect();
        out.push(Item::looks("scene", "Scene", &*self.scene, cards).disabled(self.locked() || self.held(Brightness)));
        if let Some(b) = self.slider(Brightness) {
            out.push(b);
            if self.all.in_use().len() > 1 { out.push(Item::toggle("together", "Brightness of all monitors together", self.together())); }
        }
        out.extend([Contrast, Sharpness].into_iter().filter_map(|f| self.slider(f)));
        let mut save = Item::entry("save", "Save the picture as it is now", "Name", "Save").disabled(self.locked());
        if let Kind::Entry { most, .. } = &mut save.kind { *most = 24; }
        let mut fold = vec![save];
        let own: Vec<_> = self.scenes.iter().filter(|s| s.own).map(|s| action(&*s.name, format!("Remove {}", s.name))).collect();
        if !own.is_empty() { fold.push(Item::actions("remove", "", own).disabled(self.locked())); }
        out.push(Item::fold("own", "Your own scenes", fold));
        out
    }
    fn color_tab(&self) -> Vec<Item> {
        let mut out: Vec<Item> = self.picture().into();
        out.extend(self.get(Preset).filter(|s| s.options.len() > 1).map(|s| self.pick(s, s.value).note(self.why(Preset))));
        out.extend(Feature::GAINS.into_iter().filter_map(|f| self.slider(f)));
        out
    }
    fn sound_tab(&self) -> Vec<Item> {
        let mut out: Vec<Item> = self.slider(Volume).map(|i| if i.note.is_empty() { i.note("For the monitor's own speakers or headphone jack.") } else { i }).into_iter().collect();
        out.extend(self.get(Mute).map(|s| Item::toggle("mute", "Mute", s.value == 1).note(self.why(Mute)).disabled(self.locked())));
        out
    }
    fn input_tab(&self) -> Vec<Item> {
        let Some(s) = self.get(Input) else { return vec![] };
        let mut out = vec![self.pick(s, self.asking.unwrap_or(s.value)).note(if self.asking.is_none() { "The monitor does not say which inputs have something connected." } else { "" })];
        if let Some(v) = self.asking {
            let to = reads(s, v);
            out.push(view::step("sure", format!("Switch to {to}?"), "If nothing is connected there, the screen goes black. Desktopus switches back after 15 seconds unless you keep it. If the monitor stops listening, use its own buttons."));
            out.push(Item::actions("switch", "", vec![action("yes", format!("Switch to {to}")).primary(), action("no", "Cancel")]));
        }
        out
    }
    fn guide_tab(&self) -> Vec<Item> {
        let mut out = vec![];
        if self.state.is_some() {
            out.push(Item::actions("guide", "Calibrate by eye", vec![action("start", "Start the guide").primary().disabled(self.locked())])
                .note(format!("Test pictures fill this monitor, and a card at the bottom says what to look for. The buttons of the monitor are not needed. {HONEST}")));
            let changed = self.changes();
            if !changed.is_empty() {
                out.push(Item::actions("unfinished", "Changed by the guide", vec![action("back", "Put everything back").disabled(self.locked()), action("keep", "Keep").disabled(self.locked())]).note(changed.join("\n")));
            }
        }
        out.push(Item::actions("tests", "Test pictures", vec![action("tests", "Show test pictures")]).note("Plain colors for dead pixels and uneven light, ramps, contrast patches and sharpness. A click or the arrow keys go on, Escape closes."));
        out
    }

    // ---- the guide ----
    fn steps(&self) -> Vec<Step> { self.state.as_ref().map_or(vec![], |s| guide::steps(s, self.all.in_use().len())) }
    fn remember(&self) {
        let what = if self.before == Before::default() { serde_json::Value::Null } else { serde_json::to_value(&self.before).unwrap_or_default() };
        self.all.services.memory.set(&format!("calibrate:{}", self.info.key), what);
    }
    /// Before the first change of the guide. Written down at once, so it survives a crash.
    fn protect(&mut self) {
        if let Some(s) = &self.state && self.before.values.is_empty() { self.before.protect(s); self.remember(); }
    }
    fn changes(&self) -> Vec<String> {
        let Some(state) = &self.state else { return vec![] };
        let mut out: Vec<String> = self.before.changes(state).into_iter().map(|(f, old, now)| { let s = state.setting(f).unwrap(); format!("{}: {} to {}", name(f), reads(s, old), reads(s, now)) }).collect();
        if self.before.hdr && !self.info().hdr { out.push("HDR: on to off".into()); }
        out
    }
    fn put_back(&mut self, cx: &Cx) {
        if self.locked() { return; }
        let way = self.before.way_back();
        if way.is_empty() { if self.before.hdr { self.turn_hdr(true, cx); } return; }
        self.many(cx, Then::Back, move |m, key| { let mut done = Err(String::new()); for v in &way { done = m.apply(key, v); } done });
    }
    fn keep(&mut self) {
        self.before = Before::default();
        self.remember();
        self.open = None;
    }
    fn go(&mut self, to: Step, cx: &Cx) {
        let now = self.state.as_ref().map(guide::values).unwrap_or_default();
        let key = self.info.key.clone();
        let near: Vec<(Info, Option<State>)> = if to == Step::Match { self.all.in_use().into_iter().filter(|i| i.key != key).map(|i| (i, None)).collect() } else { vec![] };
        for (i, _) in &near {
            let (all, post, key) = (self.all.clone(), cx.post.clone(), i.key.clone());
            self.all.queue(&key.clone()).run(move || { let got = all.monitors.read(&key); post.send(Got::Other(key, got)); });
        }
        let Some(Open::Guide { step, word, entered, light, others, .. }) = &mut self.open else { return };
        (*step, *light, *entered, *others) = (to, false, now, near);
        word.clear();
    }
    /// The next step, or the one before.
    fn walk(&mut self, on: bool, cx: &Cx) {
        let Some(Open::Guide { step, .. }) = &self.open else { return };
        let (steps, step) = (self.steps(), *step);
        if let Some(to) = if on { steps.into_iter().find(|s| *s > step) } else { steps.into_iter().rev().find(|s| *s < step) } { self.go(to, cx); }
    }
    fn test(&mut self, to: Option<usize>) {
        self.open = to.filter(|t| *t < TESTS.len()).map(|at| match self.open { Some(Open::Test { hint, turn, .. }) => Open::Test { at, hint, turn }, _ => Open::Test { at, hint: 1.0, turn: self.writes } });
    }
    fn cover(&mut self, e: Event, cx: &mut Cx) {
        let (what, v) = match e { Event::Pick(w) => (w, None), Event::Own(w, v) => (w, v.first().copied()), _ => return };
        if what == "close" { self.open = None; return; }
        let (step, was) = match &mut self.open {
            None => return,
            Some(Open::Test { at, .. }) => {
                let at = *at;
                return match &*what { "next" | "right" | "enter" | "down" => self.test(Some(at + 1)), "left" | "up" => self.test(Some(at.saturating_sub(1))), _ => {} };
            }
            Some(Open::Guide { step, entered, name, light, .. }) => {
                if let Some(n) = what.strip_prefix("name ") { *name = n.chars().take(24).collect(); return; }
                if let Some(v) = what.strip_prefix("patches ") { *light = v == "light"; return; }
                (*step, entered.clone())
            }
        };
        match &*what {
            "next" | "right" | "enter" => self.walk(true, cx),
            "left" => self.walk(false, cx),
            "skip" => {
                // This step then changes nothing.
                if !self.locked() && self.state.as_ref().is_some_and(|s| guide::values(s) != was) { self.many(cx, Then::Go, move |m, key| m.apply(key, &was)); }
                self.walk(true, cx);
            }
            "back" => self.put_back(cx),
            "keep" if step == Step::Finish => self.keep(),
            "save" => if let Some(Open::Guide { name, .. }) = &self.open && !name.trim().is_empty() { self.save_scene(name.clone(), cx); },
            "hdr" => if !self.locked() { self.before.hdr = true; self.remember(); self.turn_hdr(false, cx); },
            _ => {
                if let Some(r) = ROOMS.iter().find(|r| r.0 == what) {
                    if let Some(Open::Guide { room, .. }) = &mut self.open { *room = r.0; }
                    if let Some(s) = self.get(Brightness) { let v = guide::at_percent(s, r.2); self.change(Brightness, v, cx); }
                } else if let Some(p) = what.strip_prefix("preset ") { if let Ok(p) = p.parse() { self.change(Preset, p, cx); }
                } else if let Some(key) = what.strip_prefix("copy ") {
                    let Some(Open::Guide { others, .. }) = &self.open else { return };
                    let Some(theirs) = others.iter().find(|o| o.0.key == key).and_then(|o| o.1.as_ref()) else { return };
                    let values = guide::copied(theirs, self.state.as_ref().unwrap());
                    if !self.locked() { self.protect(); self.scene.clear(); self.many(cx, Then::Go, move |m, key| m.apply(key, &values)); }
                } else if let (Some(f), Some(v)) = (feature(&what).filter(|f| guide::TOUCHED.contains(f)), v) { self.change(f, v as u16, cx); }
            }
        }
    }
    /// The picture and the card of a step.
    pub fn card(&self) -> Option<(Picture, Card)> {
        let Some(Open::Guide { step, light, room, name: typed, word, others, .. }) = &self.open else { return None };
        let state = self.state.as_ref()?;
        let (steps, locked, info) = (self.steps(), self.locked(), self.info());
        let button = |id: &str, label: &str, on: bool| Button { id: id.into(), label: label.into(), on, off: locked };
        let slide = |list: &[Feature]| -> Vec<Item> { list.iter().filter_map(|f| self.slider(*f)).map(|i| i.note("")).collect() };
        let mut c = Card { step: steps.iter().position(|s| s == step).unwrap_or(0), steps: steps.len(), word: word.clone(), ..Default::default() };
        let picture;
        let (title, text): (&str, String) = match step {
            Step::Room => {
                picture = Picture::Plain([44; 3]);
                c.lines = vec![HONEST.into(), "Nothing is final: \"Put everything back\" brings the old picture back at any time.".into()];
                if info.hdr {
                    if info.hdr_ready { c.choices = vec![button("hdr", "Turn HDR off", true)]; }
                    ("HDR is on", format!("Many monitors lock brightness, contrast and color in HDR, so turn it off first{}.", if info.hdr_ready { "" } else { " in the display settings of your computer" }))
                } else { ("Before you start", "Let the monitor run for half an hour, and use the light you normally have in this room.".into()) }
            }
            Step::Brightness => {
                picture = Picture::Page;
                c.choices = ROOMS.iter().map(|r| button(r.0, r.1, *room == r.0)).collect();
                c.sliders = slide(&[Brightness]);
                ("Brightness", "Choose your room, then move the slider: white should look like paper in your room, not like a lamp.".into())
            }
            Step::Contrast => {
                picture = Picture::Near(!light);
                c.choices = vec![button("patches dark", "Dark patches", !light), button("patches light", "Light patches", *light)];
                c.sliders = slide(&[Brightness, Contrast]);
                if *light { ("Contrast", "You should just see patch 252. If the last patches melt into the white, lower the contrast.".into()) }
                else { ("Black level", "You should just see patch 3. Raise the brightness a little if you cannot, lower it if patch 1 stands out.".into()) }
            }
            Step::White => {
                picture = Picture::White;
                let list = whites(state);
                if list.len() > 1 { let now = self.get(Preset).unwrap().value; c.choices = list.iter().map(|o| button(&format!("preset {}", o.value), &o.name, o.value == now)).collect(); }
                c.sliders = slide(&Feature::GAINS);
                ("White", match (list.len() > 1, c.sliders.is_empty()) {
                    (true, true) => "Choose the preset where the middle looks neutral, neither yellowish nor bluish. 6500 K or sRGB is right for most uses.",
                    (true, false) => "The middle should look neutral, neither yellowish nor bluish. 6500 K or sRGB is right for most uses, and a user preset lets you lower the color that is too strong.",
                    _ => "The middle should look neutral, neither yellowish nor bluish. Lower the color that is too strong.",
                }.into())
            }
            Step::Gamma => {
                picture = Picture::Gamma;
                ("Gamma", "Step back or squint: in each row the patch under 2.2 should melt into the lines. Desktopus cannot change gamma. If another patch fits better, look for Gamma in the monitor's own menu.".into())
            }
            Step::Sharpness => {
                picture = Picture::Sharp;
                c.sliders = slide(&[Sharpness]);
                ("Sharpness", "Lines and letters should be crisp, without a pale or dark edge beside them.".into())
            }
            Step::Colors => {
                picture = Picture::Colors;
                ("Colors", format!("Skin should look healthy, the sky blue and not violet, leaves green and not neon, and the gradients smooth.{}", if steps.contains(&Step::White) { " If not, go back to White." } else { "" }))
            }
            Step::Match => {
                picture = Picture::Halves;
                c.sliders = slide(&[Brightness, Red, Green, Blue]);
                for (i, s) in others {
                    let all = s.as_ref().map(|s| [Brightness, Red, Green, Blue].into_iter().filter_map(|f| Some(format!("{} {}", name(f).to_lowercase(), reads(s.setting(f)?, s.setting(f)?.value)))).collect::<Vec<_>>().join(", "));
                    c.lines.push(format!("{}: {}", i.name, all.unwrap_or_else(|| "its values are not known".into())));
                    if s.is_some() { c.choices.push(button(&format!("copy {}", i.key), &format!("Copy from {}", i.name), false)); }
                }
                ("Match your monitors", "Open something white on the other monitor, look at both, and change this one until they look the same. Different models can need different numbers.".into())
            }
            Step::Finish => {
                picture = Picture::Plain([44; 3]);
                c.lines = self.changes();
                c.entry = Some(typed.clone());
                if c.lines.is_empty() { ("Finished", "Nothing is different from before.".into()) } else { ("Finished", "This is different now. Keep it, save it as a scene, or go back.".into()) }
            }
        };
        (c.title, c.text) = (title.into(), text);
        if c.word.is_empty() && let Some(f) = c.sliders.iter().filter_map(|i| feature(&i.id)).find(|f| self.blocked.contains(f)).or((*step == Step::White && self.blocked.contains(&Preset)).then_some(Preset)) { c.word = self.why(f); }
        let free = |id: &str, label: &str, on: bool| Button { id: id.into(), label: label.into(), on, off: false };
        c.foot[0] = vec![Button { off: locked || self.changes().is_empty(), ..button("back", "Put everything back", false) }];
        if c.step > 0 { c.foot[1].push(free("left", "Back", false)); }
        if !c.sliders.is_empty() || (*step == Step::White) { c.foot[1].push(free("skip", "Skip", false)); }
        c.foot[1].push(if *step == Step::Finish { button("keep", "Keep", true) } else { free("next", "Next", true) });
        Some((picture, c))
    }
}

impl Page for Monitor {
    fn tabs(&self) -> Vec<Tab> {
        // Nothing else matters while the monitor waits for an answer.
        if self.waiting().is_some() { return vec![Tab::new("input", "Input")]; }
        let mut out = vec![Tab::new("picture", "Picture")];
        if let Some(s) = &self.state {
            let has = |f: &[Feature]| f.iter().any(|f| self.get(*f).is_some());
            let reset = |t: Tab| t.reset("Restore original values", self.locked() || s.saved_at.is_none());
            out = vec![reset(out.remove(0))];
            if has(&Feature::GAINS) || self.get(Preset).is_some_and(|s| s.options.len() > 1) { out.push(reset(Tab::new("color", "Color"))); }
            if has(&[Volume, Mute]) { out.push(reset(Tab::new("sound", "Sound"))); }
            if self.get(Input).is_some_and(|s| s.options.len() > 1) { out.push(Tab::new("input", "Input")); }
        }
        if self.info().in_use && (self.state.is_some() || !self.problem.is_empty()) { out.push(Tab::new("calibrate", "Calibrate")); }
        out
    }
    fn items(&self, tab: &str) -> Vec<Item> {
        if let Some(w) = self.waiting() { return vec![view::countdown(format!("Do you see the picture from {}?", w.name), w.until.saturating_duration_since(Instant::now()).as_secs_f32())]; }
        if tab == "calibrate" { return self.guide_tab(); }
        if self.state.is_none() && self.dark { return vec![]; }
        if self.state.is_none() { return if self.problem.is_empty() { vec![Item::sentence("reading", "Reading settings…")] } else { self.hdr().into_iter().collect() }; }
        match tab { "color" => self.color_tab(), "sound" => self.sound_tab(), "input" => self.input_tab(), _ => self.picture_tab() }
    }
    fn event(&mut self, item: &str, event: Event, cx: &mut Cx) {
        match (item, event) {
            ("full", e) => self.cover(e, cx),
            ("compare", Event::Pick(_)) => self.compare(cx),
            ("hdr", Event::Toggle(on)) => self.turn_hdr(on, cx),
            ("scene", Event::Pick(name)) => if !name.is_empty() { self.pick_scene(name, cx); },
            ("together", Event::Toggle(on)) => self.all.services.memory.set("monitors:together", on),
            ("save", Event::Submit(name)) => if !self.locked() { self.save_scene(name, cx); },
            ("remove", Event::Pick(name)) => { let all = self.all.clone(); cx.work(move || { let got = all.monitors.remove_scene(&name); Got::Removed(name, got) }); }
            ("mute", Event::Toggle(on)) => self.change(Mute, if on { 1 } else { 2 }, cx),
            ("input", Event::Pick(v)) => { let now = self.get(Input).map(|s| s.value); self.asking = v.parse().ok().filter(|v| Some(*v) != now); }
            ("switch", Event::Pick(what)) => if let Some(v) = self.asking.take() && what == "yes" {
                let to = self.get(Input).map_or(String::new(), |s| reads(s, v));
                self.job(cx, move |all, key| Got::Switched(all.switch_input(key, v, to)));
            },
            ("waiting", _) => if let Some(w) = self.waiting() { let all = self.all.clone(); cx.work(move || Got::Kept(all.monitors.keep_input(w.id), w.name)); },
            ("guide", _) => if self.state.is_some() && !self.locked() {
                self.open = Some(Open::Guide { step: Step::Room, light: false, room: "", name: String::new(), word: String::new(), entered: Values::new(), others: vec![], picked: false });
                self.go(Step::Room, cx);
            },
            ("tests", _) => {
                self.writes += 1;
                self.test(Some(0));
                cx.after(Duration::from_secs(4), Got::Fade(self.writes));
            }
            ("unfinished", Event::Pick(what)) => if what == "keep" { self.keep(); } else { self.put_back(cx); },
            (f, Event::Slide(v) | Event::Release(v)) => if let Some(f) = feature(f) { self.change(f, v as u16, cx); },
            (f, Event::Pick(v)) => if let (Some(f), Ok(v)) = (feature(f), v.parse()) { self.change(f, v, cx); },
            _ => {}
        }
    }
    fn receive(&mut self, data: Mail, cx: &mut Cx) {
        let Ok(got) = data.downcast::<Got>() else { return };
        match *got {
            Got::Read(visit, got) => {
                if visit != self.visit { return; }
                match got {
                    Ok((state, scenes)) => {
                        // One that answers before it went dark may hold other values afterwards.
                        if std::mem::take(&mut self.dark) { cx.after(self.all.again * 2, Got::Look(visit)); }
                        (self.state, self.scenes) = (Some(state), scenes);
                        let now = self.values();
                        self.accepted.extend(now.clone());
                        self.all.lock().before.entry(self.info.key.clone()).or_insert(now);
                    }
                    // It is still changing between HDR and normal.
                    Err(_) if self.all.settling() => { self.dark = true; cx.after(self.all.again / 2, Got::Retry(visit)); }
                    Err(e) => (self.state, self.problem, self.dark) = (None, e, false),
                }
            }
            Got::Retry(visit) => if visit == self.visit { self.ask(visit, cx); },
            Got::Look(visit) => if visit == self.visit && self.state.is_some() { self.reread(cx); },
            Got::Again(Ok(new)) => {
                let Some(state) = &mut self.state else { return };
                for s in &new.settings {
                    self.accepted.insert(s.feature, s.value);
                    // Leave alone what the user moved in the meantime.
                    if !self.pending.contains_key(&s.feature) && let Some(old) = state.settings.iter_mut().find(|o| o.feature == s.feature) { *old = s.clone(); }
                }
                state.saved_at = new.saved_at;
                if let Some(Open::Guide { picked: true, .. }) = self.open { self.before.seen(&new); self.remember(); }
            }
            Got::Again(Err(e)) => if !self.all.settling() { self.say(cx, e) },
            Got::Set(f, write, got) => {
                let newest = self.pending.get(&f) == Some(&write);
                if newest { self.pending.remove(&f); }
                match got {
                    Ok((out, stuck)) => {
                        self.accepted.insert(f, out.value);
                        if !stuck.is_empty() { self.say(cx, format!("{} did not take the new brightness.", stuck.join(", "))); }
                        if !newest || self.state.is_none() { return; }
                        if let Some(s) = self.get_mut(f) { s.value = out.value; }
                        if out.blocked { self.blocked.insert(f); } else { self.blocked.remove(&f); }
                        self.state.as_mut().unwrap().saved_at.get_or_insert_with(|| SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64));
                        if f == Preset || Feature::GAINS.contains(&f) { self.reread(cx); }
                    }
                    Err(e) => {
                        self.say(cx, e);
                        if !newest || self.state.is_none() { return; }
                        if let Some(v) = self.accepted.get(&f).copied() && let Some(s) = self.get_mut(f) { s.value = v; }
                        self.reread(cx);
                    }
                }
            }
            Got::Many(then, got) => {
                self.busy = false;
                match got {
                    Ok(done) => {
                        self.state = Some(done.state);
                        let now = self.values();
                        self.accepted.extend(now);
                        self.blocked = done.blocked.iter().copied().collect();
                        if !done.blocked.is_empty() { self.say(cx, format!("The monitor kept its own value for: {}.", done.blocked.iter().map(|f| name(*f).to_lowercase()).collect::<Vec<_>>().join(", "))); }
                        match then {
                            Then::Scene(name) => self.scene = name,
                            Then::Own => self.comparing = None,
                            Then::Restore => { self.scene.clear(); if done.blocked.is_empty() { self.say(cx, "Original values restored.".into()); } }
                            Then::Back => {
                                self.scene.clear();
                                let hdr = self.before.hdr && !self.info().hdr;
                                // What the monitor refused can be tried again.
                                if done.blocked.is_empty() { self.before.values.clear(); self.say(cx, "Everything is back as it was.".into()); }
                                if hdr { self.turn_hdr(true, cx); } else { self.before.hdr = false; }
                                self.remember();
                            }
                            Then::Compare | Then::Go => {}
                        }
                    }
                    Err(e) => { self.say(cx, e); self.reread(cx); }
                }
            }
            Got::Hdr(on, got) => {
                self.busy = false;
                match got {
                    Ok(()) => { self.all.lock().before.remove(&self.info.key); }
                    Err(e) => { if !on && self.open.is_some() { self.before.hdr = false; self.remember(); } return self.say(cx, e); }
                }
                if on && self.before.hdr { self.before.hdr = false; self.remember(); }
                self.say(cx, format!("HDR is {}.", if on { "on" } else { "off" }));
                // Monitors keep other values for HDR, so what was read before no longer counts.
                self.blocked.clear();
                self.scene.clear();
                self.dark = true;
                self.read(cx);
                cx.refresh();
            }
            Got::Saved(name, Ok(list)) => {
                self.scenes = list;
                let guided = matches!(self.open, Some(Open::Guide { .. }));
                if guided { self.keep(); cx.toast(format!("Saved as {name}.")); }
                self.scene = name;
            }
            Got::Removed(name, Ok(list)) => { self.scenes = list; if self.scene == name { self.scene.clear(); } }
            Got::Saved(_, Err(e)) | Got::Removed(_, Err(e)) | Got::Switched(Err(e)) | Got::Word(e) => self.say(cx, e),
            Got::Switched(Ok(())) => { self.open = None; self.tick(cx); }
            Got::Kept(true, name) => {
                self.all.lock().waiting = None;
                cx.toast(format!("{name} stays on."));
                self.read(cx);
                cx.refresh();
            }
            Got::Kept(false, _) => cx.toast("Too late, Desktopus is already switching back."),
            Got::InputOver(words) => { if let Some(w) = words { cx.toast(w); } self.read(cx); cx.refresh(); }
            Got::Other(key, got) => if let Some(Open::Guide { others, .. }) = &mut self.open && let Some(o) = others.iter_mut().find(|o| o.0.key == key) { o.1 = got.ok(); },
            Got::Tick => { self.ticking = false; self.tick(cx); }
            Got::Fade(of) => if let Some(Open::Test { hint, turn, .. }) = &mut self.open && *turn == of {
                *hint = if *hint > 0.15 { *hint - 0.1 } else { 0.0 };
                if *hint > 0.0 { cx.after(Duration::from_millis(60), Got::Fade(of)); }
            },
        }
    }
    fn quick(&self) -> Vec<Item> {
        if self.state.is_none() { return if self.dark { vec![] } else { self.hdr().into_iter().collect() }; }
        let list = |own: bool| choices(self.scenes.iter().filter(|s| s.own == own).map(|s| (&*s.name, &*s.name)));
        let held = self.held(Brightness);
        let mut out = vec![Item::presets("scene", "Scene", &*self.scene, list(true), list(false)).disabled(self.locked() || held)];
        out.extend(self.hdr().map(|i| i.note(if held { "Turn it off to use the scenes." } else { "" })));
        out
    }
    /// With settings on show, the switch of HDR says enough.
    fn quick_notice(&self) -> Option<String> { self.notice("").filter(|_| self.dark || self.state.is_none()).map(|n| n.text) }
    fn notice(&self, _: &str) -> Option<Notice> {
        if self.waiting().is_some() { return None; }
        if self.dark { return Some(Notice { text: "The monitor is adjusting. This can take a few seconds.".into(), action: None }); }
        if !self.problem.is_empty() { return Some(Notice { text: self.problem.clone(), action: Some("Try again".into()) }); }
        let i = self.info();
        if !i.hdr { return None; }
        if self.held(Brightness) {
            let text = "HDR is on, so this monitor sets brightness, contrast and color itself.";
            return Some(if i.hdr_ready { Notice { text: text.into(), action: Some("Turn HDR off".into()) } } else { Notice { text: format!("{text} HDR can be turned off in the display settings."), action: None } });
        }
        const HDR: &str = "HDR is on. Many monitors then ignore brightness, contrast and color.";
        Some(if i.hdr_ready { Notice { text: HDR.into(), action: Some("Turn HDR off".into()) } } else { Notice { text: format!("{HDR} Turn HDR off in the display settings if nothing happens."), action: None } })
    }
    fn agree(&mut self, _: &str, cx: &mut Cx) { if self.problem.is_empty() { self.turn_hdr(false, cx) } else { self.read(cx) } }
    fn reset(&mut self, _: &str, cx: &mut Cx) { if !self.locked() { self.many(cx, Then::Restore, |m, key| m.restore(key)); } }
    fn status(&self) -> Option<String> { Some(about(&self.info())) }
    fn scene(&self) -> Scene { Scene { on: Some(self.info().in_use), level: self.get(Brightness).map(|s| percent(s) as f32), ..Default::default() } }
    fn full(&self) -> Option<Full> {
        if self.waiting().is_some() { return None; }
        let (picture, over) = match self.open.as_ref()? {
            Open::Test { at, hint, .. } => (TESTS[*at].1, Over::Hint(format!("{}. Click or use the arrow keys, Escape closes.", TESTS[*at].0), *hint)),
            Open::Guide { .. } => { let (p, c) = self.card()?; (p, Over::Card(c)) }
        };
        let (area, last) = (self.info().area, self.last.clone());
        Some(Full { screen: area, view: Rc::new(move |size| view::full(picture, over.clone(), area, &last, size)) })
    }
}
