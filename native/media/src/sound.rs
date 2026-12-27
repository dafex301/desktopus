//! Speakers and headphones: equalizer, comparing, presets and volume.
use crate::controls::{self, Field, KINDS};
use crate::live::lock;
use crate::math::{self, is_pass, signed};
use desktopus_core::sound::preset::{self, Band, Import, MOST_BANDS, Preset};
use desktopus_core::sound::{self, Active, Attached, Output, Sound, State, Tuning};
use desktopus_core::store::Store;
use kit::item::{action, choices, plain};
use kit::latest::Latest;
use kit::names::{better, model_of, names, output_kind};
use kit::{Choice, Cx, Device, Event, Item, Notice, Page, Post, Result, Scene, Source, Tab};
use std::any::Any;
use std::hash::{BuildHasher, Hasher};
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const ROUNDS: usize = 10;
const CHIPS: usize = 4;

fn same(a: &Preset, b: &Preset) -> bool { a.bands == b.bands && a.preamp == b.preamp && a.bass == b.bass && a.treble == b.treble }
fn db(v: f64) -> String { format!("{} dB", signed(v)) }
/// Whether Desktopus' own equalizer is at work, alone.
fn ours(s: &State) -> bool { s.active == Active::Desktopus }

struct Shared { sound: Mutex<Sound>, /** Writes happen in order, also from page to page. */ queue: Latest, count: AtomicU64, volumes: Latest }
impl Shared {
    fn next(self: &Arc<Self>, job: impl FnOnce(&Sound) + Send + 'static) {
        let me = self.clone();
        self.queue.put(self.count.fetch_add(1, SeqCst).to_string(), move |_| job(&lock(&me.sound)));
    }
}
pub struct Sounds(Arc<Shared>);
impl Sounds {
    pub fn system() -> Self { Self::new(Sound::new(sound::system(), Store::system().home())) }
    pub fn new(sound: Sound) -> Self { Self(Arc::new(Shared { sound: Mutex::new(sound), queue: Latest::new(0, 0), count: AtomicU64::new(0), volumes: Latest::default() })) }
}
impl Source for Sounds {
    fn list(&self) -> Result<Vec<Device>> {
        let got = lock(&self.0.sound).state()?;
        Ok(got.outputs.into_iter().map(|o| {
            let (title, detail) = names(&o.name);
            let (kind, name) = (output_kind(&o.name), better(&title, &got.usb));
            Device {
                id: format!("sound:{}", o.id), kind: kind.into(), model3d: model_of(kind, &name).map(Into::into), name, also: Some(title), connected: true,
                connection: if kind == "interface" { "Audio interface".into() } else if detail.is_empty() { "Sound output".into() } else { detail },
                // Most computers list many outputs, and only one plays.
                quiet: !o.default, ..Default::default()
            }
        }).collect())
    }
    fn open(&self, d: &Device, cx: &mut Cx) -> Box<dyn Page> { Box::new(Speakers::new(d, self.0.clone(), cx.post.clone())) }
    /// A comparison may be playing when the window goes away.
    fn settle(&self) { self.0.queue.idle(); let _ = lock(&self.0.sound).settle(); }
}

/// What a side of the comparison stands for.
#[derive(Clone, PartialEq)]
enum Side { Now, Off, Named(String) }
impl Side {
    fn id(&self) -> String { match self { Self::Now => "now".into(), Self::Off => "off".into(), Self::Named(n) => format!("={n}") } }
    fn read(id: &str) -> Self { match id { "now" => Self::Now, "off" => Self::Off, n => Self::Named(n[1..].into()) } }
    fn name(&self) -> &str { match self { Self::Now => "Your sound now", Self::Off => "Equalizer off", Self::Named(n) => n } }
    fn in_text(&self) -> &str { match self { Self::Now => "your own sound", Self::Off => "no equalizer", Self::Named(n) => n } }
}
type Pair = [Option<Preset>; 2];
/// The blind test. `first`: rounds in which side A is sound 1.
struct Quiz { pair: Pair, names: [String; 2], first: [bool; ROUNDS], picks: Vec<usize>, heard: [bool; 2], playing: Option<usize> }

#[derive(Clone, Copy)]
enum Heard { /** Side A or B. */ Side(usize), /** Sound 1 or 2 of the blind test. */ Quiz(usize) }
enum Msg {
    /// True: only when something changed, so a click in progress is not lost.
    State(bool, Result<Box<State>>),
    Failed(String),
    Flush(u32),
    Acted(Result<String>),
    Kept(String, Result<()>),
    Brought(Result<Import>),
    Playing(u32, Heard, Result<[f64; 2]>),
    Volume(String, bool),
}
/// What the button of the notice does.
#[derive(Clone, Copy)]
enum Act { Reload, Site, Use }

