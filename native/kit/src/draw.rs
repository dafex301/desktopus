//! Draws items. The measures are those of the design.
use crate::item::{Choice, Event, Item, Kind, LIGHTS};
use crate::theme::{color, from_hsl, to_hsl};
use crate::{BOLD, SEMI, Theme, icon};
use iced::border::Radius;
use iced::widget::{self, Column, button, column, container, mouse_area, pick_list, row, scrollable, slider, space, text, text_input, toggler};
use iced::{Background, Border, Center, Color, Element, Fill, FillPortion, Gradient, Length, Padding, Radians, Shadow, Vector, mouse};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug)]
pub enum Msg {
    Did(String, Event),
    Slide(String, f64),
    Release(String),
    Typed(String, String),
    Submit(String),
    Fold(String),
    /// Opens the list of a long menu, or closes it.
    Choose(Option<String>),
    Search(String),
    /// Opens the colour mixer of an item, or closes it.
    Mix(String, String),
    /// Hue, saturation or lightness of the mixer moved.
    Shade(String, usize, f32),
    File(String),
    /// The number of a row.
    Number(String),
}
/// What the window has to do now.
pub enum Out { Nothing, Event(String, Event), Pick(String), /** Ask for a file with these extensions, then send `Event::File`. */ File(String, Vec<String>) }

/// What belongs to the panel and not to the device: open folds, half typed words, a slider that is being dragged.
#[derive(Default)]
pub struct State { held: Option<(String, f64)>, typed: HashMap<String, String>, folds: HashSet<String>, choosing: Option<(String, String)>, mixing: Option<(String, [f32; 3])>, /** The row that belongs to the part picked on the model. */ pub picked: Option<String>, /** Item id to its number on the model. */ pub numbers: HashMap<String, usize> }

fn find<'a>(items: &'a [Item], id: &str) -> Option<&'a Item> {
    items.iter().find_map(|i| if i.id == id { Some(i) } else { match &i.kind { Kind::Fold { items, .. } | Kind::Select { items, .. } | Kind::Switch { items, .. } => find(items, id), _ => None } })
}

impl State {
    /// `items` are those on screen.
    pub fn update(&mut self, items: &[Item], msg: Msg) -> Out {
        match msg {
            Msg::Did(id, e) => { self.choosing = None; return Out::Event(id, e); }
            Msg::Slide(id, v) => { self.held = Some((id.clone(), v)); return Out::Event(id, Event::Slide(v)); }
            Msg::Release(id) => if let Some((i, v)) = self.held.take() && i == id { return Out::Event(id, Event::Release(v)); },
            Msg::Typed(id, t) => { let most = match find(items, &id).map(|i| &i.kind) { Some(Kind::Entry { most, .. }) => *most, _ => 60 }; self.typed.insert(id, t.chars().take(most).collect()); }
            Msg::Submit(id) => {
                let Some(Item { kind: Kind::Entry { value, secret, .. }, .. }) = find(items, &id) else { return Out::Nothing };
                let words = self.typed.get(&id).unwrap_or(value).trim().to_string();
                if *secret { self.typed.remove(&id); }
                if !words.is_empty() { return Out::Event(id, Event::Submit(words)); }
            }
            Msg::Fold(id) => if !self.folds.remove(&id) { self.folds.insert(id); },
            Msg::Choose(id) => self.choosing = id.map(|i| (i, String::new())),
            Msg::Search(q) => if let Some(c) = &mut self.choosing { c.1 = q; },
            Msg::Mix(id, now) => self.mixing = if self.mixing.as_ref().is_some_and(|m| m.0 == id) { None } else { let [h, s, l] = to_hsl(&now); Some((id, [h, s, l.clamp(0.05, 0.95)])) },
            Msg::Shade(id, i, v) => if let Some(m) = &mut self.mixing { m.1[i] = v; if i == 0 && m.1[1] < 0.05 { m.1[1..].copy_from_slice(&[1.0, 0.5]); } return Out::Event(id, Event::Color(from_hsl(m.1[0], m.1[1], m.1[2]))); },
            Msg::File(id) => if let Some(Item { kind: Kind::File { extensions, .. }, .. }) = find(items, &id) { return Out::File(id, extensions.clone()); },
            Msg::Number(id) => return Out::Pick(id),
        }
        Out::Nothing
    }
    /// Another page: nothing of the old one stays.
    pub fn clear(&mut self) { *self = Self::default(); }
    /// The value in a text field that the page wants to be empty again.
    pub fn forget(&mut self, id: &str) { self.typed.remove(id); }
    /// Whether the list of a menu covers the panel. Escape then closes only that.
    pub fn choosing(&self) -> bool { self.choosing.is_some() }
}

