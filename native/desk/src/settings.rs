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
    /// Slow: `store.remove_definition` with this id, then list the devices again.
    Forget(String),
    /// Look for a new version, or use the one that was found: see `About::act`.
    Update,
    /// Look for new versions by itself, or not: `set_auto` was called already.
    Auto(bool),
    /// Show what is new in this version.
    News,
    /// `visit(ISSUES)`
    Issue,
    /// `visit(LICENCES)`
    Licences,
    /// Slow: `report::write`, then `reveal`.
    Report,
    /// `reveal` the data folder.
    Folder,
    /// Slow: `moving::save`, then `reveal`.
    Save,
    /// Slow: `moving::reset`, then start again. The user has confirmed it.
    Reset,
}

pub const ISSUES: &str = "https://github.com/dafex301/desktopus/issues/new/choose";

pub const LICENCES: &str = "https://github.com/dafex301/desktopus#credits-and-licence";

/// The program itself, for the end of the settings.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct About {
    pub version: String,
    /// How far the search for a new version is, as a sentence.
    pub line: String,
    /// The words on the button beside it. Empty while there is nothing to press.
    pub act: String,
    /// This copy can install new versions by itself.
    pub itself: bool,
    /// "Start over" was pressed once.
    pub sure: bool,
}
pub fn auto(memory: &Memory) -> bool { memory.get("update") != false }
pub fn set_auto(memory: &Memory, on: bool) { memory.set("update", if on { serde_json::Value::Null } else { false.into() }); }

/// `Some(true)` is dark, None is like the system.
pub fn mode(memory: &Memory) -> Option<bool> { match memory.get("theme").as_str() { Some("dark") => Some(true), Some("light") => Some(false), _ => None } }
/// Also for the button with the sun and the moon.
pub fn set_mode(memory: &Memory, dark: Option<bool>) { memory.set("theme", dark.map(|d| if d { "dark" } else { "light" })); }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Settings { pub start: bool, pub alerts: bool, /** Id and kind of the user's own 3D models. */ pub models: Vec<(String, String)>, /** Id and name of the device files the user added. */ pub files: Vec<(String, String)>, pub about: About }
impl Settings {
    /// Slow: only on a thread.
    pub fn load(services: &Services) -> Self {
        let models = share::own_models(services).into_iter().map(|(id, m)| (id, m["kind"].as_str().unwrap_or_default().to_string())).collect();
        let files = services.engine().store.own_definitions().into_iter().map(|d| (d.id, d.name)).collect();
        Self { start: startup::on(), alerts: battery::alerts(), models, files, about: About::default() }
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
        for (id, name) in &self.files { out.push(Item::actions(format!("file-{id}"), name, vec![item::action("drop", "Remove this file")]).note("A device file you added.")); }
        let a = &self.about;
        out.push(Item::text("version", "Desktopus", &a.version).note(&a.line));
        let mut buttons = vec![item::action("news", "What's new")];
        if !a.act.is_empty() { buttons.insert(0, item::action("update", &a.act)); }
        out.push(Item::actions("about", "", buttons));
        out.push(if a.itself {
            Item::toggle("auto", "Update by itself", auto(memory)).note("Asks GitHub for a new version at the start and once a day. Nothing about you is sent.")
        } else {
            Item::toggle("auto", "Tell me about new versions", auto(memory)).note("Asks GitHub at the start and once a day. Nothing about you is sent.")
        });
        let over = if a.sure { Item::actions("over", "Really start over?", vec![item::action("yes", "Start over"), item::action("no", "Cancel")]) } else { Item::actions("over", "Start over", vec![item::action("ask", "Start over")]) };
        out.push(Item::fold("help", "Help and files", vec![
            Item::actions("help-ask", "Something does not work?", vec![item::action("report", "Save a report"), item::action("issue", "Ask for help")]).note("The report is a text file with your devices and the last messages of the program, without serial numbers. Nothing is sent. Add it to your question."),
            Item::actions("help-files", "Your settings", vec![item::action("save", "Save to a file"), item::action("folder", "Show the folder")]).note("One file for another computer. \"Open a file\" above takes it in there."),
            Item::actions("help-about", "Free and open source, MIT licence", vec![item::action("licences", "Read the licences")]),
            over.note("Desktopus forgets your choices, as on the first day. Settings inside your devices and their backups stay."),
        ]));
        out
    }
    pub fn event(&mut self, memory: &Memory, id: &str, event: Event) -> Do {
        match (id, event) {
            ("mode", Event::Pick(v)) => { set_mode(memory, match v.as_str() { "dark" => Some(true), "light" => Some(false), _ => None }); Do::Mode }
            ("start", Event::Toggle(on)) => Do::Start(on),
            ("battery", Event::Toggle(on)) => Do::Alerts(on),
            ("device", Event::File(_, content)) => Do::Open(content),
            ("auto", Event::Toggle(on)) => { set_auto(memory, on); Do::Auto(on) }
            ("about" | "help-ask" | "help-files" | "help-about" | "over", Event::Pick(what)) => match what.as_str() {
                "update" => Do::Update, "news" => Do::News, "issue" => Do::Issue, "licences" => Do::Licences, "report" => Do::Report, "folder" => Do::Folder, "save" => Do::Save, "yes" => Do::Reset,
                _ => { self.about.sure = what == "ask"; Do::Nothing }
            },
            (id, Event::Pick(device)) => {
                if let Some(file) = id.strip_prefix("file-") { return Do::Forget(file.into()); }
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
