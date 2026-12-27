//! The controls these pages draw themselves.
use desktopus_core::families::bitdo_input::Input;
use iced::widget::canvas::{self, Canvas, Frame, LineCap, LineJoin, Path, Stroke};
use iced::widget::{Column, Row, column, container, mouse_area, row, slider, space, text};
use iced::{Center, Color, Element, Fill, Length, Point, Rectangle, Renderer, Shadow, Size, Vector, mouse};
use kit::draw::{field, option, plate};
use kit::theme::color;
use kit::{BOLD, Event, SEMI, Theme, iced};

type El = Element<'static, Event>;
fn say(what: &str) -> Event { Event::Pick(what.into()) }
fn inset(t: Theme, inside: impl Into<El>) -> El { container(inside).padding(18).width(Fill).style(move |_: &iced::Theme| plate(t.surface, 20.0)).into() }

#[derive(Clone)]
pub struct Stage { pub index: usize, pub dpi: u16, pub color: String, pub on: bool }
/// The stages of a mouse, and one slider with a number for the chosen one. `typed` is a number that is not finished.
/// Answers `Pick(index)`, `Slide` and `Release`, `Own("typed:123")` and `Submit("123")`.
pub fn stages(t: Theme, all: &[Stage], value: usize, [min, max]: [u16; 2], typed: Option<&str>, disabled: bool) -> El {
    let mut out = Column::new().spacing(14);
    if all.len() > 1 {
        let columns = if all.len() > 6 { all.len().div_ceil(2) } else { all.len() };
        let mut grid = Column::new().spacing(6);
        for line in all.chunks(columns) {
            let mut r = Row::new().spacing(6);
            for s in line {
                let on = s.index == value;
                let ink = if on { t.on_accent } else { t.text }.scale_alpha(if s.on { 1.0 } else { 0.55 });
                let mut c = Column::new().spacing(8).align_x(Center);
                if !s.color.is_empty() {
                    let bar = if s.on { color(&s.color) } else { t.line };
                    c = c.push(container(space().width(22).height(6)).style(move |_: &iced::Theme| container::Style { border: iced::Border { color: Color::from_rgba8(128, 128, 128, 0.35), width: 1.0, radius: 3.0.into() }, ..plate(bar, 3.0) }));
                }
                c = c.push(text(s.dpi.to_string()).size(if all.len() > 5 { 15 } else { 16 }).font(SEMI).color(ink));
                let card = container(c).center_x(Fill).center_y(68).style(move |_: &iced::Theme| plate(if on { t.accent } else { t.surface }, 16.0));
                r = r.push(mouse_area(card).on_press(say(&s.index.to_string())).interaction(mouse::Interaction::Pointer));
            }
            for _ in line.len()..columns { r = r.push(space().width(Fill)); }
            grid = grid.push(r);
        }
        out = out.push(grid);
    }
    let Some(now) = all.iter().find(|s| s.index == value).or(all.first()) else { return out.into() };
    // A mouse can hold more than its slider reaches. That is shown and left alone.
    let fixed = disabled || !now.on || now.dpi > max;
    let soft = if fixed { 0.6 } else { 1.0 };
    let shown = now.dpi.to_string();
    let mut exact = field(t, "", typed.unwrap_or(&shown), false).align_x(iced::alignment::Horizontal::Right);
    if !fixed { exact = exact.on_input(|v| Event::Own(format!("typed:{v}"), vec![])).on_submit(Event::Submit(typed.unwrap_or(&shown).into())); }
    let name = if all.len() > 1 { format!("Stage {}", now.index + 1) } else { "Speed".into() };
    let head = row![text(name).color(t.text.scale_alpha(soft)).width(Fill), container(exact).width(92), text("DPI").font(BOLD).color(t.text.scale_alpha(soft))].spacing(10).align_y(Center);
    let accent = if fixed { t.line } else { t.accent };
    let v = now.dpi;
    let bar = slider(min as f64..=max.max(now.dpi) as f64, now.dpi as f64, move |x| Event::Slide(if fixed { v.into() } else { x })).step(50.0).height(36).on_release(Event::Release(now.dpi.into())).style(move |_: &iced::Theme, _| slider::Style {
        rail: slider::Rail { backgrounds: (accent.into(), t.line.into()), width: 8.0, border: iced::Border::default().rounded(4) },
        handle: slider::Handle { shape: slider::HandleShape::Circle { radius: 13.0 }, background: t.panel.into(), border_width: 5.0, border_color: accent } });
    out.push(column![head, bar].spacing(4)).into()
}

