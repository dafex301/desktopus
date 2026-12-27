//! Jobs for one monitor, one after the other. Of the writes to one setting only the newest waits, and at most ten a second go out.
use desktopus_core::monitor::Feature;
use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// How long a value may still change before it is sent, and the least time between two writes.
const FIRST: Duration = Duration::from_millis(80);
const GAP: Duration = Duration::from_millis(100);

/// The page, and the setting it writes. None: it reads all.
pub type Id = (u64, Option<Feature>);
struct Waiting { id: Option<Id>, ready: Instant, job: Box<dyn FnOnce() + Send> }
#[derive(Default)]
struct Inner { all: VecDeque<Waiting>, running: bool, last: Option<Instant> }
#[derive(Default)]
pub struct Queue(Mutex<Inner>, Condvar);

impl Queue {
    fn lock(&self) -> MutexGuard<'_, Inner> { self.0.lock().unwrap() }
    /// Takes the place of what waits under the same id.
    pub fn put(self: &Arc<Self>, id: Id, job: impl FnOnce() + Send + 'static) {
        let mut q = self.lock();
        let old = q.all.iter().position(|w| w.id == Some(id)).and_then(|at| q.all.remove(at));
        // A slider that keeps moving is still sent in time, and goes to the end so that it never holds up the others.
        let ready = old.map_or_else(|| Instant::now() + if q.running { Duration::ZERO } else { FIRST }, |w| w.ready);
        self.add(q, Waiting { id: Some(id), ready, job: Box::new(job) });
    }
    /// As soon as everything before it is done.
    pub fn run(self: &Arc<Self>, job: impl FnOnce() + Send + 'static) {
        self.add(self.lock(), Waiting { id: None, ready: Instant::now(), job: Box::new(job) });
    }
    fn add(self: &Arc<Self>, mut q: MutexGuard<'_, Inner>, w: Waiting) {
        q.all.push_back(w);
        self.1.notify_all();
        if !q.running {
            q.running = true;
            let me = self.clone();
            std::thread::spawn(move || me.work());
        }
    }
    /// Forgets the writes of a page that did not start yet.
    pub fn clear(&self, page: u64) { self.lock().all.retain(|w| w.id.is_none_or(|id| id.0 != page)); }
    /// Waits until nothing runs and nothing waits.
    pub fn idle(&self) { let _q = self.1.wait_while(self.lock(), |q| q.running).unwrap(); }

    fn work(&self) {
        let mut q = self.lock();
        while let Some(w) = q.all.front() {
            let gentle = w.id.is_some();
            let due = if gentle { q.last.map_or(w.ready, |l| w.ready.max(l + GAP)) } else { w.ready };
            let wait = due.saturating_duration_since(Instant::now());
            if !wait.is_zero() { q = self.1.wait_timeout(q, wait).unwrap().0; continue; }
            let w = q.all.pop_front().unwrap();
            if gentle { q.last = Some(Instant::now()); }
            drop(q);
            let _ = catch_unwind(AssertUnwindSafe(w.job));
            q = self.lock();
        }
        q.running = false;
        self.1.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Feature::*;
    use std::sync::mpsc::channel;
    #[test]
    fn only_the_newest_value_is_sent_one_write_at_a_time() {
        let (tx, rx) = channel();
        let q = Arc::new(Queue::default());
        let put = |f, v: i32, slow: u64| { let tx = tx.clone(); q.put((1, Some(f)), move || { std::thread::sleep(Duration::from_millis(slow)); tx.send((v, Instant::now())).unwrap(); }); };
        for v in 0..40 { put(Brightness, v, 0); }
        put(Contrast, 100, 0);
        q.idle();
        let got: Vec<_> = rx.try_iter().collect();
        assert_eq!(got.iter().map(|g| g.0).collect::<Vec<_>>(), [39, 100]);
        assert!(got[1].1 - got[0].1 >= Duration::from_millis(95));
        // A slider that never rests is still sent.
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(450) { put(Brightness, 1, 0); std::thread::sleep(Duration::from_millis(5)); }
        assert!((2..=5).contains(&rx.try_iter().count()));
        q.idle();
    }
    #[test]
    fn a_failure_does_not_hold_up_the_rest_and_the_queue_starts_again_later() {
        let (tx, rx) = channel();
        let q = Arc::new(Queue::default());
        q.run(|| panic!("a broken job"));
        for v in 0..2 { let tx = tx.clone(); q.run(move || tx.send(v).unwrap()); q.idle(); }
        q.put((1, None), move || tx.send(9).unwrap());
        q.clear(2);
        q.put((2, None), || panic!("cleared before it ran"));
        q.clear(2);
        q.idle();
        assert_eq!(rx.try_iter().collect::<Vec<_>>(), [0, 1, 9]);
    }
}
