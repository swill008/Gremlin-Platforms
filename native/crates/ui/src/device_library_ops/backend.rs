// SPDX-License-Identifier: GPL-3.0-only

//! The Device Library's owners as the model sees them: the [`Backend`] each call goes
//! through, its [`Failure`], and the cleaning of what QML hands in (`setSettings`, `_moves`,
//! the export file name), with the exception Python raised.

use serde_json::{json, Map, Value};

use crate::device_library_window::{self as win, get, py_int, py_str, truthy};

/// The refusal of an import onto a stick the Library no longer lists.
pub const STICK_GONE_TEXT: &str =
    "That stick isn't in the Device Library any more. Choose another one.";

/// A backend call that raised. `text` is Python's `str(e) or type(e).__name__`; [`log`]
/// writes it the way Python's `logging.getLogger("system").exception(message)` did (with its
/// traceback, for a Python backend).
///
/// [`log`]: Failure::log
pub struct Failure {
    pub text: String,
    /// The exception's type name (`type(e).__name__`).
    pub kind: String,
    /// `str(e)`, which may be empty.
    pub message: String,
    logger: Option<Logger>,
}

/// How a [`Failure`] logs itself.
pub type Logger = Box<dyn FnOnce(&str) + Send>;

impl std::fmt::Debug for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Failure").field("text", &self.text).finish()
    }
}

impl Failure {
    /// A raise of `kind` with `message` (`str(e)`).
    pub fn raised(kind: impl Into<String>, message: impl Into<String>) -> Failure {
        let (kind, message) = (kind.into(), message.into());
        let text = if message.is_empty() {
            kind.clone()
        } else {
            message.clone()
        };
        Failure {
            text,
            kind,
            message,
            logger: None,
        }
    }

    /// A failure of no particular exception type (tests, fakes).
    pub fn new(text: impl Into<String>) -> Failure {
        Failure::raised("Exception", text)
    }

    /// The last line of the traceback PySide prints for it: `ValueError: ...`, or the type
    /// alone when `str(e)` is empty.
    pub fn printed(&self) -> String {
        if self.message.is_empty() {
            self.kind.clone()
        } else {
            format!("{}: {}", self.kind, self.message)
        }
    }

    /// Logs it with `message` (Python's `log.exception(message)`).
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

/// A Python slot (or Qt callback) raised: PySide printed the traceback and the slot stopped
/// there. A Rust slot can't raise into Python (RUST-H8-SLOT-RAISE): it logs
/// `<name> raised: <Type>: <message>` and stops at the same point.
pub fn raised(name: &str, failure: &Failure) {
    log::error!(target: "system", "{name} raised: {}", failure.printed());
}

/// `library_undo.started()`: when an action starts (the program clock's seconds). Python let a
/// failure escape.
pub(super) fn step_start(be: &dyn Backend) -> Result<f64, Failure> {
    be.call("started", vec![])
        .map(|v| v.as_f64().unwrap_or(0.0))
}

/// Python's `int(x)` with the exception it raises (type, message).
pub fn py_int_strict(v: &Value) -> Result<i64, Failure> {
    let name = json_type(v);
    match v {
        Value::Number(n) if n.as_i64().is_none() && n.as_u64().is_none() => {
            let f = n.as_f64().unwrap_or(0.0);
            if f.is_nan() {
                Err(Failure::raised("ValueError", "cannot convert float NaN to integer"))
            } else if f.is_infinite() {
                Err(Failure::raised(
                    "OverflowError",
                    "cannot convert float infinity to integer",
                ))
            } else {
                Ok(f.trunc() as i64)
            }
        }
        Value::Bool(_) | Value::Number(_) => py_int(v).ok_or_else(|| {
            Failure::raised("OverflowError", "Python int too large to convert to C long")
        }),
        Value::String(t) => py_int(v).ok_or_else(|| {
            Failure::raised(
                "ValueError",
                format!(
                    "invalid literal for int() with base 10: {}",
                    gremlin_core::py_repr::str_repr(t)
                ),
            )
        }),
        _ => Err(Failure::raised(
            "TypeError",
            format!(
                "int() argument must be a string, a bytes-like object or a real number, not '{name}'"
            ),
        )),
    }
}

/// `type(x).__name__` of a value from QML.
fn json_type(v: &Value) -> &'static str {
    match v {
        Value::Null => "NoneType",
        Value::Bool(_) => "bool",
        Value::Number(n) if n.is_f64() => "float",
        Value::Number(_) => "int",
        Value::String(_) => "str",
        Value::Array(_) => "list",
        Value::Object(_) => "dict",
    }
}

/// `setSettings`'s cleaning as Python ran it, with the exception it raised: "keep" is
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
                return Err(Failure::raised(
                    "TypeError",
                    format!("'{}' object is not iterable", json_type(other)),
                ))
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

/// `_moves(moves)`: `{int(k): int(v)}` in Python's dict order, with the exception it raised.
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
/// with no name raised `ValueError: WindowsPath('C:/') has an empty name`.
pub fn export_dest(url: &str) -> Result<String, Failure> {
    win::export_dest(url).ok_or_else(|| {
        let (path, _) = win::to_local_path(url);
        let posix = if path.is_empty() {
            ".".to_owned()
        } else {
            path.replace('\\', "/")
        };
        Failure::raised(
            "ValueError",
            format!(
                "WindowsPath({}) has an empty name",
                gremlin_core::py_repr::str_repr(&posix)
            ),
        )
    })
}
