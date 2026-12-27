//! The settings of the program itself, as items. The window draws them in a dialog.
use crate::{battery, share, startup};
use kit::store::Memory;
use kit::{Device, Event, Item, Kind, Services, item};

/// What the window has to do after an event. Those that say so are slow: run them on a thread, show an error as a toast,
/// then read `Settings::load` again.
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    Nothing,
    /// Light or dark has changed: see `mode`.
    Mode,
    /// Another model for a device: dress all devices again.
    Dress,
    /// Slow: `startup::set`. The tray menu shows the same.
    Start(bool),
    /// Slow: `battery::set_alerts`.
    Alerts(bool),
    /// Slow: `share::open_file`, then list the devices again.
    Open(Vec<u8>),
    /// Slow: `store.remove_model` with this id, then dress all devices again.
    Remove(String),
}

/// `Some(true)` is dark, None is like the system.
pub fn mode(memory: &Memory) -> Option<bool> { match memory.get("theme").as_str() { Some("dark") => Some(true), Some("light") => Some(false), _ => None } }
/// Also for the button with the sun and the moon.
pub fn set_mode(memory: &Memory, dark: Option<bool>) { memory.set("theme", dark.map(|d| if d { "dark" } else { "light" })); }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Settings { pub start: bool, pub alerts: bool, /** Id and kind of the user's own 3D models. */ pub models: Vec<(String, String)> }
impl Settings {
    /// Slow: only on a thread.
    pub fn load(services: &Services) -> Self {
        let models = share::own_models(services).into_iter().map(|(id, m)| (id, m["kind"].as_str().unwrap_or_default().to_string())).collect();
        Self { start: startup::on(), alerts: battery::alerts(), models }
    }
    /// `shown` are the devices on the grid.
    pub fn items(&self, memory: &Memory, shown: &[&Device]) -> Vec<Item> {
        let (chosen, named) = (share::choices(memory, "models:for"), share::choices(memory, "models:name"));
        let mut out = vec![
            Item::segmented("mode", "Appearance", match mode(memory) { None => "", Some(true) => "dark", Some(false) => "light" }, item::choices([("", "Like the system"), ("light", "Light"), ("dark", "Dark")])),
            Item::toggle("start", "Start when I sign in", self.start),
            Item::toggle("battery", "Tell me when a battery is low", self.alerts).note("At 20%, for mice and Bluetooth devices, while Desktopus runs in the tray."),
            Item::file("device", "Open a file", &["json"], "Open a file").note("A device somebody shared, a device file, a VIA key layout or a 3D model."),
        ];
        for (id, kind) in &self.models {
            let by_name = || shown.iter().find(|d| named.get(&share::name_key(&d.kind, &d.name)).is_some_and(|m| m == id)).map(|d| d.id.clone());
            let value = chosen.iter().find(|(_, m)| *m == id).map(|(d, _)| d.clone()).or_else(by_name).unwrap_or_default();
            let fits = shown.iter().filter(|d| d.kind == *kind).map(|d| (d.id.clone(), d.name.clone()));
            let mut row = Item::select(format!("model-{id}"), id, value, item::choices([(String::new(), "Not used".to_string())].into_iter().chain(fits)));
            if let Kind::Select { items, .. } = &mut row.kind { items.push(Item::actions(format!("drop-{id}"), "", vec![item::action("drop", "Remove this model")])); }
            out.push(row);
        }
        out
    }
    pub fn event(&self, memory: &Memory, id: &str, event: Event) -> Do {
        match (id, event) {
            ("mode", Event::Pick(v)) => { set_mode(memory, match v.as_str() { "dark" => Some(true), "light" => Some(false), _ => None }); Do::Mode }
            ("start", Event::Toggle(on)) => Do::Start(on),
            ("battery", Event::Toggle(on)) => Do::Alerts(on),
            ("device", Event::File(_, content)) => Do::Open(content),
            (id, Event::Pick(device)) => {
                if let Some(model) = id.strip_prefix("drop-") { share::unname(memory, model); return Do::Remove(model.into()); }
                let Some(model) = id.strip_prefix("model-") else { return Do::Nothing };
                share::unname(memory, model);
                if !device.is_empty() {
                    let mut chosen = share::choices(memory, "models:for");
                    chosen.insert(device, model.into());
                    memory.set("models:for", chosen);
                }
                Do::Dress
            }
            _ => Do::Nothing,
        }
    }
}
