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
pub mod hosts; // MAIN-HOSTS (J3): the installed facts and the Backend's link
pub mod ui_state;

/// What Python raises: the exception class name and `str(exc)`. The rules return it where
/// the Python model would raise in a slot, a property getter or a signal handler; the Qt
/// model then logs and swallows it exactly as PySide6 does (the slot or getter gives no
/// value to QML, a connected handler stops and the emitter goes on).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PyError {
    pub class: String,
    pub message: String,
    /// `CallError.code` (the control API's error code); `None` for other exceptions.
    pub code: Option<String>,
    /// The Python traceback text (`traceback.format_exception`), when the exception came from
    /// a Python call; what PySide printed to `sys.stderr` for a failed property read.
    pub traceback: Option<String>,
    /// The caught exception itself, for the host that raised it (a `PyErr` in the Python
    /// host); the rules never look inside.
    pub source: Option<Source>,
}

/// An opaque exception object a host keeps in a [`PyError`]. Equal to every other one: it is
/// not part of what the rules compare.
#[derive(Clone)]
pub struct Source(pub std::sync::Arc<dyn std::any::Any + Send + Sync>);

impl std::fmt::Debug for Source {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Source(..)")
    }
}

impl PartialEq for Source {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

impl Eq for Source {}

impl PyError {
    pub fn new(class: &str, message: impl Into<String>) -> Self {
        Self {
            class: class.to_owned(),
            message: message.into(),
            code: None,
            traceback: None,
            source: None,
        }
    }

    /// `gremlin.error.GremlinError(message)`.
    /// `GremlinError` is a `KeyError`, so `str(exc)` is the message in quotes (its `repr`).
    pub fn gremlin(message: &str) -> Self {
        Self::new("GremlinError", format!("'{message}'"))
    }

    /// `gremlin.control_api.CallError(text, code)`: an unknown code counts as "failed".
    pub fn call_error(text: &str, code: &str) -> Self {
        // `gremlin.control_api.CODES`
        const CODES: [&str; 9] = [
            "bad_args",
            "unknown_call",
            "not_found",
            "not_ready",
            "refused",
            "busy",
            "timeout",
            "too_large",
            "failed",
        ];
        let mut error = Self::new("CallError", text);
        let code = if CODES.contains(&code) {
            code
        } else {
            "failed"
        };
        error.code = Some(code.to_owned());
        error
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

/// `int(text, 16)` of Python for ASCII text: optional spaces, a sign, a `0x` prefix, digits
/// with single underscores between them (or right after the prefix). `None` is a
/// `ValueError`. Only what `uuid.UUID(text)` can reach (32 characters) needs the value.
fn py_int_hex(text: &str) -> Option<u128> {
    let text = gremlin_core::pytext::strip(text);
    let (negative, rest) = match text.strip_prefix('+') {
        Some(rest) => (false, rest),
        None => match text.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, text),
        },
    };
    let (mut body, prefixed) = match rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X")) {
        Some(rest) => (rest, true),
        None => (rest, false),
    };
    // After the prefix one underscore may come before the first digit.
    if prefixed {
        body = body.strip_prefix('_').unwrap_or(body);
    }
    // digit ( "_"? digit )*
    let mut value: u128 = 0;
    let mut after_digit = false;
    let mut after_underscore = false;
    for c in body.chars() {
        if c == '_' {
            if !after_digit || after_underscore {
                return None;
            }
            after_underscore = true;
            after_digit = false;
            continue;
        }
        // `int()` reads every script's decimal digits and the ASCII letters a-f.
        let digit = if c.is_ascii_hexdigit() {
            c.to_digit(16)?
        } else {
            gremlin_core::pytext::decimal_digit(c)?
        };
        value = value.checked_mul(16)?.checked_add(u128::from(digit))?;
        after_digit = true;
        after_underscore = false;
    }
    if !after_digit {
        return None;
    }
    // A negative number is out of the 128-bit range `uuid.UUID` needs (but -0 is 0).
    (!negative || value == 0).then_some(value)
}

/// `str(uuid.UUID(text))` (lower case with dashes). Python 3.13 `uuid.UUID(hex)`: the text
/// loses every "urn:" and "uuid:", is stripped of braces at both ends and of all dashes,
/// must then be 32 characters, and is read with `int(text, 16)` into 128 bits. Errors are
/// the `ValueError` texts Python gives.
pub fn py_uuid(text: &str) -> Result<String, PyError> {
    let text = text.replace("urn:", "").replace("uuid:", "");
    let text = text.trim_matches(|c| c == '{' || c == '}').replace('-', "");
    if text.chars().count() != 32 {
        return Err(PyError::new(
            "ValueError",
            "badly formed hexadecimal UUID string",
        ));
    }
    let Some(value) = py_int_hex(&text) else {
        // A negative number reads fine in `int()` and is then out of range.
        let negative = text.trim().starts_with('-')
            && py_int_hex(text.trim().trim_start_matches('-')).is_some();
        return Err(PyError::new(
            "ValueError",
            if negative {
                "int is out of range (need a 128-bit value)".to_owned()
            } else {
                format!(
                    "invalid literal for int() with base 16: {}",
                    gremlin_core::py_repr::str_repr(&text)
                )
            },
        ));
    };
    let hex = format!("{value:032x}");
    Ok(format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    ))
}

/// [`py_uuid`] without the error.
pub fn py_uuid_text(text: &str) -> Option<String> {
    py_uuid(text).ok()
}

/// `Path(text).name` for a Windows path text ("" for "." and for a bare drive or root).
pub fn path_name(text: &str) -> String {
    let trimmed = text.trim_end_matches(['\\', '/']);
    let name = gremlin_core::references::basename(trimmed);
    if name == "." || (trimmed.len() == 2 && trimmed.ends_with(':')) {
        String::new()
    } else {
        name
    }
}

/// Python truthiness of a JSON value (a config value, a dictionary entry).
pub fn py_truthy(value: &serde_json::Value) -> bool {
    use serde_json::Value;
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}
