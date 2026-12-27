//! The small panel over the tray icon: the devices, and at most two settings of one of them.
use crate::app::{App, Msg, Side, Win};
use crate::artist::Place;
use crate::home::about;
use iced::widget::{column, container, mouse_area, row, sensor, space, stack, text};
use iced::{Border, Element, Fill, Padding, Point, Size, Task, mouse, window};
use kit::draw::{self, plate};
use kit::{BOLD, Device, Item, SEMI, Theme, iced};

const WIDTH: f32 = 416.0;
const TILE: Size = Size::new(122.0, 124.0);
/// The part under the tiles is as high for every device, so that nothing jumps when another one is chosen: enough for the
/// name and two settings, and for the longest seen before. What is longer than that scrolls.
const BODY: [f32; 2] = [252.0, 330.0];
/// Milliseconds in which the settings of another device appear.
const APPEAR: f32 = 150.0;
const EDGE: f32 = 16.0;
const GAP: f32 = 14.0;
const BUTTON: f32 = 48.0;
/// Three in a row, and of a third row only its start, so it shows that there are more.
fn tiles_high(count: usize) -> f32 { if count > 6 { 288.0 } else { let rows = count.div_ceil(3) as f32; rows * (TILE.height + 8.0) - 8.0 } }
#[derive(Default)]
pub struct Panel { pub win: Option<Win>, icon: [f64; 4], pub high: f32, /** Of the part under the tiles, while the panel is open. */ body: f32, /** How far the settings have appeared, 0 to 1. */ k: f32, device: Option<String>, pub page: Option<u64>, /** The user changed something. */ pub touched: bool, pub items: Vec<Item>, pub state: draw::State }
#[derive(Clone, Debug)]
pub enum TrayMsg { High(Size), /** What the settings of this device need. */ Body(String, Size), Select(String), Open }

/// A tile has room for about twelve letters.
fn short(d: &Device) -> String {
    if !d.connected { return "Not connected".into(); }
    if let Some(b) = &d.battery { return format!("{}%", b.percent); }
    let s = d.connection.split(',').next().unwrap_or("").trim_end_matches(" receiver").to_string();
    if s.chars().count() > 12 { String::new() } else { s }
}

