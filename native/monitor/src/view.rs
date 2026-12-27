//! What monitors draw themselves: the sample landscape, questions in the panel, and the full-screen guide.
use crate::picture::{Drawn, Label, Picture, draw as make};
use desktopus_core::monitor::Feature::{self, *};
use kit::draw::{self, Msg, field, paint, plate};
use kit::iced::widget::{Column, button, canvas, column, container, image, mouse_area, row, space, stack, text};
use kit::iced::{Border, Center, Color, Element, Fill, FillPortion, Point, Rectangle, Renderer, Shrink, Size, alignment, mouse};
use kit::{BOLD, Event, Item, SEMI, Theme, theme::color};
use std::cell::RefCell;
use std::rc::Rc;

// ---- pictures of a look ----
/// What common color presets do to white, as red, green and blue.
fn tint(preset: u16) -> [f32; 3] {
    match preset { 3 => [1.0, 0.82, 0.62], 4 => [1.0, 0.9, 0.78], 6 => [0.95, 0.97, 1.0], 7 => [0.92, 0.96, 1.0], 8 => [0.88, 0.94, 1.0], 9 => [0.86, 0.93, 1.0], 10 => [0.83, 0.91, 1.0], _ => [1.0; 3] }
}
const SKY: &str = "#6fa8dc"; const SUN: &str = "#fff3cf"; const FAR: &str = "#7f9fb8"; const HILL: &str = "#5c9a5f"; const NEAR: &str = "#35694a"; const ROOF: &str = "#d95a45";
fn glow(share: f32) -> f32 { 0.3 + 0.7 * share }

/// A few typical colors as this scene shows them.
pub fn swatch(s: &desktopus_core::monitor::scenes::Scene) -> Vec<Color> {
    let p = |f: Feature| s.percent.get(&f).map(|v| *v as f32);
    let light = glow(p(Brightness).unwrap_or(60.0) / 100.0);
    let top = Feature::GAINS.map(|f| p(f).unwrap_or(1.0)).into_iter().fold(0.0, f32::max);
    let gain = s.tint.map_or_else(|| Feature::GAINS.map(|f| p(f).unwrap_or(top) / top.max(0.01)), |t| t.map(|v| v as f32 / 100.0));
    [SKY, SUN, ROOF, HILL, NEAR].map(|c| { let c = color(c); Color::from_rgb(c.r * light * gain[0], c.g * light * gain[1], c.b * light * gain[2]) }).into()
}