struct Speakers {
    id: String, connection: String, part: &'static str,
    shared: Arc<Shared>, post: Post,
    /// What the app reported, and this output's settings as edited here.
    state: Option<State>, tuning: Tuning,
    /// The chosen band, and a number that is being typed.
    band: usize, typed: Option<(String, String)>,
    problem: String,
    /// What the last import could not copy.
    notes: Vec<String>,
    sides: [Side; 2],
    /// The side that plays; a comparison may be playing in place of the saved sound; answers before this are out of date.
    playing: Option<usize>, engaged: bool, turn: u32, levels: [f64; 2],
    quiz: Option<Quiz>,
    /// The Peace preset to copy.
    peace: String,
    acting: bool, closed: bool,
    /// Changes wait until nothing moved for a moment.
    waiting: bool, changes: u32,
}

impl Speakers {
    fn new(d: &Device, shared: Arc<Shared>, post: Post) -> Self {
        let me = Self {
            id: d.id.strip_prefix("sound:").unwrap_or(&d.id).into(), connection: d.connection.clone(), part: if d.kind == "headset" { "right" } else { "ring" }, shared, post,
            state: None, tuning: Tuning { on: true, preset: Preset::default() }, band: 0, typed: None, problem: String::new(), notes: vec![], sides: [Side::Now, Side::Off], playing: None, engaged: false,
            turn: 0, levels: [0.0; 2], quiz: None, peace: String::new(), acting: false, closed: false, waiting: false, changes: 0,
        };
        me.reload(false);
        me
    }
    fn next(&self, job: impl FnOnce(&Sound) -> Option<Msg> + Send + 'static) {
        let post = self.post.clone();
        self.shared.next(move |s| if let Some(m) = job(s) { post.send(m); });
    }
    fn output(&self) -> Option<&Output> { self.state.as_ref()?.outputs.iter().find(|o| o.id == self.id) }
    fn reload(&self, quiet: bool) { self.next(move |s| Some(Msg::State(quiet, s.state().map(Box::new)))); }
    fn take(&mut self, quiet: bool, got: Result<Box<State>>) {
        let got = match got { Ok(g) => *g, Err(e) => { if !quiet { (self.state, self.problem) = (None, e); } return; } };
        let facts = |s: &State| serde_json::to_string(&(&s.active, &s.folder, s.has_more, s.can_undo, &s.outputs, &s.peace_presets)).unwrap_or_default();
        if quiet && (self.waiting || self.engaged || self.quiz.is_some() || self.shared.volumes.has(&format!("{} volume", self.id)) || self.state.as_ref().is_some_and(|s| facts(s) == facts(&got))) { return; }
        self.problem = if got.outputs.iter().any(|o| o.id == self.id) { String::new() } else { "This output is no longer connected.".into() };
        // What was changed since the question is newer than the answer.
        if !self.waiting { self.tuning = got.settings.outputs.get(&self.id).cloned().unwrap_or_else(|| Tuning { on: true, preset: got.ready_made[0].clone() }); }
        self.band = self.band.min(self.tuning.preset.bands.len().saturating_sub(1));
        self.state = Some(got);
    }
    /// Runs a command, then reads everything again.
    fn act(&mut self, job: impl FnOnce(&Sound) -> Result<String> + Send + 'static) {
        if std::mem::replace(&mut self.acting, true) { return; }
        self.stop_comparing();
        self.flush();
        self.next(|s| Some(Msg::Acted(job(s))));
    }
    fn use_equalizer(&mut self, peace: bool) {
        self.act(move |s| s.switch(peace).map(|_| if peace { "Peace's equalizer is in use." } else { "Desktopus' equalizer is in use." }.into()));
    }

    fn changed(&mut self) {
        // Saving puts the saved sound back, which ends a comparison.
        (self.engaged, self.playing) = (false, None);
        self.turn += 1;
        self.changes += 1;
        self.waiting = true;
        self.post.after(Duration::from_millis(150), Msg::Flush(self.changes));
    }
    fn flush(&mut self) {
        if !std::mem::take(&mut self.waiting) { return; }
        let (id, tuning) = (self.id.clone(), self.tuning.clone());
        if let Some(s) = &mut self.state { s.settings.outputs.insert(id.clone(), tuning.clone()); }
        self.next(move |s| s.save(&id, tuning).err().map(Msg::Failed));
    }
    fn stop_comparing(&mut self) {
        self.turn += 1;
        self.playing = None;
        if std::mem::take(&mut self.engaged) { self.next(|s| s.settle().err().map(Msg::Failed)); }
    }
    /// Plays one side of a comparison.
    fn hear(&mut self, pair: Pair, second: bool, what: Heard) {
        self.flush();
        self.engaged = true;
        self.turn += 1;
        let (id, turn, [a, b]) = (self.id.clone(), self.turn, pair);
        self.next(move |s| Some(Msg::Playing(turn, what, s.compare(&id, a, b, second))));
    }

