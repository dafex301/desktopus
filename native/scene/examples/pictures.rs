//! The device pictures of the website, from the same 3D models as in the app. In the browser, ui/view3d draws them live over these.
//! Usage: cargo run --release -p scene --example pictures -- <folder>, then `python site/pictures.py <folder>` makes them small.
//! One model file from every side, large: add its id, as in `-- <folder> macbook-pro-14`.
use kit::{Device, store::Memory};
use scene::{Live, Shot, resolve};
use serde_json::{Value, json};

fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).expect("a folder"));
    std::fs::create_dir_all(&out).unwrap();
    if let Some(id) = std::env::args().nth(2) { return sides(&out, &id); }
    let rainy: Value = serde_json::from_str(include_str!("../../../core/devices/wobkey-rainy-75.json")).unwrap();
    // No brand on the monitors: brand marks are for the screen of a connected monitor in the app and nowhere else.
    let all = [
        ("keyboard", "wobkey-rainy-75", json!({ "keys": rainy["keyboard"]["keys"] })), ("mouse", "vortexseries-ignix-f7", Value::Null),
        ("controller", "8bitdo-ultimate-2", json!({ "labels": "nintendo", "buttons": 22 })), ("webcam", "obsbot-meet-2", Value::Null),
        ("mic", "rode-nt-usb-mini", Value::Null), ("interface", "focusrite-scarlett-solo-3", Value::Null),
        ("monitor", "aoc-24g4", Value::Null), ("monitor", "aoc-u27g4xm", Value::Null),
        ("mouse", "", Value::Null), ("keyboard", "", Value::Null), ("controller", "", json!({ "labels": "xbox" })),
    ];
    for (kind, model3d, model) in all {
        let name = if model3d.is_empty() { kind } else { model3d };
        let device = Device { id: name.into(), kind: kind.into(), name: name.into(), model3d: (!model3d.is_empty()).then(|| model3d.into()), model, ..Default::default() };
        let look = resolve(&device, &Memory::empty());
        assert_eq!(look.exact, !model3d.is_empty(), "{name}");
        let live = Live::build(&look, &device).unwrap();
        let (w, h) = (if look.wide { 1000 } else { 640 }, 520);
        let mut row = vec![0u8; w * h * 4];
        let (mut room, mut one) = (soft::Room::default(), vec![0u8; w * h * 4]);
        {
            let angle = live.home();
            live.cut_out(&mut room, &Shot { w, h, rect: soft::Rect { x: 0.0, y: 0.0, w: w as f32, h: h as f32 - 24.0 }, angle, zoom: 1.0, pan: [0.0; 2] }, &mut one);
            for (y, line) in one.chunks(w * 4).enumerate() {
                for (x, p) in line.as_chunks::<4>().0.iter().enumerate() {
                    let a = u32::from(p[3]);
                    let c = |v: u8| if a == 0 { 0 } else { (u32::from(v) * 255 / a).min(255) as u8 };
                    row[(y * w + x) * 4..][..4].copy_from_slice(&[c(p[2]), c(p[1]), c(p[0]), p[3]]);
                }
            }
        }
        let mut e = png::Encoder::new(std::fs::File::create(out.join(format!("{name}.png"))).unwrap(), w as u32, h as u32);
        e.set_color(png::ColorType::Rgba);
        e.write_header().unwrap().write_image_data(&row).unwrap();
        println!("{name} {} {:?}", look.body, kit::theme::own_color(&look.body, &look.accents));
    }
}

fn sides(out: &std::path::Path, id: &str) {
    let kind = scene::files::file(id).expect("a model file")["kind"].as_str().unwrap().to_string();
    let device = Device { id: id.into(), kind, name: id.into(), model3d: Some(id.into()), ..Default::default() };
    let (w, h, memory) = (1200, 900, Memory::empty());
    for finish in resolve(&device, &memory).choices {
        scene::choose(&device, &finish.id, &memory);
        let live = Live::build(&resolve(&device, &memory), &device).unwrap();
        for side in ["Angle", "Front", "Side", "Back", "Top", "Under"] {
            let mut px = vec![0u8; w * h * 4];
            live.draw(&mut soft::Room::default(), &Shot { w, h, rect: soft::Rect { x: 0.0, y: 0.0, w: w as f32, h: h as f32 }, angle: live.view(side), zoom: 1.0, pan: [0.0; 2] }, [236, 232, 226], &mut px);
            for p in px.as_chunks_mut::<4>().0 { p.swap(0, 2); p[3] = 255; }
            let mut e = png::Encoder::new(std::fs::File::create(out.join(format!("{id} {} {side}.png", finish.name))).unwrap(), w as u32, h as u32);
            e.set_color(png::ColorType::Rgba);
            e.write_header().unwrap().write_image_data(&px).unwrap();
        }
    }
}
