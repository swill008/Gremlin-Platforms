// SPDX-License-Identifier: GPL-3.0-only

//! The live layer's Run observer (06 S202, S203; 16 S107-S114): one is added while a Binding
//! Flow Editor window is open and removed when it closes, so with no window open a press costs
//! nothing extra. It wants a reason record for every event, at Trace's axis rate for an axis
//! (the wiring holds the rest back and sends the last value when the window ends), and hands
//! each record to the window's sink, which queues it onto the window's thread and never waits.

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

/// The observers the open windows add: the Run's (`observers()`), or a list of its own in tests.
pub(crate) struct Watches {
    list: &'static Observers,
}

impl Watches {
    pub(crate) fn new(list: &'static Observers) -> Self {
        Self { list }
    }

    /// Adds one observer for a window (06 S202), and its sink to the windows told of a Pause or
    /// Resume ([`run_changed`]).
    pub(crate) fn watch(&self, sink: LiveSink) -> ObserverId {
        let id = self.list.add(Arc::new(LiveObserver {
            sink: Arc::clone(&sink),
        }));
        lock(&SINKS).push((self.key(), id, sink));
        id
    }

    /// Removes the window's observer and its sink; an id not added does nothing.
    pub(crate) fn unwatch(&self, id: ObserverId) {
        self.list.remove(id);
        let key = self.key();
        lock(&SINKS).retain(|(list, own, _)| !(*list == key && *own == id));
    }

    /// Which observer list a sink was added with (each test has its own).
    fn key(&self) -> usize {
        std::ptr::from_ref(self.list) as usize
    }
}

/// A watch that unwatches when it goes out of scope, also when a test panics, so no sink is left
/// in the program's list of open windows ([`run_changed`] would go on calling it).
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
    pub(crate) fn watch_scoped(list: &'static Observers, sink: LiveSink) -> Watched {
        let watches = Watches::new(list);
        let id = watches.watch(sink);
        Watched { watches, id }
    }
}

/// How many [`LiveNews::RunChanged`] a window opened for a test hears (on a list of its own,
/// unwatched when dropped): other tests may tell open windows too, so count from a start.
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
            Arc::new(move |news| {
                if matches!(news, LiveNews::RunChanged) {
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
thread_local! {
    /// How often [`run_changed`] ran on this thread: a test's own count, which tests running at
    /// the same time on other threads (a Pause there tells every open window) can't change.
    static CALLS_HERE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How often [`run_changed`] ran on this test's thread.
#[cfg(test)]
pub(crate) fn run_changed_calls_here() -> usize {
    CALLS_HERE.with(std::cell::Cell::get)
}

/// The open windows' sinks, for what no Run observer hears: a Pause or a Resume.
static SINKS: Mutex<Vec<(usize, ObserverId, LiveSink)>> = Mutex::new(Vec::new());

/// The Run was paused or resumed (16 S75; the engine's `on_activity_changed`): every open window
/// hears [`LiveNews::RunChanged`] at once, so its gates follow with no press. Each sink queues
/// the news onto its window's thread and never waits; the list's lock isn't held while they run.
pub(crate) fn run_changed() {
    #[cfg(test)]
    CALLS_HERE.with(|calls| calls.set(calls.get() + 1));
    let sinks: Vec<LiveSink> = lock(&SINKS)
        .iter()
        .map(|(_, _, sink)| Arc::clone(sink))
        .collect();
    for sink in sinks {
        sink(LiveNews::RunChanged);
    }
}

#[cfg(test)]
mod tests {
    use gremlin_core::wiring::path_record::ClaimStep;

    use super::*;

    fn own_list() -> &'static Observers {
        Box::leak(Box::new(Observers::new()))
    }

    /// 06 S202 (kept pin and the new rule): with no window open no observer is added; a
    /// window's watch adds one that wants records, and its unwatch removes it. Fails on the
    /// old code: there was no live observer and no `Watches`.
    #[test]
    fn opening_registers_one_observer_and_closing_removes_it() {
        let list = own_list();
        let watches = Watches::new(list);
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
                    LiveNews::RunChanged => "run changed".to_owned(),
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
    /// 16 S75 (the lead: a Pause and a Resume during a Run show at once): `run_changed` tells
    /// every open window's sink, and a closed window hears nothing more. Fails on ad38974aa:
    /// there was no `run_changed`, nothing told an open window of a Pause until a press came.
    #[test]
    fn a_pause_or_resume_reaches_each_open_windows_sink_at_once() {
        let window = RunChanges::open();
        run_changed();
        assert!(window.count() >= 1);
        let list: &'static Observers = own_list();
        let heard = Arc::new(Mutex::new(0));
        let into = Arc::clone(&heard);
        let watched = Watches::watch_scoped(
            list,
            Arc::new(move |news| {
                if matches!(news, LiveNews::RunChanged) {
                    *lock(&into) += 1;
                }
            }),
        );
        run_changed();
        // At least this test's own call: a Pause in a test running at the same time tells every
        // open window too.
        assert!(*lock(&heard) >= 1);
        drop(watched);
        assert!(!list.active(), "dropping the watch removes its observer");
        let closed = *lock(&heard);
        run_changed();
        assert_eq!(*lock(&heard), closed, "a closed window hears nothing");
    }

    /// The lead: a scope guard so a panicking test can't leave a sink in SINKS: a watch dropped
    /// while a panic unwinds is unwatched too. Fails on 3175fc1a2: there was no scoped watch.
    #[test]
    fn a_watch_dropped_by_a_panic_leaves_no_sink() {
        let list: &'static Observers = own_list();
        let heard = Arc::new(Mutex::new(0));
        let into = Arc::clone(&heard);
        let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _watched = Watches::watch_scoped(
                list,
                Arc::new(move |_| {
                    *lock(&into) += 1;
                }),
            );
            panic!("a test that fails while its window is open");
        }));
        assert!(unwound.is_err());
        assert!(!list.active());
        // What it heard while open (other tests' Pauses too) is not the question: after the
        // unwinding nothing more reaches it.
        let unwatched = *lock(&heard);
        run_changed();
        assert_eq!(*lock(&heard), unwatched, "the sink was left in SINKS");
    }
}
