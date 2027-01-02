//! Every colour on screen comes from the device on it.
use iced::Color;
use std::collections::{BTreeMap, HashMap, HashSet};

pub const BODY_COLORS: [(&str, &str); 9] = [
    ("White", "#F3F3F0"), ("Graphite", "#50565F"), ("Blue", "#6E94DB"), ("Teal", "#57AEB8"), ("Green", "#5FA88A"), ("Yellow", "#F0BE4A"), ("Coral", "#EE8062"), ("Pink", "#E99AB5"), ("Lilac", "#A48BDB"),
];
/// The colour of a plain model, and of the card when the product itself has none.
pub fn kind_color(kind: &str) -> &'static str {
    match kind { "mouse" => "Coral", "headset" | "monitor" => "Green", "mic" | "tablet" | "laptop" => "Lilac", "webcam" | "pad" => "Yellow", "controller" => "Pink", "speaker" => "Teal", _ => "Blue" }
}
pub fn body_color(name: &str) -> Option<&'static str> { BODY_COLORS.iter().find(|(n, _)| *n == name).map(|(_, c)| *c) }

type Rgb = [f32; 3];
/// 0 to 255. Anything unreadable is black.
pub fn rgb(h: &str) -> Rgb { [1, 3, 5].map(|i| h.get(i..i + 2).and_then(|v| u8::from_str_radix(v, 16).ok()).unwrap_or(0) as f32) }
fn hex([r, g, b]: Rgb) -> String { let v = |x: f32| x.clamp(0.0, 255.0).round() as u8; format!("#{:02x}{:02x}{:02x}", v(r), v(g), v(b)) }
pub fn color(h: &str) -> Color { let [r, g, b] = rgb(h); Color::from_rgb8(r as u8, g as u8, b as u8) }
/// t = 0 gives a, t = 1 gives b.
pub fn mix(a: &str, b: &str, t: f32) -> String { let (x, y) = (rgb(a), rgb(b)); hex([0, 1, 2].map(|i| (x[i] + (y[i] - x[i]) * t).round())) }
pub fn to_hsl(h: &str) -> [f32; 3] {
    let [r, g, b] = rgb(h).map(|v| v / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let (d, l) = (max - min, (max + min) / 2.0);
    let hue = if d == 0.0 { 0.0 } else if max == r { ((g - b) / d + 6.0) % 6.0 } else if max == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
    [hue * 60.0, if d == 0.0 { 0.0 } else { d / (1.0 - (2.0 * l - 1.0).abs()) }, l]
}
pub fn from_hsl(h: f32, s: f32, l: f32) -> String {
    hex([0.0, 8.0, 4.0].map(|n: f32| { let k = (n + h / 30.0) % 12.0; 255.0 * (l - s * l.min(1.0 - l) * (k - 3.0).min(9.0 - k).min(1.0).max(-1.0)) }))
}
fn luminance(h: &str) -> f32 {
    let [r, g, b] = rgb(h).map(|v| { let x = v / 255.0; if x <= 0.03928 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) } });
    0.2126 * r + 0.7152 * g + 0.0722 * b
}
pub fn contrast(a: &str, b: &str) -> f32 { let (x, y) = (luminance(a), luminance(b)); (x.max(y) + 0.05) / (x.min(y) + 0.05) }
fn spread(h: &str) -> f32 { let [r, g, b] = rgb(h); r.max(g).max(b) - r.min(g).min(b) }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme { pub dark: bool, pub page: Color, pub tint: Color, pub panel: Color, pub surface: Color, pub accent: Color, pub on_accent: Color, pub text: Color, pub muted: Color, pub line: Color }

impl Theme {
    /// The colours for one device.
    pub fn device(own: &str, dark: bool) -> Self {
        let grey = spread(own) < 20.0;
        let pale = luminance(own) > 0.6;
        let tint = match (grey, dark) {
            (true, true) => if pale { "#2A2E35" } else { "#30353D" }.into(),
            (true, false) => if pale { "#D9DCE2" } else { "#CBD0D7" }.into(),
            (false, true) => mix(own, "#0F1115", 0.72),
            (false, false) => mix(own, "#FFFFFF", 0.66),
        };
        let panel = if !dark { "#FFFFFF".into() } else if grey { "#1A1C20".into() } else { mix(own, "#121418", 0.9) };
        let surface = match (grey, dark) { (true, true) => "#2B2F35".into(), (true, false) => "#ECEEF1".into(), (false, true) => mix(own, "#24282E", 0.86), (false, false) => mix(own, "#F2F3F5", 0.86) };
        let on = if dark { "#14161A" } else { "#FFFFFF" };
        let mut accent: String = if !grey { own.into() } else if dark { "#F1F2F4".into() } else { "#23272D".into() };
        if !grey {
            // The same hue, lighter or darker until it can be read both ways.
            let [h, s, mut l] = to_hsl(own);
            let target = if dark { 5.5 } else { 4.7 };
            for _ in 0..40 {
                if contrast(&accent, &panel).min(contrast(&accent, on)) >= target { break; }
                l += if dark { 0.015 } else { -0.015 };
                accent = from_hsl(h, s.max(0.6), l);
            }
        }
        let line = if dark { mix(&surface, "#FFFFFF", 0.14) } else { mix(&surface, "#1D2126", 0.12) };
        let c = color;
        Self { dark, page: c(if dark { "#101215" } else { "#ECEEF0" }), tint: c(&tint), panel: c(&panel), surface: c(&surface), accent: c(&accent), on_accent: c(on),
            text: c(if dark { "#F4F5F7" } else { "#1D2126" }), muted: c(if dark { "#C3C8D0" } else { "#454C55" }), line: c(&line) }
    }
    pub fn app(dark: bool) -> Self { Self::device("#50565F", dark) }
    /// Everything see-through by the same amount, while the panel appears.
    pub fn fade(self, a: f32) -> Self {
        let f = |c: Color| c.scale_alpha(a);
        Self { dark: self.dark, page: self.page, tint: f(self.tint), panel: f(self.panel), surface: f(self.surface), accent: f(self.accent), on_accent: f(self.on_accent), text: f(self.text), muted: f(self.muted), line: f(self.line) }
    }
}

