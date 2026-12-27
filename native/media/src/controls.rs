//! Items only these pages have. What the user does with them comes back as `Event::Own`.
use crate::math::{self, HIGH, LOW, is_pass, signed, tenth};
use desktopus_core::sound::preset::{Kind, Preset};
use kit::draw::{self, paint, plate};
use kit::iced::keyboard::{self, key::Named};
use kit::iced::widget::canvas::{self, Frame, Geometry, Path, Stroke, Text};
use kit::iced::widget::image::{FilterMethod, Handle};
use kit::iced::widget::{Column, button, column, container, image, row, space, stack, text};
use kit::iced::{self, Center, Color, Element, Fill, FillPortion, Padding, Point, Rectangle, Renderer, Size, mouse, window};
use kit::item::Action;
use kit::{BOLD, Event, MEDIUM, SEMI, Theme};
use std::time::{Duration, Instant};

type El = Element<'static, Event>;
type Style = iced::Theme;
fn own(name: &str, v: Vec<f32>) -> canvas::Action<Event> { canvas::Action::publish(Event::Own(name.into(), v)) }
fn words(s: String, x: f32, y: f32, color: Color, font: iced::Font) -> Text {
    Text { content: s, position: Point::new(x, y), color, size: 14.0.into(), font, align_x: iced::advanced::text::Alignment::Center, align_y: iced::alignment::Vertical::Center, ..Default::default() }
}
fn line(at: impl Iterator<Item = Point>) -> Path { Path::new(|b| for (i, p) in at.enumerate() { if i == 0 { b.move_to(p) } else { b.line_to(p) } }) }
fn round(color: Color, width: f32) -> Stroke<'static> { Stroke { line_cap: canvas::LineCap::Round, line_join: canvas::LineJoin::Round, ..Stroke::default().with_color(color).with_width(width) } }

pub const KINDS: [(Kind, &str, &str); 5] = [(Kind::Peak, "peak", "Peak"), (Kind::LowShelf, "low_shelf", "Low shelf"), (Kind::HighShelf, "high_shelf", "High shelf"), (Kind::LowPass, "low_pass", "Low pass"), (Kind::HighPass, "high_pass", "High pass")];

const TALL: f32 = 262.0;
const TOP: f32 = 44.0;
const BOTTOM: f32 = 34.0;
const SIDE: f32 = 20.0;

/// The curve with a round point for each band: gains above, frequencies below. Answers "pick" [band],
/// "edit" [band, freq, gain] and "remove" [band].
pub fn eq(t: Theme, p: &Preset, band: usize) -> El { canvas::Canvas::new(Eq::new(t, p, band)).width(Fill).height(TALL).into() }
struct Eq { t: Theme, p: Preset, band: usize, freqs: Vec<f64>, db: Vec<f64>, /** The curve at each band. */ at: Vec<f64>, range: f64 }
#[derive(Default)]
struct Grip { /** The band being dragged, and the scale from when that began. */ held: Option<(usize, f64)>, /** Keys work on the chosen band. */ focus: bool, keys: bool }

impl Eq {
    fn new(t: Theme, p: &Preset, band: usize) -> Self {
        let freqs = math::spread(LOW, HIGH, 200);
        let db = math::curve(p, &freqs);
        let at = math::curve(p, &p.bands.iter().map(|b| b.freq.clamp(LOW, HIGH)).collect::<Vec<_>>());
        let most = db.iter().copied().chain(p.bands.iter().map(|b| b.gain)).fold(0.0, |m: f64, v| m.max(v.abs()));
        Self { t, p: p.clone(), band, freqs, db, at, range: ((most / 6.0).ceil() * 6.0).max(12.0) }
    }
    /// The scale stands still under a point that is being dragged.
    fn range(&self, s: &Grip) -> f64 { s.held.map_or(self.range, |h| h.1) }
    fn x(f: f64, width: f32) -> f32 { SIDE + ((f.clamp(LOW, HIGH) / LOW).ln() / (HIGH / LOW).ln()) as f32 * (width - 2.0 * SIDE) }
    fn y(db: f64, range: f64) -> f32 { TOP + ((range - db.clamp(-range, range)) / (2.0 * range)) as f32 * (TALL - TOP - BOTTOM) }
    fn point(&self, i: usize, width: f32, range: f64) -> Point { Point::new(Self::x(self.p.bands[i].freq, width), Self::y(self.at[i], range)) }
    /// The nearest point within reach, since neighbours can lie over each other.
    fn near(&self, s: &Grip, bounds: Rectangle, cursor: mouse::Cursor) -> Option<usize> {
        let at = cursor.position_in(bounds)?;
        (0..self.p.bands.len()).map(|i| (self.point(i, bounds.width, self.range(s)).distance(at), i)).filter(|d| d.0 < 24.0).min_by(|a, b| a.0.total_cmp(&b.0)).map(|d| d.1)
    }
    fn edit(i: usize, freq: f64, gain: f64) -> canvas::Action<Event> { own("edit", vec![i as f32, freq as f32, gain as f32]).and_capture() }
}