type El = Element<'static, Msg>;
pub fn plate(c: Color, r: impl Into<Radius>) -> container::Style { container::Style { background: Some(c.into()), border: Border::default().rounded(r), ..Default::default() } }
pub fn paint(bg: Color, fg: Color, r: f32, off: bool) -> button::Style {
    let a = if off { 0.5 } else { 1.0 };
    button::Style { background: Some(bg.scale_alpha(a).into()), text_color: fg.scale_alpha(a), border: Border::default().rounded(r), ..Default::default() }
}
/// About how wide a word is at 15 px.
fn wide(s: &str) -> f32 { s.chars().map(|c| if "iljtfr.,:'|I ".contains(c) { 4.8 } else if c.is_uppercase() || "mwMW".contains(c) { 10.6 } else { 8.4 }).sum() }

/// A button in the panel. `on` and primary ones have the accent.
pub fn option<M: Clone + 'static>(t: Theme, label: impl Into<String>, on: bool, msg: Option<M>) -> button::Button<'static, M> {
    let off = msg.is_none();
    button(container(text(label.into()).size(15).font(SEMI).line_height(1.2)).center_x(Fill).center_y(Length::Shrink)).padding([13, 10]).on_press_maybe(msg)
        .style(move |_: &iced::Theme, _| paint(if on { t.accent } else { t.surface }, if on { t.on_accent } else { t.text }, 14.0, off))
}
pub fn round<M: Clone + 'static>(t: Theme, bg: Color, d: &'static str, msg: M) -> El2<M> {
    button(container(icon::icon(d, 24.0, t.text)).center(48)).padding(0).on_press(msg).style(move |_: &iced::Theme, _| paint(bg, t.text, 24.0, false)).into()
}
type El2<M> = Element<'static, M>;

/// Buttons side by side, on more lines when they do not fit. Each line is filled.
fn lines(all: Vec<(String, El)>, width: f32) -> El {
    let need = |s: &str| (wide(s) + 24.0).max(44.0);
    let (mut out, mut now, mut used) = (Column::new().spacing(6), vec![], 0.0);
    let close = |now: &mut Vec<(f32, El)>| row(now.drain(..).map(|(w, e)| container(e).width(FillPortion((w * 10.0) as u16)).into())).spacing(6);
    for (label, el) in all {
        let w = need(&label);
        if used > 0.0 && used + 6.0 + w > width { out = out.push(close(&mut now)); used = 0.0; }
        used += w + if used > 0.0 { 6.0 } else { 0.0 };
        now.push((w, el));
    }
    if !now.is_empty() { out = out.push(close(&mut now)); }
    out.into()
}

#[derive(Clone, PartialEq)]
struct Shown(Choice);
impl std::fmt::Display for Shown { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str(&self.0.label) } }

fn note(t: Theme, s: &str) -> El { text(s.to_string()).size(14).color(t.muted).line_height(1.4).into() }

/// The panel's items. When the list of a menu is open, that.
pub fn items(t: Theme, list: &[Item], st: &State, width: f32) -> El {
    if let Some((id, query)) = &st.choosing && let Some(Item { label, kind: Kind::Select { value, options, .. }, .. }) = find(list, id) { return chooser(t, id, label, value, options, query); }
    let mut out = Column::new().width(Fill);
    let mut before: Option<bool> = None;
    // A row of a part can be marked, so it has an edge. The others keep in line with it.
    let edge = if list.iter().any(|i| i.part.is_some()) { 10.0 } else { 0.0 };
    for i in list {
        // Rows of a mapping stand close together.
        let map = i.part.is_some();
        if let Some(b) = before { out = out.push(space().height(if b && map { 4 } else { 24 })); }
        before = Some(map);
        out = out.push(container(item(t, i, st, if map { width } else { width - 2.0 * edge })).padding([0.0, if map { 0.0 } else { edge }]));
    }
    out.into()
}

