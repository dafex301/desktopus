//! The device pictures of the website, from the same 3D models as in the app: thirteen views from left to right in one row.
//! Usage: cargo run --release -p scene --example pictures -- <folder>, then `python site/pictures.py <folder>` makes them small.
use kit::{Device, store::Memory};
use scene::{Angle, Live, Shot, resolve};
use serde_json::{Value, json};

const VIEWS: usize = 13;

fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).expect("a folder"));
    std::fs::create_dir_all(&out).unwrap();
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
        let mut row = vec![0u8; w * VIEWS * h * 4];
        let (mut room, mut one) = (soft::Room::default(), vec![0u8; w * h * 4]);
        for n in 0..VIEWS {
            one.fill(0);
            let home = live.home();
            let angle = Angle { azimuth: home.azimuth + (n as f32 / (VIEWS - 1) as f32 - 0.5) * 1.1, ..home };
            live.cut_out(&mut room, &Shot { w, h, rect: soft::Rect { x: 0.0, y: 0.0, w: w as f32, h: h as f32 - 24.0 }, angle, zoom: 1.0, pan: [0.0; 2] }, &mut one);
            for (y, line) in one.chunks(w * 4).enumerate() {
                for (x, p) in line.as_chunks::<4>().0.iter().enumerate() {
                    let a = u32::from(p[3]);
                    let c = |v: u8| if a == 0 { 0 } else { (u32::from(v) * 255 / a).min(255) as u8 };
                    row[((y * VIEWS + n) * w + x) * 4..][..4].copy_from_slice(&[c(p[2]), c(p[1]), c(p[0]), p[3]]);
                }
            }
        }
        let mut e = png::Encoder::new(std::fs::File::create(out.join(format!("{name}.png"))).unwrap(), (w * VIEWS) as u32, h as u32);
        e.set_color(png::ColorType::Rgba);
        e.write_header().unwrap().write_image_data(&row).unwrap();
        println!("{name} {} {:?}", look.body, kit::theme::own_color(&look.body, &look.accents));
    }
}