impl canvas::Program<Event> for Eq {
    type State = Grip;
    fn update(&self, s: &mut Grip, event: &iced::Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<canvas::Action<Event>> {
        match event {
            iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let near = self.near(s, bounds, cursor);
                (s.focus, s.keys) = (near.is_some(), false);
                s.held = near.map(|i| (i, self.range));
                let i = near?;
                Some(if i == self.band { canvas::Action::capture() } else { own("pick", vec![i as f32]).and_capture() })
            }
            iced::Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let (i, range) = s.held?;
                let (at, b) = (cursor.position()?, self.p.bands.get(i)?);
                let (px, py) = (f64::from((at.x - bounds.x - SIDE) / (bounds.width - 2.0 * SIDE)), f64::from((at.y - bounds.y - TOP) / (TALL - TOP - BOTTOM)));
                let freq = (LOW * (HIGH / LOW).powf(px)).clamp(LOW, HIGH).round();
                let target = (range - py * 2.0 * range).clamp(-range, range);
                let mut moved = self.p.clone();
                moved.bands[i].freq = freq;
                Some(Self::edit(i, freq, if is_pass(b) { 0.0 } else { math::gain_for(&moved, i, target, range.min(30.0)) }))
            }
            iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => { s.held.take()?; Some(canvas::Action::request_redraw().and_capture()) }
            iced::Event::Keyboard(keyboard::Event::KeyPressed { key: keyboard::Key::Named(key), modifiers, .. }) if s.focus => {
                let (i, b) = (self.band, self.p.bands.get(self.band)?);
                let fine = if modifiers.shift() { 0.2 } else { 1.0 };
                let step = 2f64.powf(fine / 12.0);
                let gain = |by: f64| Self::edit(i, b.freq, if is_pass(b) { 0.0 } else { tenth((b.gain + by).clamp(-30.0, 30.0)) });
                let freq = |f: f64| Self::edit(i, f.clamp(LOW, HIGH).round(), b.gain);
                let done = match key {
                    Named::ArrowUp => gain(0.5 * fine),
                    Named::ArrowDown => gain(-0.5 * fine),
                    Named::ArrowRight => freq((b.freq + 1.0).max(b.freq * step)),
                    Named::ArrowLeft => freq((b.freq - 1.0).min(b.freq / step)),
                    Named::Delete => own("remove", vec![i as f32]).and_capture(),
                    _ => return None,
                };
                s.keys = true;
                Some(done)
            }
            _ => None,
        }
    }
    fn mouse_interaction(&self, s: &Grip, bounds: Rectangle, cursor: mouse::Cursor) -> mouse::Interaction {
        if s.held.is_some() { mouse::Interaction::Grabbing } else if self.near(s, bounds, cursor).is_some() { mouse::Interaction::Grab } else { mouse::Interaction::default() }
    }
    fn draw(&self, s: &Grip, r: &Renderer, _: &Style, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let (t, width, range) = (self.t, bounds.width, self.range(s));
        let mut f = Frame::new(r, bounds.size());
        f.fill(&Path::rounded_rectangle(Point::ORIGIN, bounds.size(), 20.0.into()), t.surface);
        for hz in [32, 64, 125, 250, 500, 1000, 2000, 4000, 8000, 16000] {
            f.fill_text(words(if hz >= 1000 { format!("{}k", hz / 1000) } else { hz.to_string() }, Self::x(f64::from(hz), width), TALL - 17.0, t.muted, MEDIUM));
        }
        for b in &self.p.bands { let x = Self::x(b.freq, width); f.stroke(&Path::line(Point::new(x, TOP), Point::new(x, TALL - BOTTOM)), round(t.line, 4.0)); }
        f.stroke(&Path::line(Point::new(0.0, Self::y(0.0, range)), Point::new(width, Self::y(0.0, range))), round(t.line, 1.5));
        let curve = || self.freqs.iter().zip(&self.db).map(|(hz, db)| Point::new(Self::x(*hz, width), Self::y(*db, range)));
        let foot = TALL - BOTTOM + 6.0;
        f.fill(&line(curve().chain([Point::new(width - SIDE, foot), Point::new(SIDE, foot)])), t.accent.scale_alpha(0.16));
        f.stroke(&line(curve()), round(t.accent, 3.5));
        let mut taken: Vec<f32> = vec![];
        let chosen = (self.band < self.p.bands.len()).then_some(self.band);
        // The chosen one gets its number first, and is drawn over the others.
        let rest = (0..self.p.bands.len()).filter(|i| Some(*i) != chosen);
        for i in chosen.into_iter().chain(rest.clone()) {
            let b = &self.p.bands[i];
            let room = Self::x(b.freq, width).clamp(24.0, width - 24.0);
            if taken.iter().any(|x| (x - room).abs() < 40.0) { continue; }
            taken.push(room);
            f.fill_text(words(if is_pass(b) { "cut".into() } else { signed(b.gain) }, room, 21.0, if chosen == Some(i) { t.accent } else { t.text }.scale_alpha(if b.on { 1.0 } else { 0.45 }), BOLD));
        }
        for i in rest.chain(chosen) {
            let (at, on, soft) = (self.point(i, width, range), chosen == Some(i), if self.p.bands[i].on { 1.0 } else { 0.45 });
            let dot = Path::circle(at, 9.0);
            f.fill(&dot, if on { t.accent } else { t.panel }.scale_alpha(soft));
            f.stroke(&dot, round(t.accent.scale_alpha(soft), 4.0));
            if on && s.keys { f.stroke(&Path::circle(at, 16.0), round(t.accent, 3.0)); }
        }
        vec![f.into_geometry()]
    }
}