/// The options whose name or group holds every word that was typed, best match first, groups together.
pub fn search<'a>(options: &'a [Choice], typed: &str) -> Vec<&'a Choice> {
    let words: Vec<String> = typed.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() { return options.iter().collect(); }
    let whole = words.join(" ");
    let rank = |o: &Choice| { let n = o.label.to_lowercase(); if n == whole { 0 } else if n.starts_with(&whole) { 1 } else { 2 } };
    let mut found: Vec<&Choice> = options.iter().filter(|o| { let n = format!("{} {}", o.label, o.group).to_lowercase(); words.iter().all(|w| n.contains(w)) }).collect();
    found.sort_by_key(|o| rank(o));
    let mut groups: Vec<&str> = vec![];
    for o in &found { if !groups.contains(&o.group.as_str()) { groups.push(&o.group); } }
    found.sort_by_key(|o| groups.iter().position(|g| *g == o.group));
    found
}

fn chooser(t: Theme, id: &str, label: &str, value: &str, options: &[Choice], query: &str) -> El {
    let found = search(options, query);
    let first = found.iter().find(|o| !o.disabled).map_or(Msg::Choose(None), |o| Msg::Did(id.into(), Event::Pick(o.id.clone())));
    let mut out = column![
        row![round(t, t.surface, icon::BACK, Msg::Choose(None)), text(label.to_string()).size(20).font(SEMI).color(t.text)].spacing(14).align_y(Center),
        field(t, "Search", query, false).on_input(Msg::Search).on_submit(first).id(widget::Id::new("search")),
    ].spacing(12);
    let mut group = "";
    if found.is_empty() { out = out.push(note(t, "Nothing with that name.")); }
    for o in found {
        if o.group != group { group = &o.group; out = out.push(container(text(o.group.clone()).size(14).color(t.muted)).padding(Padding { top: 8.0, left: 4.0, ..Default::default() })); }
        let on = o.id == value;
        let msg = (!o.disabled).then(|| Msg::Did(id.into(), Event::Pick(o.id.clone())));
        out = out.push(button(text(o.label.clone()).size(15).font(SEMI)).width(Fill).padding([12, 14]).on_press_maybe(msg).style(move |_: &iced::Theme, s| paint(if on { t.accent } else if s == button::Status::Hovered { t.line } else { t.surface }, if on { t.on_accent } else { t.text }, 14.0, false)));
    }
    out.into()
}
pub fn field<M: Clone + 'static>(t: Theme, hint: &str, value: &str, secret: bool) -> text_input::TextInput<'static, M> {
    text_input(hint, value).secure(secret).size(15).font(SEMI).padding([12, 14]).style(move |_: &iced::Theme, s| text_input::Style {
        background: t.surface.into(), border: Border { color: if matches!(s, text_input::Status::Focused { .. }) { t.accent } else { Color::TRANSPARENT }, width: 2.0, radius: 14.0.into() }, icon: t.text, placeholder: t.muted, value: t.text, selection: t.line })
}

