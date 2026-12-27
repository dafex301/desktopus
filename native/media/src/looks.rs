//! Colour maths for the camera page: ready-made looks, LUTs, and the same steps OBS takes, so the preview comes close
//! to what OBS shows.
use desktopus_core::studio::look;
use kit::Result;
use kit::iced::widget::image::Handle;
use bytes::Bytes;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt::Write;
use std::sync::{Arc, LazyLock, Mutex};

/// Red, green and blue, each 0 to 1.
pub type Rgb = [f64; 3];
fn clamp(v: f64) -> f64 { v.clamp(0.0, 1.0) }
fn mix(a: f64, b: f64, t: f64) -> f64 { a + (b - a) * t }
fn luma([r, g, b]: Rgb) -> f64 { 0.2126 * r + 0.7152 * g + 0.0722 * b }
pub fn to_linear(v: f64) -> f64 { if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } }
pub fn to_srgb(v: f64) -> f64 { if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 } }

// ---- building blocks for looks ----

/// More contrast around the middle. 0 changes nothing, 1 is a full S-curve.
fn punch(c: Rgb, t: f64) -> Rgb { c.map(|v| mix(v, v * v * (3.0 - 2.0 * v), t)) }
/// Below 1 is paler, above 1 is stronger.
fn color(c: Rgb, t: f64) -> Rgb { let y = luma(c); c.map(|v| mix(y, v, t)) }
/// Raises black and lowers white.
fn fade(c: Rgb, black: f64, white: f64) -> Rgb { c.map(|v| mix(black, white, v)) }
fn lift(c: Rgb, power: f64) -> Rgb { c.map(|v| clamp(v).powf(power)) }
/// Adds one tint to the shadows and another to the highlights.
fn split(c: Rgb, dark: Rgb, light: Rgb) -> Rgb { let y = clamp(luma(c)); [0, 1, 2].map(|i| c[i] + dark[i] * (1.0 - y).powi(2) + light[i] * y * y) }
fn warm([r, g, b]: Rgb, t: f64) -> Rgb { [r * (1.0 + 0.1 * t), g * (1.0 + 0.015 * t), b * (1.0 - 0.14 * t)] }