impl App {
    /// Where a panel this high goes, in the points iced counts in, and the scale of that screen.
    fn spot(&self, high: f32) -> (Point, Size, f32) {
        // Without the numbers of the screen: the main one, as large as the icon says.
        let i = self.panel.icon;
        let s = desk::place::around_icon(i).unwrap_or(desk::place::Screen { area: [0.0, 0.0, i[2].max(1280.0), i[3].max(720.0)], work: [0.0, 0.0, i[2].max(1280.0), i[3].max(720.0)], scale: 1.0 });
        let p = desk::place::panel(i, &s, f64::from(high), false);
        let q = s.scale as f32;
        (Point::new(p.x as f32 / q, p.y as f32 / q), Size::new(p.width as f32 / q, p.height as f32 / q), q)
    }
    pub fn show_panel(&mut self, icon: [f64; 4]) -> Task<Msg> {
        let list = self.shown();
        let seen = self.services.memory.get("trayBody");
        self.panel.body = list.iter().filter_map(|d| seen[&d.id].as_f64()).fold(BODY[0], |a, b| a.max(b as f32)).min(BODY[1]);
        // As high as it will be, so that it does not change right after it opened.
        let high = if list.is_empty() { 180.0 } else { 2.0 * EDGE + tiles_high(list.len()) + GAP + self.panel.body + GAP + BUTTON };
        (self.panel.icon, self.panel.high) = (icon, high);
        let (at, size, q) = self.spot(high);
        // A Mac takes points of the whole desktop.
        let first = if cfg!(target_os = "macos") { 1.0 } else { q / desk::place::first_scale() as f32 };
        let at = Point::new(at.x * first, at.y * first);
        let (id, open) = window::open(window::Settings {
            size, position: window::Position::Specific(at), decorations: cfg!(target_os = "macos"), resizable: false, exit_on_close_request: false, level: window::Level::AlwaysOnTop,
            #[cfg(windows)] platform_specific: window::settings::PlatformSpecific { skip_taskbar: true, undecorated_shadow: true, corner_preference: window::settings::platform::CornerPreference::Round, ..Default::default() },
            #[cfg(target_os = "macos")] platform_specific: window::settings::PlatformSpecific { title_hidden: true, titlebar_transparent: true, fullsize_content_view: true },
            ..Default::default()
        });
        #[cfg(target_os = "macos")]
        let open = open.then(|id| window::run(id, |w| if let Ok(w) = w.window_handle() && let window::raw_window_handle::RawWindowHandle::AppKit(h) = w.as_raw() { unsafe { desk::place::plain(h.ns_view); } }));
        self.panel.win = Some(Win { id, size, q });
        let scan = self.scan();
        let list = self.panel_listed();
        Task::batch([open.discard().chain(window::gain_focus(id)), window::scale_factor(id).map(move |q| Msg::Scale(id, q)), scan, list])
    }
    pub fn hide_panel(&mut self) -> Task<Msg> {
        let Some(w) = self.panel.win.take() else { return Task::none() };
        self.clicks.hid();
        let left = self.panel_leave();
        Task::batch([left, window::close(w.id)])
    }
    fn panel_leave(&mut self) -> Task<Msg> {
        let Some(page) = self.panel.page.take() else { return Task::none() };
        self.panel.state.clear();
        let left = self.leave(page);
        // The open window reads the device again.
        if std::mem::take(&mut self.panel.touched) && let Some(s) = &self.stage && Some(&s.device.id) == self.panel.device.as_ref() { let id = s.device.id.clone(); let again = self.enter(&id); return Task::batch([left, again]); }
        left
    }
    /// There is a new list of devices.
    pub fn panel_listed(&mut self) -> Task<Msg> {
        if self.panel.win.is_none() { return Task::none(); }
        let list = self.shown();
        let last = self.services.memory.get("lastDevice").as_str().map(str::to_owned);
        let wanted = [self.panel.device.clone(), last].into_iter().flatten().find(|id| list.iter().any(|d| d.id == *id)).or_else(|| list.first().map(|d| d.id.clone()));
        match wanted {
            Some(id) if self.panel.page.is_none() || self.panel.device.as_ref() != Some(&id) => self.select(&id),
            Some(_) => Task::none(),
            None => { self.panel.device = None; self.panel_leave() }
        }
    }
    fn select(&mut self, id: &str) -> Task<Msg> {
        let left = self.panel_leave();
        let Some(d) = self.shown().into_iter().find(|d| d.id == id) else { return left };
        // Never the settings of one device under the name of another.
        self.panel.items.clear();
        self.panel.k = 0.0;
        self.panel.device = Some(id.into());
        self.desk.opened(id);
        // The next answer selects it again.
        if self.desk.waits(&d) { return left; }
        let (page, asked) = self.open(&d, true);
        self.panel.page = Some(page);
        Task::batch([left, asked, self.panel_changed(page)])
    }
    pub fn panel_changed(&mut self, page: u64) -> Task<Msg> {
        if self.panel.page != Some(page) { return Task::none(); }
        let Some(p) = self.clients.get(&page).map(|c| &c.page) else { return Task::none() };
        // Without the reason, a setting that cannot be used yet would be a riddle.
        self.panel.items = p.notice("").map(|n| Item::sentence("notice", n.text)).into_iter().chain(p.quick().into_iter().take(2)).collect();
        Task::none()
    }
    /// The settings of the chosen device are still appearing.
    pub fn panel_moves(&self) -> bool { self.panel.win.is_some() && self.panel.k < 1.0 && !self.panel.items.is_empty() }
    pub fn panel_step(&mut self, ms: f32) { if self.panel_moves() { self.panel.k = if self.still { 1.0 } else { (self.panel.k + ms / APPEAR).min(1.0) }; } }
    pub fn tray_msg(&mut self, m: TrayMsg) -> Task<Msg> {
        match m {
            TrayMsg::Select(id) => self.select(&id),
            TrayMsg::Open => { let id = self.panel.device.clone(); let hide = self.hide_panel(); Task::batch([hide, self.update(Msg::Show(id))]) }
            TrayMsg::Body(id, size) => {
                // For the next time. Now, while someone looks at it, nothing moves.
                let high = f64::from(size.height.ceil());
                let mut seen = self.services.memory.get("trayBody");
                if !seen.is_object() { seen = serde_json::json!({}); }
                if self.panel.device.as_ref() == Some(&id) && !self.panel.state.choosing() && !self.panel.items.is_empty() && seen[&id].as_f64() != Some(high) {
                    seen[&id] = high.into();
                    self.services.memory.set("trayBody", seen);
                }
                Task::none()
            }
            TrayMsg::High(size) => {
                let high = size.height.ceil().clamp(100.0, 900.0);
                let Some(id) = self.panel.win.as_ref().map(|w| w.id).filter(|_| (self.panel.high - high).abs() > 0.5) else { return Task::none() };
                self.panel.high = high;
                // It grows away from the taskbar.
                let (at, size, _) = self.spot(high);
                Task::batch([window::resize(id, size), window::move_to(id, at)])
            }
        }
    }
    pub fn ask_tiles(&mut self) {
        let Some(q) = self.panel.win.as_ref().map(|w| w.q) else { return };
        let panel = self.base().panel;
        for d in self.shown() { self.paint(Place::Tray, &d, TILE, q, 16.0, 22.0, panel); }
    }

