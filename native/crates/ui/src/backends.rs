// SPDX-License-Identifier: GPL-3.0-only

//! J2: the Rust backends of the screens, one file per screen in `backends/`, each
//! implementing that screen's trait over the J1 owners (`claude/plans/rust-port-j0-contract.md`
//! section 6). Qt-free: a backend holds owners and ports, and the model's global
//! `set_backend` takes it. Every owner it needs is a trait object, so the tests run over fakes.
//!
//! Where an owner the screen needs is not in the app context yet (the open profile, the
//! module store's writers, the search index), the backend names it as a small port trait in
//! its own file; the app implements the port when the owner lands, and the tests use fakes.
//!
//! Each backend that follows notices has a `follow(hub, sink)` function: the sink is the
//! screen's model entry points (the Qt side implements it under `qt_base`), so the
//! subscriptions are tested through the real hub without Qt.

// J2-W1A: Search, Health, Xbox Setup, Auto Mapping Tool lists.
pub mod auto_mapping;
pub mod binding_edits; // the edits Search and Health share
pub mod health;
pub mod rows; // the rows Search and Health share
pub mod search;
pub mod xbox_setup;

// J2-W1B: Options rows, Options window, Scripts.
pub mod option;
pub mod options_window;
pub mod scripts;

/// The clipboard (`search_model._set_clipboard`): text goes on it, on the GUI thread only.
/// The app implements it over Qt's clipboard; Search and Health take it as a port.
pub trait Clipboard: Send + Sync {
    fn set_text(&self, text: &str);
}

// One copy of the fakes both waves' tests use: a main thread, a hub, a settings owner, a
// recording History, an open profile, a search index, an event log.
#[cfg(test)]
pub(crate) mod test_support;
