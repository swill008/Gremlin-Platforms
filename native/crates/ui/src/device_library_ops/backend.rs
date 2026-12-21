// SPDX-License-Identifier: GPL-3.0-only

//! The Device Library's owners as the model sees them: the [`Backend`] each call goes
//! through, its [`Failure`], and the cleaning of what QML hands in (`setSettings`, `_moves`,
//! the export file name), with the error each gives.

use serde_json::{json, Map, Value};

use super::error::LibraryError;
use crate::device_library_window::{self as win, get, py_int, py_str, truthy};

/// The refusal of an import onto a stick the Library no longer lists.
pub const STICK_GONE_TEXT: &str =
    "That stick isn't in the Device Library any more. Choose another one.";

/// A backend call that failed. `text` is the error's detail, or the words for what happened
/// when it has none; [`log`] writes it to the log, the way the program logs a failed call.
///
/// [`log`]: Failure::log
pub struct Failure {
    pub text: String,
    error: LibraryError,
    logger: Option<Logger>,
}

/// How a [`Failure`] logs itself.
pub type Logger = Box<dyn FnOnce(&str) + Send>;

impl std::fmt::Debug for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Failure").field("text", &self.text).finish()
    }
}

impl std::fmt::Display for Failure {
    /// `<what>: <detail>`, the line a slot logs after `raised:`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.error)
    }
}

impl From<LibraryError> for Failure {
    fn from(error: LibraryError) -> Failure {
        let text = match error.detail() {
            "" => error.to_string(),
            detail => detail.to_owned(),
        };
        Failure {
            text,
            error,
            logger: None,
        }
    }
}

impl Failure {
    /// A failure of no particular kind (tests, fakes): the call was refused with `text`.
    pub fn new(text: impl Into<String>) -> Failure {
        LibraryError::Refused(text.into()).into()
    }

    /// Logs it with `message`.
    pub fn log(self, message: &str) {
        match self.logger {
            Some(write) => write(message),
            None => log::error!(target: "system", "{message}\n{}", self.text),
        }
    }
}

/// The owners the model calls (`gremlin.ui.rust_install._DeviceLibraryBackend`): one Python
/// call per method, named as the backend's methods, with JSON arguments and value.
pub trait Backend: Send + Sync {
    fn call(&self, method: &str, args: Vec<Value>) -> Result<Value, Failure>;
}

/// `getattr(api..., name, None) is not None` (`has(name)` on the backend).
pub(super) fn has(be: &dyn Backend, name: &str) -> bool {
    be.call("has", vec![json!(name)])
        .map(|v| truthy(Some(&v)))
        .unwrap_or(false)
}

/// A slot (or Qt callback) failed: it logs `<name> raised: <what>: <detail>` and stops there
/// (RUST-H8-SLOT-RAISE).
pub fn raised(name: &str, failure: &Failure) {
    log::error!(target: "system", "{name} raised: {failure}");
}

/// `library_undo.started()`: when an action starts (the program clock's seconds). Python let a
/// failure escape.
pub(super) fn step_start(be: &dyn Backend) -> Result<f64, Failure> {
    be.call("started", vec![])
        .map(|v| v.as_f64().unwrap_or(0.0))
}

/// Python's `int(x)` of a value from QML, with the error it gives.
pub fn py_int_strict(v: &Value) -> Result<i64, Failure> {
    let name = json_type(v);
    match v {
        Value::Number(n) if n.as_i64().is_none() && n.as_u64().is_none() => {
            let f = n.as_f64().unwrap_or(0.0);
            if f.is_nan() {
                Err(
                    LibraryError::BadValue("not a number can't be made a whole number".into())
                        .into(),
                )
            } else if f.is_infinite() {
                Err(LibraryError::OutOfRange("infinity can't be made a whole number".into()).into())
            } else {
                Ok(f.trunc() as i64)
            }
        }
        Value::Bool(_) | Value::Number(_) => {
            py_int(v).ok_or_else(|| LibraryError::OutOfRange("the number is too big".into()).into())
        }
        Value::String(t) => py_int(v).ok_or_else(|| {
            LibraryError::BadValue(format!(
                "not a whole number: {}",
                gremlin_core::py_repr::str_repr(t)
            ))
            .into()
        }),
        _ => Err(LibraryError::WrongType(format!("needs a number or text, got {name}")).into()),
    }
}

/// What a value from QML is, in words.
fn json_type(v: &Value) -> &'static str {
    match v {
        Value::Null => "nothing",
        Value::Bool(_) => "a yes/no value",
        Value::Number(n) if n.is_f64() => "a decimal number",
        Value::Number(_) => "a whole number",
        Value::String(_) => "text",
        Value::Array(_) => "a list",
        Value::Object(_) => "a set of named values",
    }
}

/// `setSettings`'s cleaning, with the error it gives: "keep" is
/// `max(1, int(keep))`, "default_parts" keeps the known parts of whatever it iterates (a
/// string's characters, a dict's keys), "folder" is a local path when truthy.
pub fn clean_settings(values: &Value) -> Result<Map<String, Value>, Failure> {
    let mut clean = Map::new();
    if let Some(keep) = get(values, "keep") {
        clean.insert("keep".to_owned(), json!(py_int_strict(keep)?.max(1)));
    }
    if let Some(parts) = get(values, "default_parts") {
        let items: Vec<Value> = match parts {
            Value::Array(list) => list.clone(),
            Value::String(t) => t.chars().map(|c| json!(c.to_string())).collect(),
            Value::Object(map) => map.keys().map(|k| json!(k)).collect(),
            other => {
                return Err(LibraryError::WrongType(format!(
                    "the parts need a list, got {}",
                    json_type(other)
                ))
                .into())
            }
        };
        let kept: Vec<Value> = items
            .into_iter()
            .filter(|p| {
                p.as_str()
                    .is_some_and(|t| gremlin_core::library::PARTS.contains(&t))
            })
            .collect();
        clean.insert("default_parts".to_owned(), Value::Array(kept));
    }
    if let Some(folder) = get(values, "folder") {
        let text = if truthy(Some(folder)) {
            win::to_local_path(&py_str(folder)).0
        } else {
            String::new()
        };
        clean.insert("folder".to_owned(), json!(text));
    }
    Ok(clean)
}

/// `_moves(moves)`: `{int(k): int(v)}` in Python's dict order, with the error it gives.
pub fn moves(moves: &Value) -> Result<Vec<(i64, i64)>, Failure> {
    let mut out: Vec<(i64, i64)> = Vec::new();
    if let Some(map) = moves.as_object() {
        for (k, v) in map {
            let key = py_int_strict(&json!(k))?;
            let val = py_int_strict(v)?;
            match out.iter_mut().find(|(a, _)| *a == key) {
                Some(slot) => slot.1 = val,
                None => out.push((key, val)),
            }
        }
    }
    Ok(out)
}

/// `_export_dest(url)`: a picked ".gmap" stays, any other name gets ".gmap" added; a path
/// with no file name is a bad value (`the path 'C:/' has no file name`).
pub fn export_dest(url: &str) -> Result<String, Failure> {
    win::export_dest(url).ok_or_else(|| {
        let (path, _) = win::to_local_path(url);
        let posix = if path.is_empty() {
            ".".to_owned()
        } else {
            path.replace('\\', "/")
        };
        LibraryError::BadValue(format!(
            "the path {} has no file name",
            gremlin_core::py_repr::str_repr(&posix)
        ))
        .into()
    })
}
