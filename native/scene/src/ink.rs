//! Letters, signs and small pictures that lie on the models.
use soft::Print;
use std::sync::LazyLock;
use tiny_skia::{FillRule, LineCap, LineJoin, Mask, Paint, Path, PathBuilder, Pixmap, Rect, Shader, Stroke, Transform};
use ttf_parser::{Face, OutlineBuilder};

static FACES: LazyLock<Vec<Face<'static>>> = LazyLock::new(|| kit::FONTS.iter().map(|f| Face::parse(f, 0).expect("a font")).collect());
/// The weights of the font there are.
#[derive(Clone, Copy)]
pub enum Weight { Medium, Semi }

struct Draw<'a> { path: &'a mut PathBuilder, x: f32, y: f32, k: f32, kx: f32 }
impl OutlineBuilder for Draw<'_> {
    fn move_to(&mut self, x: f32, y: f32) { self.path.move_to(self.x + x * self.kx, self.y - y * self.k); }
    fn line_to(&mut self, x: f32, y: f32) { self.path.line_to(self.x + x * self.kx, self.y - y * self.k); }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) { self.path.quad_to(self.x + a * self.kx, self.y - b * self.k, self.x + x * self.kx, self.y - y * self.k); }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) { self.path.cubic_to(self.x + a * self.kx, self.y - b * self.k, self.x + c * self.kx, self.y - d * self.k, self.x + x * self.kx, self.y - y * self.k); }
    fn close(&mut self) { self.path.close(); }
}
/// The font has no arrows to the side: the one that points up is turned.
fn up(c: char) -> char { if matches!(c, '←' | '→') { '↑' } else { c } }
pub fn width(text: &str, weight: Weight, px: f32) -> f32 {
    let f = &FACES[weight as usize];
    text.chars().filter_map(|c| f.glyph_index(up(c))).filter_map(|g| f.glyph_hor_advance(g)).map(f32::from).sum::<f32>() * px / f32::from(f.units_per_em())
}
/// Text on the line `y`, squeezed when it is wider than `most`. `side` 0 starts at `x`, 0.5 has its middle there.
#[allow(clippy::too_many_arguments)]
pub fn write(path: &mut PathBuilder, text: &str, weight: Weight, px: f32, x: f32, y: f32, side: f32, most: f32) {
    let f = &FACES[weight as usize];
    let k = px / f32::from(f.units_per_em());
    let wide = width(text, weight, px);
    let kx = k * (most / wide.max(1e-3)).min(1.0);
    let mut x = x - side * wide.min(most);
    for c in text.chars() {
        let Some(g) = f.glyph_index(up(c)) else { continue };
        let step = f32::from(f.glyph_hor_advance(g).unwrap_or(0)) * kx;
        if up(c) == c { f.outline_glyph(g, &mut Draw { path, x, y, k, kx }); } else {
            let mut own = PathBuilder::new();
            f.outline_glyph(g, &mut Draw { path: &mut own, x: 0.0, y: 0.0, k, kx });
            if let Some(p) = own.finish() {
                let b = p.bounds();
                let (cx, cy) = ((b.left() + b.right()) / 2.0, (b.top() + b.bottom()) / 2.0);
                if let Some(p) = p.transform(Transform::from_rotate_at(if c == '→' { 90.0 } else { -90.0 }, cx, cy).post_translate(x, y)) { path.push_path(&p); }
            }
        }
        x += step;
    }
}
/// How far below its middle a line of text stands, for letters of size 1.
pub const MIDDLE: f32 = 0.33;

/// A picture that is only ink, `w` by `h`. The path is in the same pixels.
pub fn ink(w: usize, h: usize, path: PathBuilder) -> Print { Print::ink(w, h, mask(w, h, path.finish().as_ref())) }
fn mask(w: usize, h: usize, path: Option<&Path>) -> Vec<u8> {
    let mut m = Mask::new(w as u32, h as u32).unwrap();
    if let Some(p) = path { m.fill_path(p, FillRule::Winding, true, Transform::identity()); }
    m.data().to_vec()
}
/// Letters in the middle of a small picture.
pub fn letters(text: &str, size: f32, weight: Weight, w: usize, h: usize) -> Print {
    let mut p = PathBuilder::new();
    let px = h as f32 * size;
    write(&mut p, text, weight, px, w as f32 / 2.0, h as f32 * 0.54 + px * MIDDLE, 0.5, w as f32 * 0.96);
    ink(w, h, p)
}

