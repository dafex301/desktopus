//! Test pictures, made from numbers in the real pixels of the screen.
use crate::guide::{GAMMAS, LINES, grey, patches};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Picture { Plain([u8; 3]), Page, /** Near black, else near white. */ Near(bool), White, Gamma, Sharp, Colors, Halves, Ramp }
use Picture::*;

/// Without the guide: name and picture.
pub const TESTS: [(&str, Picture); 13] = [
    ("Red", Plain([255, 0, 0])), ("Green", Plain([0, 255, 0])), ("Blue", Plain([0, 0, 255])), ("White", Plain([255; 3])), ("Black", Plain([0; 3])),
    ("Dark grey", Plain([64; 3])), ("Middle grey", Plain([128; 3])), ("Light grey", Plain([192; 3])),
    ("Ramps: look for steps", Ramp), ("Near black: patches 1 to 10 of 255", Near(true)), ("Near white: patches 245 to 254 of 255", Near(false)), ("Gamma", Gamma), ("Sharpness", Sharp),
];
impl Picture {
    /// Whether light words fit on it.
    pub fn dark(self) -> bool { match self { Plain([r, g, b]) => (r as u32 * 3 + g as u32 * 6 + b as u32) < 1280, Near(d) => d, Gamma | White | Colors | Ramp => true, _ => false } }
}

/// Words on a picture: the middle of their top in real pixels, their size in points.
#[derive(Clone, Debug)]
pub struct Label { pub x: f32, pub y: f32, pub text: String, pub size: f32, pub grey: u8, pub left: bool }
/// Blue, green, red and alpha, as the renderer wants them.
pub struct Drawn { pub w: usize, pub h: usize, pub px: Vec<u8>, pub labels: Vec<Label> }

impl Drawn {
    fn new(w: usize, h: usize, [r, g, b]: [u8; 3]) -> Self { Self { w, h, px: [b, g, r, 255].repeat(w * h), labels: vec![] } }
    fn fill(&mut self, x: usize, y: usize, w: usize, h: usize, f: impl Fn(usize, usize) -> [u8; 3]) {
        for row in y..(y + h).min(self.h) { for col in x..(x + w).min(self.w) {
            let [r, g, b] = f(col - x, row - y);
            self.px[(row * self.w + col) * 4..][..4].copy_from_slice(&[b, g, r, 255]);
        } }
    }
    fn flat(&mut self, x: usize, y: usize, w: usize, h: usize, c: [u8; 3]) { self.fill(x, y, w, h, |_, _| c); }
    fn label(&mut self, x: usize, y: usize, text: impl Into<String>, size: f32, grey: u8) { self.labels.push(Label { x: x as f32, y: y as f32, text: text.into(), size, grey, left: false }); }
    #[cfg(test)]
    pub fn at(&self, x: usize, y: usize) -> [u8; 3] { let p = &self.px[(y * self.w + x) * 4..]; [p[2], p[1], p[0]] }
}

