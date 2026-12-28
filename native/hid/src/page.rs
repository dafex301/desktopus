//! One open device.
use crate::parts::{Part, Row, tab};
use crate::session::{Hub, Note, One, Session, Want, asleep, connection};
use crate::{keyboard, macros, mouse, pad, settings};
use desktopus_core::definition::{Family, Kind, Labels};
use desktopus_core::model::Feature;
use desktopus_core::scan::{Found, Status};
use kit::page::{Away, Backups, Mail};
use kit::{Backup, Cx, Device, Event, Item, Notice, Page, Scene, Tab, item::action};
use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};

fn feature(f: &Feature) -> &'static str {
    match f {
        Feature::Dpi => "DPI", Feature::Polling => "polling rate", Feature::StageColors => "DPI lights", Feature::MouseButtons | Feature::Buttons => "buttons", Feature::Power => "power", Feature::Keys => "keys",
        Feature::Lighting => "lighting", Feature::Lights => "lights", Feature::Sticks => "sticks", Feature::Triggers => "triggers", Feature::Vibration => "vibration", Feature::Options => "swap and invert",
        Feature::Gyro => "motion", Feature::Curves => "stick response", Feature::Macros => "macros", Feature::Settings => "the settings by group",
    }
}
/// Why settings are closed until the user agrees.
pub fn consent(d: &Found) -> Option<String> {
    if !d.write_tested { return Some("Nobody has tried to change this model yet. Desktopus saves a backup first.".into()); }
    let mut open: Vec<&str> = vec![];
    for f in d.untried.iter().map(feature) { if !open.contains(&f) { open.push(f); } }
    let words = match &open[..] { [] => return None, [a] => a.to_string(), [a, b] => format!("{a} and {b}"), [all @ .., last] => format!("{}, and {last}", all.join(", ")) };
    Some(format!("Not tried on this model yet: {words}. Desktopus saves a backup first."))
}

fn hint(s: &Session) -> Option<Row> { (!s.d.hint.is_empty()).then(|| Item::sentence("hint", s.d.hint.clone()).into()) }
fn report() -> [Row; 2] {
    [Row::from(Item::actions("report", "", vec![action("report", "Save device report")])).pick(|s, _| s.wants.push(Want::Report)), Item::sentence("private", "It lists the USB id and channels. No serial number, nothing you typed.").into()]
}
/// Not supported yet, but perhaps it can be: an assistant that runs commands on this computer may add it.
fn open_for_help(d: &Found) -> bool { d.kind.is_some() && (matches!(d.status, Status::NeedsLayout | Status::ReadOnly | Status::Unknown) || (d.status == Status::Recognised && d.definition.is_none())) }
/// A name comes from the device, or from its maker. It must not be able to say more than a name.
fn plain_name(name: &str) -> String { name.chars().filter(|c| c.is_alphanumeric() || " -_.+()".contains(*c)).take(60).collect::<String>().trim().to_string() }
/// What the user hands to their assistant. `program` is where the app runs from.
pub fn for_ai(d: &Found, program: &str) -> String {
    let kind = match d.kind { Some(Kind::Mouse) => "mouse", Some(Kind::Keyboard) => "keyboard", Some(Kind::Controller) => "controller", None => "device" };
    let shell = if cfg!(windows) { format!("In PowerShell: & \"{program}\" guide | Out-String\nIn other shells: \"{program}\" guide") } else { format!("\"{program}\" guide") };
    format!("Help me add my {kind} to Desktopus, the app for my desk setup. It is connected to this computer and does not work with the app yet.\n\n\
        Name it reports: {}\nUSB id: {}\n\n\
        You need to run commands on this computer. If you cannot, say so and stop. First run this and follow what it prints:\n\n{shell}\n\n\
        Talk to the device only through that program. Ask me before you download anything or change a setting. Never send firmware, reset or pairing commands. If it needs a protocol that Desktopus does not know, tell me instead of guessing.", plain_name(&d.name), d.key)
}
fn ai_rows(s: &Session) -> Vec<Row> {
    if !open_for_help(&s.d) { return vec![]; }
    let words = if s.d.status == Status::NeedsLayout { "Your AI assistant can look for the layout file and add it." } else { "Your device is not available yet. Want to make it work yourself? Copy this to your AI assistant." };
    let more = if s.d.status == Status::NeedsLayout { "" } else { "It works best for relatives of devices Desktopus knows. A completely new protocol still needs code. " };
    vec![Item::sentence("ai-why", words).into(),
        Row::from(Item::actions("ai", "", vec![action("copy", "Copy for your AI")]).note(format!("For one that can run commands on this computer, such as Claude Code. {more}The text holds the name and USB id of the device and where Desktopus is installed."))).pick(|s, _| s.wants.push(Want::Copy))]
}
fn about_rows(s: &Session) -> Vec<Row> {
    let d = &s.d;
    let mut out = vec![];
    if let Some(state) = &s.state {
        out.extend(settings::facts(s));
        out.extend(state.firmware.as_ref().map(|f| Item::text("firmware", "Firmware", f).into()));
    }
    out.push(Item::text("usb", "USB id", &d.key).into());
    if s.state.is_some() && s.writable() && !(d.write_tested && d.untried.is_empty()) { out.push(Row::from(Item::toggle("allow", "Allow what nobody has tried", s.allowed())).toggle(|s, on| s.allow(on))); }
    if s.state.is_some() && matches!(s.family(), Some(Family::Beken1d57 | Family::Via)) { out.push(Row::from(Item::actions("again", "", vec![action("again", "Read it again")])).pick(|s, _| s.wants.push(Want::Read))); }
    out.extend(hint(s));
    if d.status != Status::NeedsLayout { out.extend(ai_rows(s)); }
    if d.kind == Some(Kind::Controller) && pad::labels(s) == Some(Labels::Nintendo) { out.push(Item::sentence("names", "Computers use Xbox names, so A and B can look swapped.").into()); }
    out.extend(report());
    out
}
fn about(s: &Session) -> Row { Row::from(Item::fold("about", "About this device", vec![])).under(about_rows(s)) }
fn layout(s: &Session) -> Vec<Row> {
    let import = Row::from(Item::file("layout", "Key layout", &["json"], "Open its VIA file")).on(|s, e| if let Event::File(_, bytes) = e {
        match String::from_utf8(bytes.clone()) { Ok(text) => s.wants.push(Want::Import(text)), Err(_) => s.toast("This is not a text file") }
    });
    std::iter::once(import).chain(ai_rows(s)).chain([about(s)]).collect()
}

