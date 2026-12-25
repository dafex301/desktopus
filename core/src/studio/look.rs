//! LUT files (.cube). Everything is checked and written again, so OBS only ever
//! gets a file in the plain form it understands.
use crate::Result;
use std::fmt::Write;
use std::path::{Path, PathBuf};

const LARGEST: usize = 65;

#[derive(Debug, PartialEq)]
pub struct Lut {
    pub size: usize,
    /// Red changes fastest, then green, then blue.
    pub colors: Vec<[f32; 3]>,
}

pub fn parse(text: &str) -> Result<Lut> {
    let mut size = 0;
    let mut colors = vec![];
    let three = |rest: &str| -> Option<[f32; 3]> {
        let v: Vec<f32> = rest.split_whitespace().map(|w| w.parse().ok().filter(|v: &f32| v.is_finite())).collect::<Option<_>>()?;
        v.try_into().ok()
    };
    for (i, line) in text.lines().enumerate() {
        let line = line.trim();
        let bad = || format!("Line {} of the LUT file cannot be read", i + 1);
        if line.is_empty() || line.starts_with('#') || line.starts_with("TITLE") {
            continue;
        }
        if line.starts_with("LUT_1D_SIZE") {
            return Err("This is a 1D LUT. Desktopus needs a 3D one".into());
        } else if let Some(rest) = line.strip_prefix("LUT_3D_SIZE") {
            size = rest.trim().parse().map_err(|_| bad())?;
            if !(2..=LARGEST).contains(&size) {
                return Err(format!("The LUT size must be from 2 to {LARGEST}"));
            }
        } else if let Some(rest) = line.strip_prefix("DOMAIN_MIN") {
            if three(rest).ok_or_else(bad)? != [0.0; 3] {
                return Err("Desktopus only reads LUTs that start at 0".into());
            }
        } else if let Some(rest) = line.strip_prefix("DOMAIN_MAX") {
            if three(rest).ok_or_else(bad)? != [1.0; 3] {
                return Err("Desktopus only reads LUTs that end at 1".into());
            }
        } else {
            if colors.len() >= LARGEST.pow(3) {
                return Err("The LUT file holds too many colors".into());
            }
            colors.push(three(line).ok_or_else(bad)?);
        }
    }
    if size == 0 || colors.len() != size.pow(3) {
        return Err(format!("The LUT file is not complete: it has {} colours, and needs {}", colors.len(), size.pow(3)));
    }
    Ok(Lut { size, colors })
}

/// Writes the LUT to Desktopus's folder. The name holds a hash of the content, so a
/// changed look gets a new path and OBS loads it again.
pub fn save(home: &Path, name: &str, text: &str) -> Result<PathBuf> {
    let lut = parse(text)?;
    let mut out = format!("# Made by Desktopus\nLUT_3D_SIZE {}\n", lut.size);
    for [r, g, b] in &lut.colors {
        let _ = writeln!(out, "{r:.6} {g:.6} {b:.6}");
    }
    let name: String = name.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(40).collect();
    let dir = home.join("looks");
    let path = dir.join(format!("{name}.{}.cube", super::short_hash(out.as_bytes())));
    if !path.exists() {
        let temp = path.with_extension("tmp");
        std::fs::create_dir_all(&dir)
            .and_then(|_| std::fs::write(&temp, out))
            .and_then(|_| std::fs::rename(&temp, &path))
            .map_err(|e| format!("Could not save the look: {e}"))?;
    }
    // OBS runs in another folder, so it needs the full path.
    std::path::absolute(path).map_err(|e| e.to_string())
}