    // ---- presets ----
    fn all_presets(&self) -> impl Iterator<Item = &Preset> { self.state.iter().flat_map(|s| s.ready_made.iter().chain(&s.settings.presets)) }
    fn named(&self, name: &str) -> Option<&Preset> { self.all_presets().find(|p| p.name == name) }
    /// The preset the sound is exactly like, or nothing.
    fn current(&self) -> Option<&Preset> { self.named(&self.tuning.preset.name).filter(|p| same(p, &self.tuning.preset)) }
    fn use_preset(&mut self, preset: Preset) {
        self.tuning = Tuning { on: true, preset };
        self.band = 0;
        self.changed();
    }
    fn by_name(&mut self, name: &str) { if let Some(p) = self.named(name).cloned() { self.notes.clear(); self.use_preset(p); } }
    /// Imports a preset and keeps it under a name that is still free.
    fn bring(&mut self, read: impl FnOnce(&Sound) -> Result<Import> + Send + 'static) {
        self.flush();
        let taken: Vec<String> = self.all_presets().map(|p| p.name.to_lowercase()).collect();
        self.next(move |s| Some(Msg::Brought(read(s).and_then(|mut got| {
            let base: String = if got.preset.name.is_empty() { "Imported" } else { &got.preset.name }.chars().take(55).collect();
            for i in 2.. {
                if !got.preset.name.is_empty() && !taken.contains(&got.preset.name.to_lowercase()) { break; }
                got.preset.name = format!("{base} {i}");
            }
            s.keep_preset(got.preset.clone())?;
            Ok(got)
        }))));
    }