fn item(t: Theme, i: &Item, st: &State, width: f32) -> El {
    let number = st.numbers.get(&i.id).copied();
    let picked = number.is_some() && st.picked.as_deref() == Some(&i.id);
    let id = i.id.clone();
    let soft = if i.disabled { 0.6 } else { 1.0 };
    let label = |right: Option<El>| -> El {
        let mut r = row![].spacing(10).align_y(Center).height(Length::Shrink);
        if let Some(n) = number {
            r = r.push(button(container(text(n).size(15).font(BOLD)).center(30)).padding(0).on_press(Msg::Number(i.id.clone())).style(move |_: &iced::Theme, _| paint(if picked { t.accent } else { t.surface }, if picked { t.on_accent } else { t.text }, 15.0, false)));
        }
        r = r.push(text(i.label.clone()).color(t.text.scale_alpha(soft)).width(Fill));
        if let Some(e) = right { r = r.push(e); }
        container(r).height(Length::Shrink).align_y(Center).into()
    };
    let value = |s: String| -> El { text(s).font(BOLD).color(t.text.scale_alpha(soft)).into() };
    let inner = |list: &[Item]| -> El {
        let mut c = Column::new().spacing(14).width(Fill);
        for x in list { c = c.push(item(t, x, st, width)); }
        c.into()
    };
    let mut body = Column::new().width(Fill);
    let mut under = 10;
    let head = !i.label.is_empty();
    match &i.kind {
        Kind::Slider { value: v, min, max, step, show } => {
            let v = st.held.as_ref().filter(|h| h.0 == i.id).map_or(*v, |h| h.1).clamp(*min, *max);
            body = body.push(label(Some(value(show(v)))));
            let (a, off) = (id.clone(), i.disabled);
            let mut s = slider(*min..=*max, v, move |v| if off { Msg::Choose(None) } else { Msg::Slide(a.clone(), v) }).step(*step).height(36).style(rail(t, if i.disabled { t.line } else { t.accent }, false));
            if !i.disabled { s = s.on_release(Msg::Release(id)); }
            body = body.push(s);
        }
        Kind::Segmented { value: v, options } => {
            if head { body = body.push(label(None)).push(space().height(under)); }
            let all = options.iter().map(|o| (o.label.clone(), option(t, &*o.label, o.id == *v, (!i.disabled && !o.disabled).then(|| Msg::Did(id.clone(), Event::Pick(o.id.clone())))).width(Fill).into())).collect();
            body = body.push(lines(all, width));
        }
        Kind::Select { value: v, options, items } => {
            let now = options.iter().find(|o| o.id == *v);
            let long = options.len() > 12 || options.iter().any(|o| !o.group.is_empty());
            let menu: El = if i.disabled || long {
                let off = i.disabled;
                button(row![text(now.map_or("Choose", |o| &o.label).to_string()).size(15).font(SEMI).width(Fill).wrapping(text::Wrapping::None), icon::icon(icon::DOWN, 18.0, t.text)].align_y(Center)).width(190).padding([12, 12]).clip(true)
                    .on_press_maybe((!off).then(|| Msg::Choose(Some(id.clone())))).style(move |_: &iced::Theme, _| paint(t.surface, t.text, 14.0, off)).into()
            } else {
                let all: Vec<Shown> = options.iter().cloned().map(Shown).collect();
                pick_list(all, now.cloned().map(Shown), move |o| Msg::Did(id.clone(), Event::Pick(o.0.id))).placeholder("Choose").text_size(15).font(SEMI).width(190).padding([12, 12])
                    .handle(pick_list::Handle::Arrow { size: Some(12.0.into()) })
                    .style(move |_: &iced::Theme, _| pick_list::Style { text_color: t.text, placeholder_color: t.muted, handle_color: t.text, background: t.surface.into(), border: Border::default().rounded(14) })
                    .menu_style(move |_: &iced::Theme| widget::overlay::menu::Style { background: t.panel.into(), border: Border { color: t.line, width: 1.0, radius: 14.0.into() }, text_color: t.text, selected_text_color: t.on_accent, selected_background: t.accent.into(), shadow: Shadow { color: Color::from_rgba(0.0, 0.0, 0.0, 0.3), offset: Vector::new(0.0, 6.0), blur_radius: 14.0 } }).into()
            };
            body = body.push(label(Some(menu)));
            if !items.is_empty() { body = body.push(space().height(14)).push(inner(items)); }
        }
        Kind::Toggle(on) | Kind::Switch { on, .. } => {
            let on = *on;
            let mut s = toggler(on).size(32).style(move |_: &iced::Theme, _| toggler::Style { background: if on { t.accent } else { t.line }.scale_alpha(soft).into(), background_border_width: 0.0, background_border_color: Color::TRANSPARENT,
                foreground: if on { t.on_accent } else { t.panel }.into(), foreground_border_width: 0.0, foreground_border_color: Color::TRANSPARENT, text_color: None, border_radius: None, padding_ratio: 0.125 });
            if !i.disabled { s = s.on_toggle(move |v| Msg::Did(id.clone(), Event::Toggle(v))); }
            body = body.push(label(Some(s.into())));
            if let Kind::Switch { items, .. } = &i.kind {
                if !i.note.is_empty() { body = body.push(space().height(6)).push(note(t, &i.note)); }
                if on && !items.is_empty() { body = body.push(space().height(12)).push(container(inner(items)).padding(16).style(move |_: &iced::Theme| plate(t.surface, 20.0))); }
            }
        }
        Kind::LightColor { value: v, palette } => {
            under = 6;
            if head { body = body.push(label(None)).push(space().height(under)); }
            let same = |c: &str| v.as_deref().is_some_and(|v| v.eq_ignore_ascii_case(c));
            let palette: Vec<String> = if palette.is_empty() { LIGHTS.map(Into::into).into() } else { palette.clone() };
            let mut r = row![].spacing(0);
            for c in &palette { r = r.push(dot(t, color(c).into(), same(c), 48.0, (!i.disabled).then(|| Msg::Did(id.clone(), Event::Color(c.clone()))))); }
            let own = v.clone().filter(|v| !palette.iter().any(|c| c.eq_ignore_ascii_case(v)));
            let all = rainbow(0.0);
            r = r.push(dot(t, own.as_deref().map_or(all, |c| color(c).into()), own.is_some(), 48.0, (!i.disabled).then(|| Msg::Mix(id.clone(), v.clone().unwrap_or("#2f6bff".into())))));
            body = body.push(container(r.wrap()).padding(Padding { left: 0.0, ..Default::default() }));
            if let Some((m, [h, s, l])) = &st.mixing && *m == i.id {
                let shade = |n: usize, v: f32, max: f32, bg: Background| {
                    let a = id.clone();
                    let line = container(container(space().width(Fill).height(8)).style(move |_: &iced::Theme| container::Style { background: Some(bg), border: Border::default().rounded(4), ..Default::default() })).center_y(36);
                    widget::stack![line, slider(0.0..=max, v, move |v| Msg::Shade(a.clone(), n, v)).step(max / 200.0).height(36).style(rail(t, t.accent, true))]
                };
                let two = |a: String, b: String| Background::Gradient(Gradient::Linear(iced::gradient::Linear::new(Radians(std::f32::consts::FRAC_PI_2)).add_stop(0.0, color(&a)).add_stop(1.0, color(&b))));
                body = body.push(space().height(6)).push(shade(0, *h, 360.0, rainbow(std::f32::consts::FRAC_PI_2))).push(shade(1, *s, 1.0, two(from_hsl(*h, 0.0, *l), from_hsl(*h, 1.0, *l)))).push(shade(2, *l, 1.0, two("#000000".into(), "#ffffff".into())));
            }
        }
        Kind::Looks { value: v, options } => {
            if head { body = body.push(label(None)).push(space().height(under)); }
            let mut grid = Column::new().spacing(8);
            for three in options.chunks(3) {
                let mut r = row![].spacing(8);
                // All three as high as the one with the most lines.
                let lines = |s: &str, k: f32| if s.is_empty() { 0.0 } else { (wide(s) * k / ((width - 16.0) / 3.0 - 16.0)).ceil() };
                // A picture is as wide as its card and keeps its shape, three by two.
                let top = |o: &crate::LookCard| if o.picture.is_some() { (((width - 16.0) / 3.0 - 16.0) / 1.5).round() } else { 44.0 };
                let high = three.iter().map(|o| 28.0 + top(o) + lines(&o.label, 1.0) * 18.75 + lines(&o.note, 0.93) * 17.5).fold(0.0, f32::max).ceil();
                for o in three {
                    let on = o.id == *v;
                    let n = o.swatch.len().max(1);
                    let mut stripes = row![].height(44);
                    for (k, c) in o.swatch.iter().enumerate() { let (c, r) = (*c, Radius { top_left: if k == 0 { 10.0 } else { 0.0 }, bottom_left: if k == 0 { 10.0 } else { 0.0 }, top_right: if k + 1 == n { 10.0 } else { 0.0 }, bottom_right: if k + 1 == n { 10.0 } else { 0.0 } }); stripes = stripes.push(container(space().height(44)).width(Fill).style(move |_: &iced::Theme| plate(c, r))); }
                    let show: El = match &o.picture { Some(p) => widget::image(p.clone()).width(Fill).height(top(o)).content_fit(iced::ContentFit::Fill).opacity(if i.disabled { 0.5_f32 } else { 1.0 }).into(), None => stripes.into() };
                    let mut c = column![show, space().height(8), text(o.label.clone()).size(15).font(SEMI).line_height(1.25)];
                    if !o.note.is_empty() { c = c.push(text(o.note.clone()).size(14).line_height(1.25).color(if on { t.on_accent } else { t.muted })); }
                    let off = i.disabled;
                    r = r.push(button(c).width(FillPortion(1)).height(high).padding(Padding { top: 8.0, right: 8.0, bottom: 11.0, left: 8.0 }).on_press_maybe((!off).then(|| Msg::Did(id.clone(), Event::Pick(o.id.clone())))).style(move |_: &iced::Theme, _| paint(if on { t.accent } else { t.surface }, if on { t.on_accent } else { t.text }, 16.0, off)));
                }
                for _ in three.len()..3 { r = r.push(space().width(FillPortion(1))); }
                grid = grid.push(r);
            }
            body = body.push(grid);
        }
        Kind::Actions(all) => {
            if head { body = body.push(label(None)).push(space().height(under)); }
            let all = all.iter().map(|a| (a.label.clone(), option(t, &*a.label, a.primary || a.pressed, (!i.disabled && !a.disabled).then(|| Msg::Did(id.clone(), Event::Pick(a.id.clone())))).width(Fill).into())).collect();
            body = body.push(lines(all, width));
        }
        Kind::Entry { value: v, placeholder, secret, action, .. } => {
            if head { body = body.push(label(None)).push(space().height(under)); }
            let mut f = field(t, placeholder, st.typed.get(&i.id).unwrap_or(v), *secret);
            if !i.disabled { let a = id.clone(); f = f.on_input(move |s| Msg::Typed(a.clone(), s)).on_submit(Msg::Submit(id.clone())); }
            let mut r = row![f].spacing(6);
            if !action.is_empty() { r = r.push(option(t, &**action, false, (!i.disabled).then(|| Msg::Submit(id))).width(wide(action) + 40.0)); }
            body = body.push(r);
        }
        Kind::File { action, .. } => {
            if head { body = body.push(label(None)).push(space().height(under)); }
            body = body.push(option(t, &**action, false, (!i.disabled).then(|| Msg::File(id))).width(Fill));
        }
        Kind::Text(v) => body = body.push(label(Some(value(v.clone())))),
        Kind::Note { text: s, warn } => body = body.push(if *warn { text(s.clone()).size(14).font(SEMI).color(t.text).line_height(1.4).into() } else { note(t, s) }),
        Kind::Fold { open, items } => {
            // The set holds what the user changed.
            let open = st.folds.contains(&i.id) != *open;
            body = body.push(button(row![text(i.label.clone()).font(SEMI).width(Fill), icon::icon(if open { icon::UP } else { icon::DOWN }, 20.0, t.text)].align_y(Center)).padding([10, 0]).width(Fill).on_press(Msg::Fold(id)).style(move |_: &iced::Theme, _| paint(Color::TRANSPARENT, t.text, 0.0, false)));
            if open { let mut c = Column::new().spacing(24).width(Fill); for x in items { c = c.push(item(t, x, st, width)); } body = body.push(space().height(10)).push(c); }
        }
        Kind::Own(view) => { if head { body = body.push(label(None)).push(space().height(under)); } body = body.push(view(t, width).map(move |e| Msg::Did(id.clone(), e))); }
    }
    if !i.note.is_empty() && !matches!(i.kind, Kind::Switch { .. }) { body = body.push(space().height(6)).push(note(t, &i.note)); }
    if i.part.is_some() { return container(body).padding([6, 10]).style(move |_: &iced::Theme| plate(if picked { t.surface } else { Color::TRANSPARENT }, 16.0)).into(); }
    body.into()
}