/// The signs on small buttons, in strokes on a square of 0 to 100.
fn sign(name: &str) -> Option<Path> {
    let mut p = PathBuilder::new();
    let mut line = |points: &[(f32, f32)]| for (i, (x, y)) in points.iter().enumerate() { if i == 0 { p.move_to(*x, *y) } else { p.line_to(*x, *y) } };
    match name {
        "minus" | "bar" => line(&[(26.0, 50.0), (74.0, 50.0)]),
        "plus" => { line(&[(26.0, 50.0), (74.0, 50.0)]); line(&[(50.0, 26.0), (50.0, 74.0)]); }
        "square" => p.push_rect(Rect::from_xywh(32.0, 32.0, 36.0, 36.0)?),
        "star" => line(&std::array::from_fn::<_, 11, _>(|i| { let a = i as f32 / 5.0 * std::f32::consts::PI - std::f32::consts::FRAC_PI_2; let r = if i % 2 == 1 { 13.0 } else { 29.0 }; (50.0 + a.cos() * r, 52.0 + a.sin() * r) })),
        // Eight small studs, a plain pattern in place of the maker's sign.
        "grid" => for x in [34.0, 50.0, 66.0] { for y in [34.0, 50.0, 66.0] { line(&[(x, y), (x + 0.01, y)]); } },
        "home" => { line(&[(26.0, 52.0), (50.0, 28.0), (74.0, 52.0)]); line(&[(34.0, 50.0), (34.0, 72.0), (66.0, 72.0), (66.0, 50.0)]); }
        "view" => { line(&[(64.0, 44.0), (72.0, 44.0), (72.0, 70.0), (42.0, 70.0), (42.0, 64.0)]); p.push_rect(Rect::from_xywh(28.0, 32.0, 30.0, 26.0)?); }
        "menu" => for y in [34.0, 50.0, 66.0] { line(&[(28.0, y), (72.0, y)]); },
        "up" => { line(&[(50.0, 28.0), (50.0, 60.0)]); line(&[(36.0, 40.0), (50.0, 27.0), (64.0, 40.0)]); line(&[(30.0, 72.0), (70.0, 72.0)]); }
        "tall" => line(&[(50.0, 28.0), (50.0, 72.0)]),
        "cross" => { line(&[(28.0, 28.0), (72.0, 72.0)]); line(&[(72.0, 28.0), (28.0, 72.0)]); }
        "ring" => p.push_circle(50.0, 50.0, 25.0),
        "box" => p.push_rect(Rect::from_xywh(27.0, 27.0, 46.0, 46.0)?),
        "peak" => { line(&[(50.0, 24.0), (77.0, 70.0), (23.0, 70.0)]); p.close(); }
        "arrow" => { line(&[(50.0, 24.0), (76.0, 70.0), (24.0, 70.0)]); p.close(); }
        _ => return None,
    }
    p.finish()
}
pub fn is_sign(name: &str) -> bool { matches!(name, "cross" | "ring" | "box" | "peak") }
/// A sign, `k` times as large as its square, with lines `width` wide.
fn stroked(name: &str, width: f32, k: f32, shift: f32) -> Option<Path> {
    let stroke = Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
    sign(name)?.stroke(&stroke, k)?.transform(Transform::from_scale(k, k).post_translate(shift, shift))
}
pub fn icon(name: &str, width: f32) -> Print { Print::ink(128, 128, mask(128, 128, stroked(name, width, 1.28, 0.0).as_ref())) }

/// `#rrggbb` as numbers from 0 to 255.
pub fn bytes(color: &str) -> [u8; 3] { let n = u32::from_str_radix(color.trim_start_matches('#'), 16).unwrap_or(0); [(n >> 16) as u8, (n >> 8) as u8, n as u8] }
/// A letter or a sign in one colour on another one, for the round buttons of a controller.
pub fn face(text: &str, color: &str, ground: &str) -> Print {
    const N: usize = 256;
    let on = if is_sign(text) { mask(N, N, stroked(text, 7.0, 1.7, 43.0).as_ref()) } else {
        let (mut p, px) = (PathBuilder::new(), N as f32 * 0.68);
        write(&mut p, text, Weight::Semi, px, 128.0, N as f32 * 0.54 + px * MIDDLE, 0.5, 246.0);
        mask(N, N, p.finish().as_ref())
    };
    let (a, b) = (bytes(color), bytes(ground));
    Print::new(N, N, on.iter().map(|k| { let c: [u8; 3] = std::array::from_fn(|i| ((u32::from(a[i]) * u32::from(*k) + u32::from(b[i]) * (255 - u32::from(*k)) + 127) / 255) as u8); [c[0], c[1], c[2], 255] }).collect())
}
/// Two dots of one colour on another one, to be repeated: cloth and wire mesh.
pub fn dots(back: &str, front: &str, r: f32) -> Print {
    let (b, f) = (bytes(back), bytes(front));
    Print::new(64, 64, (0..4096).map(|i| {
        let far = [16.0f32, 48.0].map(|c| ((i % 64) as f32 + 0.5 - c).hypot((i / 64) as f32 + 0.5 - c));
        let k = (r - far[0].min(far[1]) + 0.5).clamp(0.0, 1.0);
        let c: [u8; 3] = std::array::from_fn(|i| (f32::from(b[i]) * (1.0 - k) + f32::from(f[i]) * k + 0.5) as u8);
        [c[0], c[1], c[2], 255]
    }).collect())
}

