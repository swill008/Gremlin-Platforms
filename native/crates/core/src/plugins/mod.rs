// SPDX-License-Identifier: GPL-3.0-only

//! Program plugins, the Qt-free owner (15 S1, S2, S5-S7, S10; CONTRACT.md section 3).
//!
//! A program plugin adds support for one other program (a game) to Gremlin: a folder holding
//! a DLL with a small C interface (JSON in and out), its window's QML and a `plugin.json`
//! manifest. This module owns what needs no Windows call and no Qt:
//!
//! - [`manifest`]: `plugin.json`, read strictly;
//! - [`state`]: finding the plugins, which are on (and only while the DLL's SHA-256 is the one
//!   that was turned on), and the in-call markers that tell the next start a plugin was in a
//!   call when Gremlin ended badly;
//! - [`protocol`]: the request and reply JSON of the C interface;
//! - [`bindings`]: the binding request a plugin's window hands to Gremlin, and its preview
//!   and add answers, with their validation.
//!
//! Loading the DLL (all `unsafe`) is `drivers::plugin_dll::PluginDll`, which implements
//! [`PluginLibrary`]; threads, deadlines and the window are the app's and the UI's.

use std::io;
use std::path::Path;

pub mod bindings;
pub mod manifest;
pub mod protocol;
pub mod state;

pub use bindings::{
    ActionRequest, AddAnswer, BindingRequest, ButtonEnd, ControlKind, HatDirection, InputRef,
    KeyPress, Link, PreviewAnswer,
};
pub use manifest::{read_manifest, valid_plugin_id, Manifest};
pub use protocol::{PluginError, Reply, Request};
pub use state::{
    clear_remove_at_start, crashed_at_last_run, discover, mark_remove_at_start, note_clean_quit,
    removals_due, Found, InCallMarker, PluginState, StateFile, STATE_FILE_NAME,
};

#[cfg(test)]
mod tests;

/// The C interface version this Gremlin speaks (`gremlin_plugin_interface_version`).
pub const INTERFACE_VERSION: u32 = 1;

/// A loaded plugin library: `drivers::PluginDll`, and the fakes tests use. Gremlin calls it
/// from one thread only, never two calls at once.
pub trait PluginLibrary: Send {
    /// What `gremlin_plugin_interface_version` returned.
    fn interface_version(&self) -> u32;
    /// One call: `request_json` in, the reply JSON out (copied; the plugin's own free was
    /// called). `Err` is a Gremlin-side failure text (not a plugin's `ok: false` reply).
    fn call(&self, request_json: &str) -> Result<String, String>;
    /// `gremlin_plugin_shutdown`, before the library is dropped.
    fn shutdown(&self);
}

/// The lower-case hex SHA-256 of the file, streamed (the updater's reader).
pub fn file_sha256(path: &Path) -> io::Result<String> {
    let file = std::fs::File::open(path)?;
    crate::updater::reader_digest(file).map(|(_, hex)| hex)
}
