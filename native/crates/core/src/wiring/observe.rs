// SPDX-License-Identifier: GPL-3.0-only

//! The run observer (06 S196, 13 S147): who hears what the wiring does with each input, for
//! every input-path feature (the Path row, binding counters, recordings, the Binding Flow
//! Editor's lights). Off means off: with no observer added the wiring makes one check per event
//! ([`Observers::active`], one `Relaxed` load) and builds nothing.
//!
//! Each run has its own observers (06 S201): the Run's are [`observers`], the program's one
//! list, which every feature that watches input uses; a wiring built with a list of its own (a
//! test, Preview in stage 3) reports only to that list, so its presses are never traced, counted
//! or recorded.
//!
//! Observers are called on the input thread, with no lock held: [`Observers::each`] takes a
//! copy of the list (one shared pointer) and lets go of the lock first, so an observer may add
//! or remove observers itself.

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use serde::Serialize;

use super::path_record::PathRecord;
use crate::sync::lock;

/// What hears the wiring's run. Every method has an empty default, so an observer writes only
/// what it uses.
pub trait RunObserver: Send + Sync {
    /// Every event the wiring takes from a device (not the ones it makes itself).
    fn event(&self, _seen: &EventSeen) {}
    /// An event the wiring dropped (a Logical Device loop).
    fn dropped(&self, _device: &str, _why: &str) {}
    /// A binding's actions ran.
    fn binding_ran(&self, _binding: &BindingId) {}
    /// A reason record (only when one was built: the Path row, or an observer that wants them).
    fn path(&self, _record: &PathRecord) {}
    /// The profile stopped.
    fn run_stopped(&self) {}
    /// Read once when added: true makes the wiring build a reason record for every event.
    fn wants_path(&self) -> bool {
        false
    }
    /// Records a second at most for an axis, read for every axis event by an observer that
    /// wants paths (06 S203: the live layer gives Trace's axis rate). Inside the rate window the
    /// wiring builds each event's record and keeps only the newest, which this observer gets
    /// when the window ends; a button or hat event is never held back. None: every axis event.
    fn axis_rate(&self) -> Option<f64> {
        None
    }
}

/// An added observer's number, for [`Observers::remove`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ObserverId(u64);

type Entry = (ObserverId, Arc<dyn RunObserver>, bool);

/// The observers of one run: the Run's ([`observers`]), or a wiring's own.
pub struct Observers {
    list: Mutex<Option<Arc<[Entry]>>>,
    count: AtomicUsize,
    path_count: AtomicUsize,
    next: AtomicU64,
}

static OBSERVERS: Observers = Observers::new();

/// The Run's observers: the program's one list.
pub fn observers() -> &'static Observers {
    &OBSERVERS
}

impl Default for Observers {
    fn default() -> Self {
        Self::new()
    }
}

impl Observers {
    /// An empty list, for a wiring of its own (06 S201).
    pub const fn new() -> Self {
        Self {
            list: Mutex::new(None),
            count: AtomicUsize::new(0),
            path_count: AtomicUsize::new(0),
            next: AtomicU64::new(1),
        }
    }

    pub fn add(&self, observer: Arc<dyn RunObserver>) -> ObserverId {
        let id = ObserverId(self.next.fetch_add(1, Ordering::Relaxed));
        let wants = observer.wants_path();
        let mut list = lock(&self.list);
        let mut entries: Vec<Entry> = list.as_deref().unwrap_or_default().to_vec();
        entries.push((id, observer, wants));
        self.store(&mut list, entries);
        id
    }

    /// Removes an observer; an id not added does nothing.
    pub fn remove(&self, id: ObserverId) {
        let mut list = lock(&self.list);
        let entries: Vec<Entry> = list
            .as_deref()
            .unwrap_or_default()
            .iter()
            .filter(|entry| entry.0 != id)
            .cloned()
            .collect();
        self.store(&mut list, entries);
    }

    fn store(&self, list: &mut Option<Arc<[Entry]>>, entries: Vec<Entry>) {
        self.path_count.store(
            entries.iter().filter(|entry| entry.2).count(),
            Ordering::Relaxed,
        );
        self.count.store(entries.len(), Ordering::Relaxed);
        *list = (!entries.is_empty()).then(|| Arc::from(entries));
    }

    /// Any observer added: the wiring's one check per event.
    pub fn active(&self) -> bool {
        self.count.load(Ordering::Relaxed) > 0
    }

    /// An added observer wants a reason record for every event.
    pub fn wants_path(&self) -> bool {
        self.path_count.load(Ordering::Relaxed) > 0
    }

    /// Calls `f` with each observer in the order they were added, with no lock held.
    pub fn each(&self, mut f: impl FnMut(&dyn RunObserver)) {
        if !self.active() {
            return;
        }
        let Some(entries) = lock(&self.list).clone() else {
            return;
        };
        for (_, observer, _) in entries.iter() {
            f(observer.as_ref());
        }
    }

    /// Calls `f` with each observer that wants paths and its id, in the order they were added,
    /// with no lock held: the wiring keeps each one's axis rate window by its id (06 S203).
    pub fn each_wanting_path(&self, mut f: impl FnMut(ObserverId, &dyn RunObserver)) {
        if !self.wants_path() {
            return;
        }
        let Some(entries) = lock(&self.list).clone() else {
            return;
        };
        for (id, observer, wants) in entries.iter() {
            if *wants {
                f(*id, observer.as_ref());
            }
        }
    }
}

/// An event the wiring took. `value`: an axis -1..1, a button or key 1 or 0, a hat its
/// direction in degrees (north 0, clockwise; centre -1).
#[derive(Clone, Debug, Serialize)]
pub struct EventSeen {
    /// The Run's clock, in milliseconds.
    pub t_ms: u64,
    /// The device's id (uuid text).
    pub device: String,
    pub device_name: String,
    /// `axis`, `button` or `hat` (a key is a `button` with `keyboard` true).
    pub kind: String,
    /// The control's number (a key: `extended << 8 | scan code`, as the profile stores it).
    pub index: u32,
    pub value: f64,
    pub keyboard: bool,
}

/// One binding of the profile: a start of a control in a mode (16 S70): its input, its mode and
/// its place among that input's starts (from 1, the start's `n`; 06 S197).
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize)]
pub struct BindingId {
    pub device: String,
    /// The control as text: "button 3", "axis 2", "hat 1", "key 30".
    pub control: String,
    pub mode: String,
    pub n: u32,
}