/// Colours along a line, and `k` from 0 to 1 on it.
pub fn blend(stops: &[(f32, [f32; 4])], k: f32) -> [f32; 4] {
    let i = stops.iter().position(|s| s.0 >= k).unwrap_or(stops.len() - 1).max(1);
    let ((a, x), (b, y)) = (stops[i - 1], stops[i]);
    let t = ((k - a) / (b - a)).clamp(0.0, 1.0);
    std::array::from_fn(|c| x[c] + (y[c] - x[c]) * t)
}
fn stop(at: f32, color: &str, alpha: f32) -> (f32, [f32; 4]) { let [r, g, b] = bytes(color).map(f32::from); (at, [r, g, b, alpha]) }
fn picture(w: usize, h: usize, color: impl Fn(f32, f32) -> [f32; 3]) -> Pixmap {
    let mut map = Pixmap::new(w as u32, h as u32).unwrap();
    for (i, p) in map.pixels_mut().iter_mut().enumerate() { let c = color((i % w) as f32 + 0.5, (i / w) as f32 + 0.5).map(|v| (v + 0.5) as u8); *p = tiny_skia::PremultipliedColorU8::from_rgba(c[0], c[1], c[2], 255).unwrap(); }
    map
}
fn over(under: [f32; 3], c: [f32; 4]) -> [f32; 3] { std::array::from_fn(|i| under[i] + (c[i] - under[i]) * c[3]) }
fn done(map: Pixmap) -> Print { Print::new(map.width() as usize, map.height() as usize, map.pixels().iter().map(|p| [p.red(), p.green(), p.blue(), 255]).collect()) }

/// Soft hills under a soft sun: something calm to look at, in the light of the screen.
pub fn scenery() -> Print {
    const W: f32 = 1024.0;
    const H: f32 = 576.0;
    let sky = [stop(0.0, "#8FC7F2", 1.0), stop(0.5, "#CFE3F7", 1.0), stop(1.0, "#FFE9CF", 1.0)];
    let sun = [stop(0.0, "#FFF6DC", 1.0), stop(0.3, "#FFE1A0", 1.0), stop(0.36, "#FFD696", 0.45), stop(1.0, "#FFDCAA", 0.0)];
    let mut map = picture(W as usize, H as usize, |x, y| { let s = blend(&sky, y / H); over([s[0], s[1], s[2]], blend(&sun, (x - W * 0.7).hypot(y - H * 0.36) / 230.0)) });
    for (y, tall, waves, shift, a, b) in [(0.6, 60.0, 1.1, 0.4, "#B9A7E6", "#D7C3EC"), (0.72, 52.0, 1.5, 2.2, "#F2A48E", "#F7C6A8"), (0.86, 40.0, 1.2, 4.1, "#5FA88A", "#8CCBA6")] {
        let mut p = PathBuilder::new();
        p.move_to(0.0, H);
        for i in 0..=128 { let x = i as f32 * 8.0; p.line_to(x, H * y - (x / W * std::f32::consts::TAU * waves + shift).sin() * tall); }
        p.line_to(W, H);
        p.close();
        let c = |c: &str| { let [r, g, b] = bytes(c); tiny_skia::Color::from_rgba8(r, g, b, 255) };
        let wash = tiny_skia::LinearGradient::new((0.0, H * (y - 0.12)).into(), (0.0, H).into(), vec![tiny_skia::GradientStop::new(0.0, c(b)), tiny_skia::GradientStop::new(1.0, c(a))], tiny_skia::SpreadMode::Pad, Transform::identity());
        let paint = Paint { shader: wash.unwrap_or(Shader::SolidColor(c(a))), ..Default::default() };
        map.fill_path(&p.finish().unwrap(), &paint, FillRule::Winding, Transform::identity(), None);
    }
    done(map)
}

