// SPDX-License-Identifier: GPL-3.0-only

//! The rules of the QML module `Gremlin.Profile` (`gremlin/ui/profile.py`), with no Qt: the mode lists and Manage Modes, the profile
//! settings and vJoy lists, the label/value lists, the virtual button and hat direction
//! models, and an input's bindings. The Qt objects (`profile_qml_model.rs`, feature
//! `qt_base`) are thin shells that call these rules and replay their [`Out`]s.
//!
//! The open profile is the J1-D2 owner's ([`ProfileModel`] inside the app's `ProfileHost`);
//! what lives outside it (the notice hub, the run lock, the running mode stack, the main
//! window's mode, the vJoy output module's devices, Options' macro delay) comes through one
//! port, [`ProfilePort`], which the app installs ([`install`]). Python read all of it
//! through `shared_state.current_profile`, `gremlin.signal`, `ModeManager()`, `Backend()`,
//! `gremlin.modules.output.vjoy_axes()` and `Configuration`.
//!
//! Rule: no call into the port is made while [`ProfilePort::with_profile`] runs (the app's
//! profile lock is held then, and a notice handler may read the profile again); every rule
//! reads or edits inside the closure and sends afterwards.

use std::sync::{Arc, Mutex};

use gremlin_core::notices::Notice;
use gremlin_core::profile_model::ProfileModel;

pub mod action_tree; // ACT-HOSTS: the binding model's action tree (move, remove, insert, sync)
pub mod bindings; // InputItemModel, InputItemBindingModel
pub mod buttons; // VirtualButtonModel, HatDirectionModel
pub mod modes; // ModeListModel, ModeHierarchyModel, rename / delete / undo delete
pub mod selection; // LabelValueSelectionModel
pub mod settings; // StartupModeModel, ProfileSettingsModel, the vJoy models

#[cfg(test)]
pub(crate) mod fake; // the test port
#[cfg(test)]
mod tests; // golden tests against the Python classes

/// The QML module the types register in (Python's `QML_IMPORT_NAME`).
pub const QML_URI: &str = "Gremlin.Profile";

/// The type names registered in [`QML_URI`], as Python registered them. Python's
/// `ActionModel` (the action editors' abstract base, `gremlin/ui/action_model.py`) is not
/// one: no QML names it, and each Rust editor carries its surface itself.
pub const TYPE_NAMES: [&str; 12] = [
    "HatDirectionModel",
    "InputItemBindingModel",
    "InputItemModel",
    "LabelValueSelectionModel",
    "ModeHierarchyModel",
    "ModeListModel",
    "OutputVJoyInitialValuesModel",
    "OutputVJoyListModel",
    "ProfileSettingsModel",
    "StartupModeModel",
    "VJoyInputOrOutputModel",
    "VirtualButtonModel",
];

/// What the models need from the rest of the program.
pub trait ProfilePort: Send + Sync {
    /// Runs `f` over the open profile; false when none is open (Python
    /// `shared_state.current_profile is None`: tests and tools only).
    fn with_profile(&self, f: &mut dyn FnMut(&mut ProfileModel)) -> bool;
    /// Sends a notice through the hub (Python `signal.<name>.emit`), as a Rust owner.
    fn send(&self, notice: Notice);
    /// `binding_summary.editing_locked()`: bindings are not edited while the profile runs.
    fn editing_locked(&self) -> bool;
    /// Options > Action > Macro > Default delay (`profile.options_macro_delay()`).
    fn options_macro_delay(&self) -> f64;
    /// Every vJoy device with its axis ids, by vJoy id (`output.vjoy_axes()`, sorted).
    fn vjoy_axes(&self) -> Vec<(i64, Vec<i64>)>;
    /// `EventListener.instance.gremlin_active`: a Run is going on.
    fn run_active(&self) -> bool;
    /// `ModeManager().rename_mode(old, new)`: the running mode stack follows a rename.
    fn rename_running_mode(&self, old: &str, new: &str);
    /// `ModeManager().drop_mode(name)`: the running mode stack lets go of a deleted mode.
    fn drop_running_mode(&self, name: &str);
    /// `_follow_editor(old, new)`: the main window's mode follows a renamed or deleted mode
    /// (when it shows `old` and `new` is not empty; nothing without a main window).
    fn follow_editor(&self, old: &str, new: &str);
    /// `action_analysis.action_sequence_feedback(binding)`: the binding's warnings (no Rust
    /// owner yet: page 14 QML-PROFILE).
    fn binding_feedback(&self, at: &bindings::BindingAt) -> Vec<bindings::Feedback>;
}

/// One thing a rule did that the Qt object replays, in Python's order.
#[derive(Debug, Clone, PartialEq)]
pub enum Out {
    /// The object's own Qt signal (its Python `Signal` name).
    Signal(&'static str),
    /// A notice for the hub (Python `signal.<name>.emit`).
    Notice(Notice),
    /// `beginResetModel()` ... `endResetModel()` around the change.
    Reset,
    /// `beginRemoveRows(first, last)` ... `endRemoveRows()`.
    RowsRemoved(usize, usize),
    /// `beginMoveRows(src, src, destination)` ... `endMoveRows()`.
    RowsMoved { source: usize, destination: usize },
}

/// A slot's failure as Python raised it (the Qt object logs it as
/// `<slot> raised: <class>: <text>`, RUST-H8-SLOT-RAISE).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotError {
    pub class: &'static str,
    pub text: String,
}

impl SlotError {
    /// The Gremlin error Python raised, with its class (`GremlinError`, `ProfileError`).
    pub fn gremlin(error: &gremlin_core::error::GremlinError) -> Self {
        use gremlin_core::error::GremlinError as E;
        Self {
            class: match error {
                E::Profile(_) => "ProfileError",
                _ => "GremlinError",
            },
            text: error.to_string(),
        }
    }
}

impl std::fmt::Display for SlotError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.class, self.text)
    }
}

/// Reads or edits the open profile; `None` when there is none.
pub fn with_open<T>(port: &dyn ProfilePort, f: impl FnOnce(&mut ProfileModel) -> T) -> Option<T> {
    let mut f = Some(f);
    let mut out = None;
    port.with_profile(&mut |model| {
        if let Some(f) = f.take() {
            out = Some(f(model));
        }
    });
    out
}

/// Sends the notices among `outs` (the Qt object replays the rest itself, in order).
pub fn send_notices(port: &dyn ProfilePort, outs: &[Out]) {
    for out in outs {
        if let Out::Notice(n) = out {
            port.send(n.clone());
        }
    }
}

/// `_edit_refused()`: logs "Edit refused: the profile is running" while the profile runs.
pub fn edit_refused(port: &dyn ProfilePort) -> bool {
    if !port.editing_locked() {
        return false;
    }
    log::info!(target: "system", "Edit refused: the profile is running");
    true
}

static PORT: Mutex<Option<Arc<dyn ProfilePort>>> = Mutex::new(None);

/// Installs the port the Qt objects use (the app, at start-up; replaces an earlier one).
pub fn install(port: Arc<dyn ProfilePort>) {
    *PORT.lock().unwrap_or_else(|e| e.into_inner()) = Some(port);
}

/// Takes the port away (program end, tests).
pub fn uninstall() {
    *PORT.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// The installed port. The lock is released before the caller uses it.
pub fn port() -> Option<Arc<dyn ProfilePort>> {
    PORT.lock().unwrap_or_else(|e| e.into_inner()).clone()
}