/// A small landscape that follows the sliders. `curve`: slope and intercept for red, green and blue.
struct Landscape { curve: [(f32, f32); 3], corner: Color }
/// `share` gives a setting's part of its range, `start` its value when the page opened.
pub fn landscape(share: impl Fn(Feature) -> Option<f32>, value: impl Fn(Feature) -> Option<u16>, start: impl Fn(Feature) -> Option<u16>) -> Item {
    let light = glow(share(Brightness).unwrap_or(1.0));
    let contrast = 0.4 + 1.2 * share(Contrast).unwrap_or(0.5);
    let tint = tint(value(Preset).unwrap_or(0));
    let curve = [0, 1, 2].map(|i| {
        let g = Feature::GAINS[i];
        let k = light * match (value(g), start(g)) { (Some(v), Some(s)) if s > 0 => (v as f32 / s as f32).min(1.5), _ => 1.0 } * tint[i];
        (contrast * k, (0.5 - 0.5 * contrast) * k)
    });
    Item::own("screen", move |t, width| canvas(Landscape { curve, corner: t.panel }).width(Fill).height(width * 150.0 / 400.0).into())
}
impl<M> canvas::Program<M> for Landscape {
    type State = ();
    fn draw(&self, _: &(), renderer: &Renderer, _: &kit::iced::Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let k = bounds.width / 400.0;
        let at = |x: f32, y: f32| Point::new(x * k, y * k);
        let look = |c: Color| { let f = |v: f32, i: usize| (v * self.curve[i].0 + self.curve[i].1).clamp(0.0, 1.0); Color::from_rgb(f(c.r, 0), f(c.g, 1), f(c.b, 2)) };
        let mut f = canvas::Frame::new(renderer, bounds.size());
        let lines = |all: &[(f32, f32)]| canvas::Path::new(|p| { p.move_to(at(all[0].0, all[0].1)); for q in &all[1..] { p.line_to(at(q.0, q.1)); } p.close(); });
        // A wave of two curves down to the bottom.
        let wave = |a: (f32, f32), b: [f32; 4], c: [f32; 4]| canvas::Path::new(|p| { p.move_to(at(a.0, a.1)); for q in [b, c] { p.quadratic_curve_to(at(q[0], q[1]), at(q[2], q[3])); } p.line_to(at(400.0, 150.0)); p.line_to(at(0.0, 150.0)); p.close(); });
        f.fill_rectangle(Point::ORIGIN, bounds.size(), look(color(SKY)));
        f.fill(&canvas::Path::circle(at(292.0, 42.0), 20.0 * k), look(color(SUN)));
        f.fill(&lines(&[(0.0, 104.0), (88.0, 40.0), (146.0, 84.0), (196.0, 52.0), (288.0, 112.0), (400.0, 66.0), (400.0, 132.0), (0.0, 132.0)]), look(color(FAR)));
        f.fill(&wave((0.0, 112.0), [92.0, 74.0, 200.0, 106.0], [308.0, 138.0, 400.0, 94.0]), look(color(HILL)));
        f.fill(&wave((0.0, 130.0), [110.0, 110.0, 220.0, 128.0], [330.0, 146.0, 400.0, 122.0]), look(color(NEAR)));
        f.fill(&lines(&[(92.0, 104.0), (108.0, 91.0), (124.0, 104.0), (124.0, 119.0), (92.0, 119.0)]), look(color(ROOF)));
        for i in 0..8 { let v = (i as f32 * 36.4).round() / 255.0; f.fill_rectangle(at(i as f32 * 50.0, 132.0), Size::new(50.5 * k, 18.0 * k), look(Color::from_rgb(v, v, v))); }
        // Round corners, in the colour around the picture.
        let (w, h, r) = (bounds.width, bounds.height, 20.0_f32);
        for (x, y, dx, dy) in [(0.0_f32, 0.0_f32, r, r), (w, 0.0, -r, r), (0.0, h, r, -r), (w, h, -r, -r)] {
            f.fill(&canvas::Path::new(|p| { let (ox, oy) = (x - dx.signum(), y - dy.signum()); p.move_to(Point::new(ox, oy)); p.line_to(Point::new(x + dx, oy)); p.line_to(Point::new(x + dx, y)); p.quadratic_curve_to(Point::new(x + dx * 0.16, y + dy * 0.16), Point::new(x, y + dy)); p.line_to(Point::new(ox, y + dy)); p.close(); }), self.corner);
        }
        vec![f.into_geometry()]
    }
}

// ---- questions in the panel ----
pub fn step(id: &str, title: String, words: &'static str) -> Item {
    Item::own(id, move |t, _| container(column![text(title.clone()).size(20).font(SEMI).line_height(1.25).color(t.text), text(words).size(15).color(t.muted)].spacing(6)).padding(20).width(Fill).style(move |_: &kit::iced::Theme| plate(t.surface, 20.0)).into())
}
/// `left`: seconds until the monitor goes back.
pub fn countdown(title: String, left: f32) -> Item {
    Item::own("waiting", move |t, _| {
        let whole = left.ceil() as u32;
        let words = if left > 0.0 { format!("Switching back in {whole} {}.", if whole == 1 { "second" } else { "seconds" }) } else { "Switching back…".into() };
        let part = ((left / 15.0).clamp(0.0, 1.0) * 1000.0) as u16;
        let bar = container(row![container(space().height(8)).width(FillPortion(part.max(1))).style(move |_: &kit::iced::Theme| plate(t.accent, 4.0)), space().width(FillPortion((1000 - part).max(1)))])
            .style(move |_: &kit::iced::Theme| plate(t.line, 4.0));
        container(column![text(title.clone()).size(20).font(SEMI).line_height(1.25).color(t.text), text(words).size(15).color(t.muted), container(bar).padding([6, 0]),
            draw::option(t, "Keep this input", true, Some(Event::Pick("keep".into()))).width(Fill)].spacing(6)).padding(20).width(Fill).style(move |_: &kit::iced::Theme| plate(t.surface, 20.0)).into()
    })
}

