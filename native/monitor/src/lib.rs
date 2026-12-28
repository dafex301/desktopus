//! The pages of monitors, and the guide to calibrate them. Everything goes through the monitor itself (DDC/CI); the
//! colour tables and profiles of the system stay as they are.
mod guide;
mod page;
mod picture;
mod queue;
#[cfg(test)]
mod tests;
mod view;

use desktopus_core::monitor::{Feature, Info, Monitors, Outcome, SystemScreens, Values};
use desktopus_core::store::Store;
use kit::{Cx, Device, Post, Result, Services, Source};
use page::Got;
use queue::Queue;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// A new input waits for "Keep".
#[derive(Clone)]
struct Waiting { id: u64, key: String, name: String, until: Instant }
#[derive(Default)]
struct Shared {
    last: Option<Vec<Info>>,
    /// A monitor's values when it was first opened.
    before: HashMap<String, Values>,
    waiting: Option<Waiting>,
    pages: BTreeMap<u64, Post>,
    next: u64,
    /// The user's own values while the earlier ones show. They always go back, also when the page closes.
    owed: HashMap<String, Values>,
    queues: HashMap<String, Arc<Queue>>,
    /// HDR was just switched: until then a monitor goes dark and may not answer.
    settling: Option<Instant>,
}
/// What all pages share.
struct All { services: Arc<Services>, monitors: Monitors, shared: Mutex<Shared>, /** How long a new input may wait for a yes and a monitor may need after HDR was switched, and the time between two tries. */ keep: Duration, again: Duration }

impl All {
    fn lock(&self) -> MutexGuard<'_, Shared> { self.shared.lock().unwrap_or_else(|e| e.into_inner()) }
    /// Each monitor has its own, so a slow one does not hold up the others.
    fn queue(&self, key: &str) -> Arc<Queue> { self.lock().queues.entry(key.into()).or_default().clone() }
    fn info(&self, key: &str) -> Option<Info> { self.lock().last.iter().flatten().find(|i| i.key == key).cloned() }
    fn in_use(&self) -> Vec<Info> { self.lock().last.iter().flatten().filter(|i| i.in_use).cloned().collect() }
    fn list(&self) -> Result<Vec<Info>> {
        // The list changes while a monitor moves to another input. Keep the last one until that is settled.
        { let s = self.lock(); if s.waiting.is_some() && let Some(l) = &s.last { return Ok(l.clone()); } }
        let list = self.monitors.list()?;
        self.learned(list.clone());
        Ok(list)
    }
    /// Keeps the new list. Someone may have switched HDR elsewhere, for example in Windows.
    fn learned(&self, list: Vec<Info>) {
        let mut s = self.lock();
        let switched = s.last.iter().flatten().any(|old| list.iter().any(|i| i.key == old.key && i.hdr != old.hdr));
        if switched { s.settling = Some(Instant::now() + self.keep); }
        s.last = Some(list);
    }
    /// The list is known here before any page asks again, so that no page takes the dark screen for a fault.
    fn turn_hdr(&self, key: &str, on: bool) -> Result<()> { self.learned(self.monitors.set_hdr(key, on)?); Ok(()) }
    fn settling(&self) -> bool { self.lock().settling.is_some_and(|t| Instant::now() < t) }
    /// `share`: the same brightness in percent on all monitors. Also gives the names of those that did not take it.
    fn set(&self, key: &str, feature: Feature, value: u16, share: Option<u8>) -> Result<(Outcome, Vec<String>)> {
        let Some(share) = share else { return Ok((self.monitors.set(key, feature, value)?, vec![])) };
        let (mut mine, mut stuck) = (Err("This monitor is no longer connected.".to_string()), vec![]);
        for r in self.monitors.brightness_everywhere(share)? {
            if r.key == key { mine = r.outcome.ok_or_else(|| r.problem.unwrap_or_default()); }
            else if r.outcome.is_some_and(|o| o.blocked) { stuck.extend(self.info(&r.key).map(|i| i.name)); }
        }
        Ok((mine?, stuck))
    }
    /// Ends a comparison whose page is gone.
    fn give_back(self: &Arc<Self>, key: &str) {
        let (all, key) = (self.clone(), key.to_string());
        self.queue(&key.clone()).run(move || {
            let Some(values) = all.lock().owed.remove(&key) else { return };
            if let Err(e) = all.monitors.apply(&key, &values) && let Some(p) = all.lock().pages.values().next() { p.send(Got::Word(e)); }
        });
    }
    /// Switches the input and starts the clock here, not in the page: the window may be on the very screen that went black.
    fn switch_input(self: &Arc<Self>, key: &str, value: u16, name: String) -> Result<()> {
        let id = self.monitors.switch_input(key, value)?;
        self.lock().waiting = Some(Waiting { id, key: key.into(), name, until: Instant::now() + self.keep });
        let all = self.clone();
        std::thread::spawn(move || {
            std::thread::sleep(all.keep);
            // The monitor can need a moment before it listens again.
            for _ in 0..15 {
                match all.monitors.undo_input(id) {
                    Ok(false) => return,
                    Ok(true) => return all.input_over("Nobody confirmed the new input, so Desktopus switched back."),
                    Err(_) => std::thread::sleep(all.again),
                }
            }
            all.monitors.give_up_input(id);
            all.input_over("Desktopus could not switch back, because the monitor no longer listens to this computer. Choose the input with the buttons on the monitor.");
        });
        Ok(())
    }
    fn input_over(&self, words: &str) {
        let mut s = self.lock();
        s.waiting = None;
        // Every page reads again, one of them says why.
        for (n, p) in s.pages.values().enumerate() { p.send(Got::InputOver((n == 0).then(|| words.to_string()))); }
    }
}

