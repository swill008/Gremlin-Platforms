// SPDX-License-Identifier: GPL-3.0-only

//! Merge Axis' own backend calls (`action_plugins/merge_axis/model.py`), typed: its operation
//! list ([`MergeAxisCalls::operation_list`]) and its table write ([`simple_write`]), which
//! keeps the operation by the name profiles store (`MergeOperation.to_string`) and refuses a
//! name that isn't an operation. The axis pair
//! calls are `axis_pair.rs`'s, shared with Dual Axis Deadzone.

use std::sync::Arc;

use serde_json::{Map, Value};

use crate::action_editor_host::PyError;

use super::axis_pair::AxisPairCalls;
use super::fields::{self, set_property};
use super::rest_world::{action_of, SelectionLists};
use super::{gremlin_py_error, CallCx, TagCalls};

/// `_NAMES`: the stored name and the shown name of each operation, in `MergeOperation`
/// order.
const OPERATIONS: [(&str, &str); 7] = [
    ("average", "Average"),
    ("minimum", "Minimum"),
    ("maximum", "Maximum"),
    ("sum", "Sum"),
    ("bidirectional", "Bidirectional"),
    ("closest-to-center", "Closest to Center"),
    ("maximum-deflection", "Maximum Deflection"),
];

/// Merge Axis' calls.
pub struct MergeAxisCalls {
    pair: AxisPairCalls,
    lists: Arc<dyn SelectionLists>,
}

impl MergeAxisCalls {
    pub fn new(pair: AxisPairCalls, lists: Arc<dyn SelectionLists>) -> Self {
        Self { pair, lists }
    }

    /// The axis pair calls Merge Axis shares with Dual Axis Deadzone.
    pub fn pair(&self) -> &AxisPairCalls {
        &self.pair
    }

    /// `ap_operation_list`: the operations sorted by the shown name, valued by the stored
    /// one; the list's address.
    pub fn operation_list(&self, cx: &CallCx<'_>) -> u64 {
        let mut ops = OPERATIONS.to_vec();
        ops.sort_by(|a, b| a.1.cmp(b.1));
        let labels: Vec<String> = ops.iter().map(|o| o.1.to_owned()).collect();
        let values: Vec<String> = ops.iter().map(|o| o.0.to_owned()).collect();
        self.lists
            .reuse_or_replace(cx.record.handle, "operations", &labels, &values, &[])
    }

    /// `MergeOperation.to_enum`, as the name profiles store it.
    fn stored(name: &str) -> Result<&'static str, PyError> {
        let lower = name.to_lowercase();
        OPERATIONS
            .iter()
            .find(|(stored, _)| *stored == lower)
            .map(|(stored, _)| *stored)
            .ok_or_else(|| {
                gremlin_py_error(
                    "GremlinError",
                    &format!("MergeOperation: invalid value in lookup '{lower}'"),
                )
            })
    }
}

/// The table's changes into the data, the operation last and by its stored name (the table
/// write of [`RustEditorBackend::simple_write`](super::RustEditorBackend::simple_write) for
/// Merge Axis).
pub(super) fn simple_write(cx: &CallCx<'_>, values: &Map<String, Value>) -> Result<(), PyError> {
    let mut rest = values.clone();
    let operation = rest.shift_remove("operation");
    let hidden = cx.backend.hidden_of(&cx.record.action);
    let (kept, error) = cx.with_action(|m, id| {
        let action = action_of(m, id)?.clone();
        let first_mode = m.first_mode();
        let ids: std::collections::HashSet<String> = m
            .library()
            .iter()
            .filter_map(|a| a.attribute("id").map(str::to_owned))
            .collect();
        let has = |i: &str| ids.contains(i);
        let wcx = fields::WriteCx {
            first_mode: &first_mode,
            has_action: &has,
        };
        let (new, kept, _released, error) =
            fields::write(m.rules(), "merge-axis", &action, &hidden, &rest, &wcx);
        m.edit_action(id, |a| *a = new);
        Ok((kept, error))
    })?;
    cx.backend.set_hidden(&cx.record.action, kept);
    if let Some(e) = error {
        return Err(e);
    }
    if let Some(op) = operation {
        let stored = MergeAxisCalls::stored(op.as_str().unwrap_or_default())?;
        super::rest_world::commit(cx, "merge-axis", |a| {
            set_property(a, "operation", "string", stored);
        })?;
    }
    Ok(())
}

impl TagCalls for MergeAxisCalls {
    fn call(&self, cx: &CallCx<'_>, name: &str, args: &[Value]) -> Option<Result<Value, PyError>> {
        match name {
            _ => self.pair.rule_line(cx, name, args),
        }
    }
}

/// This family's typed calls as golden steps (`tests::golden_call`): the recorded name's
/// typed call with its answer in the recorded JSON shape; None for a name it doesn't answer.
#[cfg(test)]
pub(crate) fn golden(
    backend: &super::RustEditorBackend,
    handle: crate::action_editor_host::Handle,
    name: &str,
    _args: &[serde_json::Value],
) -> Option<Result<serde_json::Value, crate::action_editor_host::PyError>> {
    match name {
        "ap_operation_list" => Some(
            backend
                .on_editor(handle, |cx| {
                    Ok(serde_json::json!(cx
                        .backend
                        .axis_pair()?
                        .operation_list(cx)))
                })
                .map(|answer| answer.unwrap_or(Value::Null)),
        ),
        _ => None,
    }
}
