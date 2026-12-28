//! Every kind of item in one picture, light and dark: target/kit-*.png
use kit::item::{Kind, LookCard, action, choices};
use kit::page::{Mail, Notice, Page, Tab};
use kit::preview;
use kit::{Cx, Event, Item, draw, theme};

struct All;
impl Page for All {
    fn tabs(&self) -> Vec<Tab> { ["Pointer", "Buttons", "Power"].map(|t| Tab::new(t, t)).into() }
    fn items(&self, _: &str) -> Vec<Item> {
        let c = |s: &str| theme::color(s);
        vec![
            Item::segmented("stages", "DPI stages", "2400", choices(["800", "1600", "2400", "3200", "8000", "24000"].map(|v| (v, v)))),
            Item::slider("dpi", "Stage 3", 2400.0, 50.0..=26000.0, 50.0).unit("DPI").note("Small print under a slider."),
            Item::select("left", "Left button", "1", choices([("1", "Left click"), ("2", "Right click")])).part("left"),
            Item::select("right", "Right button", "2", choices([("1", "Left click"), ("2", "Right click")])).part("right"),
            Item::toggle("on", "Use stage 3", true),
            Item::toggle("off", "Motion sync", false).disabled(true),
            Item::color("light", "Color", Some("#2f6bff".into())),
            Item::looks("scene", "Scene", "a", [("a", "Everyday"), ("b", "Film"), ("c", "Night")].map(|(id, label)| LookCard { id: id.into(), label: label.into(), note: "Brightness 40%".into(), swatch: ["#f0be4a", "#ee8062", "#6e94db"].map(c).into(), ..Default::default() }).into()),
            Item::actions("do", "", vec![action("a", "Compare"), action("b", "Save").primary(), action("c", "Not now").disabled(true)]),
            Item::entry("name", "Name", "My scene", "Save"),
            Item::text("version", "Firmware", "1.09"),
            Item::sentence("words", "A sentence between settings."),
            Item::new("more", "More", Kind::Fold { open: true, items: vec![Item::file("file", "Color table", &["cube"], "Open a .cube file")] }),
        ]
    }
    fn event(&mut self, _: &str, _: Event, _: &mut Cx) {}
    fn receive(&mut self, _: Mail, _: &mut Cx) {}
    fn notice(&self, _: &str) -> Option<Notice> { Some(Notice { text: "Settings for this mouse were not tried before.".into(), action: Some("Go ahead".into()) }) }
}

#[test]
fn all_items() {
    let mut st = draw::State::default();
    st.numbers.extend([("left".to_string(), 1), ("right".to_string(), 2)]);
    st.picked = Some("left".into());
    st.update(&All.items(""), draw::Msg::Mix("light".into(), "#2f6bff".into()));
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"));
    for (name, dark) in [("light", false), ("dark", true)] {
        let p = preview::panel(&All, "Pointer", &st, "#EE8062", dark, 1720.0);
        assert!(p.2.chunks(4).any(|c| c != &p.2[..4]));
        preview::save(&dir.join(format!("kit-{name}.png")), p);
    }
}
