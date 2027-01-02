//! Names as people know them.

/// "Desktop Microphone (NT-USB Mini)" is better known by the part in brackets. Gives title and detail.
pub fn names(name: &str) -> (String, String) {
    let Some((first, inside)) = name.strip_suffix(')').and_then(|n| n.split_once(" (")).filter(|(a, b)| !a.is_empty() && !b.is_empty()) else { return (name.into(), String::new()) };
    // Windows numbers the second of two: "2- Focusrite USB Audio".
    let bare = |s: &str| -> Option<String> { let rest = s.trim_start_matches(|c: char| c.is_ascii_digit()); (rest.len() < s.len()).then(|| rest.trim_start().strip_prefix('-').map(|r| r.trim_start().into()))? };
    let inside = bare(inside).filter(|b| !b.is_empty()).unwrap_or(inside.into());
    // Sound over a screen cable: here the first part is the screen, the second only the graphics card.
    if has(&inside, &["nvidia", "amd high def", "display audio", "graphics"]) { return (bare(first).unwrap_or(first.into()), "Monitor speakers".into()); }
    (inside, first.into())
}
fn has(name: &str, any: &[&str]) -> bool { let n = name.to_lowercase(); any.iter().any(|a| n.contains(a)) }
/// The same for whole words. A `#` stands for a digit.
fn word(name: &str, any: &[&str]) -> bool {
    let n: Vec<char> = name.to_lowercase().chars().collect();
    let letter = |i: Option<usize>| i.and_then(|i| n.get(i)).is_some_and(|c| c.is_alphanumeric());
    any.iter().any(|a| {
        let a: Vec<char> = a.chars().collect();
        (0..(n.len() + 1).saturating_sub(a.len())).any(|at| a.iter().zip(&n[at..]).all(|(a, c)| if *a == '#' { c.is_ascii_digit() } else { a == c }) && !letter(at.checked_sub(1)) && (a.last() == Some(&'#') || !letter(Some(at + a.len()))))
    })
}

/// Programs also add cameras, microphones and outputs. They stay off the grid until asked for.
pub fn made(name: &str) -> bool { has(name, &["steam streaming", "virtual", "voicemeeter", "vb-audio"]) }
pub fn is_headset(name: &str) -> bool { has(name, &["headphone", "headset", "earphone", "earbud", "earset", "airpods"]) || word(name, &["buds"]) }
/// A sound card: a box for microphones, instruments and speakers.
fn is_interface(name: &str) -> bool {
    has(name, &["audio interface", "focusrite", "scarlett", "clarett", "audient", "presonus", "audiobox", "u-phoria", "uphoria", "steinberg", "minifuse", "audiofuse", "komplete audio", "fireface", "babyface",
        "universal audio", "goxlr", "m-track", "tascam", "rubix", "sound blaster", "soundblaster"])
        || word(name, &["umc#", "umc #", "motu", "ur##", "volt #", "ssl#", "ssl #"]) || ["4", "8", "16"].iter().any(|n| word(name, &[&format!("evo{n}"), &format!("evo {n}")]))
}
pub fn output_kind(name: &str) -> &'static str { if is_headset(name) { "headset" } else if is_interface(name) { "interface" } else { "speaker" } }

/// Focusrite's driver gives all its products one name. Their USB ids tell them apart.
const FOCUSRITE: [(&str, &str); 9] = [
    ("1235:8210", "Scarlett 2i2 3rd Gen"), ("1235:8211", "Scarlett Solo 3rd Gen"), ("1235:8212", "Scarlett 4i4 3rd Gen"), ("1235:8213", "Scarlett 8i6 3rd Gen"), ("1235:8214", "Scarlett 18i8 3rd Gen"),
    ("1235:8215", "Scarlett 18i20 3rd Gen"), ("1235:8218", "Scarlett Solo 4th Gen"), ("1235:8219", "Scarlett 2i2 4th Gen"), ("1235:821a", "Scarlett 4i4 4th Gen"),
];
/// The product behind such a name, when it can only be one.
pub fn better(name: &str, usb: &[String]) -> String {
    let found: Vec<_> = usb.iter().filter_map(|id| FOCUSRITE.iter().find(|f| f.0 == id)).collect();
    match found[..] { [one] if name.eq_ignore_ascii_case("focusrite usb audio") => one.1.into(), _ => name.into() }
}

/// Products with their own model in ui/models that have no file in core/devices: words in the name, kind, model.
pub const MODELS: [(&str, &str, &str); 6] = [
    ("obsbot meet 2", "webcam", "obsbot-meet-2"), ("nt-usb mini", "mic", "rode-nt-usb-mini"), ("24g4", "monitor", "aoc-24g4"), ("u27g4xm", "monitor", "aoc-u27g4xm"), ("scarlett solo 3rd gen", "interface", "focusrite-scarlett-solo-3"),
    ("macbook pro 14-inch", "laptop", "macbook-pro-14"),
];
pub fn model_of(kind: &str, name: &str) -> Option<&'static str> {
    let n = name.to_lowercase();
    // Monitors by their whole name, because others contain the same letters.
    MODELS.iter().find(|m| m.1 == kind && if kind == "monitor" { n.strip_prefix("aoc ").unwrap_or(&n) == m.0 } else { n.contains(m.0) }).map(|m| m.2)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn devices_get_the_name_on_their_box() {
        assert_eq!(names("Speakers (2- Focusrite USB Audio)"), ("Focusrite USB Audio".into(), "Speakers".into()));
        assert_eq!(names("DELL U2720Q (NVIDIA High Definition Audio)").0, "DELL U2720Q");
        assert_eq!(names("2 - AOC (AMD High Definition Audio Device)"), ("AOC".into(), "Monitor speakers".into()));
        assert_eq!(names("Webcam"), ("Webcam".into(), String::new()));
        let usb = |ids: &[&str]| ids.iter().map(|i| i.to_string()).collect::<Vec<_>>();
        assert_eq!(better("Focusrite USB Audio", &usb(&["046d:c099", "1235:8211"])), "Scarlett Solo 3rd Gen");
        assert_eq!(better("Focusrite USB Audio", &usb(&["1235:8210", "1235:8211"])), "Focusrite USB Audio");
        assert_eq!(better("Speakers", &usb(&["1235:8211"])), "Speakers");
    }
    #[test]
    fn kinds_and_models_come_from_the_name() {
        assert_eq!(["WH-1000 Headphones", "Galaxy Buds Pro", "Budstone", "Scarlett Solo 3rd Gen", "UMC204HD", "MOTU M2", "Volt 2", "EVO 16", "Steinberg UR22", "Realtek Audio"].map(output_kind),
            ["headset", "headset", "speaker", "interface", "interface", "interface", "interface", "interface", "interface", "speaker"]);
        assert_eq!((model_of("monitor", "AOC 24G4"), model_of("monitor", "24G4E"), model_of("mic", "RODE NT-USB Mini"), model_of("webcam", "NT-USB Mini")), (Some("aoc-24g4"), None, Some("rode-nt-usb-mini"), None));
        assert!(made("OBS Virtual Camera") && !made("Webcam"));
    }
}
