//! The screen of one device: its 3D model on the left, its settings on the right.
use crate::app::{App, Msg, Side};
use crate::artist::{Aim, Frame, Job};
use crate::home::{about, shadow};
use bytes::Bytes;
use iced::widget::{Stack, button, column, container, image, mouse_area, pin, row, space, stack, text};
use iced::{Center, Element, Fill, Padding, Point, Rectangle, Size, Task, mouse};
use kit::draw::{self, option, paint, plate, round};
use kit::page::{Notice, Scene};
use kit::{BOLD, Backup, Device, Event, Item, SEMI, Theme, iced, icon, item};
use scene::Spot;
use std::collections::HashSet;

const VIEWS: [&str; 5] = ["Angle", "Front", "Side", "Back", "Top"];
pub struct TabHead { id: String, label: String, camera: Option<[f32; 2]>, reset: Option<(String, bool)> }
pub struct Stage {
    pub device: Device, pub page: u64, tab: String, picked: Option<String>, view: Option<&'static str>, pub history: Option<Vec<Backup>>, /** Shows the ways to get more out of the device instead of its settings. */ pub custom: bool,
    // What the page said last.
    tabs: Vec<TabHead>, pub items: Vec<Item>, notice: Option<Notice>, status: String, scene: Scene, backups: bool,
    /// From 0, in the card, to 1, the whole window.
    pub k: f32, opening: bool, from: Rectangle, /** Milliseconds since the words may appear. */ ui: f32,
    picture: Option<(Rectangle, image::Handle)>, spots: Vec<(String, Option<Spot>)>, pub parts: HashSet<String>, pub moving: bool, /** Needs another picture. */ pub stale: bool, /** Its model cannot be shown. */ pub flat: bool, ms: f32,
    grab: Option<(Point, bool)>, over: Option<Option<String>>,
}
#[derive(Clone, Debug)]
pub enum StageMsg { Close, Step(isize), Tab(String), View(&'static str), Finish(String), Agree, Reset, Remove, Share, History, Custom, Move(Point), Down, Up, Zoom(mouse::ScrollDelta), Mark(String) }

fn ease(k: f32) -> f32 { if k < 0.5 { 4.0 * k.powi(3) } else { 1.0 - (2.0 - 2.0 * k).powi(3) / 2.0 } }
impl Stage { /// Nothing of the grid can be seen.
    pub fn covers(&self) -> bool { self.k == 1.0 && (self.picture.is_some() || self.flat) }
    pub fn grabbed(&self) -> bool { self.grab.is_some() } }

impl App {
    fn small(&self) -> bool { self.main.as_ref().is_some_and(|w| w.size.width <= 900.0) }
    /// The box the model sits in, next to the panel or above it.
    fn area(&self) -> Rectangle {
        let Size { width: w, height: h } = self.main.as_ref().map_or(Size::ZERO, |w| w.size);
        if w > 900.0 { Rectangle { x: (w - 480.0) * 0.07, y: h * 0.19, width: (w - 480.0) * 0.86, height: h * 0.64 } } else { Rectangle { x: 10.0, y: 130.0, width: w - 20.0, height: (h * 0.42 - 140.0).max(110.0) } }
    }
    /// Opens the screen of a device, from its card or from the screen of another one.
    pub fn enter(&mut self, id: &str) -> Task<Msg> {
        let list = self.shown();
        let Some(at) = list.iter().position(|d| d.id == id) else { return Task::none() };
        let (Some(from), Some(look)) = (self.box_of(id, true), self.looks.get(id).cloned()) else { return Task::none() };
        let d = list[at].clone();
        // It is only remembered so far. It opens by itself once it was found.
        if self.desk.waits(&d) { self.wanted = Some(d.id.clone()); return self.say(format!("Connecting to {}…", d.name)); }
        self.wanted = None;
        let (page, asked) = self.open(&d, false);
        let turn = self.tiles.get(&(crate::artist::Place::Home, d.id.clone())).map_or([0.0; 2], |t| t.now);
        for t in self.tiles.values_mut() { t.to = [0.0; 2]; }
        self.stop_scroll();
        self.desk.opened(&d.id);
        self.states[0].clear();
        self.over = None;
        let old = self.stage.take();
        let way = old.as_ref().map_or(0.0, |o| if o.device.id == d.id { 0.0 } else if list.iter().position(|x| x.id == o.device.id).is_some_and(|o| at < o) { -1.0 } else { 1.0 });
        let mut s = Stage { device: d.clone(), page, tab: String::new(), picked: None, view: Some("Angle"), history: None, custom: false, tabs: vec![], items: vec![], notice: None, status: String::new(), scene: Scene::default(), backups: false,
            k: 0.0, opening: true, from, ui: 0.0, picture: None, spots: vec![], parts: HashSet::new(), moving: true, stale: true, flat: false, ms: 0.0, grab: None, over: None };
        let mut left = Task::none();
        if let Some(o) = old {
            (s.k, s.ui, s.picture) = (o.k, o.ui, o.picture);
            left = self.leave(o.page);
        }
        self.stage = Some(s);
        self.artist.send(Job::Enter { look: Box::new(look), device: Box::new(d), way, turn: if way == 0.0 { turn } else { [0.0; 2] } });
        self.redraw();
        Task::batch([asked, left, self.send_scroll(), iced::widget::operation::snap_to(iced::widget::Id::new("items"), iced::widget::scrollable::RelativeOffset::START)])
    }
    /// Asks the page again what there is to see.
    pub fn redraw(&mut self) {
        let Some(s) = &mut self.stage else { return };
        let Some(page) = self.clients.get(&s.page).map(|c| &c.page) else { return };
        s.tabs = page.tabs().into_iter().map(|t| TabHead { id: t.id.into(), label: t.label, camera: t.camera, reset: t.reset.map(|r| (r.label, r.disabled)) }).collect();
        if !s.tabs.iter().any(|t| t.id == s.tab) { s.tab = s.tabs.first().map_or(String::new(), |t| t.id.clone()); }
        s.notice = page.notice(&s.tab).filter(|_| !s.custom);
        s.backups = page.backups().is_some();
        s.status = page.status().unwrap_or_else(|| { let mut w = about(&s.device); if let Some(b) = s.device.battery.as_ref().filter(|_| s.device.connected) { w += &format!(", battery {}%", b.percent); } w });
        s.items = match &s.history { _ if s.custom => custom(), Some(list) => history(list), None => page.items(&s.tab) };
        // Numbers tie a row to a place on the model.
        let numbered: Vec<&Item> = s.items.iter().filter(|i| i.part.as_ref().is_some_and(|p| s.parts.contains(p) || s.flat)).collect();
        let st = &mut self.states[0];
        st.numbers = numbered.iter().enumerate().map(|(n, i)| (i.id.clone(), n + 1)).collect();
        st.picked = s.picked.clone();
        let parts: Vec<String> = numbered.iter().filter_map(|i| i.part.clone()).collect();
        if !s.spots.iter().map(|p| &p.0).eq(&parts) { s.spots = parts.into_iter().map(|p| (p, None)).collect(); s.stale = true; }
        let mut scene = page.scene();
        if scene.picked.is_none() { scene.picked = s.items.iter().find(|i| Some(&i.id) == s.picked.as_ref()).and_then(|i| i.part.clone()); }
        if scene != s.scene || s.stale {
            s.scene = scene.clone();
            s.stale = true;
            let accent = Theme::device(self.desk.color(&s.device.id), self.dark).accent;
            self.artist.send(Job::Dress(Box::new(scene), crate::app::bytes(accent)));
        }
    }
    pub fn stage_moves(&self) -> bool {
        self.stage.as_ref().is_some_and(|s| !s.flat && (s.stale || s.moving) || if s.opening { s.k < 1.0 || s.ui < 350.0 } else { true })
    }
    pub fn stage_step(&mut self, ms: f32) -> Task<Msg> {
        let Some(s) = &mut self.stage else { return Task::none() };
        s.ms += ms;
        let ms = if self.still { 10_000.0 } else { ms };
        // The card waits until its place is taken.
        let was = s.k;
        if s.picture.is_some() || s.flat || !s.opening || s.k > 0.0 { s.k = (s.k + if s.opening { ms } else { -ms } / 560.0).clamp(0.0, 1.0); }
        // Also the very last step needs its picture.
        s.stale |= s.k != was;
        s.ui = if s.opening && s.k == 1.0 { (s.ui + ms).min(350.0) } else if !s.opening { (s.ui - ms).max(0.0) } else { s.ui };
        if !s.opening && s.k == 0.0 { self.stage = None; self.artist.send(Job::Leave); }
        Task::none()
    }
    /// The picture for the window as it is now.
    pub fn ask_stage(&mut self) {
        let area = self.area();
        let small = self.small();
        let Some(w) = &self.main else { return };
        let (q, size) = (w.q, w.size);
        let ground = self.stage.as_ref().map(|s| crate::app::bytes(self.color(&s.device.id).tint));
        let Some(s) = &mut self.stage else { return };
        if s.flat || !(s.stale || s.moving || s.k < 1.0) { return; }
        let e = ease(s.k);
        let f = s.from;
        let z = 1.0 - e;
        // The window that opens, in real pixels.
        let (x0, y0) = ((f.x * z * q).round(), (f.y * z * q).round());
        let (right, bottom) = if s.k < 1.0 { ((size.width - f.x - f.width) * z, (size.height - f.y - f.height) * z) } else if small { (0.0, size.height * 0.58 - 30.0) } else { (464.0, 0.0) };
        let (x1, y1) = (((size.width - right) * q).round(), ((size.height - bottom) * q).round());
        let mix = |a: f32, b: f32| a + (b - a) * e;
        let rect = [mix(f.x, area.x) * q - x0, mix(f.y + 6.0, area.y) * q - y0, mix(f.width, area.width) * q, mix(f.height - 92.0, area.height) * q];
        let frame = Frame { ms: std::mem::take(&mut s.ms), w: (x1 - x0).max(8.0) as usize, h: (y1 - y0).max(8.0) as usize, at: [x0 / q, y0 / q], rect, radius: 28.0 * z * q, ground: ground.unwrap(), parts: s.spots.iter().map(|p| p.0.clone()).collect(), away: !s.device.connected, q };
        s.stale = false;
        self.ask_frame(frame);
    }
    pub fn drawn(&mut self, f: Frame, pixels: Bytes, moving: bool, spots: Vec<Option<Spot>>) {
        let Some(s) = &mut self.stage else { return };
        s.picture = Some((Rectangle { x: f.at[0], y: f.at[1], width: f.w as f32 / f.q, height: f.h as f32 / f.q }, image::Handle::from_rgba(f.w as u32, f.h as u32, pixels)));
        s.moving = moving;
        for (p, spot) in f.parts.iter().zip(spots) { if let Some(mine) = s.spots.iter_mut().find(|x| x.0 == *p) { mine.1 = spot.map(|s| Spot { x: s.x / f.q + f.at[0], y: s.y / f.q + f.at[1], ..s }); } }
    }
    /// The artist knows what is under the pointer.
    pub fn picked(&mut self, on: Option<Option<String>>, click: bool) -> Task<Msg> {
        let Some(s) = &mut self.stage else { return Task::none() };
        s.over = on.clone();
        let (true, Some(Some(part))) = (click, on) else { return Task::none() };
        match s.items.iter().find(|i| i.part.as_ref() == Some(&part)).map(|i| i.id.clone()) {
            Some(id) => self.pick(&id),
            None => { let page = s.page; self.with(page, |p, cx| p.part(&part, cx)) }
        }
    }

    pub fn tab(&mut self, id: &str) -> Task<Msg> {
        let Some(s) = &mut self.stage else { return Task::none() };
        (s.tab, s.picked, s.history, s.custom) = (id.into(), None, None, false);
        if let Some(c) = s.tabs.iter().find(|t| t.id == id).and_then(|t| t.camera) { s.view = None; self.artist.send(Job::Aim(Aim::Pose(c))); }
        else if s.view != Some("Angle") { s.view = Some("Angle"); self.artist.send(Job::Aim(Aim::View("Angle"))); }
        s.moving = true;
        self.redraw();
        iced::widget::operation::snap_to(iced::widget::Id::new("items"), iced::widget::scrollable::RelativeOffset::START)
    }
    pub fn pick(&mut self, id: &str) -> Task<Msg> {
        let Some(s) = &mut self.stage else { return Task::none() };
        let Some(at) = s.items.iter().position(|i| i.id == id) else { return Task::none() };
        (s.picked, s.view) = (Some(id.into()), None);
        if let Some(p) = &s.items[at].part { s.moving = true; self.artist.send(Job::Aim(Aim::Part(p.clone()))); }
        let far = at as f32 / (s.items.len().max(2) - 1) as f32;
        self.redraw();
        iced::widget::operation::snap_to(iced::widget::Id::new("items"), iced::widget::scrollable::RelativeOffset { x: 0.0, y: far })
    }

    pub fn stage_msg(&mut self, m: StageMsg) -> Task<Msg> {
        let area = self.area();
        let (width, q) = self.main.as_ref().map_or((1.0, 1.0), |w| (w.size.width, w.q));
        let Some(s) = &mut self.stage else { return Task::none() };
        match m {
            StageMsg::Close => {
                (s.opening, s.grab, s.history, s.scene) = (false, None, None, Scene::default());
                let (page, id) = (s.page, s.device.id.clone());
                self.artist.send(Job::Aim(Aim::View("Angle")));
                self.artist.send(Job::Dress(Box::default(), [0; 3]));
                let left = self.leave(page);
                // Its card may be gone.
                if let Some(b) = self.box_of(&id, true) { if let Some(s) = &mut self.stage { s.from = b; } } else { self.stage = None; self.artist.send(Job::Leave); }
                return Task::batch([left, self.send_scroll()]);
            }
            StageMsg::Step(by) => {
                let here = s.device.id.clone();
                let list = self.shown();
                let at = list.iter().position(|d| d.id == here).unwrap_or(0) as isize;
                if list.len() > 1 { let id = list[(at + by).rem_euclid(list.len() as isize) as usize].id.clone(); return self.enter(&id); }
            }
            StageMsg::Tab(id) => return self.tab(&id),
            StageMsg::View(v) => { (s.view, s.picked, s.moving) = (Some(v), None, true); self.artist.send(Job::Aim(Aim::View(v))); self.redraw(); }
            StageMsg::Finish(id) => {
                let d = s.device.clone();
                scene::choose(&d, &id, &self.services.memory);
                self.dress();
                self.again();
            }
            StageMsg::Agree => { let (page, tab) = (s.page, s.tab.clone()); return self.with(page, |p, cx| p.agree(&tab, cx)); }
            StageMsg::Reset => { let (page, tab) = (s.page, s.tab.clone()); return self.with(page, |p, cx| p.reset(&tab, cx)); }
            StageMsg::Remove => {
                let d = s.device.clone();
                let shut = self.stage_msg(StageMsg::Close);
                self.stage = None;
                self.artist.send(Job::Leave);
                self.desk.show(&d.id, false);
                self.dress();
                let said = self.say(format!("{} removed", d.name));
                if let Some(t) = &mut self.toast { t.offer = Some(crate::app::Offer::Undo(d.id)); }
                return Task::batch([shut, said]);
            }
            StageMsg::Share => {
                let (services, d, look) = (self.services.clone(), s.device.clone(), self.looks.get(&s.device.id).cloned());
                std::thread::spawn(move || {
                    let said = desk::share::downloads().and_then(|to| desk::share::share(&services, &crate::app::Files, &d, look.filter(|l| l.exact).and_then(|l| l.model).as_deref(), &to)).unwrap_or_else(|e| e);
                    crate::app::post(Msg::Toast(said));
                });
            }
            StageMsg::History => {
                s.custom = false;
                if s.history.take().is_some() { self.redraw(); return Task::none(); }
                self.load_history(None);
            }
            StageMsg::Custom => {
                (s.custom, s.history, s.picked) = (!s.custom, None, None);
                self.redraw();
                return iced::widget::operation::snap_to(iced::widget::Id::new("items"), iced::widget::scrollable::RelativeOffset::START);
            }
            StageMsg::Down => { s.grab = Some((self.at, false)); self.artist.send(Job::Grab); }
            StageMsg::Move(p) => {
                self.at = p;
                if let Some((from, far)) = &mut s.grab {
                    if !*far && (p.x - from.x).hypot(p.y - from.y) > 5.0 { *far = true; s.view = None; }
                    if *far { s.moving = true; self.artist.send(Job::Drag([-(p.x - from.x) * 7.0 / width, -(p.y - from.y) * 7.0 / width])); }
                } else if let Some((r, _)) = s.picture.as_ref().filter(|r| s.k == 1.0 && r.0.contains(p)) {
                    self.artist.send(Job::Pick([(p.x - r.x) * q, (p.y - r.y) * q], false));
                }
            }
            // Not dragged: a click on the model.
            StageMsg::Up => if let Some((p, false)) = s.grab.take() && let Some((r, _)) = &s.picture { self.artist.send(Job::Pick([(p.x - r.x) * q, (p.y - r.y) * q], true)); },
            StageMsg::Zoom(d) => if s.over.is_some() {
                let y = match d { mouse::ScrollDelta::Lines { y, .. } => y * 100.0, mouse::ScrollDelta::Pixels { y, .. } => y };
                s.moving = true;
                let p = self.at;
                self.artist.send(Job::Zoom((y * 0.0015).exp(), [(p.x - area.x - area.width / 2.0) * q, (p.y - area.y - area.height / 2.0) * q]));
            },
            StageMsg::Mark(id) => return self.pick(&id),
        }
        Task::none()
    }

    // ---- backups ----

    /// Does `job` first, says what came of it, and reads the list.
    fn load_history(&mut self, save: Option<&'static str>) {
        let Some(b) = self.stage.as_ref().and_then(|s| self.clients.get(&s.page)).and_then(|c| c.page.backups()) else { return };
        std::thread::spawn(move || {
            if let Some(done) = save { crate::app::post(Msg::Toast(match (b.save)() { Ok(()) => done.into(), Err(e) => e })); }
            crate::app::post(Msg::History(crate::app::Parcel::new((b.list)())));
        });
    }
    pub fn history(&mut self, r: kit::Result<Vec<Backup>>) -> Task<Msg> {
        match r { Ok(list) => { if let Some(s) = &mut self.stage { (s.history, s.custom) = (Some(list), false); } self.redraw(); Task::none() } Err(e) => self.say(e) }
    }
    pub fn history_event(&mut self, id: &str, e: Event) -> Task<Msg> {
        let Event::Pick(what) = e else { return Task::none() };
        if id == "save" { self.load_history(Some("Backup saved")); return Task::none(); }
        let Some(page) = self.stage.as_ref().map(|s| s.page) else { return Task::none() };
        self.with(page, |p, cx| p.restore(&what, cx))
    }

    pub fn custom_event(&mut self, id: &str) -> Task<Msg> {
        if id == "guide" { return match desk::visit(desk::GUIDE) { Ok(()) => Task::none(), Err(e) => self.say(e) }; }
        let Some(s) = &self.stage else { return Task::none() };
        let program = kit::page::program();
        let text = self.clients.get(&s.page).and_then(|c| c.page.for_ai(&program)).unwrap_or_else(|| kit::page::customize(&s.device.kind, &s.device.name, None, &program));
        Task::batch([iced::clipboard::write(text), self.say("Copied. Paste it to your AI assistant.")])
    }

    // ---- what it looks like ----

    pub fn view_stage<'a>(&'a self, s: &'a Stage) -> Element<'a, Msg> {
        let t = self.color(&s.device.id);
        let mut all: Stack<'_, Msg> = stack![];
        if s.covers() { all = all.push(container(space()).width(Fill).height(Fill).style(move |_: &iced::Theme| plate(t.tint, 0.0))); }
        if let Some((r, p)) = &s.picture {
            let hand = if s.grab.is_some_and(|g| g.1) { mouse::Interaction::Grabbing } else { match &s.over { Some(Some(_)) => mouse::Interaction::Pointer, Some(None) => mouse::Interaction::Grab, None => mouse::Interaction::None } };
            let picture = image(p.clone()).width(r.width).height(r.height).filter_method(image::FilterMethod::Nearest);
            all = all.push(pin(mouse_area(picture).on_press(Msg::Stage(StageMsg::Down)).on_scroll(|d| Msg::Stage(StageMsg::Zoom(d))).interaction(hand)).x(r.x).y(r.y));
        }
        if s.ui > 0.0 { all = all.push(self.view_words(s, t)); }
        all.into()
    }
    fn view_words<'a>(&'a self, s: &'a Stage, t: Theme) -> Element<'a, Msg> {
        let Some(w) = &self.main else { return space().into() };
        let small = self.small();
        let seen = (s.ui / 250.0).min(1.0);
        let seen = seen * seen * (3.0 - 2.0 * seen);
        let t = t.fade(seen);
        let go = |m: StageMsg| Msg::Stage(m);
        let edge = if small { 16.0 } else { 36.0 };
        let left = if small { w.size.width } else { w.size.width - 464.0 };
        let back = button(row![icon::icon(icon::BACK, 24.0, t.text), text("All devices").size(15).font(SEMI)].spacing(6).align_y(Center)).height(48).padding(Padding { left: 10.0, right: 18.0, top: 12.0, bottom: 12.0 }).on_press(go(StageMsg::Close)).style(move |_: &iced::Theme, _| paint(t.panel, t.text, 24.0, false));
        let mut steps = row![].spacing(8);
        if s.device.connected {
            let on = s.custom;
            steps = steps.push(button(text("Customize").size(15).font(SEMI)).height(48).padding([14, 18]).on_press(go(StageMsg::Custom)).style(move |_: &iced::Theme, _| paint(if on { t.accent } else { t.panel }, if on { t.on_accent } else { t.text }, 24.0, false)));
        }
        let steps = steps.extend([round(t, t.panel, icon::BACK, go(StageMsg::Step(-1))), round(t, t.panel, icon::NEXT, go(StageMsg::Step(1))), self.dark_button(t)]);
        let head = row![back, space().width(Fill), steps].width(left - edge - if small { 16.0 } else { 24.0 });
        let size = if small { 34.0 } else if s.device.name.chars().count() > 18 { 38.0 } else { 56.0 };
        let title = column![text(s.device.name.clone()).size(size).font(SEMI).color(t.text).line_height(1.12), text(s.status.clone()).size(17).color(t.muted)].spacing(4).width(left - 64.0);
        let mut all: Stack<'_, Msg> = stack![space().width(Fill).height(Fill), pin(head).x(edge).y(if small { 16.0 } else { 24.0 }), pin(title).x(if small { 20.0 } else { 40.0 }).y(if small { 78.0 } else { 88.0 })];

        if !small && !s.flat { all = all.push(container(self.view_bar(s, t)).width(left).height(Fill).align_x(Center).align_y(iced::Bottom).padding(Padding { bottom: 24.0, ..Default::default() })); }
        let many = s.spots.len() > 8;
        let (side, words) = if many { (26.0, 14.0) } else { (34.0, 15.0) };
        for (n, (part, spot)) in s.spots.iter().enumerate() {
            let Some(p) = spot.filter(|p| p.front || !many) else { continue };
            let Some(id) = s.items.iter().find(|i| i.part.as_ref() == Some(part)).map(|i| i.id.clone()) else { continue };
            let on = s.picked.as_ref() == Some(&id);
            let a = if p.front { 1.0 } else { 0.35 };
            let (bg, fg) = if on { (t.accent, t.on_accent) } else if self.dark { (t.text, t.panel) } else { (t.panel, t.text) };
            let mark = button(container(text(n + 1).size(words).font(BOLD)).center(side)).padding(0).on_press(go(StageMsg::Mark(id))).style(move |_: &iced::Theme, _| iced::widget::button::Style { shadow: iced::Shadow { color: iced::Color::from_rgba(0.0, 0.0, 0.0, 0.3 * seen * a), offset: iced::Vector::new(0.0, 4.0), blur_radius: 10.0 }, ..paint(bg.scale_alpha(a), fg.scale_alpha(a), side / 2.0, false) });
            all = all.push(pin(mark).x(p.x - side / 2.0).y(p.y - side / 2.0));
        }
        let away = 40.0 * (1.0 - s.ui / 350.0).powi(3);
        let (x, y, wide, high) = if small { (8.0, (w.size.height * 0.42).round(), w.size.width - 16.0, w.size.height * 0.58 - 8.0) } else { (w.size.width - 464.0 + away, 16.0, 448.0, w.size.height - 32.0) };
        let panel = container(self.view_panel_of(s, t, wide - 32.0, high)).padding(16).width(wide).height(high).style(move |_: &iced::Theme| iced::widget::container::Style { shadow: shadow(0.22 * seen), ..plate(t.panel, 30.0) });
        all.push(pin(iced::widget::opaque(panel)).x((x * w.q).round() / w.q).y(y)).into()
    }
    /// Where to look from, and the finishes of the model.
    fn view_bar(&self, s: &Stage, t: Theme) -> Element<'_, Msg> {
        let mut views = row![];
        for v in VIEWS { let on = s.view == Some(v); views = views.push(button(text(v).size(15).font(SEMI)).padding([12, 11]).on_press(Msg::Stage(StageMsg::View(v))).style(move |_: &iced::Theme, _| paint(if on { t.accent } else { iced::Color::TRANSPARENT }, if on { t.on_accent } else { t.text }, 16.0, false))); }
        let mut r = row![views].spacing(18).align_y(Center);
        if let Some(l) = self.looks.get(&s.device.id).filter(|l| l.choices.len() > 1) {
            r = r.push(row(l.choices.iter().map(|c| draw::dot(t, kit::theme::color(&c.color).into(), c.id == l.choice, 36.0, Some(Msg::Stage(StageMsg::Finish(c.id.clone())))))));
        }
        container(r).padding(8).style(move |_: &iced::Theme| iced::widget::container::Style { shadow: shadow(0.2 * t.panel.a), ..plate(t.panel, 24.0) }).into()
    }
    fn view_panel_of(&self, s: &Stage, t: Theme, width: f32, high: f32) -> Element<'_, Msg> {
        let go = |m: StageMsg| Msg::Stage(m);
        let mut c = column![];
        if s.tabs.len() > 1 { c = c.push(draw::tabs(t, s.tabs.iter().map(|x| (x.label.clone(), x.id == s.tab && s.history.is_none() && !s.custom, go(StageMsg::Tab(x.id.clone())))).collect())); }
        if let Some(n) = &s.notice { c = c.push(space().height(12)).push(draw::notice(t, &n.text, n.action.clone().map(|a| (a, go(StageMsg::Agree))))); }
        let (still, moving) = s.items.split_at(if high >= PIN { s.items.iter().take_while(|i| i.pinned).count() } else { 0 });
        let rows = |list| draw::items(t, list, &self.states[0], width - 16.0).map(|m| Msg::Item(Side::Stage, m));
        if !still.is_empty() { c = c.push(container(rows(still)).padding(Padding { top: 22.0, bottom: 8.0, left: 8.0, right: 8.0 })); }
        let items = rows(moving);
        c = c.push(draw::scroll(t, container(items).padding(Padding { top: 22.0, bottom: 22.0, left: 8.0, right: 8.0 })).id(iced::widget::Id::new("items")).width(Fill).height(Fill));
        let square = |d: &'static str, m: StageMsg| button(container(icon::icon(d, 24.0, t.text)).center(48)).padding(0).on_press(go(m)).style(move |_: &iced::Theme, _| paint(t.surface, t.text, 16.0, false));
        let mut foot = row![square(icon::TRASH, StageMsg::Remove)].spacing(8);
        if s.device.connected { foot = foot.push(square(icon::SHARE, StageMsg::Share)); }
        if s.backups { foot = foot.push(square(icon::HISTORY, StageMsg::History)); }
        let wide = |label: &str, m: Option<StageMsg>| option(t, label, false, m.map(go)).height(48).width(Fill);
        if s.custom { foot = foot.push(wide("Back to settings", Some(StageMsg::Custom))); }
        else if s.history.is_some() { foot = foot.push(wide("Back to settings", Some(StageMsg::History))); }
        else if let Some((label, off)) = s.tabs.iter().find(|x| x.id == s.tab).and_then(|x| x.reset.as_ref()) { foot = foot.push(wide(label, (!off).then_some(StageMsg::Reset))); }
        c.push(foot).into()
    }
}