/// Presets as cards with their curve. Answers `Event::Pick` with the name.
pub fn curves(t: Theme, cards: &[Preset], value: Option<&str>) -> El {
    let freqs = math::spread(25.0, 18000.0, 40);
    let mut grid = Column::new().spacing(8);
    for three in cards.chunks(3) {
        // All three as high as the one with the longest name.
        let lines = three.iter().map(|p| (p.name.chars().count() as f32 * 7.8 / 112.0).ceil().max(1.0)).fold(1.0, f32::max);
        let mut r = row![].spacing(8);
        for p in three {
            let on = value == Some(&p.name);
            let picture = canvas::Canvas::new(Small(t, math::curve(p, &freqs))).width(Fill).height(40);
            r = r.push(button(column![picture, space().height(8), text(p.name.clone()).size(15).font(SEMI).line_height(1.25)]).width(FillPortion(1)).height(66.0 + lines * 18.75)
                .padding(Padding { top: 8.0, right: 8.0, bottom: 10.0, left: 8.0 }).on_press(Event::Pick(p.name.clone()))
                .style(move |_: &Style, _| paint(if on { t.accent } else { t.surface }, if on { t.on_accent } else { t.text }, 16.0, false)));
        }
        for _ in three.len()..3 { r = r.push(space().width(FillPortion(1))); }
        grid = grid.push(r);
    }
    grid.into()
}
struct Small(Theme, Vec<f64>);
impl canvas::Program<Event> for Small {
    type State = ();
    fn draw(&self, _: &(), r: &Renderer, _: &Style, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let Size { width, height } = bounds.size();
        let mut f = Frame::new(r, bounds.size());
        f.fill(&Path::rounded_rectangle(Point::ORIGIN, bounds.size(), 10.0.into()), self.0.panel);
        let curve = || self.1.iter().enumerate().map(|(i, v)| Point::new(i as f32 * width / 39.0, 20.0 - v.clamp(-9.0, 9.0) as f32 * 1.9));
        // The lower corners are round like the card.
        let foot = (0..=12).map(|i| { let (sin, cos) = (i as f32 * std::f32::consts::PI / 12.0).sin_cos(); Point::new(if i <= 6 { width - 10.0 } else { 10.0 } + cos * 10.0, height - 10.0 + sin * 10.0) });
        f.fill(&line(curve().chain(foot)), self.0.accent.scale_alpha(0.16));
        f.stroke(&line(curve()), round(self.0.accent, 2.5));
        vec![f.into_geometry()]
    }
}