fn parts(s: &Session) -> Vec<Part> {
    let plain = || vec![tab("device", "Device", |s| hint(s).into_iter().chain(ai_rows(s)).chain(report()).collect(), None)];
    let with_about = |mut all: Vec<Part>| {
        if let Some(last) = all.last_mut() { let rows = last.rows.clone(); last.rows = std::rc::Rc::new(move |s| { let mut r = rows(s); r.push(about(s)); r }); }
        all
    };
    match s.d.status {
        Status::Bluetooth => vec![],
        Status::NeedsLayout => vec![tab("layout", "Layout", layout, None)],
        Status::Unknown => plain(),
        Status::Recognised if s.d.kind == Some(Kind::Controller) => with_about(pad::tabs(s)),
        Status::Recognised => plain(),
        _ if s.state.is_none() => vec![],
        _ => {
            let all = [mouse::tabs, keyboard::tabs, macros::tabs, pad::tabs, settings::tabs].iter().flat_map(|f| f(s)).collect();
            let all = settings::fit(all);
            if all.is_empty() { vec![tab("device", "Device", about_rows, None)] } else { with_about(all) }
        }
    }
}
fn quick(s: &Session) -> Vec<Row> {
    if s.state.is_none() { return vec![]; }
    let mut all: Vec<Row> = [mouse::quick, keyboard::quick, pad::quick].iter().flat_map(|f| f(s)).collect();
    all.truncate(2);
    all
}

