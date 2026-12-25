//! Hardware check for a device: makes one small change, puts it back and
//! compares every report with the start.
//! Usage: write_check <vid:pid> <polling|dpi|key|light|color|profile|padlight>
use desktopus_core::{engine::Engine, hid::SystemBus, model::*, store::Store, Result};

/// Wireless mice sleep, so each step gets a few tries.
fn retry<T>(what: &str, mut step: impl FnMut() -> Result<T>) -> Result<T> {
    let mut last = String::new();
    for n in 1..=4 {
        match step() {
            Ok(v) => return Ok(v),
            Err(e) => last = e,
        }
        println!("{what}, try {n}: {last}");
    }
    Err(format!("{what}: {last}"))
}

fn summary(s: &DeviceState) -> (Vec<Option<u16>>, Option<usize>, Option<u16>) {
    let stages = s.dpi.iter().flat_map(|d| &d.stages).filter(|s| s.enabled).map(|s| s.dpi).collect();
    (stages, s.dpi.as_ref().map(|d| d.active + 1), s.polling.as_ref().map(|p| p.hz))
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [key, setting] = &args[..] else { return Err("Usage: write_check <vid:pid> <polling|dpi|key|light|color|profile>".into()) };
    let engine = Engine::new(Box::new(SystemBus), Store::system());
    let backup = retry("backup", || engine.backup(key))?;
    let start = summary(&backup.state);
    let mut expected = start.clone();
    let mut expected_state = backup.state.clone();
    let change = match setting.as_str() {
        "polling" => {
            let hz = if start.2.ok_or("This device has no polling rate")? == 500 { 1000 } else { 500 };
            expected.2 = Some(hz);
            Change::Polling { hz }
        }
        "dpi" => {
            // A stage that is not in use, so the pointer speed stays the same.
            let dpi = backup.state.dpi.as_ref().ok_or("This device has no DPI")?;
            let usable = |i: usize, s: &DpiStage| s.enabled && i != dpi.active && s.dpi.is_some_and(|v| v < 10_000);
            let index = dpi.stages.iter().enumerate().position(|(i, s)| usable(i, s)).ok_or("No spare DPI stage")?;
            let value = dpi.stages[index].dpi.unwrap() + 50;
            let shown = dpi.stages[..index].iter().filter(|s| s.enabled).count();
            expected.0[shown] = Some(value);
            Change::DpiStage { index, dpi: value }
        }
        "key" => {
            // F12 on the last layer becomes F13, which few programs react to.
            let map = expected_state.keymap.as_mut().ok_or("This device has no keymap")?;
            let layer = map.layers.len() - 1;
            let at = map.layers[layer].iter().position(|c| *c == 0x45).ok_or("No F12 on the last layer")?;
            map.layers[layer][at] = 0x68;
            Change::Key { layer, row: at / map.cols, col: at % map.cols, code: 0x68 }
        }
        "light" => {
            let light = expected_state.lighting.as_mut().ok_or("This device has no lighting")?;
            light.brightness = if light.brightness > 1 { light.brightness - 1 } else { light.brightness + 1 };
            Change::Lighting(*light)
        }
        "color" => {
            let light = expected_state.lighting.as_mut().ok_or("This device has no lighting")?;
            // Solid blue on the Rainy 75.
            (light.effect, light.speed, light.hue, light.saturation) = (6, if light.speed == 2 { 3 } else { 2 }, 170, 255);
            Change::Lighting(*light)
        }
        "profile" => {
            // A small dead zone in the first profile. It stays unselected.
            let pad = expected_state.controller.as_mut().ok_or("This device has no profiles")?;
            let profile = &mut pad.profiles[0];
            profile.enabled = true;
            profile.sticks = Some(Range { left: [6, 128], right: [6, 128] });
            Change::Profile { index: 0, profile: profile.clone() }
        }
        "padlight" => {
            let pad = expected_state.controller.as_mut().ok_or("This device has no light modes")?;
            let code = if pad.light == Some(5) { 2 } else { 5 };
            pad.light = Some(code);
            Change::Light { code }
        }
        _ => return Err("The setting must be polling, dpi, key, light, color or profile".into()),
    };
    println!("backup saved: {}\nstart:         {start:?}\nchange:        {change:?}", backup.file);

    let changed = engine.apply(key, &[change], true);
    match &changed {
        Ok(s) => println!("after change:  {:?}", summary(s)),
        Err(e) => println!("change failed: {e}"),
    }
    // Always runs, even when the change reported an error.
    let end = retry("restore", || engine.restore(key, &backup.file, true))?;
    println!("after restore: {:?}", summary(&end));
    for (id, before) in &backup.state.raw {
        match end.raw.get(id) {
            Some(now) if now == before => println!("report {id}: identical"),
            now => println!("report {id}: DIFFERENT\n  before {before}\n  now    {now:?}"),
        }
    }
    let keys = |s: &DeviceState| s.keymap.as_ref().map(|k| k.layers.clone());
    println!("lighting: {:?} -> {:?} -> {:?}", backup.state.lighting, changed.as_ref().ok().and_then(|s| s.lighting), end.lighting);
    println!("keymap back to start: {}", keys(&end) == keys(&backup.state));
    let profiles = |s: &DeviceState| s.controller.as_ref().map(|c| (c.profiles.clone(), c.light));
    println!("profiles back to start: {}", profiles(&end) == profiles(&backup.state));
    let changed = changed?;
    let changed_right = summary(&changed) == expected && keys(&changed) == keys(&expected_state) && changed.lighting == expected_state.lighting
        && profiles(&changed) == profiles(&expected_state);
    println!("only the intended setting changed: {changed_right}");
    if !changed_right || end.raw != backup.state.raw || keys(&end) != keys(&backup.state) || end.lighting != backup.state.lighting {
        return Err("Check failed".into());
    }
    println!("PASS");
    Ok(())
}
