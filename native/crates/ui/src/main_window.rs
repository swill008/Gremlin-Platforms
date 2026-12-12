// SPDX-License-Identifier: GPL-3.0-only

//! H25: the main window's Python models (`gremlin/ui/device.py`, `gremlin/ui/backend.py`) as
//! Qt-free rules. Part a only: nothing here is wired to QML yet.
//!
//! - [`device`]: `InputIdentifier`, `DeviceListModel`, `Device` (the per-device input list
//!   with the identifier cache).
//! - [`backend`]: `UIState` and the pure logic of `Backend`.
//!
//! # Part b contract: `InputIdentifier` as a Rust QObject
//!
//! The Rust object (type `InputIdentifier`, registered in `Gremlin.Backend`; the Python
//! registration of the name goes in the same step) has the three fields (`device_guid` as
//! text, `input_type`, `input_id` as a number or a (scan code, extended) pair), the properties
//! `label` and `isValid` with a `changed` notify (re-sent on `deviceNamesChanged`), and the
//! invokables `linearIndex()`, `equals(other)`. Python code creates and reads identifiers
//! through plain functions in `gremlin_ui` (a module `input_identifier`), not through
//! Python attributes, because a Rust-made QObject wrapped by shiboken (`wrapInstance`) has no
//! Python attributes: `make(parent_addr, guid, type, id) -> addr` (the pattern of
//! `rust_install.identifier_object`), `fields(addr) -> (guid, type, id)`,
//! `set_fields(addr, guid, type, id)` (sends `changed`), `label(addr)`,
//! `linear_index(addr)` (raises `GremlinError` text as Python does), `equal(a, b)`.
//! The Python callers that make or mutate identifiers today and move to these functions:
//! `gremlin/ui/device.py` (`Device.inputIdentifier`, `LogicalDeviceSelectorModel`),
//! `gremlin/ui/backend.py` (`UIState` defaults, `Backend._highlight_input`),
//! `gremlin/ui/axis_pair_view.py` (`AxisView`, mutates the three fields),
//! `gremlin/ui/osc_device_model.py` (`inputIdentifier`, sets the fields),
//! `gremlin/ui/rust_install.py` (`identifier_object`, `identifier_fields`,
//! `physical_label`), and the action models `condition`, `macro`, `map_to_logical_device`,
//! `dual_axis_deadzone`, `merge_axis`, `axis_pair` (`AxisRef.of(identifier)` reads the
//! fields). Python's `InputIdentifier.__eq__` is the three-field comparison
//! ([`device::InputIdentifier`]'s `==`).
//!
//! Where Python raises, the rules return a [`PyError`] (class name and text) and the model
//! turns it into Python's behaviour (RUST-H8-SLOT-RAISE).

pub mod backend;
pub mod device;

/// What Python raises: the exception class name and `str(exc)`. The rules return it where
/// the Python model would raise in a slot, a property getter or a signal handler; the Qt
/// model then logs and swallows it exactly as PySide6 does (the slot or getter gives no
/// value to QML, a connected handler stops and the emitter goes on).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PyError {
    pub class: String,
    pub message: String,
}

impl PyError {
    pub fn new(class: &str, message: impl Into<String>) -> Self {
        Self {
            class: class.to_owned(),
            message: message.into(),
        }
    }

    /// `gremlin.error.GremlinError(message)`.
    /// `GremlinError` is a `KeyError`, so `str(exc)` is the message in quotes (its `repr`).
    pub fn gremlin(message: &str) -> Self {
        Self::new("GremlinError", format!("'{message}'"))
    }

    /// `IndexError: list index out of range`.
    pub fn index() -> Self {
        Self::new("IndexError", "list index out of range")
    }
}

/// A Python list index: negative counts from the end; `None` where Python raises
/// `IndexError`.
pub fn py_index(len: usize, row: i64) -> Option<usize> {
    let len = i64::try_from(len).ok()?;
    let at = if row < 0 { row + len } else { row };
    (0..len).contains(&at).then_some(at as usize)
}