/// A large key, and what pressing it does.
pub fn cap(t: Theme, name: &str, does: &str) -> El {
    let key = |words: &str, bg: Color, ink: Color| {
        let label = text(words.to_string()).size(if words.chars().count() > 3 { 16 } else { 24 }).font(BOLD).color(ink).line_height(1.05).align_x(Center);
        let edge = Shadow { color: Color::from_rgb(bg.r * 0.8, bg.g * 0.8, bg.b * 0.8), offset: Vector::new(0.0, 5.0), blur_radius: 0.0 };
        container(container(label).max_width(140).padding([0, 14]).center_y(66)).width(Length::Shrink).style(move |_: &iced::Theme| container::Style { shadow: edge, ..plate(bg, 18.0) })
    };
    let all = row![key(name, t.accent, t.on_accent), kit::icon::icon(kit::icon::NEXT, 24.0, t.muted), key(does, t.panel, t.text)].spacing(14).align_y(Center);
    inset(t, container(all).center_x(Fill).padding([0, 4]))
}

const FIRST: [[f32; 2]; 2] = [[0.0, 0.0], [1.0, 1.0]];
/// The line through `points` (0 to 1 both ways), fitted between the dead zones, as an SVG path of 380 by 160.
pub fn curve_path(from: f32, to: f32, points: Option<&[[f32; 2]]>) -> String {
    let points = points.unwrap_or(&FIRST);
    let point = |x: f32, y: f32| format!("{:.1} {:.1}", x * 380.0, 160.0 - y * 150.0);
    // Monotone cubic, so it never swings past a point.
    let slope: Vec<f32> = points.windows(2).map(|w| (w[1][1] - w[0][1]) / (w[1][0] - w[0][0])).collect();
    let last = points.len() - 1;
    let lean = |i: usize| if i == 0 { slope[0] } else if i == last { slope[last - 1] } else { let (a, b) = (slope[i - 1], slope[i]); if a * b <= 0.0 { 0.0 } else { 2.0 * a * b / (a + b) } };
    let at = |x: f32| from + (to - from) * x;
    let mut d = format!("M{}L{}", point(0.0, 0.0), point(from, 0.0));
    for (i, w) in points.windows(2).enumerate() {
        let ([px, py], [x, y]) = (w[0], w[1]);
        let third = (x - px) / 3.0;
        d += &format!("C{} {} {}", point(at(px + third), py + lean(i) * third), point(at(x - third), y - lean(i + 1) * third), point(at(x), y));
    }
    format!("{d}L{}", point(1.0, 1.0))
}
struct Curve { t: Theme, from: f32, to: f32, line: String }
impl canvas::Program<Event> for Curve {
    type State = ();
    fn draw(&self, _: &(), renderer: &Renderer, _: &iced::Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let k = bounds.width / 380.0;
        let mut f = Frame::new(renderer, bounds.size());
        for y in [160.0, 110.0, 60.0, 10.0] { f.stroke(&Path::line(Point::new(0.0, y * k), Point::new(380.0 * k, y * k)), Stroke::default().with_color(self.t.line).with_width(1.5 * k)); }
        for (x, w) in [(0.0, self.from), (self.to, 1.0 - self.to)] { f.fill_rectangle(Point::new(x * 380.0 * k, 10.0 * k), Size::new(w * 380.0 * k, 150.0 * k), self.t.line); }
        f.fill(&kit::icon::path(&format!("{}L380 160L0 160Z", self.line), k), self.t.accent.scale_alpha(0.16));
        f.stroke(&kit::icon::path(&self.line, k), Stroke { line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default().with_color(self.t.accent).with_width(4.0 * k) });
        vec![f.into_geometry()]
    }
}
/// How far a stick moves in the game for how far it is pushed.
pub fn curve(t: Theme, width: f32, from: f32, to: f32, points: Option<&[[f32; 2]]>) -> El {
    inset(t, Canvas::new(Curve { t, from, to, line: curve_path(from, to, points) }).width(Fill).height((width - 36.0) * 170.0 / 380.0))
}

