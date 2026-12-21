// SPDX-License-Identifier: GPL-3.0-only

//! Map to Keyboard's own backend calls (`action_plugins/map_to_keyboard/model.py`), typed:
//! the keys the action holds ([`MapToKeyboardCalls::keys`]), what the key table makes of
//! recorded scan codes (`resolve`) and writing the new keys (`write`). The keys are the action's
//! `<input>` elements (scan code, extended flag); their names come from the key table
//! (`core::keys`) over the keyboard layout the app gives.

use std::sync::{Arc, Mutex};

use serde_json::Value;

use gremlin_core::action_write::{bool_prop, int_prop, push_all, read_bool, read_int, PyInt};
use gremlin_core::error::GremlinError;
use gremlin_core::keys::{Key, KeyLayout, KeyTables};
use gremlin_core::profile_xml::{Element, Node};

use crate::action_editors::map_to_keyboard::ResolvedKey;
use crate::editor_error::EditorError;

use super::{CallCx, RustEditorBackend};

/// The keyboard layout calls, shared with the key sender's thread.
pub trait SharedLayout: KeyLayout + Send + Sync {}
impl<T: KeyLayout + Send + Sync> SharedLayout for T {}

/// A key's code as recorded: scan code and extended flag.
pub type KeyCode = (u32, bool);

/// A recorded code `[scan code, extended]` (`event.identifier`; the flag may be 0 / 1).
pub fn code_of(code: &Value) -> Result<KeyCode, EditorError> {
    let scan = code
        .get(0)
        .and_then(Value::as_u64)
        .and_then(|s| u32::try_from(s).ok())
        .ok_or_else(|| EditorError::WrongType("scan code must be int".into()))?;
    let extended = match code.get(1) {
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|f| f != 0.0),
        _ => false,
    };
    Ok((scan, extended))
}

/// Map to Keyboard's calls.
pub struct MapToKeyboardCalls {
    tables: Mutex<KeyTables>,
    layout: Arc<dyn SharedLayout>,
}

/// Registers Map to Keyboard's calls with the backend (Python `register_tag`).
pub fn register(backend: &RustEditorBackend, layout: Arc<dyn SharedLayout>) {
    backend.set_family(Arc::new(MapToKeyboardCalls {
        tables: Mutex::new(KeyTables::new()),
        layout,
    }));
}

impl RustEditorBackend {
    /// Map to Keyboard's calls ([`register`]).
    pub fn keyboard(&self) -> Result<Arc<MapToKeyboardCalls>, EditorError> {
        self.family()
    }
}

/// A keyboard error in the program's words.
fn key_error(e: GremlinError) -> EditorError {
    match e {
        GremlinError::Keyboard(text) => EditorError::Keyboard(text.to_string()),
        other => EditorError::Refused(other.to_string()),
    }
}

impl MapToKeyboardCalls {
    fn key_of(&self, scan: u32, extended: bool) -> Result<Key, EditorError> {
        let mut tables = self.tables.lock().unwrap_or_else(|e| e.into_inner());
        tables
            .key_from_code(&*self.layout, scan, extended)
            .map_err(key_error)
    }

    /// `[_key_of(code) ...]`.
    fn keys_of_codes(&self, codes: &[KeyCode]) -> Result<Vec<Key>, EditorError> {
        codes
            .iter()
            .map(|&(scan, extended)| self.key_of(scan, extended))
            .collect()
    }

    /// The keys the action holds (`data.keys`, read from its `<input>` elements).
    fn held(&self, action: &Element) -> Result<Vec<Key>, EditorError> {
        let mut keys = Vec::new();
        for input in action.elements().filter(|e| e.tag == "input") {
            let scan = read_int(input, "scan-code")
                .and_then(|i| i.as_i64())
                .and_then(|i| u32::try_from(i).ok())
                .ok_or_else(|| {
                    EditorError::ProfileData("Property 'scan-code' can't be read".into())
                })?;
            let extended = read_bool(input, "is-extended").ok_or_else(|| {
                EditorError::ProfileData("Property 'is-extended' can't be read".into())
            })?;
            keys.push(self.key_of(scan, extended)?);
        }
        Ok(keys)
    }

