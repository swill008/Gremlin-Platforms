// SPDX-License-Identifier: GPL-3.0-only

//! What the layers above hand in, and the snapshot of the entries.

use super::*;

impl Config {
    /// Hands the settings what the layers above give: the activity trace, the
    /// names Options shows and the History the changed settings are recorded in. `None` keeps
    /// what was set.
    pub fn use_hooks(
        &self,
        trace: Option<TraceFn>,
        title: Option<TitleFn>,
        history: Option<Arc<History>>,
    ) {
        let mut inner = lock(&self.inner);
        if trace.is_some() {
            inner.trace = trace;
        }
        if title.is_some() {
            inner.title = title;
        }
        if history.is_some() {
            inner.history = history;
        }
    }

    /// Calls `hook` after every change: a register that changed something, a set that changed
    /// the value, a purge that removed settings. It runs on the changing thread with no lock
    /// held.
    pub fn use_on_change(&self, hook: Option<ChangeFn>) {
        lock(&self.inner).on_change = hook;
    }

    /// Adds a hook called after every change, beside the one [`Config::use_on_change`] sets
    /// and kept for the run (no way to take it off): for a part that follows one setting
    /// without taking the one hook from the watchdog. It runs on the changing thread with no
    /// lock held, so it must be quick and must not change a setting itself.
    pub fn add_on_change(&self, hook: ChangeFn) {
        lock(&self.inner).listeners.push(hook);
    }

    /// Delivers the failed-write notice at the moment it is raised, not later. Without a sink the
    /// notice waits for [`Config::take_notices`]; the program sets the sink once the start
    /// notices are told. It runs on the saving thread with no lock held.
    pub fn use_on_notice(&self, sink: Option<NoticeFn>) {
        lock(&self.inner).on_notice = sink;
    }

    /// Writes the file through `writer` instead of the built-in safe write.
    pub fn use_writer(&self, writer: Option<WriteFn>) {
        lock(&self.inner).writer = writer;
    }

    /// Every setting as held, in key order (a copy).
    pub fn snapshot(&self) -> Vec<(Key, Entry)> {
        lock(&self.inner)
            .data
            .iter()
            .map(|(k, e)| (k.clone(), e.clone()))
            .collect()
    }

    /// Replaces every setting with `entries` as they are (no checks, no save): the settings
    /// the way a caller that held [`Config::snapshot`] puts them back.
    pub fn restore(&self, entries: Vec<(Key, Entry)>) {
        lock(&self.inner).data = entries.into_iter().collect();
    }
}