// ---- the guide ----
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Button { pub id: String, pub label: String, pub on: bool, pub off: bool }
/// Everything the card at the bottom says. Its events are `Event::Own` with the name of a button or slider.
#[derive(Clone, Default)]
pub struct Card {
    pub step: usize, pub steps: usize,
    pub title: String, pub text: String,
    /// Something that just happened.
    pub word: String,
    pub lines: Vec<String>,
    pub choices: Vec<Button>,
    pub sliders: Vec<Item>,
    /// The name typed for a scene.
    pub entry: Option<String>,
    /// On the left, then on the right.
    pub foot: [Vec<Button>; 2],
}
/// What covers the screen.
#[derive(Clone)]
pub enum Over { Card(Card), /** A hint and how visible it is. */ Hint(String, f32) }
/// The last test picture, so that it is made once.
pub type Last = Rc<RefCell<Option<(Picture, [u32; 2], f32, image::Handle, Vec<Label>)>>>;
/// Points at the bottom that the card may cover.
const CARD: f32 = 350.0;

fn own(name: impl Into<String>) -> Event { Event::Own(name.into(), vec![]) }

pub fn full(picture: Picture, over: Over, area: Option<[i32; 4]>, last: &Last, size: Size) -> Element<'static, Event> {
    let real = area.map_or([size.width as u32, size.height as u32], |a| [a[2] as u32, a[3] as u32]);
    let scale = real[0] as f32 / size.width.max(1.0);
    let guide = matches!(over, Over::Card(_));
    let ground: Element<'static, Event> = if let Picture::Plain([r, g, b]) = picture {
        container(space()).width(Fill).height(Fill).style(move |_: &kit::iced::Theme| plate(Color::from_rgb8(r, g, b), 0.0)).into()
    } else {
        let free = if guide { CARD } else { 0.0 };
        let mut last = last.borrow_mut();
        if last.as_ref().is_none_or(|l| (l.0, l.1, l.2) != (picture, real, free)) {
            let Drawn { w, h, px, labels } = make(picture, real[0] as usize, real[1] as usize, scale, (free * scale) as usize);
            *last = Some((picture, real, free, image::Handle::from_rgba(w as u32, h as u32, px), labels));
        }
        let (.., handle, labels) = last.as_ref().unwrap();
        stack![image(handle.clone()).width(Fill).height(Fill).content_fit(kit::iced::ContentFit::Fill).filter_method(image::FilterMethod::Nearest), canvas(Labels(labels.clone(), scale)).width(Fill).height(Fill)].into()
    };
    match over {
        Over::Card(c) => stack![ground, container(card(Theme::app(picture.dark()), c, (size.width - 32.0).min(900.0))).width(Fill).height(Fill).padding(20).align_x(Center).align_y(alignment::Vertical::Bottom)].into(),
        Over::Hint(words, seen) => {
            let t = Theme::app(!picture.dark());
            let hint = container(text(words).size(18).font(SEMI).color(t.text.scale_alpha(seen))).padding([14, 22]).style(move |_: &kit::iced::Theme| plate(t.panel.scale_alpha(seen * 0.92), 16.0));
            let all = if seen > 0.0 { stack![ground, container(hint).width(Fill).height(Fill).padding(40).align_x(Center).align_y(alignment::Vertical::Bottom)].into() } else { ground };
            mouse_area(all).on_press(own("next")).interaction(if seen > 0.0 { mouse::Interaction::Pointer } else { mouse::Interaction::Hidden }).into()
        }
    }
}