/// From this height of the panel on, the picture of a camera leaves enough room for what changes it.
const PIN: f32 = 640.0;
fn when(ms: u64) -> String { chrono::DateTime::from_timestamp_millis(ms as i64).map_or(String::new(), |t| t.with_timezone(&chrono::Local).format("%-d %B %Y, %H:%M").to_string()) }
fn custom() -> Vec<Item> {
    vec![Item::sentence("why", "Want more than these settings? Make it yourself."),
        Item::actions("ai", "Build with AI", vec![item::action("copy", "Copy for your AI")]).note("For an assistant that can run commands on this computer, such as Claude Code. It can set up keys and buttons for you, make a 3D model, or work out what only the maker's app can do. The text holds the name and USB id of the device and where Desktopus is installed."),
        Item::actions("guide", "Build it yourself", vec![item::action("open", "Open the guide")]).note("What you can add with a file, and how to find a new setting with usb-rea. Opens our website."),
        Item::sentence("code", "A setting that Desktopus does not know yet needs code. You then run your own copy of the program.")]
}
fn history(list: &[Backup]) -> Vec<Item> {
    let mut out = vec![Item::actions("save", "Backups", vec![item::action("save", "Save one now")]).note("Desktopus also saves one before it changes anything.")];
    out.extend(list.iter().map(|b| Item::actions(format!("b{}", b.id), when(b.saved_at), vec![item::action(b.id.clone(), "Go back to this")])));
    if list.is_empty() { out.push(Item::sentence("none", "No backups yet.")); }
    out
}
