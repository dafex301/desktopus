use super::*;

/// `SHOTS` says where pictures go.
fn out() -> String { std::env::var("SHOTS").unwrap_or_else(|_| "D:/Project/desktopus-work/shots/scene".into()) }
fn device(kind: &str, model3d: &str) -> Device { Device { id: format!("t:{kind}:{model3d}"), kind: kind.into(), name: "Test".into(), model3d: (!model3d.is_empty()).then(|| model3d.into()), ..Default::default() } }
fn real() -> [Device; 9] {
    let mut all = [("keyboard", "wobkey-rainy-75"), ("mouse", "vortexseries-ignix-f7"), ("controller", "8bitdo-ultimate-2"), ("webcam", "obsbot-meet-2"), ("mic", "rode-nt-usb-mini"), ("interface", "focusrite-scarlett-solo-3"), ("monitor", "aoc-24g4"), ("monitor", "aoc-u27g4xm"), ("laptop", "macbook-pro-14")].map(|(k, m)| device(k, m));
    let file: Value = serde_json::from_str(include_str!("../../../core/devices/wobkey-rainy-75.json")).unwrap();
    all[0].model = json!({ "keys": file["keyboard"]["keys"] });
    all[2].model = json!({ "labels": "nintendo", "buttons": 22 });
    for m in &mut all[6..8] { m.words = Some("AOC".into()); }
    all
}
fn built(d: &Device) -> Live { let look = resolve(d, &Memory::empty()); assert_eq!(look.exact, d.model3d.is_some()); Live::build(&look, d).unwrap() }
fn shot(w: usize, h: usize, angle: Angle) -> Shot { Shot { w, h, rect: soft::Rect { x: 0.0, y: h as f32 * 0.016, w: w as f32, h: h as f32 * 0.752 }, angle, zoom: 1.0, pan: [0.0; 2] } }
fn save(name: &str, w: usize, h: usize, px: &[u8]) {
    std::fs::create_dir_all(out()).unwrap();
    let mut e = png::Encoder::new(std::fs::File::create(format!("{}/{name}.png", out())).unwrap(), w as u32, h as u32);
    e.set_color(png::ColorType::Rgba);
    let rgba: Vec<u8> = px.as_chunks::<4>().0.iter().flat_map(|p| [p[2], p[1], p[0], 255]).collect();
    e.write_header().unwrap().write_image_data(&rgba).unwrap();
}
fn picture(name: &str, live: &Live, angle: Angle, wide: bool) {
    let (w, h) = (if wide { 855 } else { 414 }, 555);
    let mut px = vec![0; w * h * 4];
    live.draw(&mut soft::Room::default(), &shot(w, h, angle), [236, 232, 226], &mut px);
    save(name, w, h, &px);
}