    // ---- what is on screen ----
    fn equalizer_tab(&self, state: &State) -> Vec<Item> {
        let p = &self.tuning.preset;
        let more = action("more", "Add band").disabled(p.bands.len() >= MOST_BANDS);
        let slider = |id: &str, label: &str, v: f64, low: f64, high: f64| Item::slider(id, label, v, low..=high, 0.5).show(db);
        let now = if self.tuning.on { self.current().map_or("", |c| &c.name) } else { "" };
        let (curve, band) = (p.clone(), self.band);
        let mut out = vec![
            Item::segmented("chips", "", now, choices(state.ready_made.iter().take(CHIPS).map(|x| (&*x.name, &*x.name)))),
            Item::own("curve", move |t, _| controls::eq(t, &curve, band)),
        ];
        if let Some(b) = p.bands.get(band) {
            let kind = KINDS.iter().find(|k| k.0 == b.kind).map_or("", |k| k.1);
            let number = |id: &'static str, label, v: f64, off| Field { id, label, off, secret: false, width: 0.0, text: match &self.typed { Some((f, s)) if f == id => s.clone(), _ => plain((v * 100.0).round() / 100.0) } };
            let exact = Arc::new([number("freq", "Hz", b.freq, false), number("gain", "dB", b.gain, is_pass(b)), number("q", "Q", b.q, false)]);
            let mut i = Item::select("band", format!("Band {}", band + 1), kind, choices(KINDS.iter().map(|k| (k.1, k.2))));
            if let kit::Kind::Select { items, .. } = &mut i.kind {
                items.push(Item::own("exact", move |t, _| controls::fields(t, &*exact)));
                items.push(Item::actions("do", "", vec![action("switch", if b.on { "Turn off" } else { "Turn on" }), action("remove", "Remove"), more]));
            }
            out.push(i);
        } else { out.push(Item::actions("do", "", vec![more])); }
        let level = p.level();
        out.extend([
            slider("bass", "Bass", p.bass, -12.0, 12.0), slider("treble", "Treble", p.treble, -12.0, 12.0),
            slider("preamp", "Level", p.preamp, -24.0, 0.0).note(if level < p.preamp { format!("Plays at {}, so the boosts have room and nothing clips.", db(level)) } else { String::new() }),
            Item::toggle("on", "Equalizer on for this output", self.tuning.on),
        ]);
        out
    }
    /// Both sides. A preset that is gone counts as off.
    fn sides(&self) -> [Side; 2] { self.sides.clone().map(|s| match &s { Side::Named(n) if self.named(n).is_none() => Side::Off, _ => s }) }
    fn pair(&self) -> Pair { self.sides().map(|s| match s { Side::Off => None, Side::Now => Some(self.tuning.preset.clone()), Side::Named(n) => self.named(&n).cloned() }) }
    fn compare_tab(&self, state: &State) -> Vec<Item> {
        let ready = ours(state) && self.output().is_some_and(|o| o.attached == Attached::Yes);
        let sides = self.sides();
        let values: Vec<Side> = [Side::Now, Side::Off].into_iter().chain(self.all_presets().map(|p| Side::Named(p.name.clone()))).collect();
        let mut out = vec![];
        if !ready { out.push(Item::sentence("why", if ours(state) { "Comparing needs an output that Equalizer APO is set up for." } else { "Comparing works once Desktopus' equalizer is the one in use." })); }
        for (i, s) in sides.iter().enumerate() { out.push(Item::select(format!("side-{i}"), format!("Sound {}", ["A", "B"][i]), s.id(), choices(values.iter().map(|v| (v.id(), v.name()))))); }
        let mut buttons = vec![action("a", "A").pressed(self.playing == Some(0)), action("b", "B").pressed(self.playing == Some(1))];
        if self.playing.is_some() { buttons.push(action("stop", "Stop")); }
        let mut listen = Item::own("listen", move |t, _| controls::big(t, &buttons, !ready)).disabled(!ready)
            .note(if self.playing.is_some() { format!("Equally loud: A at {}, B at {}.", db(self.levels[0]), db(self.levels[1])) } else { "Start some music first. Both play equally loud, because louder usually sounds better.".into() });
        listen.label = "Listen".into();
        out.push(listen);
        out.push(Item::actions("blind", "Blind test", vec![action("start", "Start the blind test")]).disabled(!ready || sides[0] == sides[1])
            .note(format!("{ROUNDS} short rounds without knowing which sound is playing. Then you see what your ears prefer.")));
        out
    }
    fn quiz_tab(&self, q: &Quiz) -> Vec<Item> {
        let round = q.picks.len();
        if round == ROUNDS {
            let (best, clear, winner) = q.outcome();
            let words = match winner {
                None => "You chose each one equally often. For your ears and this music they are equally good.".into(),
                Some(_) if clear => format!("You chose it in {best} of {ROUNDS} rounds, more than chance would give."),
                Some(w) => format!("You chose {} in {best} of {ROUNDS} rounds. That can still be chance.", q.names[w]),
            };
            let title = match winner { Some(w) if clear => format!("You prefer {}", q.names[w]), _ => "No clear winner".into() };
            let mut after = vec![];
            if let Some(w) = winner { after.push(action("use", if q.pair[w].is_some() { format!("Use {}", q.names[w]) } else { "Turn the equalizer off".into() }).primary()); }
            after.push(action("close", "Close"));
            return vec![Item::own("result", move |t, _| controls::step(t, &title, &words, Some((ROUNDS, ROUNDS)))), Item::actions("after", "", after)];
        }
        let both = q.heard == [true; 2];
        let sounds = [0, 1].map(|i| action(i.to_string(), format!("Sound {}", i + 1)).pressed(q.playing == Some(i)));
        let mut listen = Item::own("sounds", move |t, _| controls::big(t, &sounds, false));
        listen.label = "Listen".into();
        vec![
            Item::own("round", move |t, _| controls::step(t, &format!("Round {} of {ROUNDS}", round + 1), "Switch as often as you like. The two change places at random.", Some((round, ROUNDS)))),
            listen,
            Item::actions("prefer", "I prefer", [0, 1].map(|i| { let a = action(i.to_string(), format!("Sound {}", i + 1)); if both { a.primary() } else { a } }).into()).disabled(!both)
                .note(if both { "No difference? Choose either." } else { "Listen to both first." }),
            Item::actions("stop", "", vec![action("stop", "Stop the test")]),
        ]
    }
    fn presets_tab(&self, state: &State) -> Vec<Item> {
        let (own, now) = (&state.settings.presets, &self.tuning.preset);
        let mine = own.iter().any(|x| x.name == now.name);
        let current = self.current().map(|c| c.name.clone());
        let cards = |id: &str, label: &str, list: &[Preset]| {
            let (list, value) = (list.to_vec(), current.clone());
            let mut i = Item::own(id, move |t, _| controls::curves(t, &list, value.as_deref()));
            i.label = label.into();
            i
        };
        let mut out = vec![];
        if !self.notes.is_empty() { let words = format!("Desktopus cannot do the same for: {}", self.notes.join("; ")); out.push(Item::own("skipped", move |t, _| controls::step(t, "Not everything was copied", &words, None))); }
        if !own.is_empty() { out.push(cards("yours", "Yours", own)); }
        out.push(cards("ready", "Ready-made", &state.ready_made).note(self.current().map_or("", |c| &c.note)));
        let mut save = Item::entry("save", "Save your sound as a preset", "Name", "Save");
        if let kit::Kind::Entry { value, .. } = &mut save.kind && mine { *value = now.name.clone(); }
        out.push(save);
        out.push(Item::file("file", "Import", &["txt", "peace"], "Open a preset file").note("Reads AutoEq, Equalizer APO and Peace files."));
        if let Some(peace) = self.peace() {
            let mut i = Item::select("peace", "From Peace", peace, choices(state.peace_presets.iter().map(|n| (&**n, &**n))));
            if let kit::Kind::Select { items, .. } = &mut i.kind { items.push(Item::actions("copy", "", vec![action("copy", "Copy this preset")])); }
            out.push(i);
        }
        let mut last = vec![action("export", "Export your sound")];
        if mine { last.push(action("delete", format!("Delete {}", now.name)).disabled(self.acting)); }
        out.push(Item::actions("out", "", last));
        out
    }
    fn peace(&self) -> Option<&str> { let all = &self.state.as_ref()?.peace_presets; all.iter().find(|p| **p == self.peace).or(all.first()).map(|p| &**p) }
    fn volume(&self, o: &Output) -> Item { Item::slider("volume", "Volume", o.volume.unwrap_or(0.0).round().into(), 0.0..=100.0, 1.0).unit("%").part(self.part).disabled(o.volume.is_none()) }
    fn sound_tab(&self, state: &State, o: &Output) -> Vec<Item> {
        let mut out = vec![self.volume(o), Item::toggle("mute", "Mute", o.muted)];
        if state.folder.is_some() && state.has_peace {
            let now = match state.active { Active::Desktopus => "own", Active::Peace => "peace", _ => "" };
            out.push(Item::segmented("engine", "Equalizer in use", now, choices([("own", "Desktopus"), ("peace", "Peace")])).disabled(self.acting).note(if ours(state) { "Starting Peace may switch it on again." } else { "" }));
        }
        if state.folder.is_some() && state.has_more { out.push(Item::sentence("more", "Equalizer APO's config.txt holds more settings of its own. They work on top of this equalizer.")); }
        if state.can_undo { out.push(Item::actions("undo", "", vec![action("undo", "Undo changes to config.txt").disabled(self.acting)])); }
        out
    }
    fn send(&self, what: &str, job: impl FnOnce(&Sound, &str) -> Result<()> + Send + 'static) {
        let (shared, id, post) = (self.shared.clone(), self.id.clone(), self.post.clone());
        self.shared.volumes.put(format!("{id} {what}"), move |newest| { let done = job(&lock(&shared.sound), &id); if let Err(e) = done { post.send(Msg::Volume(e, newest())); } });
    }

