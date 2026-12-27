//! Handing looks and effects to OBS Studio. One connection for all pages.
use crate::controls::{Field, fields};
use crate::live::lock;
use crate::studio::Shared;
use desktopus_core::studio::Kind;
use desktopus_core::studio::obs::{Applied, Effects, Status};
use kit::draw::option;
use kit::iced::Fill;
use kit::iced::widget::column;
use kit::item::{action, choices};
use kit::{Cx, Event, Item, Result};
use std::sync::Arc;

pub struct Obs {
    group: Kind,
    /// What people call the device, and what the system calls it.
    device: String,
    name: String,
    hardware: bool,
    shared: Arc<Shared>,
    source: String,
    pub applied: Option<Applied>,
    pub busy: bool,
    port: String,
    password: String,
}
/// What asking OBS brought.
#[derive(Default)]
pub struct Answer { /** A source that was opened, and what it holds. */ source: Option<(String, Option<Applied>)>, toast: Option<String> }

fn list(group: Kind, s: &Status) -> &Vec<String> { if group == Kind::Camera { &s.cameras } else { &s.microphones } }
/// Opens the only source there is.
fn only(shared: &Shared, group: Kind, a: &mut Answer) -> Result<()> {
    let status = lock(&shared.status).clone();
    if let Some([one]) = status.as_ref().map(|s| &list(group, s)[..]) { a.source = Some((one.clone(), None)); a.source = Some((one.clone(), Some(shared.system.obs_read(group, one)?))); }
    Ok(())
}
fn keep(shared: &Shared, status: Status) { *lock(&shared.status) = Some(Arc::new(status)); }

impl Obs {
    pub fn new(group: Kind, device: String, name: String, hardware: bool, shared: Arc<Shared>, cx: &Cx) -> Self {
        let port = cx.services.memory.get("obs-port").as_u64().unwrap_or(4455).to_string();
        let mut me = Self { group, device, name, hardware, shared, source: String::new(), applied: None, busy: false, port, password: String::new() };
        // OBS may have been closed, or changed, since the last visit.
        if !cx.quick && lock(&me.shared.status).is_some() {
            me.ask(cx, move |s, a| { *lock(&s.status) = s.system.obs_status().ok().map(Arc::new); only(s, group, a) });
        }
        me
    }
    /// Asks OBS something, one thing at a time. A lost connection brings the form back.
    fn ask(&mut self, cx: &Cx, job: impl FnOnce(&Shared, &mut Answer) -> Result<()> + Send + 'static) {
        if std::mem::replace(&mut self.busy, true) { return; }
        let shared = self.shared.clone();
        cx.work(move || {
            let mut a = Answer::default();
            if let Err(e) = job(&shared, &mut a) {
                a.toast = Some(e);
                let status = shared.system.obs_status().ok().map(Arc::new);
                *lock(&shared.status) = status;
            }
            a
        });
    }
    pub fn receive(&mut self, a: Answer, cx: &mut Cx) {
        self.busy = false;
        if let Some((source, applied)) = a.source { (self.source, self.applied) = (source, applied); }
        if let Some(t) = a.toast { cx.toast(t); }
    }
    fn port(&self) -> Option<u16> { self.port.parse().ok().filter(|p| *p > 0) }

