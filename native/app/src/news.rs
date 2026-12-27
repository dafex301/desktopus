//! New versions: looking for one, fetching it and changing to it without being in the way.
use crate::app::{App, Msg, Over, post};
use crate::home::shadow_sheet;
use iced::widget::{column, row, text};
use iced::{Element, Fill, Task};
use kit::{Result, SEMI, iced};
use std::time::{Duration, Instant, SystemTime};
use update::{How, News, Ready};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const DAY: Duration = Duration::from_secs(24 * 3600);

#[derive(Clone, Debug, Default)]
pub enum Find {
    #[default] Unknown,
    Looking, Newest,
    /// There is one, but this copy cannot install it by itself.
    Out(News),
    Loading(String, u32), Ready(Ready), Failed(String),
}
#[derive(Clone, Debug)]
pub enum NewsMsg {
    /// Every few minutes.
    Tick,
    /// The user wants to know now.
    Look,
    Found(Result<Option<News>>, bool), Part(String, u32), Got(Result<Ready>, bool),
    /// Restart into the new version, or open its page.
    Use,
}
#[derive(Default)]
pub struct Updates { pub find: Find, /** When GitHub was asked last. */ asked: Option<SystemTime>, /** Since when no window is open. */ alone: Option<Instant>, /** What is installed once everything is closed, and whether it comes back without a window. */ pub leaving: Option<(Ready, bool)>, /** Everything is forgotten once all is closed, and it starts again. */ pub over: bool }

/// Once at the start. Later than everything the user waits for.
pub fn watch() {
    // Somebody who builds it themself does not want it replaced.
    if cfg!(debug_assertions) { return; }
    std::thread::spawn(|| { std::thread::sleep(Duration::from_secs(15)); loop { post(Msg::News(NewsMsg::Tick)); std::thread::sleep(Duration::from_secs(300)); } });
}
/// Before any window: changes to a version that was fetched last time. True when this program must end now.
pub fn at_start(hidden: bool) -> bool {
    update::settle(VERSION);
    !cfg!(debug_assertions) && desk::settings::auto(&kit::store::Memory::system()) && update::ready(VERSION).is_some_and(|r| match update::install(&r, hidden) { Ok(()) => true, Err(e) => { desk::log::note(format!("The new version was not installed: {e}")); false } })
}