struct Pages(Arc<All>);
impl Source for Pages {
    fn list(&self) -> Result<Vec<Device>> {
        Ok(self.0.list()?.into_iter().map(|m| Device {
            id: format!("monitor:{}", m.key), kind: "monitor".into(), connection: about(&m), connected: true, model3d: kit::names::model_of("monitor", &m.name).map(Into::into), data: Value::Null,
            words: Some(if !m.maker.is_empty() { m.maker.clone() } else if m.built_in { String::new() } else { m.name.clone() }).filter(|w| !w.is_empty()), name: m.name, maker: m.maker, ..Default::default()
        }).collect())
    }
    fn open(&self, device: &Device, cx: &mut Cx) -> Box<dyn kit::page::Page> {
        match self.0.info(device.id.trim_start_matches("monitor:")) { Some(info) => Box::new(page::Monitor::new(self.0.clone(), info, cx)), None => Box::new(kit::page::Away) }
    }
    /// Ends a comparison, waits for the last writes, and goes back from an input nobody confirmed: quitting ends its clock.
    fn settle(&self) {
        let owed: Vec<String> = self.0.lock().owed.keys().cloned().collect();
        for key in owed { self.0.give_back(&key); }
        let queues: Vec<_> = self.0.lock().queues.values().cloned().collect();
        for q in queues { q.idle(); }
        if let Some(id) = self.0.monitors.waiting_input() && self.0.monitors.undo_input(id).is_ok() { self.0.lock().waiting = None; }
    }
}

fn about(m: &Info) -> String {
    if !m.in_use { return "Not in use".into(); }
    let all: Vec<&str> = [m.connection.as_str(), if m.hdr { "HDR on" } else { "" }].into_iter().filter(|s| !s.is_empty()).collect();
    if all.is_empty() { "Built in".into() } else { all.join(", ") }
}

fn with(services: &Arc<Services>, monitors: Monitors, keep: Duration, again: Duration) -> Arc<All> {
    Arc::new(All { services: services.clone(), monitors, shared: Default::default(), keep, again })
}
pub fn source(services: &Arc<Services>) -> Arc<dyn Source> {
    Arc::new(Pages(with(services, Monitors::new(Box::new(SystemScreens), &Store::system()), Duration::from_secs(15), Duration::from_secs(2))))
}
