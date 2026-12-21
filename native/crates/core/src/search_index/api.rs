// SPDX-License-Identifier: GPL-3.0-only

//! Making an index, its sources and listeners, and reading its rows.

use super::*;

impl SearchIndex {
    pub fn new(config: IndexConfig) -> Arc<Self> {
        let index = Arc::new_cyclic(|me| Self {
            folder: config.folder,
            facts: config.facts,
            ctx: config.ctx,
            clock: config.clock,
            registry: config.registry,
            open: config.open,
            state: Mutex::new(State {
                sources: Vec::new(),
                parts: Vec::new(),
                open_key: String::new(),
                snapshot: Arc::new(Vec::new()),
                state: "ready",
                done: 0,
                total: 0,
                unreadable: Vec::new(),
                generation: 0,
                stop: Arc::new(Event::new()),
                open_ticket: 0,
                file_tickets: HashMap::new(),
                file_stamps: HashMap::new(),
            }),
            callbacks: Mutex::new(Callbacks::default()),
            building: Mutex::new(()),
            idle: Event::new(),
            tickets: AtomicU64::new(1),
            follow: Mutex::new(None),
            me: me.clone(),
        });
        index.idle.set();
        if let Some(library) = config.library {
            index.register_source(
                "Device Library",
                library_source(library, Arc::clone(&index.facts)),
            );
        }
        index
    }

    /// The index as its threads hold it (None only while it is being dropped).
    pub(super) fn arc(&self) -> Option<Arc<Self>> {
        self.me.upgrade()
    }

    // ---- plug-in point ----

    /// Adds a place to search: `lister()` gives rows (on a program thread). Read at the
    /// next build.
    pub fn register_source(&self, name: &str, lister: Lister) {
        let mut state = lock(&self.state);
        match state.sources.iter_mut().find(|(n, _)| n == name) {
            Some(entry) => entry.1 = lister,
            None => state.sources.push((name.to_owned(), lister)),
        }
    }

    /// `callback()` after the rows change; it may be called on a program thread.
    #[cfg(test)]
    pub fn set_on_change(&self, callback: Option<Callback>) {
        lock(&self.callbacks).on_change = callback;
    }

    /// Drops the `set_on_change` callback if it is still `callback`.
    #[cfg(test)]
    pub fn clear_on_change(&self, callback: &Callback) {
        let mut callbacks = lock(&self.callbacks);
        if callbacks
            .on_change
            .as_ref()
            .is_some_and(|c| Arc::ptr_eq(c, callback))
        {
            callbacks.on_change = None;
        }
    }

    /// Another `callback()` after the rows change (Health); it may run on a program thread.
    pub fn add_listener(&self, callback: Callback) {
        let mut callbacks = lock(&self.callbacks);
        if !callbacks
            .listeners
            .iter()
            .any(|c| Arc::ptr_eq(c, &callback))
        {
            callbacks.listeners.push(callback);
        }
    }

    pub fn remove_listener(&self, callback: &Callback) {
        lock(&self.callbacks)
            .listeners
            .retain(|c| !Arc::ptr_eq(c, callback));
    }

    // ---- reading ----

    pub fn rows(&self) -> Rows {
        Arc::clone(&lock(&self.state).snapshot)
    }

    pub fn status(&self) -> Status {
        let state = lock(&self.state);
        Status {
            state: state.state,
            done: state.done,
            total: state.total,
            unreadable: state.unreadable.clone(),
        }
    }

    /// Waits (bounded, real time) for a build to end and its listeners to be told; true when it has.
    pub fn wait(&self, timeout: Duration) -> bool {
        self.idle.wait_timeout(timeout)
    }
}