fn chip(t: Theme, words: String, on: bool) -> El {
    container(text(words).size(15).font(SEMI).color(if on { t.on_accent } else { t.text })).padding([5, 12]).style(move |_: &iced::Theme| plate(if on { t.accent } else { t.panel }, 15.0)).into()
}
fn chips(t: Theme, words: impl IntoIterator<Item = String>, on: bool) -> El { Row::with_children(words.into_iter().map(|w| chip(t, w, on))).spacing(6).wrap().vertical_spacing(6).into() }

struct Stick { t: Theme, at: [i8; 2], soft: f32 }
impl canvas::Program<Event> for Stick {
    type State = ();
    fn draw(&self, _: &(), renderer: &Renderer, _: &iced::Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let k = bounds.width / 80.0;
        let mut f = Frame::new(renderer, bounds.size());
        f.fill(&Path::circle(Point::new(40.0 * k, 40.0 * k), 38.0 * k), self.t.panel.scale_alpha(self.soft));
        f.fill(&Path::circle(Point::new((40.0 + self.at[0] as f32 * 0.26) * k, (40.0 + self.at[1] as f32 * 0.26) * k), 9.0 * k), self.t.accent.scale_alpha(self.soft));
        vec![f.into_geometry()]
    }
}
/// What a controller sends right now.
pub fn live(t: Theme, input: Option<&Input>) -> El {
    let stick = |at: [i8; 2]| -> El { Canvas::new(Stick { t, at, soft: if input.is_some() { 1.0 } else { 0.45 } }).width(64).height(64).into() };
    let mut sent = Column::new().spacing(6).push(text(if input.is_some() { "Your computer receives" } else { "Press a button on the controller" }).color(t.text));
    if let Some(i) = input { sent = sent.push(if i.held.is_empty() { chips(t, ["Nothing".into()], false) } else { chips(t, i.held.iter().map(|h| h.to_string()), true) }); }
    inset(t, row![container(sent).width(Fill).center_y(Length::Shrink), stick(input.map_or([0; 2], |i| i.left)), stick(input.map_or([0; 2], |i| i.right))].spacing(12).align_y(Center))
}

/// A fact with one thing to do about it: answers `Pick("again")`.
pub fn check(t: Theme, label: &str, value: &str, action: &str, disabled: bool) -> El {
    row![text(label.to_string()).color(t.text).width(Fill), text(value.to_string()).font(BOLD).color(t.text), option(t, action, false, (!disabled).then(|| say("again"))).width(110)].spacing(12).align_y(Center).into()
}

/// The keys of a macro: answers `Pick` with "record", "stop" or "clear".
pub fn recorder(t: Theme, words: &[String], recording: bool, foreign: bool, disabled: bool) -> El {
    let none = if recording { "Press the keys now" } else if foreign { "Made in another app. It stays until you replace it." } else { "Empty" };
    let shown: El = if words.is_empty() { text(none).size(14).color(t.muted).into() } else { chips(t, words.iter().cloned(), false) };
    let shown = kit::draw::scroll(t, container(shown).width(Fill));
    let filled = !words.is_empty() || foreign;
    let go = |what: &str| (!disabled).then(|| say(what));
    let mut buttons = row![if recording { option(t, "Stop", true, go("stop")) } else { option(t, if filled { "Record again" } else { "Record" }, true, go("record")) }.width(Fill)].spacing(6);
    if !recording && filled { buttons = buttons.push(option(t, "Clear", false, go("clear")).width(Fill)); }
    inset(t, column![container(shown).max_height(180), buttons].spacing(14))
}

