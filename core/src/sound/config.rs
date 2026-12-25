//! Equalizer APO's config.txt. Only the lines that include Desktopus's or Peace's
//! file are ever touched; every other byte stays as it is.

pub const OURS: &str = "desktopus.txt";
/// Its name from before the app was renamed. Such a line is ours too.
pub const OLD: &str = "setel.txt";
pub const PEACE: &str = "peace.txt";

/// Some(true): included. Some(false): the line is there but commented out.
fn include(line: &[u8], file: &str) -> Option<bool> {
    let text = String::from_utf8_lossy(line);
    let text = text.trim_start_matches('\u{feff}').trim();
    let bare = text.trim_start_matches('#').trim_start();
    let (key, value) = bare.split_once(':')?;
    (key.trim().eq_ignore_ascii_case("include") && value.trim().eq_ignore_ascii_case(file)).then_some(bare == text)
}

/// Length of the byte order mark that some editors put first.
fn mark(text: &[u8]) -> usize {
    if text.starts_with(b"\xef\xbb\xbf") { 3 } else { 0 }
}

fn lines(config: &[u8]) -> impl Iterator<Item = &[u8]> {
    config.split_inclusive(|b| *b == b'\n')
}

pub fn includes(config: &[u8], file: &str) -> Option<bool> {
    lines(config).filter_map(|l| include(l, file)).max()
}

/// The same for our own line, under either name.
pub fn includes_ours(config: &[u8]) -> Option<bool> {
    includes(config, OURS).max(includes(config, OLD))
}

/// Gives a line with the old name the new one. Everything else in it stays.
pub fn renew(config: &[u8]) -> Vec<u8> {
    let Some(on) = includes(config, OLD) else { return config.to_vec() };
    if includes(config, OURS).is_some() {
        let rest = remove(config, OLD);
        return if on { switch(&rest, OURS, true) } else { rest };
    }
    let mut out = vec![];
    for line in lines(config) {
        let at = include(line, OLD).and_then(|_| line.windows(OLD.len()).position(|w| w.eq_ignore_ascii_case(OLD.as_bytes())));
        match at {
            Some(at) => out.extend([&line[..at], OURS.as_bytes(), &line[at + OLD.len()..]].concat()),
            None => out.extend(line),
        }
    }
    out
}

/// Whether other lines change the sound too, such as filters typed by hand.
pub fn has_more(config: &[u8]) -> bool {
    lines(config).any(|l| {
        let text = String::from_utf8_lossy(l);
        let text = text.trim_start_matches('\u{feff}').trim();
        !text.starts_with('#') && text.contains(':') && [OURS, OLD, PEACE].iter().all(|f| include(l, f).is_none())
    })
}

/// Turns the include of `file` on or off by removing or adding a "#".
pub fn switch(config: &[u8], file: &str, on: bool) -> Vec<u8> {
    let mut out = vec![];
    for line in lines(config) {
        let (mark, line) = line.split_at(mark(line));
        out.extend(mark);
        match include(line, file) {
            Some(now) if now != on && on => {
                let start = line.iter().position(|b| !b"# \t".contains(b)).unwrap_or(0);
                out.extend(&line[start..]);
            }
            Some(now) if now != on => {
                out.extend(b"# ");
                out.extend(line);
            }
            _ => out.extend(line),
        }
    }
    out
}

/// Adds Desktopus's include as the first line. Further down, a "Device:" or
/// "Channel:" line above it could limit where it works.
pub fn add_ours(config: &[u8]) -> Vec<u8> {
    let start = mark(config);
    let line = format!("Include: {OURS}\r\n");
    [&config[..start], line.as_bytes(), &config[start..]].concat()
}

pub fn remove_ours(config: &[u8]) -> Vec<u8> {
    remove(&remove(config, OLD), OURS)
}

fn remove(config: &[u8], file: &str) -> Vec<u8> {
    let start = mark(config);
    let rest: Vec<u8> = lines(&config[start..]).filter(|l| include(l, file).is_none()).flatten().copied().collect();
    [&config[..start], &rest].concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switching_is_reversible_and_leaves_the_rest_alone() {
        for before in ["Include: peace.txt\r\n", "\u{feff}Include: peace.txt", "# mine: caf\u{e9}\nDevice: x\n  include : Peace.TXT  \nPreamp: -2 dB\n"] {
            let before = before.as_bytes();
            assert_eq!(includes(before, PEACE), Some(true));
            let off = switch(before, PEACE, false);
            assert_eq!(includes(&off, PEACE), Some(false));
            let ours = add_ours(&off);
            assert_eq!((includes(&ours, OURS), includes(&ours, PEACE)), (Some(true), Some(false)));
            assert_eq!(remove_ours(&ours), off);
            assert_eq!(includes(&switch(&ours, OURS, false), OURS), Some(false));
            assert_eq!(switch(&switch(&ours, OURS, false), OURS, true), ours);
            let back = switch(&off, PEACE, true);
            assert_eq!(includes(&back, PEACE), Some(true));
            assert_eq!(String::from_utf8_lossy(&back).replace(' ', ""), String::from_utf8_lossy(before).replace(' ', ""));
        }
        assert_eq!(switch(&[0xe9, b'\n'], PEACE, true), [0xe9, b'\n']);
    }

    #[test]
    fn a_line_from_before_the_new_name_is_ours() {
        for (old, new) in [
            ("\u{feff}Include: Setel.TXT\r\n# Include: peace.txt\r\n", "\u{feff}Include: desktopus.txt\r\n# Include: peace.txt\r\n"),
            ("#  include : setel.txt  \nPreamp: -2 dB", "#  include : desktopus.txt  \nPreamp: -2 dB"),
            ("Include: setel.txt\r\n# Include: desktopus.txt\r\n", "Include: desktopus.txt\r\n"),
            ("# Include: setel.txt\nInclude: desktopus.txt\n", "Include: desktopus.txt\n"),
            ("Include: other-setel.txt\n", "Include: other-setel.txt\n"),
        ] {
            assert_eq!(String::from_utf8_lossy(&renew(old.as_bytes())), new);
            assert_eq!(includes_ours(old.as_bytes()), includes(new.as_bytes(), OURS));
            assert_eq!(remove_ours(old.as_bytes()), remove_ours(new.as_bytes()));
        }
        assert!(!has_more(b"Include: setel.txt\r\n"));
    }

    #[test]
    fn sees_other_settings() {
        assert!(!has_more(b"# note: x\r\nInclude: peace.txt\r\nInclude: desktopus.txt\r\n"));
        assert!(has_more(b"Include: peace.txt\r\nPreamp: -3 dB\r\n"));
    }
}
