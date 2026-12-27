//! The keys of a keyboard, and their usual names.
use serde_json::Value;
use std::collections::BTreeMap;

/// One unit is the width of a letter key.
#[derive(Clone, Debug, PartialEq)]
pub struct Key { pub row: i64, pub col: i64, pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
impl Key { pub fn id(&self) -> String { format!("{}.{}", self.row, self.col) } }
pub fn keys(v: &Value) -> Vec<Key> {
    let n = |k: &Value, f: &str, or: f64| k[f].as_f64().unwrap_or(or) as f32;
    v.as_array().into_iter().flatten().map(|k| Key { row: k["row"].as_i64().unwrap_or(0), col: k["col"].as_i64().unwrap_or(0), x: n(k, "x", 0.0), y: n(k, "y", 0.0), w: n(k, "w", 1.0), h: n(k, "h", 1.0) }).collect()
}
/// The board of the design, for keyboards that do not say where their keys are.
pub fn board() -> Vec<Key> {
    let rows: [&[f32]; 5] = [&[1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 2.], &[1.5, 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1.5], &[1.75, 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 2.25], &[2.25, 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1.75, 1.], &[1.25, 1.25, 1.25, 6.25, 1., 1., 1., 1., 1.]];
    rows.iter().enumerate().flat_map(|(y, row)| row.iter().enumerate().scan(0.0, move |x, (col, w)| { *x += w; Some(Key { row: y as i64, col: col as i64, x: *x - w, y: y as f32, w: *w, h: 1.0 }) })).collect()
}

/// The usual names of the keys, by their place. Keys nobody can be sure of stay blank.
pub fn usual(keys: &[Key]) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut all: Vec<&Key> = keys.iter().collect();
    all.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
    let mut lines: Vec<Vec<&Key>> = vec![];
    for k in all { match lines.last_mut() { Some(l) if (l[0].y - k.y).abs() < 0.3 => l.push(k), _ => lines.push(vec![k]) } }
    let n = lines.len();
    if n < 4 || lines[n - 2].len() < 10 { return out; }
    let mut name = |line: &[&Key], names: &str| for (k, n) in line.iter().zip(names.split(' ')) { out.insert(k.id(), n.to_string()); };
    if n >= 5 { name(&lines[n - 5], if n >= 6 { "` 1 2 3 4 5 6 7 8 9 0 - = Back" } else { "Esc 1 2 3 4 5 6 7 8 9 0 - = Back" }); }
    if n >= 6 { name(&lines[n - 6], "Esc F1 F2 F3 F4 F5 F6 F7 F8 F9 F10 F11 F12"); }
    name(&lines[n - 4], "Tab Q W E R T Y U I O P [ ] \\");
    name(&lines[n - 3], "Caps A S D F G H J K L ; ' Enter");
    name(&lines[n - 2], "Shift Z X C V B N M , . / Shift ↑");
    let bottom = &lines[n - 1];
    let bar = bottom.iter().enumerate().fold(0, |a, (i, k)| if k.w > bottom[a].w { i } else { a });
    name(&bottom[..bar], "Ctrl Win Alt");
    name(&bottom[bar + 1..], "Alt Fn");
    // The arrows stand around the key below the one that points up, or left of it on a very small board.
    let Some(above) = lines[n - 2].get(12) else { return out };
    match bottom.iter().position(|k| (k.x - above.x).abs() < 0.3) {
        Some(down) if down > 0 => { let from = (down + 1).saturating_sub(if down == bottom.len() - 1 { 3 } else { 2 }); name(&bottom[from..(from + 3).min(bottom.len())], "← ↓ →"); }
        _ => { out.remove(&above.id()); }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keys_get_their_usual_names() {
        let (b, n) = (board(), usual(&board()));
        let of = |id: &str| n[id].as_str();
        assert_eq!([of("0.0"), of("0.13"), of("1.1"), of("2.12"), of("3.12"), of("4.0"), of("4.4"), of("4.5")], ["Esc", "Back", "Q", "Enter", "↑", "Ctrl", "Alt", "Fn"]);
        assert!(!n.contains_key("4.3"), "the space bar");
        assert_eq!([of("4.6"), of("4.7"), of("4.8")], ["←", "↓", "→"]);
        assert!(usual(&b[..20]).is_empty());
        let device: Value = serde_json::from_str(include_str!("../../../core/devices/wobkey-rainy-75.json")).unwrap();
        let n = usual(&keys(&device["keyboard"]["keys"]));
        assert_eq!(["Esc", "F1", "Q", "A", "↑", "Enter"].map(|name| n.values().filter(|v| *v == name).count()), [1; 6]);
    }
}