    fn advice(&self) -> Option<(String, &'static str, Act)> {
        if !self.problem.is_empty() { return Some((self.problem.clone(), "Try again", Act::Reload)); }
        let (state, output) = (self.state.as_ref()?, self.output()?);
        if self.quiz.is_some() { return None; }
        let (words, label, act) = if state.folder.is_none() { ("The equalizer needs Equalizer APO, a free program. Install it, choose this output in its Device Selector, restart and come back.", "Open its website", Act::Site) }
            else if state.active == Active::Both { ("Desktopus and Peace are both on, so their changes add up.", "Use only Desktopus", Act::Use) }
            else if output.attached == Attached::No { ("The equalizer cannot be heard here yet. Open Device Selector from the Start menu, tick this output and restart the computer.", "Check again", Act::Reload) }
            else if output.attached == Attached::EnhancementsOff { ("Audio enhancements are off for this output, and that stops the equalizer. Turn them on in Windows under Settings, System, Sound.", "Check again", Act::Reload) }
            else if ours(state) { return None; }
            else if state.active == Active::Peace { ("Peace is your equalizer now. Desktopus can take over: it keeps a copy of config.txt and only pauses Peace.", "Use Desktopus", Act::Use) }
            else { ("The equalizer is off. Desktopus keeps a copy of config.txt before it adds its line.", "Use Desktopus", Act::Use) };
        Some((words.into(), label, act))
    }

