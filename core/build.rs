//! Collects the device database, so adding a device means adding one file.
use std::{env, fs, path::Path};

fn main() {
    println!("cargo::rerun-if-changed=devices");
    let dir = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("devices");
    let mut files: Vec<_> = fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
    files.sort();
    let list: String = files.iter().map(|p| format!("    include_str!({:?}),\n", p.display().to_string())).collect();
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("built_in.rs");
    fs::write(out, format!("const BUILT_IN: &[&str] = &[\n{list}];\n")).unwrap();
}