    /// `what`: the button that hands over what the page has. `before` goes over it.
    pub fn items(&self, what: &str, before: Option<Item>) -> Vec<Item> {
        let Some(status) = lock(&self.shared.status).clone() else {
            let (password, port, off) = (self.password.clone(), self.port.clone(), self.busy || self.port().is_none());
            return vec![
                Item::sentence("how", "In OBS, open Tools, WebSocket Server Settings and turn the server on. Show Connect Info has the password. It is used once and never stored."),
                Item::own("login", move |t, _| column![
                    fields(t, &[Field { id: "password", label: "Password", text: password.clone(), off: false, secret: true, width: 0.0 }, Field { id: "port", label: "Port", text: port.clone(), off: false, secret: false, width: 96.0 }]),
                    option(t, "Connect to OBS", true, (!off).then(|| Event::Submit(String::new()))).width(Fill),
                ].spacing(14).into()),
            ];
        };
        let names = list(self.group, &status);
        let has = self.applied.as_ref().is_some_and(|a| !a.effects.is_empty());
        let camera = self.group == Kind::Camera;
        let mut out = vec![Item::text("obs", "OBS", format!("Connected, {}", status.version))];
        if names.is_empty() {
            out.push(Item::actions("create", format!("No {} source yet", if camera { "camera" } else { "microphone" }), if self.hardware { vec![action("add", "Add it to OBS").primary()] } else { vec![] }).disabled(self.busy)
                .note(if self.hardware { format!("Adds {} to the scene that is open in OBS. OBS then turns it on.", self.device) } else { "Add one in OBS, then connect again.".into() }));
        } else {
            let others = self.applied.as_ref().map_or(0, |a| a.others);
            out.push(Item::select("source", "Source in OBS", &*self.source, choices([("", "Choose")].into_iter().chain(names.iter().map(|n| (&**n, &**n))))).disabled(self.busy)
                .note(if others > 0 { format!("It has {others} other {}, which Desktopus leaves alone.", if others == 1 { "filter" } else { "filters" }) } else { String::new() }));
        }
        if !self.source.is_empty() {
            out.extend(before);
            out.push(Item::actions("apply", "", vec![action("apply", what).primary().disabled(self.applied.is_none())]).disabled(self.busy));
            out.push(Item::actions("change", "", vec![action("out", "Take it out"), action("use", "Use what OBS has")]).disabled(self.busy || !has));
        }
        if camera {
            out.push(match status.virtual_camera {
                None => Item::sentence("virtual", "This OBS has no virtual camera."),
                Some(on) => Item::toggle("virtual", "Virtual camera", on).disabled(self.busy).note("For Zoom, Discord and others: choose OBS Virtual Camera there."),
            });
        }
        out.push(Item::actions("leave", "", vec![action("leave", "Disconnect").disabled(self.busy)]));
        out
    }

    /// `wanted` gives the effects and the LUT they need. True: the page takes over what OBS already has.
    pub fn event(&mut self, item: &str, e: Event, wanted: impl FnOnce() -> (Effects, Option<(String, String)>), cx: &mut Cx) -> bool {
        let group = self.group;
        match (item, e) {
            ("login", Event::Own(field, _)) => match field.split_once('=') {
                Some(("password", v)) => self.password = v.into(),
                Some(("port", v)) => self.port = v.chars().filter(char::is_ascii_digit).take(5).collect(),
                _ => {}
            },
            ("login", Event::Submit(_)) => if let Some(port) = self.port() && !self.busy {
                let (password, services) = (std::mem::take(&mut self.password), cx.services.clone());
                self.ask(cx, move |s, a| {
                    keep(s, s.system.obs_connect(port, &password)?);
                    services.memory.set("obs-port", port);
                    only(s, group, a)
                });
            },
            ("create", _) => { let name = self.name.clone(); self.ask(cx, move |s, a| { keep(s, s.system.obs_create_source(group, &name)?); only(s, group, a) }); }
            ("source", Event::Pick(n)) if !self.busy => {
                (self.source, self.applied) = (n.clone(), None);
                self.ask(cx, move |s, a| { if !n.is_empty() { let got = s.system.obs_read(group, &n)?; a.source = Some((n, Some(got))); } Ok(()) });
            }
            ("apply", _) => self.apply(wanted(), "OBS has it. Every setting was checked.", cx),
            ("change", Event::Pick(p)) if p == "out" => self.apply(Default::default(), "Desktopus' filters are gone from this source.", cx),
            ("change", _) => return true,
            ("virtual", Event::Toggle(on)) => self.ask(cx, move |s, a| {
                let status = s.system.obs_virtual_camera(on)?;
                a.toast = Some(if status.virtual_camera == Some(true) { "The virtual camera is on." } else { "The virtual camera is off." }.into());
                keep(s, status);
                Ok(())
            }),
            ("leave", _) => self.ask(cx, |s, _| { s.system.obs_disconnect(); *lock(&s.status) = None; Ok(()) }),
            _ => {}
        }
        false
    }
    fn apply(&mut self, (effects, lut): (Effects, Option<(String, String)>), done: &'static str, cx: &Cx) {
        let (group, source) = (self.group, self.source.clone());
        self.ask(cx, move |s, a| {
            let got = s.system.obs_apply(group, &source, &effects, lut)?;
            *a = Answer { source: Some((source, Some(got))), toast: Some(done.into()) };
            Ok(())
        });
    }
}
