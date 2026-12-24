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
    PROGRAM_SINKS.run_state_changed();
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
}
