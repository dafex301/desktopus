//! What the pages for mice, keyboards and controllers share: rows that know what to do, and tabs made of them.
use crate::session::Session;
use desktopus_core::model::Change;
use kit::{Action, Choice, Event, Item, Kind, item::choices};
use std::rc::Rc;

type Run = Rc<dyn Fn(&mut Session, &Event)>;
/// An item and what happens when the user does something with it or with one of the items in it.
pub struct Row { pub item: Item, runs: Vec<(String, Run)> }
impl From<Item> for Row { fn from(item: Item) -> Self { Self { item, runs: vec![] } } }
impl Row {
    pub fn on(mut self, f: impl Fn(&mut Session, &Event) + 'static) -> Self { self.runs.push((self.item.id.clone(), Rc::new(f))); self }
    pub fn pick(self, f: impl Fn(&mut Session, &str) + 'static) -> Self { self.on(move |s, e| if let Event::Pick(id) = e { f(s, id) }) }
    pub fn slide(self, f: impl Fn(&mut Session, f64) + 'static) -> Self { self.on(move |s, e| if let Event::Slide(v) | Event::Release(v) = e { f(s, *v) }) }
    pub fn toggle(self, f: impl Fn(&mut Session, bool) + 'static) -> Self { self.on(move |s, e| if let Event::Toggle(v) = e { f(s, *v) }) }
    pub fn color(self, f: impl Fn(&mut Session, &str) + 'static) -> Self { self.on(move |s, e| if let Event::Color(v) = e { f(s, v) }) }
    pub fn submit(self, f: impl Fn(&mut Session, &str) + 'static) -> Self { self.on(move |s, e| if let Event::Submit(v) = e { f(s, v) }) }
    /// Puts rows into a fold or under a menu.
    pub fn under(mut self, rows: Vec<Row>) -> Self {
        if let Kind::Fold { items, .. } | Kind::Select { items, .. } = &mut self.item.kind {
            for r in rows { items.push(r.item); self.runs.extend(r.runs); }
        }
        self
    }
    pub fn has(&self, id: &str) -> bool { self.run(id).is_some() }
    pub fn run(&self, id: &str) -> Option<Run> { self.runs.iter().find(|r| r.0 == id).map(|r| r.1.clone()) }
}

/// What the reset button of a tab does.
#[derive(Clone)]
pub struct Undo { pub label: String, pub disabled: bool, pub changes: Vec<Change> }
/// A tab that works out its rows only when it is open: some devices have hundreds of settings.
pub struct Part { pub id: &'static str, pub label: String, pub camera: Option<[f32; 2]>, pub rows: Rc<dyn Fn(&Session) -> Vec<Row>>, pub reset: Option<Undo> }
pub fn tab(id: &'static str, label: impl Into<String>, rows: impl Fn(&Session) -> Vec<Row> + 'static, reset: Option<Undo>) -> Part {
    Part { id, label: label.into(), camera: None, rows: Rc::new(rows), reset }
}

/// Few short choices side by side, more as a menu.
pub fn choose(id: impl Into<String>, label: impl Into<String>, value: impl ToString, options: Vec<Choice>) -> Item {
    let short = options.len() <= 5 && options.iter().map(|o| o.label.chars().count() + 3).sum::<usize>() < 44;
    (if short { Item::segmented } else { Item::select })(id.into(), label.into(), value.to_string(), options)
}
/// Settings with odd steps, such as 30 seconds, 1, 2, 5 and 10 minutes, as a slider over the list.
pub fn steps(id: &str, label: &str, value: u16, list: &[u16], show: fn(u16) -> String, set: impl Fn(&mut Session, u16) + 'static) -> Row {
    let mut all = [list, &[value]].concat();
    all.sort_unstable();
    all.dedup();
    let words = all.clone();
    let at = move |all: &[u16], i: f64| all[(i.max(0.0) as usize).min(all.len() - 1)];
    let now = all.iter().position(|v| *v == value).unwrap_or(0);
    let item = Item::slider(id, label, now as f64, 0.0..=(all.len() - 1) as f64, 1.0).show(move |i| show(at(&words, i)));
    Row::from(item).slide(move |s, i| set(s, at(&all, i)))
}
/// Which modifiers are held together with a key.
pub fn hold<T: Copy + Into<u32>>(list: &[(&str, T)], held: impl Fn(T) -> bool) -> Vec<Action> {
    list.iter().map(|(label, bit)| kit::item::action((*bit).into().to_string(), *label).pressed(held(*bit))).collect()
}
/// Ctrl, Shift, Alt and Win as mice and USB reports count them.
pub const HID_MODS: [(&str, u8); 4] = [("Ctrl", 1), ("Shift", 2), ("Alt", 4), ("Win", 8)];
pub fn numbered(list: impl IntoIterator<Item = (impl ToString, impl Into<String>)>) -> Vec<Choice> { choices(list.into_iter().map(|(id, label)| (id.to_string(), label))) }
pub fn number<T: std::str::FromStr + Default>(id: &str) -> T { id.parse().unwrap_or_default() }

/// The keys a shortcut can hold, with the one it holds now.
pub fn plain_keys(s: &Session, most: u16, now: u16) -> Vec<Choice> {
    let keys = s.names.iter().filter(|n| (4..=most).contains(&n.code)).map(|n| Choice { id: n.code.to_string(), label: n.name.clone(), group: n.group.clone(), ..Default::default() });
    let mut all: Vec<_> = keys.collect();
    if !all.iter().any(|k| k.id == now.to_string()) { all.insert(0, Choice { id: now.to_string(), label: "Choose a key".into(), ..Default::default() }); }
    all
}

/// One key at a time: which one, and what it does out of hundreds of jobs.
pub struct Keymap {
    /// Starts the ids of all its rows.
    pub id: String,
    pub value: Option<String>,
    /// What the large key says.
    pub name: String,
    pub keys: Vec<Choice>,
    /// Id and name of what it does now.
    pub job: (String, String),
    pub jobs: Vec<Choice>,
    pub hold: Option<Vec<Action>>,
    /// Id, name and job of the keys that are different now.
    pub changed: Vec<(String, String, String)>,
    pub disabled: bool,
    pub hint: &'static str,
}
impl Keymap {
    pub fn rows(mut self, pick: impl Fn(&mut Session, &str) + Clone + 'static, set: impl Fn(&mut Session, &str) + 'static, flip: impl Fn(&mut Session, u16) + 'static) -> Vec<Row> {
        let id = |what: &str| format!("{}{what}", self.id);
        let mut keys = self.keys;
        if self.value.is_none() { keys.insert(0, Choice { label: "Choose a key".into(), disabled: true, ..Default::default() }); }
        let mut out: Vec<Row> = vec![Row::from(Item::select(id("which"), "Key", self.value.clone().unwrap_or_default(), keys)).pick(pick.clone())];
        if self.value.is_some() {
            let (name, does) = (self.name, self.job.1.clone());
            out.push(Item::own(id("cap"), move |t, _| crate::controls::cap(t, &name, &does)).into());
            // With Ctrl held it says "Ctrl+C" where the list has "C".
            match self.jobs.iter_mut().find(|j| j.id == self.job.0) { Some(j) => j.label = self.job.1, None => self.jobs.insert(0, Choice { id: self.job.0.clone(), label: self.job.1, ..Default::default() }) }
            out.push(Row::from(Item::select(id("job"), "Pressing this key does", self.job.0, self.jobs).disabled(self.disabled)).pick(set));
            if let Some(hold) = self.hold { out.push(Row::from(Item::actions(id("hold"), "Hold together with it", hold).disabled(self.disabled)).pick(move |s, bit| flip(s, number(bit)))); }
        }
        if !self.hint.is_empty() { out.push(Item::sentence(id("hint"), self.hint).into()); }
        if !self.changed.is_empty() {
            let all = self.changed.into_iter().map(|(id, label, job)| kit::item::action(id, format!("{label}: {job}"))).collect();
            out.push(Row::from(Item::actions(id("changed"), "Changed keys", all)).pick(pick));
        }
        out
    }
}