/// `scale`: real pixels per point. `free`: real pixels at the bottom that the card covers.
pub fn draw(p: Picture, w: usize, h: usize, scale: f32, free: usize) -> Drawn {
    let s = |v: f32| (v * scale).round() as usize;
    let high = h.saturating_sub(free).max(h * 35 / 100);
    let wide = (w * 86 / 100).min(s(1500.0));
    let left = (w - wide) / 2;
    match p {
        Plain(c) => Drawn::new(w, h, c),
        Page => {
            let mut d = Drawn::new(w, h, [255; 3]);
            let lines = ["Paper and light", "Hold a sheet of white paper next to the screen, in the light you usually have.", "Then look at this page for a while, not only for a second.", "",
                "A screen that is too bright looks like a lamp and tires the eyes.", "One that is too dark looks grey, and small letters are hard to read."];
            let top = (high.saturating_sub(s(250.0))) / 2;
            for (i, t) in lines.iter().enumerate() { d.label(w / 2, top + s(if i == 0 { 0.0 } else { 34.0 + i as f32 * 34.0 }), *t, if i == 0 { 34.0 } else { 20.0 }, 20); }
            d
        }
        Near(dark) => {
            let mut d = Drawn::new(w, h, [if dark { 0 } else { 255 }; 3]);
            let one = wide / 10;
            let tall = (high / 2).min(one * 3 / 2);
            let top = (high - tall) / 2;
            for (i, v) in patches(dark).into_iter().enumerate() {
                d.flat(left + i * one + one / 10, top, one * 8 / 10, tall, [v; 3]);
                d.label(left + i * one + one / 2, top + tall + s(14.0), v.to_string(), 20.0, if dark { 125 } else { 110 });
            }
            d
        }
        White => {
            let mut d = Drawn::new(w, h, [118; 3]);
            let (top, tall, third) = (high / 6, high * 45 / 100, wide / 3);
            for (i, (name, c)) in [("Warm", [255, 238, 216]), ("Neutral", [255; 3]), ("Cool", [220, 234, 255])].into_iter().enumerate() {
                d.flat(left + i * third + s(10.0), top, third - s(20.0), tall, c);
                d.label(left + i * third + third / 2, top.saturating_sub(s(36.0)), name, 22.0, 255);
            }
            let step = (wide - s(20.0)) / 11;
            for i in 0..11 { d.flat(left + s(10.0) + i * step, top + tall + s(24.0), step, high / 6, [(i * 255 / 10) as u8; 3]); }
            d
        }
        Gamma => {
            let mut d = Drawn::new(w, h, [118; 3]);
            let (one, band) = (wide / 5, high * 23 / 100);
            let top = high / 8;
            for (i, g) in GAMMAS.iter().enumerate() { d.label(left + i * one + one / 2, top.saturating_sub(s(38.0)), format!("{g:.1}"), 22.0, 255); }
            for (n, (a, b)) in LINES.into_iter().enumerate() {
                let y = top + n * (band + s(18.0));
                // Whole rows of real pixels in turn.
                d.fill(left, y, one * 5, band, |_, row| [if row % 2 == 0 { a } else { b }; 3]);
                for (i, g) in GAMMAS.iter().enumerate() { d.flat(left + i * one + one / 4, y + band / 4, one / 2, band / 2, [grey(a, b, *g); 3]); }
            }
            d
        }
        Sharp => {
            let mut d = Drawn::new(w, h, [215; 3]);
            let (one, tall) = (wide / 4, high * 42 / 100);
            let top = high / 10;
            let (black, white) = ([0; 3], [255; 3]);
            let pad = s(12.0);
            for (i, n) in [1, 2, 3].into_iter().enumerate() {
                let x = left + i * one + pad;
                d.fill(x, top, one - 2 * pad, tall / 2, |col, _| if (col / n) % 2 == 0 { black } else { white });
                d.fill(x, top + tall / 2, one - 2 * pad, tall / 2, |_, row| if (row / n) % 2 == 0 { black } else { white });
                d.label(left + i * one + one / 2, top + tall + s(8.0), format!("{n} pixel{}", if n == 1 { "" } else { "s" }), 18.0, 20);
            }
            // Single lines on plain grey, where a pale or dark edge beside them shows best.
            let x = left + 3 * one + pad;
            for i in 0..6 { let c = if i % 2 == 0 { black } else { white }; d.flat(x + i * (one - 2 * pad) / 6, top, 1 + i / 2, tall, c); d.flat(x, top + i * tall / 6, one - 2 * pad, 1 + i / 2, c); }
            d.label(left + 3 * one + one / 2, top + tall + s(8.0), "Single lines", 18.0, 20);
            let mut y = top + tall + s(50.0);
            for size in [16.0, 20.0, 28.0] { d.label(w / 2, y, "Quick brown foxes jump over lazy dogs. 0123456789 Il1 O0 rn m", size, 0); y += s(size * 1.5); }
            d
        }
        Colors => {
            let mut d = Drawn::new(w, h, [118; 3]);
            let (pw, tall, top) = (wide * 56 / 100, high * 80 / 100, high / 10);
            d.fill(left, top, pw, tall, |x, y| land(x as f32 / pw as f32, y as f32 / tall as f32, pw as f32 / tall as f32));
            let rows: [(&str, [[u8; 3]; 5]); 3] = [
                ("Skin", [[246, 219, 197], [228, 184, 150], [198, 146, 108], [150, 100, 68], [88, 58, 42]]),
                ("Sky", [[205, 225, 240], [160, 200, 232], [112, 168, 218], [66, 126, 190], [34, 74, 134]]),
                ("Leaves", [[186, 200, 112], [138, 164, 74], [94, 132, 60], [58, 98, 50], [32, 62, 38]])];
            let x = left + pw + s(24.0);
            let (one, band) = ((left + wide - x) / 5, tall / 3);
            for (n, (name, list)) in rows.into_iter().enumerate() {
                let y = top + n * band;
                d.labels.push(Label { x: x as f32, y: y as f32, text: name.into(), size: 20.0, grey: 255, left: true });
                for (i, c) in list.into_iter().enumerate() { d.flat(x + i * one, y + s(32.0), one, band.saturating_sub(s(46.0)), c); }
            }
            d
        }
        Halves => {
            let mut d = Drawn::new(w, h, [255; 3]);
            d.flat(0, high / 2, w, h, [128; 3]);
            d
        }
        Ramp => {
            let mut d = Drawn::new(w, h, [0; 3]);
            let last = (w - 1) as f32;
            for (i, mask) in [[1, 1, 1], [1, 0, 0], [0, 1, 0], [0, 0, 1]].into_iter().enumerate() {
                let (y, next) = (h * [0, 40, 60, 80][i] / 100, h * [40, 60, 80, 100][i] / 100);
                d.fill(0, y, w, next - y, |x, _| mask.map(|m| m * (x as f32 / last * 255.0).round() as u8));
            }
            d
        }
    }
}

