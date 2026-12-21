// SPDX-License-Identifier: GPL-3.0-only

//! The timed and queued parts of the Home card list and Configure Module's list, without Qt:
//! `ModuleListModel`'s single-shot timers (`_reload_timer` 200 ms, `_refresh_timer` 50 ms: a
//! new start restarts them, as `QTimer.start` does), its 50 ms output poll, the input events
//! kept per device and applied once per event-loop turn (`_joy_pending`), and the program
//! notices that reach a model while its rules hold it (delivered as soon as they let go).
//! The models (`module_model.rs`) make the timers on the program clock and queue each firing
//! to the model's Qt thread; a model that is gone takes nothing.

use std::time::Duration;

/// `_reload_timer`'s interval.
pub const RELOAD_DELAY: Duration = Duration::from_millis(200);
/// `_refresh_timer`'s interval.
pub const REFRESH_DELAY: Duration = Duration::from_millis(50);
/// `_dest_timer`'s interval.
pub const DEST_POLL: Duration = Duration::from_millis(50);

/// A single-shot timer that a new start restarts: each start is numbered and only the
/// latest one fires.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Restart {
    latest: u64,
    fired: bool,
}

impl Restart {
    /// `timer.start()`: the number the firing must carry.
    pub fn start(&mut self) -> u64 {
        self.latest += 1;
        self.fired = false;
        self.latest
    }

    /// The firing numbered `n` runs (true once, for the latest start only).
    pub fn fire(&mut self, n: u64) -> bool {
        if n != self.latest || self.fired {
            return false;
        }
        self.fired = true;
        true
    }

    /// `timer.isActive()`.
    pub fn active(&self) -> bool {
        self.latest > 0 && !self.fired
    }
}

/// The newest item per key, applied once per event-loop turn (`_joy_pending` and its 0 ms
/// timer): a key keeps its first place, its item is replaced.
#[derive(Debug)]
pub struct Pending<T> {
    items: Vec<(String, T)>,
    queued: bool,
}

impl<T> Default for Pending<T> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            queued: false,
        }
    }
}

impl<T> Pending<T> {
    /// Keeps `item` for `key`; true when a drain must be queued (none is waiting).
    pub fn push(&mut self, key: &str, item: T) -> bool {
        match self.items.iter_mut().find(|(k, _)| k == key) {
            Some(entry) => entry.1 = item,
            None => self.items.push((key.to_string(), item)),
        }
        if self.queued {
            return false;
        }
        self.queued = true;
        true
    }

    /// `_drain_joy`: every kept item, in key order of arrival.
    pub fn drain(&mut self) -> Vec<T> {
        self.queued = false;
        std::mem::take(&mut self.items)
            .into_iter()
            .map(|(_, item)| item)
            .collect()
    }
}

/// Program notices for a model whose rules are running (a backend call reached the program, and
/// the program told every model something): kept and delivered when the rules let go, in order.
#[derive(Debug)]
pub struct Gate<T> {
    held: u32,
    waiting: Vec<T>,
}

impl<T> Default for Gate<T> {
    fn default() -> Self {
        Self {
            held: 0,
            waiting: Vec::new(),
        }
    }
}

impl<T> Gate<T> {
    pub fn hold(&mut self) {
        self.held += 1;
    }

    /// Lets go; the notices that waited, once the outermost hold lets go.
    pub fn release(&mut self) -> Vec<T> {
        self.held = self.held.saturating_sub(1);
        if self.held > 0 {
            return Vec::new();
        }
        std::mem::take(&mut self.waiting)
    }

    /// A notice: `Some` to deliver now, `None` when it waits for the release.
    pub fn arrive(&mut self, notice: T) -> Option<T> {
        if self.held > 0 {
            self.waiting.push(notice);
            return None;
        }
        Some(notice)
    }
}

/// A step of a slot after its rules: one of the effects they recorded, or a notice that came
/// during them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step<E, N> {
    Effect(E),
    Notice(N),
}