struct Labels(Vec<Label>, f32);
impl<M> canvas::Program<M> for Labels {
    type State = ();
    fn draw(&self, _: &(), renderer: &Renderer, _: &kit::iced::Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let mut f = canvas::Frame::new(renderer, bounds.size());
        for l in &self.0 {
            f.fill_text(canvas::Text { content: l.text.clone(), position: Point::new(l.x / self.1, l.y / self.1), color: Color::from_rgb8(l.grey, l.grey, l.grey), size: l.size.into(), font: SEMI,
                align_x: if l.left { text::Alignment::Left } else { text::Alignment::Center }, ..Default::default() });
        }
        vec![f.into_geometry()]
    }
}

fn press(t: Theme, b: Button) -> Element<'static, Event> {
    let Button { id, label, on, off } = b;
    button(text(label).size(16).font(SEMI).wrapping(text::Wrapping::None)).padding([11, 18]).on_press_maybe((!off).then(|| own(id)))
        .style(move |_: &kit::iced::Theme, _| paint(if on { t.accent } else { t.surface }, if on { t.on_accent } else { t.text }, 14.0, off)).into()
}
fn card(t: Theme, c: Card, width: f32) -> Element<'static, Event> {
    let dots = row((0..c.steps).map(|i| container(space().width(if i == c.step { 22 } else { 8 }).height(8)).style(move |_: &kit::iced::Theme| plate(if i <= c.step { t.accent } else { t.line }, 4.0)).into())).spacing(6);
    let mut out = Column::new().spacing(14).push(row![text(c.title).size(22).font(BOLD).width(Fill), dots].align_y(Center));
    out = out.push(text(c.text).size(18).line_height(1.35));
    if !c.word.is_empty() { out = out.push(text(c.word).size(16).font(SEMI)); }
    // Many lines stand in two columns, so that the card stays low.
    if !c.lines.is_empty() {
        let half = if c.lines.len() > 3 { c.lines.len().div_ceil(2) } else { c.lines.len() };
        out = out.push(row(c.lines.chunks(half).map(|l| Column::with_children(l.iter().map(|l| text(l.clone()).size(16).color(t.muted).into())).spacing(4).width(Fill).into())).spacing(24));
    }
    let entry = c.entry.map(|name| row![field(t, "Name of the scene", &name, false).size(16).on_input(|s| own(format!("name {s}"))).on_submit(own("save")),
        press(t, Button { id: "save".into(), label: "Save as scene".into(), off: name.trim().is_empty(), ..Default::default() })].spacing(8).align_y(Center));
    if !c.choices.is_empty() { out = out.push(row(c.choices.into_iter().map(|b| press(t, b))).spacing(8).wrap()); }
    if let Some(e) = entry { out = out.push(e); }
    if !c.sliders.is_empty() {
        let one = (width - 48.0) / c.sliders.len() as f32;
        out = out.push(row(c.sliders.into_iter().map(|i| container(draw::items(t, &[i], &draw::State::default(), one).map(|m| match m {
            Msg::Slide(id, v) => Event::Own(id, vec![v as f32]),
            _ => own(""),
        })).width(FillPortion(1)).into())).spacing(24));
    }
    let [left, right] = c.foot;
    out = out.push(row![row(left.into_iter().map(|b| press(t, b))).spacing(8), space().width(Fill), row(right.into_iter().map(|b| press(t, b))).spacing(8)].align_y(Center));
    container(out).padding(24).width(width).height(Shrink).style(move |_: &kit::iced::Theme| container::Style { text_color: Some(t.text), border: Border { color: t.line, width: 1.0, radius: 24.0.into() }, ..plate(t.panel, 24.0) }).into()
}