pub struct Ready { pub id: &'static str, pub name: &'static str, pub note: &'static str, pub make: fn(Rgb) -> Rgb }
pub const LOOKS: [Ready; 9] = [
    Ready { id: "portrait", name: "Portrait", note: "Soft light, healthy skin", make: |c| warm(color(punch(lift(c, 0.9), 0.15), 1.05), 0.35) },
    Ready { id: "warm", name: "Warm evening", note: "Like a lamp in the room", make: |c| split(warm(c, 0.8), [0.02, 0.0, -0.01], [0.03, 0.01, -0.03]) },
    Ready { id: "cool", name: "Cool daylight", note: "Clean and a little blue", make: |c| punch(warm(c, -0.55), 0.2) },
    Ready { id: "cinema", name: "Cinema", note: "Teal shadows, orange light", make: |c| split(punch(color(c, 0.95), 0.4), [-0.035, 0.012, 0.045], [0.045, 0.01, -0.05]) },
    Ready { id: "film", name: "Faded film", note: "Soft blacks, muted color", make: |c| split(fade(color(punch(c, 0.25), 0.78), 0.075, 0.95), [0.0, 0.01, 0.02], [0.02, 0.012, -0.02]) },
    Ready { id: "vivid", name: "Vivid", note: "Strong color and contrast", make: |c| punch(color(c, 1.35), 0.35) },
    Ready { id: "bright", name: "Dark room", note: "Opens up the shadows", make: |c| color(lift(c, 0.72), 1.08) },
    Ready { id: "mono", name: "Black and white", note: "Classic grey", make: |c| punch([0.35 * c[0] + 0.5 * c[1] + 0.15 * c[2]; 3], 0.3) },
    Ready { id: "noir", name: "Noir", note: "Hard black and white", make: |c| punch(punch([0.5 * c[0] + 0.4 * c[1] + 0.1 * c[2]; 3], 1.0), 0.5).map(|v| v * 0.97) },
];

// ---- LUTs ----

/// A LUT and its colours as light, which is how OBS stores and blends them.
pub struct Lut { file: look::Lut, light: Vec<[f32; 3]> }
impl Lut {
    fn new(file: look::Lut) -> Self {
        let light = file.colors.iter().map(|c| c.map(|v| to_linear(clamp(v.into())) as f32)).collect();
        Self { file, light }
    }
    pub fn make(make: impl Fn(Rgb) -> Rgb, size: usize) -> Self {
        let at = |i: usize| i as f64 / (size - 1) as f64;
        let colors = (0..size.pow(3)).map(|i| make([at(i % size), at(i / size % size), at(i / size / size)]).map(|v| clamp(v) as f32)).collect();
        Self::new(look::Lut { size, colors })
    }
    pub fn parse(text: &str) -> Result<Self> { look::parse(text).map(Self::new) }
    pub fn text(&self) -> String {
        let mut out = format!("LUT_3D_SIZE {}\n", self.file.size);
        for [r, g, b] in &self.file.colors { let _ = writeln!(out, "{r:.6} {g:.6} {b:.6}"); }
        out
    }
    /// Looks a colour up between the eight nearest entries. Returns light.
    fn sample(&self, c: [f32; 3]) -> [f32; 3] {
        let size = self.file.size;
        let at = c.map(|v| v.clamp(0.0, 1.0) * (size - 1) as f32);
        let low = at.map(|v| (v as usize).min(size - 2));
        let part = [0, 1, 2].map(|i| at[i] - low[i] as f32);
        let first = (low[2] * size + low[1]) * size + low[0];
        let mut out = [0.0; 3];
        for corner in 0..8 {
            let bit = [corner & 1, corner >> 1 & 1, corner >> 2];
            let weight: f32 = (0..3).map(|i| if bit[i] == 1 { part[i] } else { 1.0 - part[i] }).product();
            let found = self.light[first + (bit[2] * size + bit[1]) * size + bit[0]];
            for i in 0..3 { out[i] += weight * found[i]; }
        }
        out
    }
}

// ---- the steps OBS takes ----

/// Setting, name, lowest and highest value here. OBS allows more, but nobody needs it.
pub const COLOR: [(&str, &str, f64, f64); 5] = [("brightness", "Brightness", -0.3, 0.3), ("contrast", "Contrast", -1.0, 1.0), ("gamma", "Gamma", -1.0, 1.0), ("saturation", "Saturation", -1.0, 2.0), ("hue_shift", "Hue", -180.0, 180.0)];

/// What the user chose for a camera.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look { pub id: Option<String>, pub amount: f64, pub color: BTreeMap<String, f64>, pub sharpness: f64 }
impl Default for Look { fn default() -> Self { Self { id: None, amount: 1.0, color: BTreeMap::new(), sharpness: 0.0 } } }

/// The colour settings as a power, a matrix (rows) and an offset.
fn correction(color: &BTreeMap<String, f64>) -> (f64, [Rgb; 3], Rgb) {
    let get = |k| color.get(k).copied().unwrap_or(0.0);
    let (gamma, contrast, s) = (get("gamma"), get("contrast"), get("saturation") + 1.0);
    let power = if gamma < 0.0 { 1.0 - gamma } else { 1.0 / (1.0 + gamma) };
    let scale = if contrast < 0.0 { 1.0 / (1.0 - contrast) } else { 1.0 + contrast };
    let vivid = [0, 1, 2].map(|row| [0, 1, 2].map(|col| (1.0 - s) * [0.299, 0.587, 0.114][col] + if row == col { s } else { 0.0 }));
    // A turn around the grey axis.
    let (sin, cos) = get("hue_shift").to_radians().sin_cos();
    let (side, third) = (sin / 3f64.sqrt(), (1.0 - cos) / 3.0);
    let turn = [[cos + third, third - side, third + side], [third + side, cos + third, third - side], [third - side, third + side, cos + third]];
    let both = turn.map(|row| [0, 1, 2].map(|col| (0..3).map(|k| row[k] * vivid[k][col]).sum::<f64>()));
    (power, both.map(|row| row.map(|v| v * scale)), both.map(|row| get("brightness") * (row[0] + row[1] + row[2])))
}

/// One colour through the whole look, without sharpening.
pub fn grade(c: Rgb, look: &Look, lut: Option<&Lut>) -> Rgb {
    let (power, matrix, offset) = correction(&look.color);
    let light = c.map(|v| to_linear(v).powf(power));
    let mut out = [0, 1, 2].map(|i| clamp(matrix[i][0] * light[0] + matrix[i][1] * light[1] + matrix[i][2] * light[2] + offset[i]));
    if let Some(lut) = lut {
        let found = lut.sample(out.map(|v| to_srgb(v) as f32));
        out = [0, 1, 2].map(|i| mix(out[i], found[i].into(), look.amount));
    }
    out.map(|v| clamp(to_srgb(v)))
}

// ---- pictures ----

pub const WIDE: usize = 640;
pub const HIGH: usize = 360;
/// Round corners of the preview: 20 px on a panel that shows it 408 px wide.
const CORNER: f32 = 20.0 * WIDE as f32 / 408.0;

/// `WIDE` x `HIGH` pixels as the window wants them: blue, green, red, 255.
pub struct Picture(pub Vec<u32>);
fn parts(p: u32) -> [usize; 3] { [p >> 16 & 255, p >> 8 & 255, p & 255].map(|v| v as usize) }
fn pack([r, g, b]: [u32; 3]) -> u32 { 255 << 24 | r << 16 | g << 8 | b }

impl Picture {
    /// The middle of a picture in the preview's size. Each pixel is the average of those it covers.
    pub fn shrink<'a>(w: usize, h: usize, row: impl Fn(usize) -> &'a [u32]) -> Self {
        let (cw, ch) = if w * HIGH > h * WIDE { ((h * WIDE / HIGH).max(1), h) } else { (w, (w * HIGH / WIDE).max(1)) };
        let (left, top) = ((w - cw) / 2, (h - ch) / 2);
        let span = |i: usize, from: usize, to: usize| { let a = i * from / to; a..((i + 1) * from / to).max(a + 1) };
        let across: Vec<_> = (0..WIDE).map(|x| { let s = span(x, cw, WIDE); left + s.start..left + s.end }).collect();
        let mut out = Vec::with_capacity(WIDE * HIGH);
        for y in 0..HIGH {
            let rows: Vec<&[u32]> = span(y, ch, HIGH).map(|y| row(top + y)).collect();
            for x in &across {
                let mut sum = [0u32; 3];
                for r in &rows { for p in &r[x.clone()] { let c = parts(*p); for i in 0..3 { sum[i] += c[i] as u32; } } }
                let n = (rows.len() * x.len()) as u32;
                out.push(pack(sum.map(|s| (s + n / 2) / n)));
            }
        }
        Self(out)
    }
    /// Stands in for the camera until it is started: sky, land, skin tones and greys.
    pub fn test() -> &'static Self {
        static STILL: LazyLock<Picture> = LazyLock::new(|| {
            let hex = |h: u32| [h >> 16 & 255, h >> 8 & 255, h & 255].map(|v| v as f32);
            let blend = |a: [f32; 3], b: [f32; 3], t: f32| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t);
            let mut px: Vec<[f32; 3]> = Vec::with_capacity(WIDE * HIGH);
            for y in 0..HIGH {
                let mid = y as f32 + 0.5;
                let c = if y < 200 { blend(hex(0x5b8fc9), hex(0xd9e4ea), mid / 200.0) } else { blend(hex(0x6f8f4e), hex(0x2f3d25), (mid - 200.0) / 160.0) };
                px.extend(std::iter::repeat_n(c, WIDE));
            }
            let mut ellipse = |cx: f32, cy: f32, rx: f32, ry: f32, c: u32| for y in 0..HIGH { for x in 0..WIDE {
                let (dx, dy) = ((x as f32 + 0.5 - cx) / rx, (y as f32 + 0.5 - cy) / ry);
                let edge = ((1.0 - dx.hypot(dy)) * rx.min(ry) + 0.5).clamp(0.0, 1.0);
                if edge > 0.0 { let p = &mut px[y * WIDE + x]; *p = blend(*p, hex(c), edge); }
            } };
            for (i, (skin, shirt)) in [(0xf3d3bd, 0xb23a3a), (0xd9a27e, 0x2f5d8c), (0xa86f4b, 0xd8a13a), (0x5c3a28, 0x4a7a5a)].into_iter().enumerate() {
                let x = 110.0 + i as f32 * 140.0;
                ellipse(x, 330.0, 62.0, 90.0, shirt);
                ellipse(x, 190.0, 38.0, 48.0, skin);
            }
            for y in 338..HIGH { for x in 0..WIDE { px[y * WIDE + x] = [(x / 40 * 17) as f32; 3]; } }
            Picture(px.into_iter().map(|c| pack(c.map(|v| v.round() as u32))).collect())
        });
        &STILL
    }
}