#[test]
fn a_device_gets_its_model_and_its_finish() {
    let memory = Memory::empty();
    let mouse = device("mouse", "vortexseries-ignix-f7");
    let usual = resolve(&mouse, &memory);
    assert!(usual.exact && usual.choices.len() > 1 && usual.choice == usual.choices[0].id && usual.body == usual.choices[0].color);
    choose(&mouse, &usual.choices[1].id, &memory);
    let other = resolve(&mouse, &memory);
    assert_eq!((&other.choice, &other.body), (&usual.choices[1].id, &usual.choices[1].color));
    assert_ne!(other.key, usual.key);
    // Only this one device, and nothing that is not there.
    assert_eq!(resolve(&Device { id: "another".into(), ..mouse.clone() }, &memory), usual);
    choose(&mouse, "Nothing", &memory);
    assert_eq!(resolve(&mouse, &memory), usual);
    // Another model of the user, one that does not fit and one that is not there.
    for (id, model) in [("example-office-mouse", "example-office-mouse"), ("aoc-24g4", "vortexseries-ignix-f7"), ("missing", "vortexseries-ignix-f7")] {
        memory.set("models:for", json!({ mouse.id.clone(): id }));
        assert_eq!(resolve(&mouse, &memory).model.as_deref(), Some(model));
    }
    memory.set("models:for", Value::Null);
    memory.set("models:name", json!({ "mouse:test": "example-office-mouse" }));
    assert_eq!(resolve(&mouse, &memory).model.as_deref(), Some("example-office-mouse"));
}
#[test]
fn a_plain_model_has_the_colour_of_its_kind() {
    let memory = Memory::empty();
    let look = resolve(&device("mouse", ""), &memory);
    assert_eq!((look.exact, look.choice.as_str(), look.body.as_str(), look.choices.len(), look.wide), (false, "Coral", "#EE8062", 9, false));
    assert_eq!(resolve(&device("toaster", ""), &memory).kind, "other");
    assert!(resolve(&device("keyboard", ""), &memory).wide);
    // What the model shows is part of the key.
    let screen = device("monitor", "");
    assert_ne!(resolve(&screen, &memory).key, resolve(&Device { words: Some("AOC".into()), ..screen.clone() }, &memory).key);
}
#[test]
fn every_kind_can_be_built_and_all_its_parts_are_found() {
    for d in KINDS.map(|k| device(k, "")).into_iter().chain(real()) {
        let live = built(&d);
        let names = live.parts();
        assert!(!names.is_empty());
        for (name, spot) in names.iter().zip(live.spots(&shot(414, 555, live.home()), &names)) {
            let s = spot.unwrap_or_else(|| panic!("{}: {name}", d.id));
            assert!(s.x > -40.0 && s.x < 454.0 && s.y > -40.0 && s.y < 480.0, "{}: {name} at {s:?}", d.id);
            // Seen from its own side it looks at the camera.
            let there = live.spots(&shot(414, 555, live.face(name).unwrap()), &[name.clone()])[0].unwrap();
            assert!(there.front, "{}: {name}", d.id);
        }
        assert_eq!(live.pick(&shot(414, 555, live.home()), 2.0, 2.0), None);
        assert!((0..10).any(|i| live.pick(&shot(414, 555, live.home()), 207.0, 60.0 + i as f32 * 40.0).is_some()), "{}", d.id);
        assert_eq!(live.spots(&shot(414, 555, live.home()), &["nothing".into()]), [None]);
    }
}
#[test]
fn a_click_finds_the_key_and_the_button() {
    let [keys, mouse, pad, ..] = real();
    for (d, part) in [(keys, "2.3"), (mouse, "left"), (pad, "0")] {
        let live = built(&d);
        let shot = shot(414, 555, live.face(part).unwrap());
        let at = live.spots(&shot, &[part.into()])[0].unwrap();
        assert_eq!(live.pick(&shot, at.x, at.y), Some(Some(part.into())));
    }
}
#[test]
fn things_move_until_they_arrive() {
    let [keys, _, pad, ..] = real();
    let mut live = built(&pad);
    assert!(!live.advance(16.0), "at rest nothing moves");
    live.dress(&Scene { held: ["stick_left".to_string()].into(), values: [("trigger_left".to_string(), vec![0.5]), ("stick_right".to_string(), vec![1.0, -1.0])].into(), ..Default::default() }, [0; 3]);
    assert!(live.advance(16.0));
    assert!((0..60).any(|_| !live.advance(16.0)));
    assert_eq!(["p8", "p6", "rx", "ry", "lx"].map(|n| live.pose.at(n)), [1.0, 0.5, 1.0, -1.0, 0.0]);
    let mut live = built(&keys);
    let stamp = live.made.make.model.stamp;
    live.dress(&Scene::default(), [0; 3]);
    assert!(!live.advance(16.0));
    assert_eq!(live.made.make.model.stamp, stamp, "the shadow is not made again for nothing");
    live.dress(&Scene { picked: Some("2.3".into()), ..Default::default() }, [0; 3]);
    assert!(live.advance(16.0));
    assert!(!live.advance(f32::INFINITY));
    assert_ne!(live.made.make.model.stamp, stamp);
}

/// Pictures to look at: `cargo test -p scene pictures -- --ignored --nocapture`, and one name after `SHOW=` for a single one.
#[test]
#[ignore]
fn pictures() {
    let only = std::env::var("SHOW").unwrap_or_default();
    let plain = KINDS.map(|k| (format!("plain-{k}"), device(k, "")));
    for (name, d) in real().into_iter().enumerate().map(|(i, d)| (format!("real{i}"), d)).chain(plain).filter(|(n, _)| n.contains(&only)) {
        let start = std::time::Instant::now();
        let live = built(&d);
        let wide = matches!(d.kind.as_str(), "keyboard" | "tablet");
        println!("{name}: {} ms, {} kB, {} things, {} triangles", start.elapsed().as_millis(), live.bytes() / 1024, live.made.make.model.things.len(), live.made.make.model.meshes.iter().map(soft::Mesh::triangles).sum::<usize>());
        picture(&name, &live, live.home(), wide);
    }
}

