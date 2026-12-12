// SPDX-License-Identifier: GPL-3.0-only

//! J2: the Rust screen backends (claude/plans/rust-port-j0-contract.md section 6). One file
//! per screen in `backends/`, each implementing that screen's backend trait over the J1
//! owners and the notice hub. Qt-free and Python-free: they build and test with no feature.
//!
//! Where an owner the screen needs is not in the app context yet (the open profile, the
//! module store's writers, the search index), the backend names it as a small port trait in
//! its own file; the app implements the port when the owner lands, and the tests use fakes.
//!
//! Each backend that follows notices has a `follow(hub, sink)` function: the sink is the
//! screen's model entry points (the Qt side implements it under `qt_base`), so the
//! subscriptions are tested through the real hub without Qt.

pub mod auto_mapping; // J2-W1A
pub mod binding_edits; // J2-W1A: the edits Search and Health share
pub mod health; // J2-W1A
pub mod rows; // J2-W1A: the rows Search and Health share
pub mod search; // J2-W1A
pub mod xbox_setup; // J2-W1A

/// The clipboard (`search_model._set_clipboard`): text goes on it, on the GUI thread only.
/// The app implements it over Qt's clipboard; Search and Health take it as a port.
pub trait Clipboard: Send + Sync {
    fn set_text(&self, text: &str);
}

#[cfg(test)]
pub(crate) mod test_support; // J2-W1A: a main thread, a recording History and an event log for the backends' tests