pub struct Field { pub id: &'static str, pub label: &'static str, pub text: String, pub off: bool, pub secret: bool, /** 0 shares what is left. */ pub width: f32 }
/// Text fields side by side. Answers "id=text" for every letter, and `Event::Submit` for Enter.
pub fn fields(t: Theme, all: &[Field]) -> El {
    row(all.iter().map(|x| {
        let mut f = draw::field(t, "", &x.text, x.secret);
        if !x.off { let id = x.id; f = f.on_input(move |s| Event::Own(format!("{id}={s}"), vec![])).on_submit(Event::Submit(String::new())); }
        let c = column![text(x.label).size(14).color(t.muted), f].spacing(6);
        if x.width > 0.0 { c.width(x.width) } else { c.width(Fill) }.into()
    })).spacing(6).into()
}

/// The two large buttons for listening, and a small one after them.
pub fn big(t: Theme, all: &[Action], off: bool) -> El {
    row(all.iter().enumerate().map(|(n, a)| {
        let (on, off) = (a.pressed, off || a.disabled);
        let label = container(text(a.label.clone()).size(if n < 2 { 17 } else { 15 }).font(SEMI)).center(Fill);
        button(label).padding(0).height(88).width(if n < 2 { Fill } else { 88.into() }).on_press_maybe((!off).then(|| Event::Pick(a.id.clone())))
            .style(move |_: &Style, _| paint(if on { t.accent } else { t.surface }, if on { t.on_accent } else { t.text }, if n < 2 { 20.0 } else { 14.0 }, off)).into()
    })).spacing(6).into()
}

/// One calm step of something that takes a few. `rounds`: how many are done, and how many there are.
pub fn step(t: Theme, title: &str, words: &str, rounds: Option<(usize, usize)>) -> El {
    let mut c = Column::new().spacing(6).width(Fill);
    if let Some((done, all)) = rounds {
        let dots = row((0..all).map(|n| container(space().height(8)).width(Fill).style(move |_: &Style| plate(if n < done { t.accent } else { t.line }, 4.0)).into())).spacing(6);
        c = c.push(container(dots).padding(Padding { bottom: 10.0, ..Default::default() }));
    }
    c = c.push(text(title.to_string()).size(20).font(SEMI).line_height(1.25).color(t.text)).push(text(words.to_string()).size(15).color(t.muted).line_height(1.4));
    container(c).padding(20).style(move |_: &Style| plate(t.surface, 20.0)).into()
}

/// How loud it is, 0 to 1. While it is on screen it asks for the next value with "tick".
pub fn meter(t: Theme, label: &'static str, peak: f32, live: bool) -> El {
    // 60 dB below full is as good as silent.
    let db = 20.0 * peak.max(1e-9).log10();
    let share = (100.0 + db * 100.0 / 60.0).clamp(0.0, 100.0);
    let value = if share > 95.0 { "Too loud".into() } else if share > 0.0 { format!("{} dB", db.round() + 0.0) } else { "Silent".into() };
    let head = row![text(label).color(t.text).width(Fill), text(value).font(BOLD).color(t.text)].spacing(10).align_y(Center);
    column![head, space().height(8), canvas::Canvas::new(Meter { t, share, gap: Duration::from_millis(if live { 40 } else { 120 }) }).width(Fill).height(32)].into()
}
struct Meter { t: Theme, share: f32, gap: Duration }
const BARS: usize = 28;
impl canvas::Program<Event> for Meter {
    type State = Option<Instant>;
    fn update(&self, next: &mut Option<Instant>, event: &iced::Event, _: Rectangle, _: mouse::Cursor) -> Option<canvas::Action<Event>> {
        let iced::Event::Window(window::Event::RedrawRequested(now)) = event else { return None };
        if let Some(at) = next && *now < *at { return Some(canvas::Action::request_redraw_at(*at)); }
        *next = Some(*now + self.gap);
        Some(own("tick", vec![]))
    }
    fn draw(&self, _: &Self::State, r: &Renderer, _: &Style, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let mut f = Frame::new(r, bounds.size());
        let wide = (bounds.width + 4.0) / BARS as f32;
        for i in 0..BARS {
            let on = self.share > (i as f32 + 0.5) * 100.0 / BARS as f32;
            f.fill(&Path::rounded_rectangle(Point::new(i as f32 * wide, 0.0), Size::new(wide - 4.0, bounds.height), 4.0.into()), if on { self.t.accent } else { self.t.line });
        }
        vec![f.into_geometry()]
    }
}

