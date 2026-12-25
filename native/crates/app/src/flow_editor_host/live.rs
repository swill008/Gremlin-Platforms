// SPDX-License-Identifier: GPL-3.0-only

//! The live layer's Run observer (06 S202, S203; 16 S107-S114): one is added while a Binding
//! Flow Editor window is open and removed when it closes, so with no window open a press costs
//! nothing extra. It wants a reason record for every event, at Trace's axis rate for an axis
//! (the wiring holds the rest back and sends the last value when the window ends), and hands
//! each record to the window's sink, which queues it onto the window's thread and never waits.
//! A Pause or Resume made with no press sends no record, so the engine tells the open windows
//! itself ([`run_state_changed`], 16 S75).

use std::sync::{Arc, Mutex};

use gremlin_core::sync::lock;
use gremlin_core::trace;
use gremlin_core::wiring::path_record::PathRecord;
use gremlin_core::wiring::{ObserverId, Observers, RunObserver};
use gremlin_ui::backends::flow_editor::{LiveNews, LiveSink};

/// The editor's observer.
pub(crate) struct LiveObserver {
    sink: LiveSink,
}

impl RunObserver for LiveObserver {
    fn path(&self, record: &PathRecord) {
        (self.sink)(LiveNews::Path(record.clone()));
    }

    fn run_stopped(&self) {
        (self.sink)(LiveNews::Stopped);
    }

    fn wants_path(&self) -> bool {
        true
    }

    /// 06 S203: Trace's axis rate (01 S148).
    fn axis_rate(&self) -> Option<f64> {
        Some(trace::global().axis_rate())
    }
}

/// The open windows' sinks, for the news no Run observer hears: a Pause or Resume made with no
/// press (16 S75).
pub(crate) struct Sinks {
    list: Mutex<Vec<(ObserverId, LiveSink)>>,
}

impl Sinks {
    pub(crate) const fn new() -> Self {
        Self {
            list: Mutex::new(Vec::new()),
        }
    }

    /// Hands `RunState` to every open window's sink (each queues it, never waits).
    fn run_state_changed(&self) {
        let sinks: Vec<LiveSink> = lock(&self.list)
            .iter()
            .map(|(_, sink)| Arc::clone(sink))
            .collect();
        for sink in sinks {
            sink(LiveNews::RunState);
        }
    }
}

/// The program's windows' sinks (the ones the Run's own observers are added for).
static PROGRAM_SINKS: Sinks = Sinks::new();

/// The program's [`Sinks`], for the program's [`Watches`].
pub(crate) fn program_sinks() -> &'static Sinks {
    &PROGRAM_SINKS
}

/// The engine: the Run was paused or resumed (`Engine::after`, beside the main window's
/// `on_activity_changed`). Every open Binding Flow Editor hears it (16 S75).
pub(crate) fn run_state_changed() {
    #[cfg(test)]
    CALLS_HERE.with(|calls| calls.set(calls.get() + 1));
    PROGRAM_SINKS.run_state_changed();
}

