//! The grid of devices, and the dialogs over it.
use crate::app::{App, Msg, Offer, Over, Side};
use crate::artist::Place;
use iced::widget::{Id, Stack, button, column, container, image, mouse_area, opaque, operation, pin, row, scrollable, space, stack, text};
use iced::{Border, Center, Color, Element, Fill, Padding, Point, Rectangle, Shadow, Size, Task, Vector, mouse};
use kit::draw::{self, option, paint, plate, round};
use kit::{BOLD, Device, SEMI, Theme, iced, icon};

pub const GAP: f32 = 18.0;
const CARD: f32 = 370.0;
/// Room of the words under a model.
const FOOT: f32 = 92.0;
const LOW: u8 = 40;
const PICK: Size = Size::new(182.0, 220.0);

#[derive(Default)]
pub struct Home { scroll: f32, goal: f32, speed: f32, told: f32 }
#[derive(Clone, Debug)]
pub enum HomeMsg { Open(String), Wheel(mouse::ScrollDelta), /** The bar was dragged. */ Bar(f32) }

pub fn shadow(a: f32) -> Shadow { Shadow { color: Color::from_rgba(0.0, 0.0, 0.0, a), offset: Vector::new(0.0, 12.0), blur_radius: 26.0 } }
pub fn about(d: &Device) -> String { if d.connected { d.connection.clone() } else { "Not connected".into() } }
pub fn power(d: &Device) -> Option<(String, bool)> { d.battery.as_ref().filter(|_| d.connected).map(|b| (format!("{}%{}", b.percent, if b.charging { " charging" } else { "" }), b.percent < LOW && !b.charging)) }

impl App {
    /// Where the cards lie on the page, the one with the plus last, and how high the page is.
    pub fn boxes(&self, list: &[Device]) -> (Vec<Rectangle>, f32) {
        let Some(w) = &self.main else { return (vec![], 0.0) };
        let snap = |v: f32| (v * w.q).round() / w.q;
        let room = w.size.width - 84.0;
        let n = (((room + GAP) / 288.0) as usize).max(1);
        let one = (room - GAP * (n as f32 - 1.0)) / n as f32;
        // Every card goes to the first place where it fits.
        let mut taken: Vec<Vec<bool>> = vec![];
        let wide = list.iter().map(|d| w.size.width > 900.0 && self.looks.get(&d.id).is_some_and(|l| l.wide)).chain([false]);
        let all = wide.map(|wide| {
            let span = if wide { 2.min(n) } else { 1 };
            let mut row = 0;
            let col = loop {
                if taken.len() == row { taken.push(vec![false; n]); }
                if let Some(c) = (0..=n - span).find(|c| !taken[row][*c..c + span].contains(&true)) { break c; }
                row += 1;
            };
            taken[row][col..col + span].fill(true);
            let (x, right) = (snap(36.0 + col as f32 * (one + GAP)), snap(36.0 + (col + span) as f32 * (one + GAP) - GAP));
            Rectangle { x, y: snap(90.0 + row as f32 * (CARD + GAP)), width: right - x, height: snap(CARD) }
        }).collect();
        (all, 90.0 + taken.len() as f32 * (CARD + GAP) - GAP + 36.0)
    }
    /// Where the card of a device is in the window now, also when it has to be scrolled to first.
    pub fn box_of(&mut self, id: &str, show: bool) -> Option<Rectangle> {
        let list = self.shown();
        let i = list.iter().position(|d| d.id == id)?;
        let b = *self.boxes(&list).0.get(i)?;
        let high = self.main.as_ref()?.size.height;
        if show && (b.y < self.home.scroll || b.y + b.height > self.home.scroll + high) {
            self.home.goal = (b.y + b.height + 24.0 - high).max(if b.y < self.home.scroll { b.y - 24.0 } else { 0.0 }).clamp(0.0, self.longest());
            (self.home.scroll, self.home.speed) = (self.home.goal, 0.0);
        }
        Some(Rectangle { y: b.y - self.home.scroll, ..b })
    }
    fn longest(&self) -> f32 { (self.boxes(&self.shown()).1 - self.main.as_ref().map_or(0.0, |w| w.size.height)).max(0.0) }
    /// After the window changed its size.
    pub fn fit(&mut self) { let most = self.longest(); self.home.goal = self.home.goal.min(most); if self.home.scroll > most { self.home.scroll = most; } }
    pub fn stop_scroll(&mut self) { self.home.goal = self.home.scroll; self.home.speed = 0.0; }