/// Record and replay: a notice that came while the rules ran was recorded with the number of
/// effects recorded before it, so it is handled at that point among them, where the nested handler
/// ran (in the middle of the slot).
pub fn interleave<E, N>(effects: Vec<E>, waiting: Vec<(usize, N)>) -> Vec<Step<E, N>> {
    let mut out = Vec::with_capacity(effects.len() + waiting.len());
    let mut waiting = waiting.into_iter().peekable();
    for (at, effect) in effects.into_iter().enumerate() {
        while let Some((_, note)) = waiting.next_if(|(pos, _)| *pos <= at) {
            out.push(Step::Notice(note));
        }
        out.push(Step::Effect(effect));
    }
    out.extend(waiting.map(|(_, note)| Step::Notice(note)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use gremlin_core::clock::{Clock, VirtualClock};
    use std::sync::{Arc, Mutex};

    /// A model's queue as the tests see it: the closures a timer thread queued, run when the
    /// "event loop" turns; nothing runs once the model is gone.
    type Job = Box<dyn FnOnce(&mut Model) + Send>;

    #[derive(Default)]
    struct Loop {
        queued: Vec<Job>,
        gone: bool,
    }

    #[derive(Default)]
    struct Model {
        reload: Restart,
        refresh: Restart,
        log: Vec<String>,
        dragging: bool,
        polls: u32,
        reload_pending_at_save: Option<bool>,
    }

    fn turn(lp: &Arc<Mutex<Loop>>, model: &mut Model) {
        let jobs: Vec<_> = std::mem::take(&mut lp.lock().unwrap().queued);
        for job in jobs {
            job(model);
        }
    }

    fn schedule_reload(clock: &VirtualClock, lp: &Arc<Mutex<Loop>>, model: &mut Model) {
        let n = model.reload.start();
        let lp = Arc::clone(lp);
        clock.call_after(
            "Home reload",
            RELOAD_DELAY,
            Box::new(move || {
                let mut q = lp.lock().unwrap();
                if q.gone {
                    return;
                }
                q.queued.push(Box::new(move |m: &mut Model| {
                    if m.reload.fire(n) {
                        m.log
                            .push(format!("reload dragging={}", m.dragging).to_string());
                    }
                }));
            }),
        );
    }

    #[test]
    fn a_reload_timer_firing_during_a_drag_waits_for_the_drag_slot() {
        let clock = VirtualClock::starting_now();
        let lp = Arc::new(Mutex::new(Loop::default()));
        let mut model = Model::default();
        schedule_reload(&clock, &lp, &mut model);
        // The drop slot runs on the Qt thread while the timer fires on its own thread: the
        // firing is queued, so it can't land inside the slot.
        model.dragging = true;
        clock.step(RELOAD_DELAY);
        assert_eq!(model.log, Vec::<String>::new());
        model.log.push("drop".into());
        model.dragging = false;
        turn(&lp, &mut model);
        assert_eq!(model.log, vec!["drop", "reload dragging=false"]);
    }

    #[test]
    fn a_restarted_reload_fires_once_for_the_latest_start() {
        let clock = VirtualClock::starting_now();
        let lp = Arc::new(Mutex::new(Loop::default()));
        let mut model = Model::default();
        schedule_reload(&clock, &lp, &mut model);
        clock.step(Duration::from_millis(150));
        schedule_reload(&clock, &lp, &mut model);
        clock.step(Duration::from_millis(60));
        turn(&lp, &mut model);
        assert!(model.log.is_empty(), "the first start was restarted");
        clock.step(Duration::from_millis(150));
        turn(&lp, &mut model);
        assert_eq!(model.log, vec!["reload dragging=false"]);
        assert!(!model.reload.active());
    }

    #[test]
    fn a_dest_poll_after_the_window_closed_does_nothing() {
        let clock = VirtualClock::starting_now();
        let lp = Arc::new(Mutex::new(Loop::default()));
        let mut model = Model::default();
        let q = Arc::clone(&lp);
        let handle = clock.call_every(
            "Home output poll",
            DEST_POLL,
            Arc::new(move || {
                let mut q = q.lock().unwrap();
                if q.gone {
                    return;
                }
                q.queued.push(Box::new(|m: &mut Model| m.polls += 1));
            }),
        );
        clock.step(DEST_POLL);
        turn(&lp, &mut model);
        assert_eq!(model.polls, 1);
        // A poll queued, then the window closes before the loop turns: the model drops its
        // timer and its queue refuses the job.
        clock.step(DEST_POLL);
        {
            let mut q = lp.lock().unwrap();
            q.gone = true;
            q.queued.clear();
        }
        handle.cancel();
        clock.step(DEST_POLL * 4);
        turn(&lp, &mut model);
        assert_eq!(model.polls, 1);
        assert!(!handle.is_alive());
    }

    #[test]
    fn a_save_while_a_reload_is_pending_keeps_the_reload() {
        let clock = VirtualClock::starting_now();
        let lp = Arc::new(Mutex::new(Loop::default()));
        let mut model = Model::default();
        schedule_reload(&clock, &lp, &mut model);
        clock.step(Duration::from_millis(100));
        // Save emits configChanged: the refresh timer starts, the reload stays pending.
        model.reload_pending_at_save = Some(model.reload.active());
        let n = model.refresh.start();
        let lp2 = Arc::clone(&lp);
        clock.call_after(
            "Home refresh",
            REFRESH_DELAY,
            Box::new(move || {
                lp2.lock()
                    .unwrap()
                    .queued
                    .push(Box::new(move |m: &mut Model| {
                        if m.refresh.fire(n) {
                            m.log.push("refresh".into());
                        }
                    }));
            }),
        );
        clock.step(REFRESH_DELAY);
        turn(&lp, &mut model);
        clock.step(Duration::from_millis(50));
        turn(&lp, &mut model);
        assert_eq!(model.reload_pending_at_save, Some(true));
        assert_eq!(model.log, vec!["refresh", "reload dragging=false"]);
    }

    #[test]
    fn pending_inputs_keep_the_newest_per_device_in_arrival_order() {
        let mut p: Pending<i32> = Pending::default();
        assert!(p.push("b", 1));
        assert!(!p.push("a", 2));
        assert!(!p.push("b", 3));
        assert_eq!(p.drain(), vec![3, 2]);
        assert!(p.push("a", 4), "a new turn queues a new drain");
    }

    #[test]
    fn a_notice_is_replayed_where_it_came_among_the_effects() {
        let steps = interleave(
            vec!["a", "b", "c"],
            vec![(0, "first"), (2, "after b"), (2, "also"), (3, "last")],
        );
        assert_eq!(
            steps,
            vec![
                Step::Notice("first"),
                Step::Effect("a"),
                Step::Effect("b"),
                Step::Notice("after b"),
                Step::Notice("also"),
                Step::Effect("c"),
                Step::Notice("last"),
            ]
        );
        assert_eq!(
            interleave::<&str, &str>(vec![], vec![(0, "n")]),
            vec![Step::Notice("n")]
        );
    }

    #[test]
    fn notices_wait_for_the_rules_to_let_go() {
        let mut g: Gate<&str> = Gate::default();
        assert_eq!(g.arrive("now"), Some("now"));
        g.hold();
        g.hold();
        assert_eq!(g.arrive("config"), None);
        assert_eq!(g.release(), Vec::<&str>::new());
        assert_eq!(g.arrive("names"), None);
        assert_eq!(g.release(), vec!["config", "names"]);
    }
}