    fn band_event(&mut self, item: &str, e: &Event) {
        let p = &mut self.tuning.preset;
        match (item, e) {
            ("curve", Event::Own(what, v)) => {
                let Some(i) = v.first().map(|i| *i as usize).filter(|i| *i < p.bands.len()) else { return };
                self.band = i;
                match (&**what, &v[1..]) {
                    ("edit", [freq, gain]) => (p.bands[i].freq, p.bands[i].gain) = (f64::from(*freq).round(), math::tenth((*gain).into())),
                    ("remove", _) => { p.bands.remove(i); }
                    _ => return,
                }
            }
            ("band", Event::Pick(kind)) => if let (Some(b), Some(k)) = (p.bands.get_mut(self.band), KINDS.iter().find(|k| k.1 == kind)) { b.kind = k.0; if is_pass(b) { b.gain = 0.0; } },
            ("exact", Event::Own(typed, _)) => {
                let (Some((id, words)), Some(b)) = (typed.split_once('='), p.bands.get_mut(self.band)) else { return };
                let words: String = words.replace(',', ".").chars().filter(|c| c.is_ascii_digit() || "+-.".contains(*c)).take(9).collect();
                let number = words.parse::<f64>().ok();
                self.typed = Some((id.into(), words));
                let Some(v) = number else { return };
                match id { "freq" => b.freq = v.clamp(10.0, 20000.0), "gain" => b.gain = v.clamp(-30.0, 30.0), _ => b.q = v.clamp(0.1, 30.0) }
            }
            ("do", Event::Pick(what)) => match &**what {
                "more" if p.bands.len() < MOST_BANDS => { p.bands.push(Band::new(preset::Kind::Peak, 1000.0, 0.0, 1.0)); self.band = p.bands.len() - 1; }
                "switch" => if let Some(b) = p.bands.get_mut(self.band) { b.on = !b.on; },
                "remove" if self.band < p.bands.len() => { p.bands.remove(self.band); }
                _ => return,
            },
            _ => return,
        }
        self.band = self.band.min(self.tuning.preset.bands.len().saturating_sub(1));
        self.changed();
    }
    fn quiz_event(&mut self, item: &str, picked: &str) {
        let Some(q) = &mut self.quiz else { return };
        let (round, i) = (q.picks.len(), usize::from(picked == "1"));
        match (item, picked) {
            // Side A is sound 1 in about half of the rounds.
            ("sounds", _) if round < ROUNDS => { let (pair, second) = (q.pair.clone(), q.first[round] == (i == 1)); self.hear(pair, second, Heard::Quiz(i)); }
            ("prefer", _) if round < ROUNDS && q.heard == [true; 2] => {
                q.picks.push(if q.first[round] { i } else { 1 - i });
                (q.heard, q.playing) = ([false; 2], None);
                self.turn += 1;
                if round + 1 == ROUNDS { self.stop_comparing(); }
            }
            ("after", "use") => {
                let Some(w) = q.outcome().2 else { return };
                match self.quiz.take().and_then(|mut q| q.pair[w].take()) { Some(p) => self.use_preset(p), None => { self.tuning.on = false; self.changed(); } }
            }
            ("after" | "stop", _) => { self.stop_comparing(); self.quiz = None; }
            _ => {}
        }
    }
}
impl Quiz {
    /// Rounds won by the better one, whether that beats chance, and which one it is.
    fn outcome(&self) -> (usize, bool, Option<usize>) {
        let wins = self.picks.iter().filter(|p| **p == 0).count();
        let (best, _, clear) = math::verdict(wins, ROUNDS);
        (best, clear, match (wins * 2).cmp(&ROUNDS) { std::cmp::Ordering::Equal => None, std::cmp::Ordering::Greater => Some(0), _ => Some(1) })
    }
}

/// Opens Equalizer APO's own site in the browser. The address is fixed.
fn site() -> Result<()> {
    // With its full path, so that no other explorer.exe can take its place.
    let windows = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    std::process::Command::new(std::path::Path::new(&windows).join("explorer.exe")).arg("https://sourceforge.net/projects/equalizerapo/").spawn().map(|_| ()).map_err(|e| e.to_string())
}