impl App {
    fn seek(&mut self, asked: bool) -> Task<Msg> {
        self.news.asked = Some(SystemTime::now());
        if !matches!(self.news.find, Find::Ready(_)) { self.news.find = Find::Looking; }
        std::thread::spawn(move || post(Msg::News(NewsMsg::Found(update::check(VERSION), asked))));
        Task::none()
    }
    pub fn news_msg(&mut self, m: NewsMsg) -> Task<Msg> {
        let then = match m {
            NewsMsg::Tick => {
                let auto = desk::settings::auto(&self.services.memory);
                if self.main.is_some() || self.panel.win.is_some() { self.news.alone = None; } else { self.news.alone.get_or_insert_with(Instant::now); }
                // Nobody has looked at it for a while: it comes back in the tray as if nothing had happened.
                if auto && matches!(self.news.find, Find::Ready(_)) && self.news.alone.is_some_and(|t| t.elapsed() > Duration::from_secs(600)) { return self.news_msg(NewsMsg::Use); }
                // By the clock on the wall, which goes on while the computer sleeps.
                let due = self.news.asked.is_none_or(|t| t.elapsed().map_or(true, |d| d > DAY));
                if auto && due && !matches!(self.news.find, Find::Loading(..)) { self.seek(false) } else { Task::none() }
            }
            NewsMsg::Look => if matches!(self.news.find, Find::Looking | Find::Loading(..)) { Task::none() } else { self.seek(true) },
            // Something that is ready stays ready.
            NewsMsg::Found(Ok(None), _) if matches!(self.news.find, Find::Ready(_)) => Task::none(),
            NewsMsg::Found(Ok(None), _) => { self.news.find = Find::Newest; Task::none() }
            NewsMsg::Found(Ok(Some(n)), asked) => {
                let known = matches!(&self.news.find, Find::Ready(r) if r.version == n.version);
                // One that did not take is only tried again when the user asks.
                if known { return Task::none(); }
                if update::how() == How::Page || !asked && update::failed(VERSION).is_some_and(|v| v == n.version) { self.news.find = Find::Out(n); } else {
                    self.news.find = Find::Loading(n.version.clone(), 0);
                    std::thread::spawn(move || {
                        let (version, last) = (n.version.clone(), std::cell::Cell::new(0));
                        let got = update::fetch(&n, |part| { let p = (part * 100.0) as u32; if p >= last.get() + 5 { last.set(p); post(Msg::News(NewsMsg::Part(version.clone(), p))); } });
                        post(Msg::News(NewsMsg::Got(got, asked)));
                    });
                }
                Task::none()
            }
            // Without internet there is nothing to say, unless the user has asked.
            NewsMsg::Found(Err(e), asked) | NewsMsg::Got(Err(e), asked) => {
                desk::log::note(format!("Looking for a new version: {e}"));
                if !matches!(self.news.find, Find::Ready(_)) { self.news.find = if asked { Find::Failed(e) } else { Find::Unknown }; }
                Task::none()
            }
            NewsMsg::Part(v, p) => { if matches!(self.news.find, Find::Loading(..)) { self.news.find = Find::Loading(v, p); } Task::none() }
            NewsMsg::Got(Ok(r), _) => { desk::log::note(format!("Version {} is ready", r.version)); self.news.find = Find::Ready(r); Task::none() }
            NewsMsg::Use => match self.news.find.clone() {
                Find::Ready(r) => { self.news.leaving = Some((r, self.main.is_none())); self.update(Msg::Quit) }
                Find::Out(n) => match desk::visit(&n.page) { Ok(()) => Task::none(), Err(e) => self.say(e) },
                _ => Task::none(),
            },
        };
        self.about();
        then
    }
    /// What the settings say about it.
    pub fn about(&mut self) {
        let a = &mut self.settings.about;
        a.version = VERSION.into();
        a.itself = update::how() != How::Page;
        let (line, act) = match &self.news.find {
            Find::Unknown => (String::new(), "Check for updates"),
            Find::Looking => ("Looking for a new version…".into(), ""),
            Find::Newest => ("This is the newest version.".into(), "Check again"),
            Find::Out(n) => (format!("Version {} is out.", n.version), "Open its page"),
            Find::Loading(v, 0) => (format!("Fetching version {v}…"), ""),
            Find::Loading(v, p) => (format!("Fetching version {v}, {p}%"), ""),
            Find::Ready(r) => (format!("Version {} is ready.", r.version), "Restart to update"),
            Find::Failed(e) => (e.clone(), "Try again"),
        };
        (a.line, a.act) = (line, act.into());
    }
    /// The button in the settings.
    pub fn news_button(&mut self) -> Task<Msg> { let m = if matches!(self.news.find, Find::Ready(_) | Find::Out(_)) { NewsMsg::Use } else { NewsMsg::Look }; self.news_msg(m) }
    /// A quiet button beside the title while there is something to do.
    pub fn view_news(&self) -> Option<Element<'_, Msg>> {
        let words = match &self.news.find { Find::Ready(r) => format!("Update to {}", r.version), Find::Out(n) => format!("Version {} is out", n.version), _ => return None };
        let t = self.base();
        Some(iced::widget::button(text(words).size(15).font(SEMI).color(t.page)).padding([10, 18]).on_press(Msg::News(NewsMsg::Use)).style(move |_: &iced::Theme, _| iced::widget::button::Style { background: Some(t.text.into()), text_color: t.page, border: iced::Border { radius: 20.0.into(), ..Default::default() }, ..Default::default() }).into())
    }
    /// Everything is closed. Says why it goes on, if it does.
    pub fn last_step(&mut self) -> Result<()> {
        if let Some((r, hidden)) = self.news.leaving.take() { return update::install(&r, hidden); }
        if std::mem::take(&mut self.news.over) {
            desk::moving::reset(&self.services)?;
            // It waits for this one to end, as after an update.
            let again = std::env::current_exe().and_then(|p| std::process::Command::new(p).arg("--after-update").spawn());
            if let Err(e) = again { desk::log::note(format!("It did not start again: {e}")); }
        }
        Ok(())
    }
    /// After an update, the first window tells once what has changed.
    pub fn greet(&mut self) {
        let seen = self.services.memory.get("seen");
        if seen == VERSION { return; }
        self.services.memory.set("seen", VERSION);
        if !seen.is_null() && !notes().is_empty() { self.over = Some(Over::News); }
    }
    pub fn view_changes(&self) -> Element<'_, Msg> {
        let t = self.base();
        let mut all = column![].spacing(12);
        for line in notes() {
            all = all.push(if let Some(h) = line.strip_prefix('#') { Element::from(text(h.trim_start_matches('#').trim().to_string()).size(17).font(SEMI).color(t.text)) }
                else if let Some(b) = line.strip_prefix("- ") { row![text("•").size(16).color(t.muted), text(b.to_string()).size(16).color(t.text).width(Fill)].spacing(10).into() }
                else { text(line).size(16).color(t.text).into() });
        }
        shadow_sheet(self, format!("New in {VERSION}"), all.into())
    }
}
/// The part of CHANGELOG.md about this version, one paragraph or point per line.
fn notes() -> Vec<String> { section(include_str!("../../../CHANGELOG.md"), VERSION) }
fn section(all: &str, version: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let (mut inside, mut open) = (false, false);
    for line in all.lines() {
        if let Some(h) = line.strip_prefix("## ") { if inside { break; } inside = h.trim_start_matches('[').strip_prefix(version).is_some_and(|r| !r.starts_with(|c: char| c.is_ascii_digit() || c == '.')); continue; }
        if !inside { continue; }
        let words = line.trim().replace("**", "").replace('`', "");
        if words.is_empty() { open = false; continue; }
        // Lines of one paragraph belong together.
        if open && !words.starts_with(['-', '#']) { let last = out.last_mut().unwrap(); last.push(' '); last.push_str(&words); } else { out.push(words); }
        open = !line.starts_with('#');
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_notes_of_one_version_are_found() {
        let all = "# Changes\n\n## Unreleased\n\n- no\n\n## 0.1.1 - 2026-12-28\n\n### New\n\n- **One** thing\n  in two lines\n- `two`\n\n## 0.1.10\n\n- other\n";
        assert_eq!(super::section(all, "0.1.1"), ["### New", "- One thing in two lines", "- two"]);
        assert_eq!(super::section(all, "0.1.10"), ["- other"]);
        assert!(super::section(all, "0.1").is_empty());
    }
}