    pub fn home_moves(&self) -> bool { self.main.is_some() && self.home.scroll != self.home.goal || self.tiles.values().any(|t| t.now != t.to) }
    pub fn scroll_step(&mut self, ms: f32) -> Task<Msg> {
        let ms = if self.still { 10_000.0 } else { ms };
        let h = &mut self.home;
        if h.scroll == h.goal { return Task::none(); }
        // A spring without bounce: it starts and ends softly, and more wheel only moves the goal.
        let w = 0.021;
        let (x, end) = (h.scroll - h.goal, (-w * ms).exp());
        let b = h.speed + w * x;
        h.scroll = h.goal + (x + b * ms) * end;
        h.speed = (h.speed - w * b * ms) * end;
        if (h.scroll - h.goal).abs() < 0.3 && h.speed.abs() < 0.01 { (h.scroll, h.speed) = (h.goal, 0.0); }
        self.send_scroll()
    }
    /// Whole pixels, or letters and pictures would move apart.
    pub fn send_scroll(&mut self) -> Task<Msg> {
        let q = self.main.as_ref().map_or(1.0, |w| w.q);
        self.home.told = (self.home.scroll * q).round() / q;
        operation::scroll_to(Id::new("home"), scrollable::AbsoluteOffset { x: 0.0, y: self.home.told })
    }
    /// The device under the pointer turns a little towards it, all others go back.
    pub fn hover(&mut self, p: Point) {
        let list = self.shown();
        let on = self.stage.is_none() && self.over.is_none() && !self.still;
        for (d, b) in list.iter().zip(self.boxes(&list).0) {
            let Some(t) = self.tiles.get_mut(&(Place::Home, d.id.clone())) else { continue };
            let (x, y) = ((p.x - b.x) / b.width, (p.y + self.home.scroll - b.y) / b.height);
            t.to = if on && d.connected && (0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y) { [-(x * 2.0 - 1.0) * 0.75, -(y * 2.0 - 1.0) * 0.25] } else { [0.0; 2] };
        }
    }
    pub fn home_msg(&mut self, m: HomeMsg) -> Task<Msg> {
        match m {
            HomeMsg::Open(id) => if self.stage.is_none() { return self.enter(&id); },
            HomeMsg::Wheel(d) => if self.stage.is_none() {
                let y = match d { mouse::ScrollDelta::Lines { y, .. } => y * 110.0, mouse::ScrollDelta::Pixels { y, .. } => y };
                self.home.goal = (self.home.goal - y).clamp(0.0, self.longest());
            },
            HomeMsg::Bar(y) => if (y - self.home.told).abs() > 1.5 { (self.home.scroll, self.home.goal, self.home.speed, self.home.told) = (y, y, 0.0, y); },
        }
        Task::none()
    }
    pub fn ask_cards(&mut self) {
        let Some(w) = &self.main else { return };
        let (q, size) = (w.q, w.size);
        let page = self.base().page;
        // While a device covers the grid nobody sees new pictures of it.
        if self.stage.as_ref().is_none_or(|s| s.k < 1.0) {
            let list = self.shown();
            let boxes = self.boxes(&list).0;
            for (d, b) in list.iter().zip(boxes) { if b.y < self.home.scroll + size.height + 400.0 { self.paint(Place::Home, d, b.size(), q, FOOT, 28.0, page); } }
        }
        if self.over == Some(Over::Add) { let panel = self.base().panel; for d in self.others() { self.paint(Place::Add, &d, PICK, q, 46.0, 22.0, panel); } }
    }

    // ---- what it looks like ----

