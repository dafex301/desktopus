//! Writes to slow devices: one after the other, and only the newest value of each setting.
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// Runs on a thread. Afterwards it can ask whether no newer value of the same setting waits: if one does, its answer is
/// no longer what the user sees.
type Job = Box<dyn FnOnce(&dyn Fn() -> bool) + Send>;
#[derive(Default)]
struct Line { waiting: Vec<(String, Job)>, running: bool }

/// `first` is how long a value may still change before it is sent, `gap` the least time between two writes.
#[derive(Clone)]
pub struct Latest { first: Duration, gap: Duration, line: Arc<(Mutex<Line>, Condvar)> }
impl Default for Latest { fn default() -> Self { Self::new(80, 100) } }
impl Latest {
    pub fn new(first: u64, gap: u64) -> Self { Self { first: Duration::from_millis(first), gap: Duration::from_millis(gap), line: Arc::default() } }
    /// Replaces what waits under the same id.
    pub fn put(&self, id: impl Into<String>, job: impl FnOnce(&dyn Fn() -> bool) + Send + 'static) {
        let id = id.into();
        let mut line = self.line.0.lock().unwrap();
        // To the end, so a slider that keeps moving never holds up the others.
        line.waiting.retain(|w| w.0 != id);
        line.waiting.push((id, Box::new(job)));
        if std::mem::replace(&mut line.running, true) { return; }
        let me = self.clone();
        std::thread::spawn(move || {
            std::thread::sleep(me.first);
            loop {
                let start = Instant::now();
                let (id, job) = {
                    let mut line = me.line.0.lock().unwrap();
                    if line.waiting.is_empty() { line.running = false; me.line.1.notify_all(); return; }
                    line.waiting.remove(0)
                };
                // A job that panics must not stop the ones after it.
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job(&|| !me.has(&id))));
                if !me.line.0.lock().unwrap().waiting.is_empty() { std::thread::sleep(me.gap.saturating_sub(start.elapsed())); }
            }
        });
    }
    pub fn has(&self, id: &str) -> bool { self.line.0.lock().unwrap().waiting.iter().any(|w| w.0 == id) }
    /// Forgets what waits under ids that start with `prefix`.
    pub fn clear(&self, prefix: &str) { self.line.0.lock().unwrap().waiting.retain(|w| !w.0.starts_with(prefix)); }
    pub fn busy(&self) -> bool { self.line.0.lock().unwrap().running }
    /// Returns when nothing is being sent and nothing waits. Never call it on the window's thread.
    pub fn idle(&self) { drop(self.line.1.wait_while(self.line.0.lock().unwrap(), |l| l.running).unwrap()); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_newest_value_is_sent_one_after_the_other() {
        let (q, log) = (Latest::new(300, 5), Arc::new(Mutex::new(vec![])));
        // The first job stays under way until it is told to go on, however slow the computer is.
        let ((started, on_its_way), (go, wait)) = (std::sync::mpsc::channel(), std::sync::mpsc::channel::<()>());
        let wait = Arc::new(Mutex::new(Some((started, wait))));
        let put = |id: &'static str, v: i32| {
            let (log, wait) = (log.clone(), wait.clone());
            q.put(id, move |newest| {
                let first = wait.lock().unwrap().take();
                if let Some((started, wait)) = first { started.send(()).unwrap(); wait.recv().unwrap(); }
                log.lock().unwrap().push((id, v, newest()));
            });
        };
        for v in 0..5 { put("a", v); }
        put("b", 1);
        on_its_way.recv().unwrap();
        put("a", 9);
        put("c:x", 1);
        q.clear("c:");
        assert!(q.busy() && q.has("b") && !q.has("c:x"));
        go.send(()).unwrap();
        q.idle();
        assert_eq!((&log.lock().unwrap()[..], q.busy()), (&[("a", 4, false), ("b", 1, true), ("a", 9, true)][..], false));
    }
}
