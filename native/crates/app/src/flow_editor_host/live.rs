// SPDX-License-Identifier: GPL-3.0-only

//! The live layer's Run observer (06 S202, S203; 16 S107-S114): one is added while a Binding
//! Flow Editor window is open and removed when it closes, so with no window open a press costs
//! nothing extra. It wants a reason record for every event, at Trace's axis rate for an axis
//! (the wiring holds the rest back and sends the last value when the window ends), and hands
//! each record to the window's sink, which queues it onto the window's thread and never waits.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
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

/// The observers the open windows added, by the number `watch` gave them.
pub(crate) struct Watches {
    list: &'static Observers,
    next: AtomicU64,
    added: Mutex<HashMap<u64, ObserverId>>,
}

impl Watches {
    /// Watches over the Run's observers (`observers()`), or a list of its own in tests.
    pub(crate) fn new(list: &'static Observers) -> Self {
        Self {
            list,
            next: AtomicU64::new(1),
            added: Mutex::new(HashMap::new()),
        }
    }

    /// Adds one observer for a window (06 S202); its number.
    pub(crate) fn watch(&self, sink: LiveSink) -> u64 {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let added = self.list.add(Arc::new(LiveObserver { sink }));
        lock(&self.added).insert(id, added);
        id
    }

    /// Removes the window's observer; an unknown number does nothing.
    pub(crate) fn unwatch(&self, id: u64) {
        let removed = lock(&self.added).remove(&id);
        if let Some(added) = removed {
            self.list.remove(added);
        }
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
}