/// The marks of monitor brands, for the screen of a connected monitor of that brand and nowhere else. They belong to
/// their owners. Only marks without copyright may be here, such as plain letters, with the source.
struct Mark { name: &'static str, size: [f32; 2], scale: [f32; 2], paths: &'static [(&'static str, f32, f32)] }
// commons.wikimedia.org/wiki/File:Aoc_international_logo.svg: public domain as plain shapes, a trademark of AOC.
const MARKS: [Mark; 1] = [Mark { name: "AOC", size: [132.29, 43.84], scale: [1.1784, 1.1555], paths: &[
    ("m 0,0 10.863,-23.611 c 1.788,-3.808 2.787,-5.042 6.603,-5.042 V -18.248 -9.516 0 h 9.957 V -37.265 H 16.234 c -9.288,0 -11.088,3.911 -15.553,13.654 L -10.295,0 Z", 12.1316, 43.4534),
    ("m 0,0 c 10.185,0 17.344,-2.244 17.344,-13.771 v -10.516 c 0,-11.414 -7.159,-13.657 -17.344,-13.657 -10.075,0 -17.231,2.243 -17.231,13.657 v 10.516 C -17.231,-2.244 -10.075,0 0,0 m 0,-8.738 c -5.146,0 -6.825,-0.55 -6.942,-6.037 v -8.396 c 0.117,-5.607 1.796,-6.154 6.942,-6.154 5.263,0 7.05,0.547 7.05,6.154 v 8.396 c 0,5.487 -1.787,6.037 -7.05,6.037", 68.8491, 43.8433),
    ("m 0,0 v 1.116 c 0,4.038 -0.104,7.731 -3.468,10.523 -3.365,2.803 -7.499,2.803 -11.87,2.803 -10.07,0 -17.458,-0.566 -17.458,-14.217 V -9.4 c 0,-12.319 6.604,-14.102 17.458,-14.102 10.3,0 15.11,1.007 15.234,12.189 v 1.468 H -10.3 v -1.468 c -0.335,-3.234 -2.682,-3.57 -6.043,-3.57 -5.705,0 -6.269,1.789 -6.269,7.05 v 5.928 c 0,5.489 0.23,7.609 6.269,7.609 4.146,0 6.043,-0.223 6.043,-4.588 L -10.3,0 Z", 132.2916, 27.1562),
] }];

/// The brand in the middle of a dark screen, as a monitor shows it when it starts.
pub fn greeting(words: &str, shape: f32) -> Print {
    let (w, h) = (1024.0f32, (1024.0 / shape).round());
    let mut map = picture(w as usize, h as usize, |x, y| [(0.12, 1.05, 0.75, [62.0, 111.0, 208.0]), (0.95, -0.1, 0.7, [150.0, 92.0, 214.0])].into_iter().fold([11.0, 13.0, 18.0], |under, (cx, cy, r, [a, b, c])| {
        over(under, [a, b, c, 0.85 * (1.0 - (x - w * cx).hypot(y - h * cy) / (w * r)).max(0.0)])
    }));
    let white = Paint { shader: Shader::SolidColor(tiny_skia::Color::WHITE), ..Default::default() };
    if let Some(m) = MARKS.iter().find(|m| m.name == words) {
        let k = w * 0.5 / m.size[0];
        for (d, x, y) in m.paths {
            let Some(p) = svg(d) else { continue };
            let at = Transform::from_scale(m.scale[0], m.scale[1]).post_translate(*x, *y).post_scale(k, k).post_translate((w - m.size[0] * k) / 2.0, (h - m.size[1] * k) / 2.0);
            map.fill_path(&p, &white, FillRule::Winding, at, None);
        }
        return done(map);
    }
    let px = (200.0 * w * 0.74 / width(words, Weight::Semi, 200.0).max(1.0)).min(250.0);
    let mut p = PathBuilder::new();
    write(&mut p, words, Weight::Semi, px, w / 2.0, 0.0, 0.5, w);
    if let Some(p) = p.finish() { let b = p.bounds(); map.fill_path(&p, &white, FillRule::Winding, Transform::from_translate(0.0, h / 2.0 - (b.top() + b.bottom()) / 2.0), None); }
    done(map)
}
fn svg(d: &str) -> Option<Path> {
    use svgtypes::SimplePathSegment::*;
    let mut p = PathBuilder::new();
    for s in svgtypes::SimplifyingPathParser::from(d) {
        match s.ok()? {
            MoveTo { x, y } => p.move_to(x as f32, y as f32),
            LineTo { x, y } => p.line_to(x as f32, y as f32),
            CurveTo { x1, y1, x2, y2, x, y } => p.cubic_to(x1 as f32, y1 as f32, x2 as f32, y2 as f32, x as f32, y as f32),
            Quadratic { x1, y1, x, y } => p.quad_to(x1 as f32, y1 as f32, x as f32, y as f32),
            ClosePath => p.close(),
        }
    }
    p.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_font_has_every_letter_of_the_legends() {
        for c in "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789~!@#$%^&*()_+{}|:\"<>?`-=[]\\;',./↑↓".chars() { assert!(FACES[1].glyph_index(c).is_some(), "{c}"); }
        assert_eq!(MARKS.iter().flat_map(|m| m.paths).filter(|p| svg(p.0).is_none()).count(), 0);
    }
}