impl Page for Speakers {
    fn tabs(&self) -> Vec<Tab> {
        let (Some(s), Some(_)) = (&self.state, self.output()) else { return vec![Tab::new("equalizer", "Equalizer")] };
        if self.quiz.is_some() { return vec![Tab::new("compare", "Blind test")]; }
        let sound = Tab::new("sound", "Sound");
        if s.folder.is_none() { return vec![sound]; }
        vec![Tab::new("equalizer", "Equalizer").reset("Reset equalizer", same(&self.tuning.preset, &s.ready_made[0])), Tab::new("compare", "Compare"), Tab::new("presets", "Presets"), sound]
    }
    fn items(&self, tab: &str) -> Vec<Item> {
        let (Some(s), Some(o)) = (&self.state, self.output()) else { return if self.problem.is_empty() { vec![Item::sentence("reading", "Reading settings…")] } else { vec![] } };
        if let Some(q) = &self.quiz { return self.quiz_tab(q); }
        match tab {
            "sound" => self.sound_tab(s, o),
            _ if s.folder.is_none() => self.sound_tab(s, o),
            "compare" => self.compare_tab(s),
            "presets" => self.presets_tab(s),
            _ => self.equalizer_tab(s),
        }
    }
    fn quick(&self) -> Vec<Item> {
        let (Some(s), Some(o)) = (&self.state, self.output()) else { return vec![] };
        if s.folder.is_none() || !ours(s) { return vec![self.volume(o), Item::toggle("mute", "Mute", o.muted)]; }
        let now = self.current().filter(|_| self.tuning.on).map_or("", |c| &c.name);
        let mut all = if now.is_empty() { choices([("", if self.tuning.on { "Your own sound" } else { "Off" })]) } else { vec![] };
        all.extend(choices(s.ready_made.iter().map(|p| (&*p.name, &*p.name))));
        all.extend(s.settings.presets.iter().map(|p| Choice { id: p.name.clone(), label: p.name.clone(), group: "Yours".into(), disabled: false }));
        vec![self.volume(o), Item::select("preset", "Equalizer", now, all)]
    }
    fn event(&mut self, item: &str, e: Event, cx: &mut Cx) {
        // A number that is being typed keeps its letters until something else happens.
        if !(item == "exact" && matches!(e, Event::Own(..))) { self.typed = None; }
        if self.state.is_none() { return; }
        match (item, e) {
            ("curve" | "band" | "exact" | "do", e) => self.band_event(item, &e),
            ("chips" | "yours" | "ready", Event::Pick(n)) => self.by_name(&n),
            ("preset", Event::Pick(n)) => if !n.is_empty() { self.by_name(&n); },
            (_, Event::Slide(v)) if item == "bass" => { self.tuning.preset.bass = v; self.changed(); }
            (_, Event::Slide(v)) if item == "treble" => { self.tuning.preset.treble = v; self.changed(); }
            (_, Event::Slide(v)) if item == "preamp" => { self.tuning.preset.preamp = v; self.changed(); }
            ("on", Event::Toggle(on)) => { self.tuning.on = on; self.changed(); }
            ("side-0" | "side-1", Event::Pick(v)) => { self.sides = self.sides(); self.sides[usize::from(item == "side-1")] = Side::read(&v); self.stop_comparing(); }
            ("listen", Event::Pick(p)) => if p == "stop" { self.stop_comparing(); } else { let b = p == "b"; self.hear(self.pair(), b, Heard::Side(b.into())); },
            ("blind", _) => {
                self.stop_comparing();
                let random = std::hash::RandomState::new().build_hasher().finish();
                self.quiz = Some(Quiz { pair: self.pair(), names: self.sides().map(|s| s.in_text().into()), first: std::array::from_fn(|i| random >> i & 1 == 1), picks: vec![], heard: [false; 2], playing: None });
            }
            ("sounds" | "prefer" | "after" | "stop", Event::Pick(p)) => self.quiz_event(item, &p),
            ("save", Event::Submit(title)) => {
                let preset = Preset { name: title.clone(), note: String::new(), ..self.tuning.preset.clone() };
                self.next(|s| Some(Msg::Kept(title, s.keep_preset(preset))));
            }
            ("file", Event::File(name, bytes)) => {
                if bytes.len() > 1_000_000 { return cx.toast("This file is too large for a preset."); }
                let end = |s: &str, e: &str| if s.to_lowercase().ends_with(e) { s[..s.len() - e.len()].to_string() } else { s.to_string() };
                let short = [".txt", ".peace"].iter().find(|e| name.to_lowercase().ends_with(**e)).map_or(name.clone(), |e| end(&name, e));
                let name = end(&short, " parametriceq");
                self.bring(move |_| preset::import(&name, &String::from_utf8_lossy(&bytes)));
            }
            ("peace", Event::Pick(n)) => self.peace = n,
            ("copy", _) => if let Some(n) = self.peace().map(String::from) { self.bring(move |s| s.import_peace(&n)); },
            ("out", Event::Pick(p)) if p == "export" => { let p = self.tuning.preset.clone(); self.next(move |s| Some(Msg::Failed(s.export(&p).map_or_else(|e| e, |got| format!("Saved as {}", got.path))))); }
            ("out", _) => { let n = self.tuning.preset.name.clone(); self.act(move |s| s.delete_preset(&n).map(|_| "Preset deleted. The sound stays until you choose another one.".into())); }
            ("volume", Event::Slide(v)) => if let Some(o) = self.state.iter_mut().flat_map(|s| &mut s.outputs).find(|o| o.id == self.id) { o.volume = Some(v as f32); self.send("volume", move |s, id| s.set_volume(id, v as f32)); },
            ("mute", Event::Toggle(on)) => if let Some(o) = self.state.iter_mut().flat_map(|s| &mut s.outputs).find(|o| o.id == self.id) { o.muted = on; self.send("mute", move |s, id| s.set_muted(id, on)); },
            ("engine", Event::Pick(v)) => {
                let now = match self.state.as_ref().map(|s| s.active) { Some(Active::Desktopus) => "own", Some(Active::Peace) => "peace", _ => "" };
                if v != now { self.use_equalizer(v == "peace"); }
            }
            ("undo", _) => self.act(|s| s.undo().map(|exact| if exact { "config.txt is exactly as it was before Desktopus." } else { "Another program changed config.txt too, so Desktopus took out only its own changes." }.into())),
            _ => {}
        }
    }
    fn receive(&mut self, data: Box<dyn Any + Send>, cx: &mut Cx) {
        let Ok(msg) = data.downcast::<Msg>() else { return };
        match *msg {
            Msg::State(quiet, got) => self.take(quiet, got),
            Msg::Failed(e) => cx.toast(e),
            Msg::Flush(n) => if n == self.changes { self.flush(); },
            Msg::Acted(done) => { self.acting = false; cx.toast(done.unwrap_or_else(|e| e)); if !self.closed { self.reload(false); } }
            Msg::Kept(_, Err(e)) => cx.toast(e),
            Msg::Kept(title, Ok(())) => {
                cx.toast("Preset saved.");
                if self.closed { return; }
                (self.tuning.preset.name, self.tuning.preset.note) = (title, String::new());
                self.changed();
                self.flush();
                self.reload(false);
            }
            Msg::Brought(Err(e)) => cx.toast(e),
            Msg::Brought(Ok(got)) => {
                if self.closed { return; }
                let p = got.preset;
                if let Some(s) = &mut self.state { s.settings.presets.retain(|x| x.name != p.name); s.settings.presets.push(p.clone()); }
                self.notes = got.skipped;
                cx.toast(if p.bands.is_empty() { format!("Imported {}. It has a level but no bands.", p.name) } else { format!("Imported {}.", p.name) });
                self.use_preset(p);
            }
            Msg::Playing(_, _, Err(e)) => cx.toast(e),
            Msg::Playing(turn, what, Ok(levels)) => {
                if turn != self.turn { return; }
                self.levels = levels;
                match what { Heard::Side(i) => self.playing = Some(i), Heard::Quiz(i) => if let Some(q) = &mut self.quiz { q.playing = Some(i); q.heard[i] = true; } }
            }
            Msg::Volume(e, newest) => { cx.toast(e); if newest { self.reload(true); } }
        }
    }
    fn notice(&self, _: &str) -> Option<Notice> { self.advice().map(|(text, label, _)| Notice { text, action: Some(label.into()) }) }
    fn agree(&mut self, _: &str, cx: &mut Cx) {
        match self.advice() {
            Some((.., Act::Reload)) => self.reload(false),
            Some((.., Act::Site)) => if let Err(e) = site() { cx.toast(e); },
            Some((.., Act::Use)) => self.use_equalizer(false),
            None => {}
        }
    }
    fn reset(&mut self, _: &str, _: &mut Cx) { if let Some(p) = self.state.as_ref().map(|s| s.ready_made[0].clone()) { self.use_preset(p); } }
    fn status(&self) -> Option<String> {
        let idle = self.output().is_some_and(|o| !o.default);
        Some([&*self.connection, if idle { "not in use now" } else { "" }].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", "))
    }
    fn scene(&self) -> Scene {
        let o = self.output();
        Scene { on: Some(o.is_some_and(|o| !o.muted)), level: o.and_then(|o| if o.muted { Some(0.0) } else { o.volume }), ..Default::default() }
    }
    // Peace or the Windows volume may have changed in the meantime.
    fn focus(&mut self, _: &mut Cx) { if self.state.is_some() && !self.waiting && !self.engaged && self.quiz.is_none() { self.reload(true); } }
    fn unsaved(&self) -> bool { self.waiting || self.shared.queue.busy() || self.shared.volumes.busy() }
    fn leave(&mut self, _: &mut Cx) { self.closed = true; self.flush(); self.stop_comparing(); self.quiz = None; }
}
/// The window may drop a page without a word.
impl Drop for Speakers { fn drop(&mut self) { self.flush(); self.stop_comparing(); } }