    /// `kb_keys`: the names of the keys the action holds.
    pub fn keys(&self, cx: &CallCx<'_>) -> Result<Vec<String>, EditorError> {
        cx.with_action(|m, id| {
            let action = super::rest_world::action_of(m, id)?;
            Ok(self
                .held(action)?
                .iter()
                .map(|k| k.name().to_owned())
                .collect())
        })
    }

    /// `kb_resolve`: the keys the action holds now and what the key table makes of `codes`
    /// (each key's name and whether it is a modifier). A code the table doesn't know raises
    /// before anything is read.
    pub fn resolve(
        &self,
        cx: &CallCx<'_>,
        codes: &[KeyCode],
    ) -> Result<(Vec<String>, Vec<ResolvedKey>), EditorError> {
        let resolved = self.keys_of_codes(codes)?;
        let modifiers = self
            .tables
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .modifier_keys();
        let resolved = resolved
            .iter()
            .map(|k| ResolvedKey {
                name: k.name().to_owned(),
                modifier: modifiers.contains(k),
            })
            .collect();
        Ok((self.keys(cx)?, resolved))
    }

    /// `kb_write` (`data.keys = ...`): the action's keys are `codes`, in order.
    pub fn write(&self, cx: &CallCx<'_>, codes: &[KeyCode]) -> Result<(), EditorError> {
        let keys = self.keys_of_codes(codes)?;
        cx.with_action(|m, id| {
            m.edit_action(id, |a| {
                a.children
                    .retain(|n| !matches!(n, Node::Element(e) if e.tag == "input"));
                for key in &keys {
                    let mut input = Element::new("input");
                    push_all(
                        &mut input,
                        [
                            int_prop("scan-code", &PyInt::from_i64(i64::from(key.scan_code()))),
                            bool_prop("is-extended", key.is_extended()),
                        ],
                    );
                    a.children.push(Node::Element(input));
                }
            });
            Ok(())
        })
    }
}

/// This family's typed calls as golden steps (`tests::golden_call`): the recorded name's
/// typed call with its answer in the recorded JSON shape; None for a name it doesn't answer.
#[cfg(test)]
pub(crate) fn golden(
    backend: &super::RustEditorBackend,
    handle: crate::action_editor_host::Handle,
    name: &str,
    args: &[serde_json::Value],
) -> Option<Result<serde_json::Value, crate::editor_error::EditorError>> {
    use serde_json::json;
    // The recorded codes (a list that isn't one raised as Python's iteration did).
    let codes = || -> Result<Vec<KeyCode>, EditorError> {
        args.first()
            .and_then(Value::as_array)
            .ok_or_else(|| EditorError::WrongType("'NoneType' object is not iterable".into()))?
            .iter()
            .map(code_of)
            .collect()
    };
    let answer = |f: &dyn Fn(&CallCx<'_>) -> Result<Value, EditorError>| {
        backend
            .on_editor(handle, f)
            .map(|answer| answer.unwrap_or(Value::Null))
    };
    Some(match name {
        "kb_keys" => answer(&|cx| Ok(json!(cx.backend.keyboard()?.keys(cx)?))),
        "kb_resolve" => answer(&|cx| {
            let (keys, resolved) = cx.backend.keyboard()?.resolve(cx, &codes()?)?;
            Ok(json!({
                "keys": keys,
                "resolved": resolved
                    .iter()
                    .map(|k| json!([k.name, k.modifier]))
                    .collect::<Vec<_>>(),
            }))
        }),
        "kb_write" => answer(&|cx| {
            cx.backend.keyboard()?.write(cx, &codes()?)?;
            Ok(Value::Null)
        }),
        _ => return None,
    })
}