/// A made-up landscape in the evening: soft gradients as in a photo. Both from 0 to 1, `shape` is width by height.
fn land(x: f32, y: f32, shape: f32) -> [u8; 3] {
    let mix = |a: [f32; 3], b: [f32; 3], t: f32| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t.clamp(0.0, 1.0));
    let mut c = mix([52.0, 104.0, 176.0], [226.0, 226.0, 220.0], (y / 0.62).powf(1.3));
    let sun = (((x - 0.72) * shape).powi(2) + (y - 0.36).powi(2)).sqrt();
    c = mix(c, [255.0, 232.0, 190.0], (1.0 - sun / 0.45).max(0.0).powi(2));
    if sun < 0.05 { c = [255.0, 250.0, 232.0]; }
    for (base, wave, turns, far, near) in [(0.50, 0.050, 9.0, [128.0, 152.0, 176.0], [150.0, 170.0, 180.0]), (0.62, 0.035, 6.0, [96.0, 134.0, 92.0], [128.0, 150.0, 84.0]), (0.78, 0.030, 4.0, [44.0, 84.0, 46.0], [92.0, 122.0, 50.0])] {
        let edge: f32 = base + wave * ((x * turns + base * 20.0).sin() + 0.4 * (x * turns * 2.7).sin());
        if y > edge { c = mix(near, far, (y - edge) / 0.25 + 0.35 * (x * 3.0).cos()); }
    }
    c.map(|v| v.round().clamp(0.0, 255.0) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lines_are_whole_rows_of_real_pixels() {
        for (w, h, scale) in [(1920, 1080, 1.0), (2560, 1440, 1.25), (3840, 2160, 1.5)] {
            let d = draw(Gamma, w, h, scale, (360.0 * scale) as usize);
            let x = (w - (w * 86 / 100).min((1500.0 * scale) as usize)) / 2 + 3;
            let y = (0..h).find(|y| d.at(x, *y) == [0; 3]).unwrap();
            assert_eq!([0, 1, 2, 3].map(|i| d.at(x, y + i)[0]), [0, 128, 0, 128]);
            for (a, b) in LINES { assert!(d.px.chunks_exact(4).any(|p| p[0] == grey(a, b, 2.2))); }
        }
    }
    #[test]
    fn every_patch_has_its_own_value_and_every_picture_fits() {
        for dark in [true, false] {
            let d = draw(Near(dark), 1920, 1080, 1.0, 360);
            for v in patches(dark) { assert!(d.px.chunks_exact(4).filter(|p| p[..3] == [v; 3]).count() > 5000); }
        }
        let r = draw(Ramp, 2560, 1440, 1.0, 0);
        assert!((0..=255).all(|v| r.px[..2560 * 4].chunks_exact(4).any(|p| p[..3] == [v; 3])));
        for (w, h, scale) in [(1366, 768, 1.0), (1080, 1920, 1.0), (1920, 1080, 1.5)] {
            for p in TESTS.map(|t| t.1).into_iter().chain([Page, White, Colors, Halves]) { assert_eq!(draw(p, w, h, scale, (360.0 * scale) as usize).px.len(), w * h * 4); }
        }
    }
}