/// The camera's picture, 16 to 9, with a few words on it.
pub fn preview(t: Theme, width: f32, picture: Option<Handle>, words: &'static str) -> El {
    let high = width * 9.0 / 16.0;
    let under: El = match picture {
        Some(p) => image(p).width(width).height(high).content_fit(iced::ContentFit::Fill).filter_method(FilterMethod::Linear).into(),
        None => container(space().width(width).height(high)).style(move |_: &Style| plate(t.surface, 20.0)).into(),
    };
    let pill = container(text(words).size(14).font(SEMI).color(t.text)).padding([5, 12]).style(move |_: &Style| plate(t.panel, 15.0));
    stack![under, container(pill).padding(10).width(Fill).height(high).align_y(iced::alignment::Vertical::Bottom)].into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use canvas::Program;
    use desktopus_core::sound::preset::Band;
    use mouse::{Button::Left, Cursor::Available};

    fn sent(a: Option<canvas::Action<Event>>) -> Option<(String, Vec<f32>)> { match a?.into_inner().0 { Some(Event::Own(n, v)) => Some((n, v)), _ => None } }
    const AT: Rectangle = Rectangle { x: 10.0, y: 20.0, width: 400.0, height: TALL };
    fn moved(p: Point) -> iced::Event { iced::Event::Mouse(mouse::Event::CursorMoved { position: p }) }

    #[test]
    fn a_point_is_dragged_on_the_curve() {
        let mut p = Preset { bands: vec![Band::new(Kind::Peak, 200.0, 3.0, 1.0), Band::new(Kind::Peak, 5000.0, 0.0, 1.0)], ..Default::default() };
        let mut s = Grip::default();
        let q = Eq::new(Theme::app(false), &p, 1);
        let from = q.point(0, 400.0, q.range) + iced::Vector::new(10.0, 20.0);
        let press = iced::Event::Mouse(mouse::Event::ButtonPressed(Left));
        assert!(q.update(&mut s, &press, AT, Available(from + iced::Vector::new(40.0, 0.0))).is_none(), "out of reach");
        assert_eq!(sent(q.update(&mut s, &press, AT, Available(from + iced::Vector::new(9.0, -9.0)))), Some(("pick".into(), vec![0.0])));
        // To 1000 Hz and up to 6 dB.
        let to = Point::new(10.0 + Eq::x(1000.0, 400.0), 20.0 + Eq::y(6.0, 12.0));
        let (name, v) = sent(q.update(&mut s, &moved(to), AT, Available(to))).unwrap();
        assert_eq!((&*name, v[0]), ("edit", 0.0));
        assert!((v[1] - 1000.0).abs() < 2.0, "{v:?}");
        (p.bands[0].freq, p.bands[0].gain) = (v[1].into(), v[2].into());
        assert!((math::curve(&p, &[1000.0])[0] - 6.0).abs() < 0.1, "{v:?}");
        // Far above the drawing it stops at the edge of the scale, which does not move while the point is held.
        let q = Eq::new(Theme::app(false), &p, 0);
        let (_, v) = sent(q.update(&mut s, &moved(Point::new(to.x, -500.0)), AT, Available(Point::new(to.x, -500.0)))).unwrap();
        assert_eq!((v[2], q.range(&s)), (12.0, 12.0));
        q.update(&mut s, &iced::Event::Mouse(mouse::Event::ButtonReleased(Left)), AT, Available(to));
        assert!(q.update(&mut s, &moved(to), AT, Available(to)).is_none());
    }
    #[test]
    fn the_meter_asks_again_and_again_but_not_more_often() {
        let (m, mut next, now) = (Meter { t: Theme::app(true), share: 0.0, gap: Duration::from_millis(40) }, None, Instant::now());
        let mut at = |ms| sent(m.update(&mut next, &iced::Event::Window(window::Event::RedrawRequested(now + Duration::from_millis(ms))), AT, mouse::Cursor::Unavailable)).is_some();
        assert_eq!([0, 10, 39, 40, 60, 85].map(&mut at), [true, false, false, true, false, true]);
    }
}