fn notice(s: &Session) -> Option<Notice> {
    let d = &s.d;
    let say = |text: &str| Some(Notice { text: text.into(), action: None });
    let again = s.gave_up.then(|| "Try again".to_string());
    match d.status {
        Status::Bluetooth => return say("Only the battery can be seen over Bluetooth. Use its cable or USB receiver to change settings."),
        Status::NeedsLayout => return say("Desktopus needs the layout of this keyboard. Its maker offers a VIA file for it."),
        Status::Recognised if d.kind == Some(Kind::Controller) => {
            let how = d.hint.find("To change settings,").and_then(|i| { let rest = &d.hint[i..]; Some(&rest[..=rest.find('.')?]) });
            return say(&format!("Live view only. {}", how.unwrap_or("Settings cannot be changed here.")));
        }
        _ if !s.readable() => return None,
        _ => {}
    }
    if s.state.is_none() {
        if asleep(s) {
            let wake = match d.kind { Some(Kind::Keyboard) => "Press any key on it", Some(Kind::Controller) => "Press Home on it", _ => "Move it" };
            return Some(Notice { text: format!("Asleep. {wake} to wake it up"), action: again });
        }
        return Some(Notice { text: s.problem.clone().unwrap_or("Reading its settings…".into()), action: again });
    }
    if let Some(away) = s.queue.away() { return say(if away.to_lowercase().contains("no longer connected") { "Not connected. Changes apply when it is back" } else { "Asleep. Changes apply when it wakes" }); }
    if d.status == Status::Asleep { return say("Asleep. Changes apply when it wakes"); }
    if d.status == Status::ReadOnly { return say("Read only. The settings of this model cannot be changed."); }
    if s.allowed() { return None; }
    Some(Notice { text: consent(d)?, action: Some("Allow".into()) })
}

struct Open { one: One, view: u64, told: Arc<AtomicBool>, watch: Option<u64>, /** The tab that was drawn last. */ shown: RefCell<String> }

pub fn open(hub: &Arc<Hub>, device: &Device, cx: &mut Cx) -> Box<dyn Page> {
    let Some(one) = hub.get(&device.id) else { return Box::new(Away) };
    let (view, told) = one.enter(cx.post.clone());
    let live = { let s = one.lock(); !cx.quick && s.d.kind == Some(Kind::Controller) && s.d.status != Status::Bluetooth };
    let watch = live.then(|| one.watch());
    Box::new(Open { one, view, told, watch, shown: RefCell::default() })
}

impl Open {
    /// Changes the session and does what that asks for. The window draws again anyway, so this page needs no word of it.
    fn act(&mut self, cx: &mut Cx, f: impl FnOnce(&mut Session)) {
        self.told.store(true, SeqCst);
        let wants = { let mut s = self.one.lock(); f(&mut s); std::mem::take(&mut s.wants) };
        for w in wants {
            match w {
                Want::Read => self.one.read(true),
                Want::Macros => self.one.load_macros(),
                Want::Active => self.one.look_again(),
                Want::Report => self.one.report(),
                Want::Copy => {
                    let program = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or("Desktopus".into());
                    cx.copy(for_ai(&self.one.lock().d, &program));
                    cx.toast("Copied. Paste it to your AI assistant.");
                }
                Want::Import(text) => self.one.import(text),
                Want::Tab(id) => cx.go_tab(id),
                Want::Item(id) => cx.pick(id),
            }
        }
        self.one.drive();
        self.told.store(false, SeqCst);
    }
    fn stop_watching(&mut self) { if let Some(w) = self.watch.take() { self.one.unwatch(w); } }
}

