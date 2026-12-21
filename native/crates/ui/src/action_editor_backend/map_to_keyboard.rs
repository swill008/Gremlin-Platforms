// SPDX-License-Identifier: GPL-3.0-only

//! Map to Keyboard's own backend calls (`action_plugins/map_to_keyboard/model.py`): the keys
//! the action holds (`kb_keys`), what the key table makes of recorded scan codes
//! (`kb_resolve`) and writing the new keys (`kb_write`). The keys are the action's
//! `<input>` elements (scan code, extended flag); their names come from the key table
//! (`core::keys`) over the keyboard layout the app gives.

use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use gremlin_core::action_write::{bool_prop, int_prop, push_all, read_bool, read_int, PyInt};
use gremlin_core::error::GremlinError;
use gremlin_core::keys::{Key, KeyLayout, KeyTables};
use gremlin_core::profile_xml::{Element, Node};

use crate::action_editor_host::PyError;

use super::{gremlin_py_error, py_error, CallCx, RustEditorBackend, TagCalls};

/// The keyboard layout calls, shared with the key sender's thread.
pub trait SharedLayout: KeyLayout + Send + Sync {}
impl<T: KeyLayout + Send + Sync> SharedLayout for T {}

/// Map to Keyboard's calls.
pub struct MapToKeyboardCalls {
    tables: Mutex<KeyTables>,
    layout: Arc<dyn SharedLayout>,
}

/// Registers Map to Keyboard's calls (`register_tag`).
pub fn register(backend: &RustEditorBackend, layout: Arc<dyn SharedLayout>) {
    backend.register_tag(
        "map-to-keyboard",
        Arc::new(MapToKeyboardCalls {
            tables: Mutex::new(KeyTables::new()),
            layout,
        }),
    );
}

/// A `KeyboardError` as Python's `str()` gives it.
fn key_error(e: GremlinError) -> PyError {
    match e {
        GremlinError::Keyboard(text) => gremlin_py_error("KeyboardError", &text),
        other => gremlin_py_error("GremlinError", &other.to_string()),
    }
}

impl MapToKeyboardCalls {
    fn key_of(&self, scan: u32, extended: bool) -> Result<Key, PyError> {
        let mut tables = self.tables.lock().unwrap_or_else(|e| e.into_inner());
        tables
            .key_from_code(&*self.layout, scan, extended)
            .map_err(key_error)
    }

    /// `[_key_of(code) ...]`: a code is `[scan code, extended]` (the flag may be 0 / 1).
    fn keys_of_codes(&self, codes: &Value) -> Result<Vec<Key>, PyError> {
        let list = codes
            .as_array()
            .ok_or_else(|| py_error("TypeError", "'NoneType' object is not iterable"))?;
        list.iter()
            .map(|code| {
                let scan = code
                    .get(0)
                    .and_then(Value::as_u64)
                    .and_then(|s| u32::try_from(s).ok())
                    .ok_or_else(|| py_error("TypeError", "scan code must be int"))?;
                let extended = match code.get(1) {
                    Some(Value::Bool(b)) => *b,
                    Some(Value::Number(n)) => n.as_f64().is_some_and(|f| f != 0.0),
                    _ => false,
                };
                self.key_of(scan, extended)
            })
            .collect()
    }

    /// The keys the action holds (`data.keys`, read from its `<input>` elements).
    fn held(&self, action: &Element) -> Result<Vec<Key>, PyError> {
        let mut keys = Vec::new();
        for input in action.elements().filter(|e| e.tag == "input") {
            let scan = read_int(input, "scan-code")
                .and_then(|i| i.as_i64())
                .and_then(|i| u32::try_from(i).ok())
                .ok_or_else(|| {
                    gremlin_py_error("ProfileError", "Property 'scan-code' can't be read")
                })?;
            let extended = read_bool(input, "is-extended").ok_or_else(|| {
                gremlin_py_error("ProfileError", "Property 'is-extended' can't be read")
            })?;
            keys.push(self.key_of(scan, extended)?);
        }
        Ok(keys)
    }

    fn names(&self, cx: &CallCx<'_>) -> Result<Vec<String>, PyError> {
        cx.with_action(|m, id| {
            let action = super::rest_world::action_of(m, id)?;
            Ok(self
                .held(action)?
                .iter()
                .map(|k| k.name().to_owned())
                .collect())
        })
    }
}

impl TagCalls for MapToKeyboardCalls {
    fn call(&self, cx: &CallCx<'_>, name: &str, args: &[Value]) -> Option<Result<Value, PyError>> {
        Some(match name {
            "kb_keys" => self.names(cx).map(|n| json!(n)),
            "kb_resolve" => (|| {
                let resolved = self.keys_of_codes(args.first().unwrap_or(&Value::Null))?;
                let modifiers = self
                    .tables
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .modifier_keys();
                Ok(json!({
                    "keys": self.names(cx)?,
                    "resolved": resolved
                        .iter()
                        .map(|k| json!([k.name(), modifiers.contains(k)]))
                        .collect::<Vec<_>>(),
                }))
            })(),
            "kb_write" => (|| {
                let keys = self.keys_of_codes(args.first().unwrap_or(&Value::Null))?;
                cx.with_action(|m, id| {
                    m.edit_action(id, |a| {
                        a.children
                            .retain(|n| !matches!(n, Node::Element(e) if e.tag == "input"));
                        for key in &keys {
                            let mut input = Element::new("input");
                            push_all(
                                &mut input,
                                [
                                    int_prop(
                                        "scan-code",
                                        &PyInt::from_i64(i64::from(key.scan_code())),
                                    ),
                                    bool_prop("is-extended", key.is_extended()),
                                ],
                            );
                            a.children.push(Node::Element(input));
                        }
                    });
                    Ok(Value::Null)
                })
            })(),
            _ => return None,
        })
    }
}

/// This family's typed calls as golden steps (`tests::golden_call`): the recorded name's
/// typed call with its answer in the recorded JSON shape; None for a name it doesn't answer.
#[cfg(test)]
pub(crate) fn golden(
    _backend: &super::RustEditorBackend,
    _handle: crate::action_editor_host::Handle,
    _name: &str,
    _args: &[serde_json::Value],
) -> Option<Result<serde_json::Value, crate::action_editor_host::PyError>> {
    None
}
