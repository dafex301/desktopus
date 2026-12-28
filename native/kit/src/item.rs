//! Settings as data. A page lists items, the window draws them and answers with an `Event`.
use crate::Theme;
use iced::Element;
use std::rc::Rc;

/// What the user did with an item.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// A slider moves. Comes often.
    Slide(f64),
    /// The slider was let go.
    Release(f64),
    /// The id of a choice, look or action.
    Pick(String),
    Toggle(bool),
    /// `#rrggbb`
    Color(String),
    /// The text of an entry, without spaces around it, never empty.
    Submit(String),
    /// Name and content of a file the user chose.
    File(String, Vec<u8>),
    /// From an item a page draws itself: a name and numbers, whatever the page wants.
    Own(String, Vec<f32>),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Choice { pub id: String, pub label: String, pub group: String, pub disabled: bool }
/// A ready-made look: `swatch` holds colours from left to right. A picture takes their place.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LookCard { pub id: String, pub label: String, pub note: String, pub swatch: Vec<iced::Color>, pub picture: Option<iced::widget::image::Handle> }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Action { pub id: String, pub label: String, pub primary: bool, pub disabled: bool, pub pressed: bool }

pub type Show = Rc<dyn Fn(f64) -> String>;
/// Draws an item of a page's own, for a given width.
pub type Own = Rc<dyn Fn(Theme, f32) -> Element<'static, Event>>;

#[derive(Clone)]
pub enum Kind {
    Slider { value: f64, min: f64, max: f64, step: f64, show: Show },
    /// Up to five short options.
    Segmented { value: String, options: Vec<Choice> },
    /// A menu on the right of its row. `items` are drawn under it.
    Select { value: String, options: Vec<Choice>, items: Vec<Item> },
    Toggle(bool),
    /// A toggle whose settings show under it, in a quiet block, while it is on.
    Switch { on: bool, items: Vec<Item> },
    LightColor { value: Option<String>, palette: Vec<String> },
    Looks { value: String, options: Vec<LookCard> },
    Actions(Vec<Action>),
    Entry { value: String, placeholder: String, secret: bool, most: usize, action: String },
    /// `extensions` without dots.
    File { extensions: Vec<String>, action: String },
    /// Words on the right.
    Text(String),
    /// A sentence between settings. Use few.
    Note { text: String, warn: bool },
    /// Seldom used settings, closed until asked for.
    Fold { open: bool, items: Vec<Item> },
    Own(Own),
}

#[derive(Clone)]
pub struct Item {
    /// Unique on the tab, also among nested items.
    pub id: String,
    pub label: String,
    /// Small print under it, only when there is something to say.
    pub note: String,
    pub disabled: bool,
    /// A part of the 3D model. The row and the model then show the same number.
    pub part: Option<String>,
    /// For the first items of a tab: they stay in place while the rest scrolls, where the window is high enough.
    pub pinned: bool,
    pub kind: Kind,
}

pub fn choices<I: Into<String>, L: Into<String>>(list: impl IntoIterator<Item = (I, L)>) -> Vec<Choice> {
    list.into_iter().map(|(id, label)| Choice { id: id.into(), label: label.into(), ..Default::default() }).collect()
}
pub fn action(id: impl Into<String>, label: impl Into<String>) -> Action {
    Action { id: id.into(), label: label.into(), ..Default::default() }
}
impl Action {
    pub fn primary(mut self) -> Self { self.primary = true; self }
    pub fn disabled(mut self, on: bool) -> Self { self.disabled = on; self }
    pub fn pressed(mut self, on: bool) -> Self { self.pressed = on; self }
}