/// The same with everything a page can put on a model.
#[test]
#[ignore]
fn dressed() {
    let all = real();
    let scene = |json: Value| { let set = |k: &str| json[k].as_array().into_iter().flatten().map(|v| v.as_str().unwrap().to_string()).collect(); Scene {
        picked: json["picked"].as_str().map(String::from), changed: set("changed"), held: set("held"), light: json["light"].as_str().map(String::from), level: json["level"].as_f64().map(|v| v as f32), on: json["on"].as_bool(),
        values: json["values"].as_object().into_iter().flatten().map(|(k, v)| (k.clone(), v.as_array().unwrap().iter().map(|v| v.as_f64().unwrap() as f32).collect())).collect(),
        names: json["names"].as_object().map(|m| m.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap().to_string())).collect()),
    } };
    let list = [
        ("keys", all[0].clone(), "Angle", json!({ "picked": "2.3", "changed": ["1.1", "1.2"], "held": ["3.4"], "light": "#4d8dff", "level": 100 })),
        ("keys-rainbow", all[0].clone(), "Angle", json!({ "light": "rainbow", "level": 100, "names": { "1.1": "Volume Up", "2.2": "→", "2.3": "Q", "3.3": "Play / Pause" } })),
        ("keys-under", all[0].clone(), "Under", json!({})),
        ("mouse", all[1].clone(), "Angle", json!({ "picked": "side_back", "changed": ["wheel"], "held": ["left"], "light": "#40ff80" })),
        ("mouse-top", all[1].clone(), "Top", json!({})),
        ("mouse-under", all[1].clone(), "Under", json!({ "picked": "top" })),
        ("pad", all[2].clone(), "Angle", json!({ "picked": "0", "changed": ["14"], "held": ["3"], "light": "Rainbow", "values": { "stick_left": [1, 0], "stick_right": [0, 1], "trigger_right": [1] } })),
        ("pad-xbox", Device { model: json!({ "labels": "xbox" }), ..all[2].clone() }, "Angle", json!({ "light": "Fire" })),
        ("pad-playstation", Device { model: json!({ "labels": "playstation" }), ..all[2].clone() }, "Top", json!({ "light": "Tracking" })),
        ("pad-back", all[2].clone(), "Back", json!({ "light": "Fire" })),
        ("pad-under", all[2].clone(), "Under", json!({ "picked": "18" })),
        ("screen-off", all[6].clone(), "Angle", json!({ "on": false, "picked": "stand" })),
        ("screen-back", all[7].clone(), "Back", json!({})),
        ("mic", all[4].clone(), "Angle", json!({ "on": false, "level": 100, "picked": "grille" })),
        ("audio", all[5].clone(), "Angle", json!({ "level": 90, "picked": "knob", "light": "#ff3030" })),
        ("laptop", all[8].clone(), "Angle", json!({ "level": 100, "on": true })),
        ("laptop-front", all[8].clone(), "Front", json!({ "on": true })),
        ("laptop-top", all[8].clone(), "Top", json!({ "picked": "mics" })),
        ("laptop-side", all[8].clone(), "Side", json!({})),
        ("laptop-back", all[8].clone(), "Back", json!({})),
        ("laptop-picked", all[8].clone(), "Angle", json!({ "picked": "keys", "changed": ["camera"], "level": 0 })),
        ("plain-keys", device("keyboard", ""), "Angle", json!({ "light": "rainbow", "level": 100, "picked": "2.3", "held": ["2.4"], "names": { "2.3": "Ä", "4.6": "Volume Up" } })),
        ("plain-pad", device("controller", ""), "Angle", json!({ "picked": "0", "held": ["14", "4"], "values": { "stick_left": [-1, -1], "trigger_left": [1] } })),
        ("plain-pad-under", Device { model: json!({ "buttons": 22, "labels": "playstation" }), ..device("controller", "") }, "Under", json!({ "picked": "18" })),
        ("plain-mouse", device("mouse", ""), "Under", json!({ "picked": "wheel" })),
    ];
    let only = std::env::var("SHOW").unwrap_or_default();
    for (name, d, view, s) in list.into_iter().filter(|l| l.0.contains(&only)) {
        let mut live = built(&d);
        live.dress(&scene(s), [0x3d, 0x70, 0xcf]);
        live.advance(f32::INFINITY);
        picture(&format!("dressed-{name}"), &live, live.view(view), d.kind == "keyboard");
    }
}

/// How long one picture takes at best, and one after something moved. Run it alone, with both crates optimised.
#[test]
#[ignore]
fn speed() {
    for (w, h) in [(1860, 1230), (414, 555)] { for (i, d) in real().iter().enumerate() {
        let mut px = vec![0; w * h * 4];
        let mut live = built(d);
        let mut room = soft::Room::default();
        let mut time = |live: &mut Live, held: bool| {
            let mut all: Vec<f32> = (0..30).map(|n| {
                if held { live.dress(&Scene { held: live.parts().into_iter().skip(n % 2).take(1).collect(), ..Default::default() }, [61, 112, 207]); live.advance(16.0); }
                let start = std::time::Instant::now();
                let home = live.home();
                live.draw(&mut room, &shot(w, h, Angle { azimuth: home.azimuth + n as f32 * 0.02, ..home }), [236, 232, 226], &mut px);
                start.elapsed().as_secs_f32() * 1000.0
            }).collect();
            all.sort_by(f32::total_cmp);
            all[0]
        };
        println!("{w}x{h} {i}: turning {:.1} ms, moving {:.1} ms", time(&mut live, false), time(&mut live, true));
        save(&format!("large{i}-{w}"), w, h, &px);
    } }
}