/// How the preview is shown just now.
#[derive(Clone, Default)]
pub struct Wish { pub look: Look, pub lut: Option<Arc<Lut>>, /** Without the look. */ pub before: bool }

type Pool = Arc<Mutex<Vec<Vec<u32>>>>;
/// Pixels that go back to the pool once the window is done with them.
struct Lent(Vec<u32>, Pool);
impl AsRef<[u8]> for Lent { fn as_ref(&self) -> &[u8] { bytemuck::cast_slice(&self.0) } }
impl Drop for Lent { fn drop(&mut self) { let mut p = self.1.lock().unwrap(); if p.len() < 3 { p.push(std::mem::take(&mut self.0)); } } }

/// Puts looks on pictures and keeps the memory for the next one.
#[derive(Default)]
pub struct Painter { pool: Pool, rgb: Vec<[f32; 3]> }
impl Painter {
    pub fn paint(&mut self, from: &Picture, wish: &Wish) -> Handle {
        let mut out = self.pool.lock().unwrap().pop().unwrap_or_default();
        out.clear();
        if wish.before || wish.look.id.is_none() && wish.look.color.values().all(|v| *v == 0.0) && wish.look.sharpness == 0.0 { out.extend_from_slice(&from.0); } else { self.grade(from, wish, &mut out); }
        for (x, y) in (0..CORNER as usize).flat_map(|y| (0..CORNER as usize).map(move |x| (x, y))) {
            let inside = (CORNER + 0.5 - (CORNER - x as f32 - 0.5).hypot(CORNER - y as f32 - 0.5)).clamp(0.0, 1.0);
            if inside == 1.0 { continue; }
            for at in [y * WIDE + x, y * WIDE + WIDE - 1 - x, (HIGH - 1 - y) * WIDE + x, (HIGH - 1 - y) * WIDE + WIDE - 1 - x] {
                out[at] = u32::from_le_bytes(out[at].to_le_bytes().map(|v| (f32::from(v) * inside).round() as u8));
            }
        }
        Handle::from_rgba(WIDE as u32, HIGH as u32, Bytes::from_owner(Lent(out, self.pool.clone())))
    }
    /// The same steps as `grade`, with tables instead of powers, and sharpening after them.
    fn grade(&mut self, from: &Picture, wish: &Wish, out: &mut Vec<u32>) {
        static SRGB: LazyLock<Vec<f32>> = LazyLock::new(|| (0..=4096).map(|i| to_srgb(f64::from(i) / 4096.0) as f32).collect());
        let srgb = |v: f32| SRGB[(v * 4096.0 + 0.5) as usize];
        let (power, m, offset) = correction(&wish.look.color);
        let light: [f32; 256] = std::array::from_fn(|i| to_linear(i as f64 / 255.0).powf(power) as f32);
        let (m, offset, amount) = (m.map(|r| r.map(|v| v as f32)), offset.map(|v| v as f32), wish.look.amount as f32);
        self.rgb.clear();
        self.rgb.extend(from.0.iter().map(|p| {
            let c = parts(*p).map(|v| light[v]);
            let mut o = [0, 1, 2].map(|i| (m[i][0] * c[0] + m[i][1] * c[1] + m[i][2] * c[2] + offset[i]).clamp(0.0, 1.0));
            if let Some(lut) = &wish.lut { let found = lut.sample(o.map(srgb)); o = [0, 1, 2].map(|i| (o[i] + (found[i] - o[i]) * amount).clamp(0.0, 1.0)); }
            o.map(srgb)
        }));
        let done = |c: [f32; 3]| pack(c.map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u32));
        let sharp = wish.look.sharpness as f32;
        if sharp == 0.0 { out.extend(self.rgb.iter().map(|c| done(*c))); return; }
        for y in 0..HIGH {
            let rows = [y.saturating_sub(1), y, (y + 1).min(HIGH - 1)].map(|y| &self.rgb[y * WIDE..(y + 1) * WIDE]);
            for x in 0..WIDE {
                let (l, r) = (x.saturating_sub(1), (x + 1).min(WIDE - 1));
                // Nine times the middle minus all nine is eight times the middle minus those around it.
                out.push(done([0, 1, 2].map(|i| { let c = rows[1][x][i]; c + sharp * (9.0 * c - rows.iter().map(|row| row[l][i] + row[x][i] + row[r][i]).sum::<f32>()) })));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const COLORS: [Rgb; 6] = [[0.0; 3], [1.0; 3], [0.5; 3], [0.8, 0.58, 0.45], [0.1, 0.4, 0.9], [1.0, 0.0, 0.0]];
    fn near(a: &[f64], b: &[f64], by: f64) { assert!(a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() <= by), "{a:?} is not {b:?}"); }
    fn with(k: &str, v: f64) -> Look { Look { color: [(k.to_string(), v)].into(), ..Default::default() } }
    fn wide(v: [f32; 3]) -> Rgb { v.map(f64::from) }

    #[test]
    fn light_and_stored_values_turn_into_each_other() { for v in [0.0, 0.02, 0.2, 0.5, 1.0] { near(&[to_srgb(to_linear(v))], &[v], 1e-9); } }
    #[test]
    fn a_look_that_does_nothing_changes_nothing() {
        let lut = Lut::make(|c| c, 33);
        for c in COLORS { near(&grade(c, &Look::default(), None), &c, 1e-6); near(&grade(c, &Look::default(), Some(&lut)), &c, 6e-3); }
    }
    #[test]
    fn colours_are_looked_up_between_entries_red_first() {
        let lut = Lut::make(|[r, g, b]| [g, b, r], 5);
        near(&wide(lut.file.colors[1]), &[0.0, 0.0, 0.25], 1e-3);
        near(&wide(lut.sample([0.25, 0.5, 1.0])), &[to_linear(0.5), 1.0, to_linear(0.25)], 1e-6);
        near(&wide(Lut::make(|c| c, 2).sample([0.5, 0.25, 0.0])), &[0.5, 0.25, 0.0], 1e-6);
    }
    #[test]
    fn strength_blends_between_the_plain_and_the_full_look() {
        let lut = Lut::make(|_| [1.0; 3], 2);
        let at = |amount| grade([0.0; 3], &Look { amount, ..Default::default() }, Some(&lut));
        near(&at(0.0), &[0.0; 3], 1e-3);
        near(&at(0.5).map(to_linear), &[0.5; 3], 1e-3);
    }
    #[test]
    fn colour_settings_follow_the_steps_obs_takes() {
        let light = to_linear(0.5);
        let grey = |k, v| grade([0.5; 3], &with(k, v), None).map(to_linear);
        near(&grey("contrast", 1.0), &[light * 2.0; 3], 1e-3);
        near(&grey("contrast", -1.0), &[light / 2.0; 3], 1e-3);
        near(&grey("brightness", 0.1), &[light + 0.1; 3], 1e-3);
        near(&grey("gamma", 1.0), &[light.sqrt(); 3], 1e-3);
        near(&grey("gamma", -1.0), &[light.powi(2); 3], 1e-3);
        let mut both = with("saturation", 1.0);
        both.color.insert("hue_shift".into(), 90.0);
        near(&grade([0.5; 3], &both, None), &[0.5; 3], 1e-3);
        near(&grade([1.0, 0.0, 0.0], &with("saturation", -1.0), None).map(to_linear), &[0.299; 3], 1e-3);
        // A third of a turn moves red to green.
        near(&grade([1.0, 0.0, 0.0], &with("hue_shift", 120.0), None), &[0.0, 1.0, 0.0], 1e-3);
        assert_eq!(correction(&BTreeMap::new()).2, [0.0; 3]);
    }
    #[test]
    fn every_ready_made_look_is_a_complete_valid_lut_that_changes_something() {
        for (n, l) in LOOKS.iter().enumerate() {
            assert!(LOOKS[..n].iter().all(|o| o.id != l.id));
            // The id becomes part of a file name, and "own-" marks the user's files.
            assert!(l.id.chars().all(|c| c.is_ascii_lowercase()) && !l.id.starts_with("own"));
            let lut = Lut::make(l.make, 33);
            let back = Lut::parse(&lut.text()).unwrap();
            assert_eq!(back.file.size, 33);
            for (a, b) in back.file.colors.iter().zip(&lut.file.colors) { near(&wide(*a), &wide(*b), 1e-5); }
            assert!(COLORS.iter().any(|c| (0..3).any(|i| ((l.make)(*c)[i] - c[i]).abs() > 0.02)), "{}", l.id);
            // Brighter in stays brighter out, or skies and faces get bands.
            let sums: Vec<f64> = (0..20).map(|v| grade([f64::from(v) * 0.05; 3], &Look::default(), Some(&lut)).iter().sum()).collect();
            assert!(sums.windows(2).all(|w| w[1] >= w[0] - 1e-6), "{}", l.id);
        }
    }
    #[test]
    fn broken_lut_files_are_refused() {
        let good = Lut::make(|c| c, 2).text();
        assert_eq!(Lut::parse(&format!("TITLE \"a\"\r\n# b\r\n{}", good.replace('\n', "\r\n"))).unwrap().file.size, 2);
        for bad in ["".into(), "LUT_3D_SIZE 2\n0 0 0".into(), "LUT_1D_SIZE 2".into(), "LUT_3D_SIZE 999".into(), format!("{good}0 0 0"), good.replacen("1.000000", "x", 1), format!("DOMAIN_MAX 2 2 2\n{good}")] { assert!(Lut::parse(&bad).is_err(), "{bad}"); }
    }
    #[test]
    fn the_picture_gets_the_same_colours_as_grade() {
        let mut look = with("contrast", 0.3);
        look.color.extend([("hue_shift".to_string(), 20.0), ("gamma".to_string(), 0.2)]);
        look.id = Some("cinema".into());
        look.amount = 0.7;
        let lut = Arc::new(Lut::make(LOOKS[3].make, 33));
        let from = Picture((0..WIDE * HIGH).map(|i| pack([(i * 7 % 256) as u32, (i / 5 % 256) as u32, (i / 900) as u32])).collect());
        let mut painter = Painter::default();
        let Handle::Rgba { pixels, .. } = painter.paint(&from, &Wish { look: look.clone(), lut: Some(lut.clone()), before: false }) else { panic!() };
        for at in (WIDE * 40..WIDE * 300).step_by(977) {
            let want = grade(parts(from.0[at]).map(|v| v as f64 / 255.0), &look, Some(&lut));
            // Blue comes first.
            let got = [2, 1, 0].map(|i| f64::from(pixels[at * 4 + i]) / 255.0);
            near(&got, &want, 1.6 / 255.0);
            assert_eq!(pixels[at * 4 + 3], 255);
        }
        assert_eq!(pixels[..4], [0; 4], "a see-through corner");
        drop(pixels);
        assert_eq!(painter.pool.lock().unwrap().len(), 1, "the memory comes back");
        let Handle::Rgba { pixels, .. } = painter.paint(&from, &Wish { look, lut: None, before: true }) else { panic!() };
        assert_eq!(pixels[WIDE * 400..WIDE * 400 + 4], from.0[WIDE * 100].to_le_bytes());
    }
    #[test]
    fn pictures_shrink_to_their_middle() {
        // 4:3, with other colours above and below what is shown.
        let rows: Vec<Vec<u32>> = (0..960).map(|y| (0..1280).map(|x| if (120..840).contains(&y) { pack([(x % 2 * 100) as u32, 50, 7]) } else { pack([255; 3]) }).collect()).collect();
        assert!(Picture::shrink(1280, 960, |y| &rows[y]).0.iter().all(|p| *p == pack([50, 50, 7])));
        assert_eq!(Picture::shrink(160, 120, |y| &rows[y][..160]).0.len(), WIDE * HIGH);
        assert_eq!(Picture::test().0.len(), WIDE * HIGH);
    }
}