#[cfg(test)]
thread_local! {
    /// How often [`run_state_changed`] ran on this thread: a test's own count, which tests running
    /// at the same time on other threads (a Pause there tells every open window) can't change.
    static CALLS_HERE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How often [`run_state_changed`] ran on this test's thread.
#[cfg(test)]
pub(crate) fn run_state_changed_calls_here() -> usize {
    CALLS_HERE.with(std::cell::Cell::get)
}

/// The observers the open windows add: the Run's (`observers()`), or a list of its own in tests;
/// and where their sinks are kept for the run-state news.
pub(crate) struct Watches {
    list: &'static Observers,
    sinks: &'static Sinks,
}

impl Watches {
    pub(crate) fn new(list: &'static Observers, sinks: &'static Sinks) -> Self {
        Self { list, sinks }
    }

    /// Adds one observer for a window (06 S202), and keeps its sink for the run-state news.
    pub(crate) fn watch(&self, sink: LiveSink) -> ObserverId {
        let id = self.list.add(Arc::new(LiveObserver {
            sink: Arc::clone(&sink),
        }));
        lock(&self.sinks.list).push((id, sink));
        id
    }

    /// Removes the window's observer and its sink; an id not added does nothing.
    pub(crate) fn unwatch(&self, id: ObserverId) {
        self.list.remove(id);
        lock(&self.sinks.list).retain(|(kept, _)| *kept != id);
    }
}

/// A watch that unwatches when it goes out of scope, also when a test panics, so no sink is left
/// in a list of open windows' sinks ([`run_state_changed`] would go on calling it).
#[cfg(test)]
pub(crate) struct Watched {
    watches: Watches,
    id: ObserverId,
}

#[cfg(test)]
impl Drop for Watched {
    fn drop(&mut self) {
        self.watches.unwatch(self.id);
    }
}

#[cfg(test)]
impl Watches {
    /// [`watch`](Self::watch), unwatched when the answer is dropped.
    pub(crate) fn watch_scoped(
        list: &'static Observers,
        sinks: &'static Sinks,
        sink: LiveSink,
    ) -> Watched {
        let watches = Watches::new(list, sinks);
        let id = watches.watch(sink);
        Watched { watches, id }
    }
}

/// How many [`LiveNews::RunState`] a window opened for a test hears (its observer on a list of
/// its own, its sink in the program's [`Sinks`], unwatched when dropped): other tests may tell
/// open windows too, so count from a start.
#[cfg(test)]
pub(crate) struct RunChanges {
    heard: Arc<std::sync::atomic::AtomicUsize>,
    _watch: Watched,
}

#[cfg(test)]
impl RunChanges {
    pub(crate) fn open() -> Self {
        let heard = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let into = Arc::clone(&heard);
        let list: &'static Observers = Box::leak(Box::new(Observers::new()));
        let watch = Watches::watch_scoped(
            list,
            program_sinks(),
            Arc::new(move |news| {
                if matches!(news, LiveNews::RunState) {
                    into.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                }
            }),
        );
        Self {
            heard,
            _watch: watch,
        }
    }

    pub(crate) fn count(&self) -> usize {
        self.heard.load(std::sync::atomic::Ordering::SeqCst)
    }
}

#[cfg(test)]
mod tests {
    use gremlin_core::wiring::path_record::ClaimStep;

    use super::*;

    fn own_list() -> &'static Observers {
        Box::leak(Box::new(Observers::new()))
    }

    fn own_sinks() -> &'static Sinks {
        Box::leak(Box::new(Sinks::new()))
    }

    /// 06 S202 (kept pin and the new rule): with no window open no observer is added; a
    /// window's watch adds one that wants records, and its unwatch removes it. Fails on the
    /// old code: there was no live observer and no `Watches`.
    #[test]
    fn opening_registers_one_observer_and_closing_removes_it() {
        let list = own_list();
        let watches = Watches::new(list, own_sinks());
        assert!(!list.active(), "no window, no observer");
        let id = watches.watch(Arc::new(|_| {}));
        assert!(list.active());
        assert!(list.wants_path());
        watches.unwatch(id);
        assert!(!list.active(), "closing removes it");
        watches.unwatch(id);
        assert!(!list.active());
    }

    /// 06 S202, 16 S113: what the observer hears reaches the window's sink: a record as it
    /// is, and the stop. Fails on the old code: no live observer.
    #[test]
    fn the_observer_hands_records_and_the_stop_to_the_sink() {
        let heard: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let into = Arc::clone(&heard);
        let observer = LiveObserver {
            sink: Arc::new(move |news| {
                let word = match news {
                    LiveNews::Path(r) => format!("path {}", r.control),
                    LiveNews::Stopped => "stopped".to_owned(),
                    LiveNews::RunState => "run state".to_owned(),
                };
                lock(&into).push(word);
            }),
        };
        let record = PathRecord {
            device: "dev".to_owned(),
            device_name: "Stick".to_owned(),
            control: "button 3".to_owned(),
            raw: 1.0,
            claim: ClaimStep::Free,
            mode: "Default".to_owned(),
            bindings: Vec::new(),
            steps: Vec::new(),
            round: None,
            actions: Vec::new(),
            outputs: Vec::new(),
            steps_us: Vec::new(),
        };
        observer.path(&record);
        observer.run_stopped();
        assert_eq!(*lock(&heard), vec!["path button 3", "stopped"]);
        assert!(observer.wants_path());
        assert!(observer.axis_rate().is_some());
    }

    /// 16 S75: a Pause or Resume with no press reaches each open window's sink as `RunState`,
    /// and a closed window's sink no longer hears it. Fails on 29b0aca2b: there was no
    /// run-state news and nothing to send it.
    #[test]
    fn a_pause_with_no_press_reaches_the_open_windows() {
        let sinks = own_sinks();
        let watches = Watches::new(own_list(), sinks);
        let heard: Arc<Mutex<Vec<&'static str>>> = Arc::new(Mutex::new(Vec::new()));
        let sink_of = |name: &'static str| -> LiveSink {
            let into = Arc::clone(&heard);
            Arc::new(move |news| {
                if matches!(news, LiveNews::RunState) {
                    lock(&into).push(name);
                }
            })
        };
        let first = watches.watch(sink_of("first"));
        let _second = watches.watch(sink_of("second"));
        sinks.run_state_changed();
        assert_eq!(*lock(&heard), vec!["first", "second"]);
        watches.unwatch(first);
        sinks.run_state_changed();
        assert_eq!(*lock(&heard), vec!["first", "second", "second"]);
    }

    /// 16 S75 (the box's pin, on the program's list): a window opened for a test hears the
    /// program's run-state news, and a scoped watch dropped takes its observer and its sink away.
    #[test]
    fn a_pause_or_resume_reaches_each_open_windows_sink_at_once() {
        let window = RunChanges::open();
        run_state_changed();
        assert!(window.count() >= 1);
        let list: &'static Observers = own_list();
        let sinks = own_sinks();
        let heard = Arc::new(Mutex::new(0));
        let into = Arc::clone(&heard);
        let watched = Watches::watch_scoped(
            list,
            sinks,
            Arc::new(move |news| {
                if matches!(news, LiveNews::RunState) {
                    *lock(&into) += 1;
                }
            }),
        );
        sinks.run_state_changed();
        assert_eq!(*lock(&heard), 1);
        drop(watched);
        assert!(!list.active(), "dropping the watch removes its observer");
        sinks.run_state_changed();
        assert_eq!(*lock(&heard), 1, "a closed window hears nothing");
    }

    /// The lead: a scope guard so a panicking test can't leave a sink in the open windows'
    /// sinks: a watch dropped while a panic unwinds is unwatched too. Fails on 3175fc1a2: there
    /// was no scoped watch.
    #[test]
    fn a_watch_dropped_by_a_panic_leaves_no_sink() {
        let list: &'static Observers = own_list();
        let sinks = own_sinks();
        let heard = Arc::new(Mutex::new(0));
        let into = Arc::clone(&heard);
        let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _watched = Watches::watch_scoped(
                list,
                sinks,
                Arc::new(move |_| {
                    *lock(&into) += 1;
                }),
            );
            panic!("a test that fails while its window is open");
        }));
        assert!(unwound.is_err());
        assert!(!list.active());
        sinks.run_state_changed();
        assert_eq!(*lock(&heard), 0, "the sink was left in the list");
    }
}