    pub fn view_panel(&self) -> Element<'_, Msg> {
        let base = self.base();
        let list = self.shown();
        let mut c = column![].spacing(GAP);
        if list.is_empty() { c = c.push(container(text(if self.ready { "No devices found" } else { "Looking for your devices…" }).color(base.muted)).center_x(Fill).padding([28, 16])); } else {
            let mut rows = column![].spacing(8);
            for three in list.chunks(3) { rows = rows.push(row(three.iter().map(|d| self.view_tile(d))).spacing(8)); }
            c = c.push(container(draw::scroll(base, rows)).height(tiles_high(list.len())));
        }
        let d = list.iter().find(|d| Some(&d.id) == self.panel.device.as_ref());
        if let Some(d) = d {
            // Accents come from the device, the background stays neutral.
            let t = Theme { panel: base.panel, ..self.color(&d.id) };
            let mut words = about(d);
            if let Some(b) = d.battery.as_ref().filter(|_| d.connected) { words += &format!(", {}%{}", b.percent, if b.charging { ", charging" } else { "" }); }
            let title = row![text(d.name.clone()).size(24).font(SEMI).color(t.text).line_height(1.2).width(Fill), text(words).size(15).color(t.muted)].spacing(12).align_y(iced::Bottom);
            let mut body = column![title].spacing(16);
            if !self.panel.items.is_empty() { body = body.push(draw::items(t.fade(self.panel.k), &self.panel.items, &self.panel.state, 368.0).map(|m| Msg::Item(Side::Tray, m))); }
            let (one, two) = (d.id.clone(), d.id.clone());
            let inside = sensor(container(body).padding(Padding { top: 4.0, left: 8.0, right: 8.0, bottom: 4.0 })).key(d.id.clone()).on_show(move |s| Msg::Tray(TrayMsg::Body(one.clone(), s))).on_resize(move |s| Msg::Tray(TrayMsg::Body(two.clone(), s)));
            c = c.push(container(draw::scroll(base, inside)).height(self.panel.body));
        }
        let button = draw::option(base, if d.is_some() { "Open all settings" } else { "Open Desktopus" }, false, Some(Msg::Tray(TrayMsg::Open))).width(Fill).height(BUTTON);
        // Over the button, so that it moves nothing.
        c = c.push(match &self.toast {
            Some(t) => stack![button, container(text(t.text.clone()).size(15).color(base.panel).center()).padding([0, 18]).center(Fill).style(move |_: &iced::Theme| plate(base.text, 22.0))].height(BUTTON).into(),
            None => Element::from(button),
        });
        let inside = sensor(container(c).padding(EDGE).width(WIDTH)).on_show(|s| Msg::Tray(TrayMsg::High(s))).on_resize(|s| Msg::Tray(TrayMsg::High(s)));
        // Only a screen too low for all of it makes it scroll.
        container(draw::scroll(base, inside)).width(Fill).height(Fill).style(move |_: &iced::Theme| plate(base.panel, 0.0)).into()
    }
    fn view_tile(&self, d: &Device) -> Element<'static, Msg> {
        let t = self.color(&d.id);
        let low = d.connected && d.battery.as_ref().is_some_and(|b| b.percent < 40);
        let words = text(short(d)).size(14).font(BOLD).wrapping(text::Wrapping::None);
        let words: Element<'static, Msg> = if low { container(words.color(kit::theme::color("#1d2126"))).padding([2, 9]).style(|_: &iced::Theme| plate(kit::theme::color("#ff9e6b"), 10.0)).into() } else { words.color(t.text).into() };
        let on = Some(&d.id) == self.panel.device.as_ref();
        let ring = container(space()).width(Fill).height(Fill).style(move |_: &iced::Theme| iced::widget::container::Style { border: Border { color: if on { t.accent } else { iced::Color::TRANSPARENT }, width: 3.0, radius: 22.0.into() }, ..Default::default() });
        let all = stack![self.picture(Place::Tray, &d.id, t, TILE, 22.0), container(words).padding(Padding { left: 10.0, right: 10.0, bottom: 8.0, top: 0.0 }).align_bottom(Fill), ring].width(TILE.width).height(TILE.height);
        mouse_area(all).on_press(Msg::Tray(TrayMsg::Select(d.id.clone()))).interaction(mouse::Interaction::Pointer).into()
    }
}