/// 1.50 becomes "1.5", 3.0 becomes "3".
pub fn plain(v: f64) -> String {
    let s = format!("{v:.3}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

impl Item {
    pub fn new(id: impl Into<String>, label: impl Into<String>, kind: Kind) -> Self {
        Self { id: id.into(), label: label.into(), note: String::new(), disabled: false, part: None, pinned: false, kind }
    }
    pub fn slider(id: impl Into<String>, label: impl Into<String>, value: f64, range: std::ops::RangeInclusive<f64>, step: f64) -> Self {
        Self::new(id, label, Kind::Slider { value, min: *range.start(), max: *range.end(), step, show: Rc::new(plain) })
    }
    /// How the slider's value reads, instead of the bare number.
    pub fn show(mut self, f: impl Fn(f64) -> String + 'static) -> Self {
        if let Kind::Slider { show, .. } = &mut self.kind { *show = Rc::new(f); }
        self
    }
    /// "%" and "°" sit at the number, words after a space.
    pub fn unit(self, unit: &'static str) -> Self {
        self.show(move |v| format!("{}{}{unit}", plain(v), if matches!(unit, "%" | "°") { "" } else { " " }))
    }
    pub fn segmented(id: impl Into<String>, label: impl Into<String>, value: impl Into<String>, options: Vec<Choice>) -> Self {
        Self::new(id, label, Kind::Segmented { value: value.into(), options })
    }
    pub fn select(id: impl Into<String>, label: impl Into<String>, value: impl Into<String>, options: Vec<Choice>) -> Self {
        Self::new(id, label, Kind::Select { value: value.into(), options, items: vec![] })
    }
    /// What the user prepared in the window, one click away in the tray: their own first, then as many ready-made ones
    /// as fit, and always the one in use.
    pub fn presets(id: impl Into<String>, label: impl Into<String>, value: impl Into<String>, own: Vec<Choice>, ready: Vec<Choice>) -> Self {
        const FIT: usize = 9;
        let value = value.into();
        let mut all: Vec<Choice> = own.into_iter().chain(ready).collect();
        if let Some(at) = all.iter().position(|c| c.id == value).filter(|at| *at >= FIT) { let now = all.remove(at); all.insert(FIT - 1, now); }
        all.truncate(FIT);
        Self::segmented(id, label, value, all)
    }
    pub fn toggle(id: impl Into<String>, label: impl Into<String>, on: bool) -> Self { Self::new(id, label, Kind::Toggle(on)) }
    pub fn actions(id: impl Into<String>, label: impl Into<String>, list: Vec<Action>) -> Self { Self::new(id, label, Kind::Actions(list)) }
    pub fn looks(id: impl Into<String>, label: impl Into<String>, value: impl Into<String>, options: Vec<LookCard>) -> Self {
        Self::new(id, label, Kind::Looks { value: value.into(), options })
    }
    pub fn color(id: impl Into<String>, label: impl Into<String>, value: Option<String>) -> Self {
        Self::new(id, label, Kind::LightColor { value, palette: LIGHTS.map(Into::into).into() })
    }
    pub fn entry(id: impl Into<String>, label: impl Into<String>, placeholder: impl Into<String>, action: impl Into<String>) -> Self {
        Self::new(id, label, Kind::Entry { value: String::new(), placeholder: placeholder.into(), secret: false, most: 60, action: action.into() })
    }
    pub fn file(id: impl Into<String>, label: impl Into<String>, extensions: &[&str], action: impl Into<String>) -> Self {
        Self::new(id, label, Kind::File { extensions: extensions.iter().map(|e| e.to_string()).collect(), action: action.into() })
    }
    pub fn text(id: impl Into<String>, label: impl Into<String>, value: impl Into<String>) -> Self { Self::new(id, label, Kind::Text(value.into())) }
    pub fn sentence(id: impl Into<String>, text: impl Into<String>) -> Self { Self::new(id, "", Kind::Note { text: text.into(), warn: false }) }
    pub fn fold(id: impl Into<String>, label: impl Into<String>, items: Vec<Item>) -> Self { Self::new(id, label, Kind::Fold { open: false, items }) }
    pub fn own(id: impl Into<String>, view: impl Fn(Theme, f32) -> Element<'static, Event> + 'static) -> Self { Self::new(id, "", Kind::Own(Rc::new(view))) }

    pub fn note(mut self, note: impl Into<String>) -> Self { self.note = note.into(); self }
    pub fn disabled(mut self, on: bool) -> Self { self.disabled = on; self }
    pub fn pinned(mut self) -> Self { self.pinned = true; self }
    pub fn part(mut self, part: impl Into<String>) -> Self { self.part = Some(part.into()); self }
}

pub const LIGHTS: [&str; 9] = ["#ff3b30", "#ff9500", "#ffd60a", "#34c759", "#32d5e6", "#2f6bff", "#a55bff", "#ff4fa3", "#ffffff"];
