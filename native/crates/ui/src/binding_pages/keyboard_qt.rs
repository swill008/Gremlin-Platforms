// SPDX-License-Identifier: GPL-3.0-only

//! The Keyboard page's Qt-side core (05 S128, S131; moved from the Qt parts of
//! `gremlin/ui/keyboard_layout.py`): the page over its [`Driver`], the live tint, the key
//! events and the unsaved-layout notices. No Qt: the `QObject` ([`crate::keyboard_layout_model`])
//! passes its [`QtSink`] in, so the order of what is sent is tested with a fake sink.
//!
//! A key event never needs the engine: the tint and the stamp live in [`KeyLive`], so an event
//! that arrives while a step runs (the pane's commit) is counted at once and its signals go
//! out with the step's own, in order, when the step ends. A pending-layout notice that
//! arrives during a step reloads the store at the next point it is free and skips only the
//! rebuild, as Python's `_writing` guard did.

use std::rc::Rc;

use super::control_layout::ControlLayout;
use super::keyboard_layout::{KeyHooks, KeyLive, KeyboardBackend, KeyboardPage};
use super::qt_base::{Call, Driver, EventQueue, QtSink};

/// The page, its driver and the shared live state.
pub struct KeyboardCore<B: KeyboardBackend> {
    pub driver: Rc<Driver<KeyboardPage<B>>>,
    pub live: Rc<KeyLive>,
    hooks: Rc<dyn KeyHooks>,
}

impl<B: KeyboardBackend> KeyboardCore<B> {
    /// Makes the page over `b` (it sends into `queue`; `hooks` is the backend's handle for
    /// key events) and loads the key list: the unsaved layout, else the file's. Python's
    /// module-level store stayed loaded across models; a new model reads what the store holds.
    pub fn new(b: B, queue: EventQueue, hooks: Rc<dyn KeyHooks>, live: Rc<KeyLive>) -> Self {
        let mut page = KeyboardPage::with_live(b, live.clone());
        page.load();
        let driver = Rc::new(Driver::new(ControlLayout::new(page), queue));
        Self {
            driver,
            live,
            hooks,
        }
    }

    /// `_on_key`: `ident` is `key_id_of(event.identifier)`. The signals are sent at once,
    /// or with the running step's own when one runs.
    pub fn on_key(
        &self,
        sink: &mut dyn QtSink,
        ident: Option<i64>,
        pressed: bool,
        synthetic: bool,
    ) {
        self.live.on_key(&*self.hooks, ident, pressed, synthetic);
        if !self.driver.busy() {
            self.driver.deliver(sink);
        }
    }

    /// `_on_pending` and `_pending_changed` for a "discarded" or "replaced" notice that is
    /// ours: the store reads the layout again, then the model rebuilds and drops its Undo
    /// steps (`_on_reloaded`). One step; while another runs only the store reloads.
    pub fn pending_reloaded(&self, sink: &mut dyn QtSink) {
        if self.driver.busy() {
            // Python loaded the store at once and only the model's re-read was skipped
            // (`_writing`): the store reads the layout again as soon as the step lets it.
            self.live.reload.set(true);
            return;
        }
        self.driver.step("_on_reloaded", Call::Notice, sink, |e| {
            e.page.load();
            e.on_reloaded();
        });
    }

    /// `addKey`: the row key to select (`""`: nothing). One step.
    pub fn add_key(&self, sink: &mut dyn QtSink, code: &[i64], mode: &str) -> String {
        self.driver
            .slot("addKey", sink, String::new(), |e| e.add_key(code, mode))
    }

    /// `canDelete`.
    pub fn can_delete(&self, key: &str) -> bool {
        self.driver.read(|e| e.can_delete(key)).unwrap_or(false)
    }
}

#[cfg(test)]
mod tests;
