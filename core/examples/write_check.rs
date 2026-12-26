//! Hardware check for a device: makes one small change, puts it back and
//! compares every report with the start.
//! Usage: write_check <vid:pid> <polling|dpi|key|light|color|profile|padlight|button|power|stage|macros|macro>
//! `macros` only reads them. `macro` stores one in an empty place, where no key or button plays it.
use desktopus_core::{engine::Engine, hid::SystemBus, macros::{Macro, Step}, model::*, store::Store, Result};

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

fn slots(s: &DeviceState) -> Result<&[Macro]> {
    s.macros.as_ref().map(|m| &m.slots[..]).ok_or("No macros were read".into())
}

fn show(s: &DeviceState) -> Result<()> {
    for (i, m) in slots(s)?.iter().enumerate() {
        println!("macro {}: {m:?}", i + 1);
    }
    for (id, bytes) in s.raw.iter().filter(|(id, _)| id.starts_with("macro")) {
        println!("{id}: {} bytes, {}", bytes.len() / 2, bytes.get(..160).unwrap_or(bytes));
    }
    Ok(())
}

fn check_macro(engine: &Engine, key: &str) -> Result<()> {
    let start = retry("read macros", || engine.load_macros(key))?;
    show(&start)?;
    let index = slots(&start)?.iter().rposition(|m| m.steps.is_empty() && !m.foreign).ok_or("No macro is empty, so nothing was tried")?;
    let backup = retry("backup", || engine.backup(key))?;
    let macros = |s: &DeviceState| s.raw.iter().filter(|(id, _)| id.starts_with("macro")).map(|(a, b)| (a.clone(), b.clone())).collect::<Vec<_>>();
    if macros(&backup.state).is_empty() || macros(&backup.state) != macros(&start) {
        return Err("The backup does not hold the macros, so nothing was tried".into());
    }
    // F13, which few programs react to.
    let steps = vec![Step::Down { key: 0x68 }, Step::Wait { ms: 50 }, Step::Up { key: 0x68 }, Step::Wait { ms: 10 }];
    let value = Macro { steps, ..Default::default() };
    println!("backup saved: {}\nwriting macro {}: {value:?}", backup.file, index + 1);
    let changed = engine.apply(key, &[Change::Macro { index, value: value.clone() }], true).and_then(|_| {
        // Asks the device again, instead of trusting what the write returned.
        retry("read again", || engine.load_macros(key))
    });
    match &changed {
        Ok(s) => show(s)?,
        Err(e) => println!("change failed: {e}"),
    }
    // Always runs, even when the change reported an error.
    retry("restore", || engine.restore(key, &backup.file, true))?;
    let end = retry("read macros", || engine.load_macros(key))?;
    let changed = changed?;
    let mut wanted = slots(&start)?.to_vec();
    wanted[index] = value;
    let stored = slots(&changed)? == wanted;
    let same = end.raw == backup.state.raw && end.lighting == backup.state.lighting
        && end.keymap.as_ref().map(|k| &k.layers) == backup.state.keymap.as_ref().map(|k| &k.layers);
    println!("only the intended macro changed: {stored}\neverything back to start, byte for byte: {same}");
    if !stored || !same {
        show(&end)?;
        return Err("Check failed".into());
    }
    println!("PASS");
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [key, setting] = &args[..] else { return Err("Usage: write_check <vid:pid> <polling|dpi|key|light|color|profile>".into()) };
    let engine = Engine::new(Box::new(SystemBus), Store::system());
    match setting.as_str() {
        "macros" => return show(&retry("read macros", || engine.load_macros(key))?),
        "macro" => return check_macro(&engine, key),
        _ => {}
    }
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
        "button" => {
            // The two side buttons do the same for a moment.
            let button = |code| expected_state.buttons.iter().position(|b| b.code == code).ok_or("No side buttons");
            let (at, _) = (button(5)?, button(6)?);
            expected_state.buttons[at].code = 6;
            Change::Button { slot: expected_state.buttons[at].slot, code: 6, modifier: 0, key: 0 }
        }
        "power" => {
            let power = expected_state.power.as_mut().ok_or("This device has no sleep time")?;
            power.sleep_seconds += if power.sleep_seconds < 1800 { 30 } else { 0 };
            Change::Power(power.clone())
        }
        "stage" => {
            let index = expected_state.dpi.as_ref().ok_or("This device has no DPI")?.stages.len() - 1;
            let color = "#010203".to_string();
            expected_state.dpi.as_mut().unwrap().stages[index].color = color.clone();
            Change::StageColor { index, color }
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
    let small = |s: &DeviceState| {
        let colors: Vec<_> = s.dpi.iter().flat_map(|d| &d.stages).map(|s| format!("{:?}", s.color)).collect();
        (s.buttons.iter().map(|b| (b.slot, b.code, b.modifier, b.key)).collect::<Vec<_>>(), s.power.as_ref().map(|p| (p.sleep_seconds, p.debounce_ms)), colors)
    };
    let changed = changed?;
    println!("buttons, sleep, colors: {:?}\n                     -> {:?}", small(&backup.state), small(&changed));
    let changed_right = summary(&changed) == expected && keys(&changed) == keys(&expected_state) && changed.lighting == expected_state.lighting
        && profiles(&changed) == profiles(&expected_state) && small(&changed) == small(&expected_state);
    println!("only the intended setting changed: {changed_right}");
    if !changed_right || end.raw != backup.state.raw || keys(&end) != keys(&backup.state) || end.lighting != backup.state.lighting {
        return Err("Check failed".into());
    }
    println!("PASS");
    Ok(())
}