/// A colour people would name: neither grey nor almost black or white.
fn colourful(h: &str) -> bool { let [_, s, l] = to_hsl(h); spread(h) >= 60.0 && s >= 0.35 && l > 0.15 && l < 0.92 }

/// The colour a product brings to its card: its body when that has one, else the strongest on it.
pub fn own_color(body: &str, accents: &[String]) -> Option<String> {
    if spread(body) >= 20.0 && (colourful(body) || spread(body) >= 40.0) { return Some(body.into()); }
    accents.iter().filter(|a| colourful(a)).rev().max_by(|a, b| spread(a).total_cmp(&spread(b))).cloned()
}

/// Card colours for the whole grid: `devices` holds id, kind, body and accents. A product without a colour gets that
/// of its kind, or the next free one, and keeps it in `saved`.
pub fn card_colors(devices: &[(String, String, String, Vec<String>)], saved: &mut BTreeMap<String, String>) -> HashMap<String, String> {
    let mut out: HashMap<String, String> = devices.iter().filter_map(|(id, _, body, accents)| Some((id.clone(), own_color(body, accents)?))).collect();
    let plain: Vec<_> = devices.iter().filter(|d| !out.contains_key(&d.0)).collect();
    let mut used: HashSet<String> = plain.iter().filter_map(|d| saved.get(&d.0).cloned()).collect();
    for (id, kind, ..) in plain {
        if saved.get(id).and_then(|n| body_color(n)).is_none() {
            let usual = kind_color(kind);
            let name = if !used.contains(usual) { usual } else { ["Blue", "Coral", "Green", "Lilac", "Yellow", "Pink", "Teal"].into_iter().find(|n| !used.contains(*n)).unwrap_or(usual) };
            saved.insert(id.clone(), name.into());
            used.insert(name.into());
        }
        out.insert(id.clone(), body_color(&saved[id]).unwrap().into());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn text_can_be_read_on_every_body_colour() {
        let read = |c: Color| hex([c.r * 255.0, c.g * 255.0, c.b * 255.0]);
        for c in BODY_COLORS.iter().map(|c| c.1).chain(["#ff7a4d", "#3e6bd1"]) { for dark in [false, true] {
            let t = Theme::device(c, dark);
            for (a, b) in [(t.text, t.tint), (t.muted, t.tint), (t.text, t.panel), (t.text, t.surface), (t.muted, t.panel), (t.accent, t.panel), (t.on_accent, t.accent)] { assert!(contrast(&read(a), &read(b)) >= 4.5, "{} on {} from {c}", read(a), read(b)); }
        } }
    }
    #[test]
    fn a_card_takes_the_products_own_colour_else_that_of_its_kind() {
        let d = |id: &str, kind: &str, body: &str, accents: &[&str]| (id.to_string(), kind.to_string(), body.to_string(), accents.iter().map(|a| a.to_string()).collect::<Vec<_>>());
        let list = [d("kb", "keyboard", "#ecebe8", &["#1d1d1d", "#c9ccd1"]), d("pad", "controller", "#484848", &["#3e4a66"]), d("coral", "mouse", "#EE8062", &[]), d("wheel", "mouse", "#222222", &["#ff7a4d"]), d("m1", "monitor", "#333333", &[]), d("m2", "monitor", "#333333", &[])];
        let mut saved = BTreeMap::new();
        let c = card_colors(&list, &mut saved);
        assert_eq!([&c["kb"], &c["pad"], &c["coral"], &c["wheel"]], ["#6E94DB", "#E99AB5", "#EE8062", "#ff7a4d"]);
        assert_ne!(c["m1"], c["m2"]);
        let mut back = list.to_vec();
        back.reverse();
        assert_eq!(card_colors(&back, &mut saved), c);
    }
}