fn rainbow(turn: f32) -> Background {
    let mut g = iced::gradient::Linear::new(Radians(turn));
    for (n, c) in ["#ff0000", "#ffff00", "#00ff00", "#00ffff", "#0000ff", "#ff00ff", "#ff0000"].iter().enumerate() { g = g.add_stop(n as f32 / 6.0, color(c)); }
    Background::Gradient(Gradient::Linear(g))
}
/// A round colour to pick.
pub fn dot<M: Clone + 'static>(t: Theme, c: Background, on: bool, size: f32, msg: Option<M>) -> El2<M> {
    let d = size - 16.0;
    let inside = container(space().width(d).height(d)).style(move |_: &iced::Theme| container::Style { background: Some(c), border: Border { color: Color::from_rgba8(128, 128, 128, 0.45), width: 1.0, radius: (d / 2.0).into() }, ..Default::default() });
    let ring = container(inside).padding(3).style(move |_: &iced::Theme| container::Style { border: Border { color: if on { t.accent } else { Color::TRANSPARENT }, width: 2.5, radius: (size / 2.0).into() }, ..Default::default() });
    let area = mouse_area(container(ring).center(size));
    match msg { Some(m) => area.on_press(m).interaction(mouse::Interaction::Pointer).into(), None => area.into() }
}
/// The line of a slider, with the part before the thumb in the accent. `bare`: only the thumb.
fn rail(t: Theme, accent: Color, bare: bool) -> impl Fn(&iced::Theme, slider::Status) -> slider::Style {
    move |_, _| slider::Style { rail: slider::Rail { backgrounds: if bare { (Color::TRANSPARENT.into(), Color::TRANSPARENT.into()) } else { (accent.into(), t.line.into()) }, width: 8.0, border: Border::default().rounded(4) },
        handle: slider::Handle { shape: slider::HandleShape::Circle { radius: 13.0 }, background: t.panel.into(), border_width: 5.0, border_color: accent } }
}

