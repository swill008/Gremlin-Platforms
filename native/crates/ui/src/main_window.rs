// SPDX-License-Identifier: GPL-3.0-only

//! H25: the main window's models (`gremlin/ui/device.py`, `gremlin/ui/backend.py`) as
//! Qt-free rules (the Qt objects over them are in `main_window/`'s part b).
//!
//! - [`device`]: `InputIdentifier`, `DeviceListModel`, `Device` (the per-device input list
//!   with the identifier cache).
//! - [`backend`]: `UIState` and the pure logic of `Backend`.
//!
//! # `InputIdentifier` as a Rust QObject
//!
//! The Rust object (type `InputIdentifier`, registered in `Gremlin.Backend`) has the three
//! fields (`device_guid` as text, `input_type`, `input_id` as a number or a (scan code,
//! extended) pair), the properties `label` and `isValid` with a `changed` notify (re-sent on
//! `deviceNamesChanged`), and the invokables `linearIndex()`, `equals(other)`. The program's
//! code makes, reads and changes identifiers through the plain functions of
//! `input_identifier_model` (`new_address`, `rules_at`, `set_rules_at`). The comparison is the
//! three-field one ([`device::InputIdentifier`]'s `==`).
//!
//! Where an operation fails, the rules return a [`MainError`] (what happened and its text) and
//! the model layer logs it as a failing slot (RUST-H8-SLOT-RAISE).

pub use gremlin_core::json_value::truthy as py_truthy;

pub mod backend;
pub mod device;
mod error;
pub use error::MainError;
pub mod hosts; // MAIN-HOSTS (J3): the installed facts and the Backend's link
pub mod ui_state;

/// A list index as the old models read it: negative counts from the end; `None` past either
/// end.
pub fn py_index(len: usize, row: i64) -> Option<usize> {
    let len = i64::try_from(len).ok()?;
    let at = if row < 0 { row + len } else { row };
    (0..len).contains(&at).then_some(at as usize)
}

/// `int(text, 16)` of Python for ASCII text: optional spaces, a sign, a `0x` prefix, digits
/// with single underscores between them (or right after the prefix). `None` is no
/// number. Only what `uuid.UUID(text)` can reach (32 characters) needs the value.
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
/// must then be 32 characters, and is read with `int(text, 16)` into 128 bits. Anything else
/// is "not a valid device id".
pub fn py_uuid(text: &str) -> Result<String, MainError> {
    let bad = || MainError::BadValue("not a valid device id".to_owned());
    let text = text.replace("urn:", "").replace("uuid:", "");
    let text = text.trim_matches(|c| c == '{' || c == '}').replace('-', "");
    if text.chars().count() != 32 {
        return Err(bad());
    }
    let value = py_int_hex(&text).ok_or_else(bad)?;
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