impl Page for Open {
    fn tabs(&self) -> Vec<Tab> {
        parts(&self.one.lock()).into_iter().map(|p| {
            let t = Tab { camera: p.camera, ..Tab::new(p.id, p.label) };
            match p.reset { Some(r) => t.reset(r.label, r.disabled), None => t }
        }).collect()
    }
    fn items(&self, tab: &str) -> Vec<Item> {
        self.shown.replace(tab.into());
        let s = self.one.lock();
        parts(&s).iter().find(|p| p.id == tab).map(|p| (p.rows)(&s).into_iter().map(|r| r.item).collect()).unwrap_or_default()
    }
    fn event(&mut self, item: &str, event: Event, cx: &mut Cx) {
        self.act(cx, |s| {
            if item != "dpi" || matches!(event, Event::Pick(_)) { mouse::finish_typing(s); }
            let run = parts(s).iter().find_map(|p| (p.rows)(s).iter().find_map(|r| r.run(item))).or_else(|| quick(s).iter().find_map(|r| r.run(item)));
            if let Some(run) = run { run(s, &event); }
        });
    }
    fn receive(&mut self, data: Mail, cx: &mut Cx) {
        let Ok(note) = data.downcast::<Note>() else { return };
        match *note {
            Note::Changed => self.told.store(false, SeqCst),
            Note::Toast(text) => cx.toast(text),
            Note::Refresh => cx.refresh(),
        }
    }
    fn quick(&self) -> Vec<Item> { quick(&self.one.lock()).into_iter().map(|r| r.item).collect() }
    fn quick_notice(&self) -> Option<String> {
        let s = self.one.lock();
        let quick = quick(&s);
        // What was never tried matters here only when it closes something that is shown.
        let open = !quick.is_empty() && quick.iter().all(|r| !r.item.disabled);
        notice(&s).filter(|n| !(open && n.action.as_deref() == Some("Allow"))).map(|n| n.text)
    }
    fn notice(&self, _: &str) -> Option<Notice> { notice(&self.one.lock()) }
    fn agree(&mut self, _: &str, cx: &mut Cx) {
        let Some(action) = self.notice("").and_then(|n| n.action) else { return };
        if action == "Allow" { self.act(cx, |s| s.allow(true)); } else { self.one.read(false); }
    }
    fn reset(&mut self, tab: &str, cx: &mut Cx) {
        self.act(cx, |s| {
            s.ui.typed = None;
            if let Some(undo) = parts(s).into_iter().find(|p| p.id == tab).and_then(|p| p.reset).filter(|r| !r.disabled) { s.set(undo.changes); }
        });
    }
    fn status(&self) -> Option<String> {
        let s = self.one.lock();
        let battery = s.d.battery.as_ref().or(s.state.as_ref().and_then(|s| s.battery.as_ref()));
        let first = if s.d.status == Status::Asleep { "Asleep".into() } else { connection(&s.d, s.family()) };
        Some(match battery { Some(b) => format!("{first}, battery {}%{}", b.percent, if b.charging { ", charging" } else { "" }), None => first })
    }
    fn scene(&self) -> Scene {
        let s = self.one.lock();
        if s.d.kind == Some(Kind::Controller) { return pad::scene(&s); }
        match &s.state { None => Scene::default(), Some(x) if x.keymap.is_some() || x.lighting.is_some() => keyboard::scene(&s), Some(_) => mouse::scene(&s) }
    }
    fn part(&mut self, part: &str, cx: &mut Cx) {
        self.act(cx, |s| if let Some(state) = &s.state {
            if s.d.kind == Some(Kind::Controller) { pad::on_part(s, part) } else if state.keymap.is_some() { keyboard::on_part(s, part) } else { mouse::on_part(s, part) }
        });
    }
    fn backups(&self) -> Option<Backups> {
        let (key, services) = { let s = self.one.lock(); s.state.as_ref().filter(|_| s.writable())?; (s.d.key.clone(), self.one.hub.services.clone()) };
        let (key2, services2) = (key.clone(), services.clone());
        Some(Backups {
            list: Arc::new(move || Ok(services.engine().store.backups(&key).into_iter().map(|b| Backup { id: b.file, saved_at: b.saved_at }).collect())),
            save: Arc::new(move || services2.engine().backup(&key2).map(drop)),
        })
    }
    fn restore(&mut self, backup: &str, _: &mut Cx) { self.one.restore(backup); }
    fn unsaved(&self) -> bool { self.one.lock().queue.unsaved() }
    fn leave(&mut self, cx: &mut Cx) {
        self.act(cx, |s| { mouse::finish_typing(s); macros::end(s, false); });
        self.stop_watching();
        self.one.leave(self.view);
    }
    /// A recording takes every key while its tab is open.
    fn key(&mut self, key: Option<(kit::iced::keyboard::key::Code, bool)>, cx: &mut Cx) -> bool {
        if self.one.lock().ui.take.is_none() { return false; }
        let shown = { let s = self.one.lock(); parts(&s).iter().any(|p| p.id == *self.shown.borrow() && (p.rows)(&s).iter().any(|r| r.has("macro"))) };
        self.act(cx, |s| match key {
            _ if !shown => macros::end(s, false),
            Some((code, down)) => if let Some(t) = &mut s.ui.take { t.press(code, down); },
            None => macros::end(s, true),
        });
        shown
    }
}
impl Drop for Open {
    /// Changes that wait are still written: the session goes on without a page.
    fn drop(&mut self) {
        self.stop_watching();
        self.one.leave(self.view);
        self.one.forget(self.view);
    }
}