/// The notice on top of the panel.
pub fn notice<M: Clone + 'static>(t: Theme, words: &str, action: Option<(String, M)>) -> El2<M> {
    let mut r = row![text(words.to_string()).size(15).width(Fill).color(t.text)].spacing(14).align_y(Center);
    if let Some((label, msg)) = action { let w = wide(&label) + 32.0; r = r.push(option(t, label, true, Some(msg)).width(w)); }
    container(r).padding([14, 16]).width(Fill).style(move |_: &iced::Theme| container::Style { border: Border { color: t.line, width: 2.0, radius: 20.0.into() }, ..Default::default() }).into()
}
/// The tabs of a panel.
pub fn tabs<M: Clone + 'static>(t: Theme, all: Vec<(String, bool, M)>) -> El2<M> {
    let r = row(all.into_iter().map(|(label, on, msg)| { let w = ((wide(&label) + 16.0) * 10.0) as u16; button(container(text(label).size(15).font(SEMI)).center(Fill)).height(44).width(FillPortion(w)).padding(0).on_press(msg).style(move |_: &iced::Theme, _| paint(if on { t.accent } else { Color::TRANSPARENT }, if on { t.on_accent } else { t.text }, 14.0, false)).into() }));
    container(r).padding(4).style(move |_: &iced::Theme| plate(t.surface, 18.0)).into()
}
pub fn scroll<M: 'static>(t: Theme, inside: impl Into<El2<M>>) -> scrollable::Scrollable<'static, M> {
    scrollable(inside).direction(scrollable::Direction::Vertical(scrollable::Scrollbar::new().width(4).margin(2).scroller_width(4))).style(move |_: &iced::Theme, _| {
        let rail = scrollable::Rail { background: None, border: Border::default(), scroller: scrollable::Scroller { background: t.line.into(), border: Border::default().rounded(2) } };
        scrollable::Style { container: container::Style::default(), vertical_rail: rail, horizontal_rail: rail, gap: None, auto_scroll: scrollable::AutoScroll { background: t.panel.into(), border: Border::default().rounded(12), shadow: Shadow::default(), icon: t.text } }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn choices_are_found_by_name_and_group_best_match_first() {
        let all: Vec<Choice> = [("Backspace", "Editing"), ("Page back", "Media"), ("Back", "Media")].map(|(l, g)| Choice { id: l.into(), label: l.into(), group: g.into(), ..Default::default() }).into();
        let find = |q| search(&all, q).iter().map(|o| o.label.clone()).collect::<Vec<_>>();
        // A list with headings keeps each group in one piece, so "Page back" follows "Back".
        assert_eq!(find(" back "), ["Back", "Page back", "Backspace"]);
        assert_eq!(find("media page"), ["Page back"]);
        assert_eq!((find("").len(), find("nothing").len()), (3, 0));
    }
}