    pub fn view_main(&self) -> Element<'_, Msg> {
        let mut all: Stack<'_, Msg> = stack![];
        if !self.stage.as_ref().is_some_and(|s| s.covers()) { all = all.push(self.view_home()); }
        if let Some(s) = &self.stage { all = all.push(self.view_stage(s)); }
        match self.over { Some(Over::Add) => all = all.push(self.view_add()), Some(Over::Settings) => all = all.push(self.view_settings()), Some(Over::News) => all = all.push(self.view_changes()), Some(Over::Which) => all = all.push(self.view_which()), None => {} }
        if let Some(t) = &self.toast { all = all.push(self.view_toast(&t.text, t.offer.as_ref().map(Offer::words))); }
        all.into()
    }
    fn view_home(&self) -> Element<'_, Msg> {
        let t = self.base();
        let Some(w) = &self.main else { return space().into() };
        let size = w.size;
        let list = self.shown();
        let (boxes, high) = self.boxes(&list);
        let away = list.iter().filter(|d| !d.connected).count();
        let count = if !self.ready { "Looking for devices…".into() } else if list.is_empty() { String::new() } else { format!("{} connected{}", list.len() - away, if away > 0 { format!(", {away} not connected") } else { String::new() }) };
        let tools = row![round(t, t.panel, icon::REFRESH, Msg::Refresh), round(t, t.panel, icon::GEAR, Msg::Over(Some(Over::Settings))), self.dark_button(t)].spacing(8);
        let head = row![text("Devices").size(30).font(SEMI).color(t.text), container(text(count).size(16).color(t.muted)).padding(Padding { top: 7.0, ..Default::default() }), space().width(Fill), self.view_news().unwrap_or_else(|| space().into()), tools].spacing(14).align_y(Center).height(48).width(size.width - 84.0);
        let mut page = stack![space().width(size.width - 12.0).height(if list.is_empty() { size.height } else { high }), pin(head).x(36).y(24)];
        if self.ready && list.is_empty() { page = page.push(self.view_empty(t, size)); }
        for (n, b) in boxes.iter().enumerate() {
            if list.is_empty() || b.y + b.height < self.home.scroll - 40.0 || b.y > self.home.scroll + size.height + 40.0 { continue; }
            page = page.push(pin(match list.get(n) { Some(d) => self.view_card(d, *b), None => self.view_plus(t, *b) }).x(b.x).y(b.y));
        }
        let line = t.line;
        let list = scrollable(mouse_area(page).on_scroll(|d| Msg::Home(HomeMsg::Wheel(d)))).id(Id::new("home")).on_scroll(|v| Msg::Home(HomeMsg::Bar(v.absolute_offset().y))).width(Fill).height(Fill)
            .direction(scrollable::Direction::Vertical(scrollable::Scrollbar::new().width(4).margin(4).scroller_width(4)))
            .style(move |theme: &iced::Theme, s| { let mut d = scrollable::default(theme, s); d.vertical_rail.background = None; d.vertical_rail.scroller.background = line.into(); d });
        container(list).width(Fill).height(Fill).style(move |_: &iced::Theme| plate(t.page, 0.0)).into()
    }
    pub fn dark_button(&self, t: Theme) -> Element<'static, Msg> { round(t, t.panel, if self.dark { icon::SUN } else { icon::MOON }, Msg::Dark) }
    fn view_empty(&self, t: Theme, size: Size) -> Element<'_, Msg> {
        let mut r = row![option(t, "Look again", true, Some(Msg::Refresh)).padding([13, 22])].spacing(6);
        if !self.others().is_empty() { r = r.push(option(t, "Show what was found", false, Some(Msg::Over(Some(Over::Add)))).padding([13, 22])); }
        let c = column![text("Connect your first device").size(44).font(SEMI).color(t.text), container(text("Plug in a mouse, keyboard, controller, camera or microphone, or pair it over Bluetooth.").color(t.muted).center()).max_width(420), r.width(iced::Shrink)].spacing(16).align_x(Center);
        container(c).width(size.width).padding(Padding { top: 90.0 + size.height * 0.12, ..Default::default() }).align_x(Center).into()
    }
    fn view_card(&self, d: &Device, b: Rectangle) -> Element<'_, Msg> {
        let t = self.color(&d.id);
        let foot = column![text(d.name.clone()).size(22).font(SEMI).color(t.text).line_height(1.15), text(about(d)).size(15).color(t.muted)].spacing(3);
        let mut line = row![container(foot).width(Fill)].align_y(iced::Bottom).spacing(8);
        if let Some((words, low)) = power(d) {
            let (bg, fg) = if low { (kit::theme::color("#ff9e6b"), kit::theme::color("#1d2126")) } else { (t.panel, t.text) };
            line = line.push(container(text(words).size(14).font(BOLD).color(fg)).padding([5, 12]).style(move |_: &iced::Theme| plate(bg, 15.0)));
        }
        let all = stack![self.picture(Place::Home, &d.id, t, b.size(), 28.0), container(line).padding(Padding { top: 0.0, right: 22.0, bottom: 18.0, left: 22.0 }).align_bottom(Fill).width(Fill)].width(b.width).height(b.height);
        mouse_area(all).on_press(Msg::Home(HomeMsg::Open(d.id.clone()))).interaction(mouse::Interaction::Pointer).into()
    }
    /// The picture is the whole card, corners too, so nothing has to be cut or mixed.
    pub fn picture(&self, place: Place, id: &str, t: Theme, size: Size, radius: f32) -> Element<'static, Msg> {
        match self.tiles.get(&(place, id.to_string())).and_then(|t| t.picture.clone()) {
            Some(p) => image(p).width(size.width).height(size.height).filter_method(image::FilterMethod::Nearest).into(),
            None => container(space()).width(size.width).height(size.height).style(move |_: &iced::Theme| plate(t.tint, radius)).into(),
        }
    }
    fn view_plus(&self, t: Theme, b: Rectangle) -> Element<'_, Msg> {
        let more = self.others().len();
        let sub = if more > 0 { format!("{more} more found") } else { "Plug in or pair one".into() };
        let ring = container(icon::icon(icon::PLUS, 34.0, t.text)).center(88).style(move |_: &iced::Theme| plate(t.panel, 44.0));
        let foot = column![text("Add device").size(22).font(SEMI).color(t.text).line_height(1.15), text(sub).size(15).color(t.muted)].spacing(3);
        let all = stack![container(ring).center(Fill).padding(Padding { bottom: 80.0, ..Default::default() }), container(foot).padding(Padding { top: 0.0, right: 22.0, bottom: 18.0, left: 22.0 }).align_bottom(Fill)].width(b.width).height(b.height);
        button(all).padding(0).on_press(Msg::Over(Some(Over::Add))).style(move |_: &iced::Theme, _| paint(t.tint, t.text, 28.0, false)).into()
    }

    /// A box in the middle over everything. A click beside it closes it.
    fn dialog<'a>(&'a self, title: String, width: f32, inside: Element<'a, Msg>) -> Element<'a, Msg> {
        let t = self.base();
        let size = self.main.as_ref().map_or(Size::ZERO, |w| w.size);
        let head = row![text(title).size(24).font(SEMI).color(t.text).width(Fill), round(t, t.surface, icon::CLOSE, Msg::Over(None))].align_y(Center);
        let sheet = container(column![head, inside].spacing(18)).padding(24).width(width.min(size.width - 32.0)).max_height(size.height - 64.0).style(move |_: &iced::Theme| iced::widget::container::Style { shadow: shadow(0.3), ..plate(t.panel, 30.0) });
        let back = mouse_area(container(space()).width(Fill).height(Fill).style(|_: &iced::Theme| plate(Color::from_rgba(0.0, 0.0, 0.0, 0.35), 0.0))).on_press(Msg::Over(None));
        opaque(stack![back, container(opaque(sheet)).center(Fill)])
    }
    fn view_add(&self) -> Element<'_, Msg> {
        let t = self.base();
        let others = self.others();
        let inside: Element<'_, Msg> = if others.is_empty() { container(text("Everything that was found is already on your desk.").color(t.muted)).center_x(Fill).padding([40, 0]).into() } else {
            let mut rows = column![].spacing(14);
            for four in others.chunks(4) { rows = rows.push(row(four.iter().map(|d| self.view_pick(d))).spacing(14)); }
            draw::scroll(t, rows).into()
        };
        let foot = row![container(text("Not here? Plug it in, wake it up or pair it over Bluetooth.").size(15).color(t.muted)).width(Fill), option(t, "Open a shared file", false, Some(Msg::Item(Side::Settings, draw::Msg::File("device".into())))).padding([13, 18]), option(t, "Look again", false, Some(Msg::Refresh)).padding([13, 18])].spacing(16).align_y(Center);
        self.dialog("Add device".into(), 820.0, column![container(inside).max_height((self.main.as_ref().map_or(600.0, |w| w.size.height) - 260.0).max(120.0)), foot].spacing(18).into())
    }
    fn view_pick(&self, d: &Device) -> Element<'static, Msg> {
        let t = self.color(&d.id);
        let foot = column![text(d.name.clone()).size(17).font(SEMI).color(t.text).wrapping(text::Wrapping::None), text(about(d)).size(14).color(t.muted).wrapping(text::Wrapping::None)];
        let plus = container(icon::icon(icon::PLUS, 18.0, t.text)).center(36).style(move |_: &iced::Theme| plate(t.panel, 18.0));
        let all = stack![self.picture(Place::Add, &d.id, t, PICK, 22.0), container(plus).align_right(Fill).padding(12), container(foot).padding(Padding { top: 0.0, right: 16.0, bottom: 12.0, left: 16.0 }).align_bottom(Fill).width(Fill).clip(true)].width(PICK.width).height(PICK.height);
        mouse_area(all).on_press(Msg::Add(d.id.clone())).interaction(mouse::Interaction::Pointer).into()
    }
    /// Two files for one device, and the user says which one counts.
    fn view_which(&self) -> Element<'_, Msg> {
        let t = self.base();
        let Some((q, _)) = &self.asking else { return space().into() };
        let back = if q.own { "The one you have now moves to the folder \"replaced\" beside your settings." } else { "To go back, remove the file in the settings." };
        let words = format!("This file calls itself {} and is for the same device. If you use it, it takes the place of what you have. {back}\n\nOnly use files from people you trust. Changing anything on the device stays locked until you allow it again.", q.name);
        let foot = row![option(t, "Keep what I have", true, Some(Msg::Over(None))).padding([13, 22]), option(t, "Use this file", false, Some(Msg::Use)).padding([13, 22])].spacing(8);
        self.dialog(format!("You already have {}", q.here), 520.0, column![text(words).color(t.muted), foot].spacing(22).into())
    }
    fn view_settings(&self) -> Element<'_, Msg> {
        let t = self.base();
        let items = draw::items(t, &self.settings.items(&self.services.memory, &self.desk.shown()), &self.states[1], 396.0).map(|m| Msg::Item(Side::Settings, m));
        self.dialog("Settings".into(), 460.0, container(draw::scroll(t, container(items).padding(Padding { right: 16.0, ..Default::default() }))).max_height((self.main.as_ref().map_or(600.0, |w| w.size.height) - 180.0).max(120.0)).into())
    }
    pub fn view_toast(&self, words: &str, offer: Option<&'static str>) -> Element<'_, Msg> {
        let (bg, fg) = if self.dark { ("#f4f5f7", "#14161a") } else { ("#1d2126", "#ffffff") };
        let (bg, fg) = (kit::theme::color(bg), kit::theme::color(fg));
        let mut r = row![text(words.to_string()).size(15).font(SEMI).color(fg)].spacing(18).align_y(Center);
        if let Some(o) = offer { r = r.push(button(text(o).size(15).font(SEMI)).padding([8, 0]).on_press(Msg::Undo).style(move |_: &iced::Theme, _| iced::widget::button::Style { text_color: fg, border: Border::default(), ..Default::default() })); }
        container(container(r).padding([17, 26]).max_width(640).style(move |_: &iced::Theme| iced::widget::container::Style { shadow: shadow(0.25), ..plate(bg, 28.0) })).width(Fill).height(Fill).align_x(Center).align_y(iced::Bottom).padding(24).into()
    }
}

/// Words in a sheet over the window.
pub fn shadow_sheet<'a>(app: &'a App, title: String, inside: Element<'static, Msg>) -> Element<'a, Msg> {
    app.dialog(title, 560.0, container(draw::scroll(app.base(), container(inside).padding(Padding { right: 16.0, ..Default::default() }))).max_height((app.main.as_ref().map_or(600.0, |w| w.size.height) - 180.0).max(120.0)).into())
}
