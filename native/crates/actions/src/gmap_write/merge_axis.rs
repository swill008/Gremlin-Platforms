// SPDX-License-Identifier: GPL-3.0-only

//! `merge-axis`: what Python's `_from_xml` then `_to_xml` make of this action
//! (action_plugins/merge_axis/__init__.py), for the `.gmap` wires (RUST-GMAP-DIFFS).

use gremlin_core::action_write::{
    action_ids_node, action_node, first_property, property_node, push_all, py_uuid, raw_value,
    read_action_id, read_action_ids, read_string, read_text_of, string_prop,
};
use gremlin_core::profile_model::WriteCtx;
use gremlin_core::profile_xml::{Element, Node};

/// Flip to true when `write` is done and its golden cases pass.
pub(super) const DONE: bool = true;

/// A `uuid` property read and written back (`str(uuid.UUID(text))`).
pub(super) fn uuid_prop(action: &Element, name: &str) -> Option<Element> {
    let text = raw_value(first_property(action, name), &["uuid"])??;
    Some(property_node("uuid", name, &py_uuid(&text)?))
}

/// An axis number: an int (as `str(int)`) or a uuid, the type kept.
pub(super) fn axis_prop(action: &Element, name: &str) -> Option<Element> {
    let kind = first_property(action, name)?.attribute("type")?.to_owned();
    let text = read_text_of(action, name, &["int", "uuid"])?;
    let shown = match kind.as_str() {
        "int" => gremlin_core::action_write::PyInt::parse(&text)?.text(),
        _ => py_uuid(&text)?,
    };
    // `read_text_of` has no text as "", which `int("")` and `UUID("")` refuse.
    if text.is_empty() {
        return None;
    }
    Some(property_node(&kind, name, &shown))
}

/// The stored name of each merge operation.
const OPERATIONS: [&str; 7] = [
    "average",
    "minimum",
    "maximum",
    "sum",
    "bidirectional",
    "closest-to-center",
    "maximum-deflection",
];

/// The ids inside `<name>` (`read_action_ids(node.find(name))`); each must be in the library.
pub(super) fn child_ids(action: &Element, name: &str, ctx: &WriteCtx<'_>) -> Option<Vec<String>> {
    let holder = action.child(name)?;
    let ids = read_action_ids(holder)?;
    ids.iter().all(|id| (ctx.has_action)(id)).then_some(ids)
}

/// The node `_to_xml` returns (no `action-label` / `activation-mode`: the core adds them);
/// None: Python could not load or write this action.
pub(super) fn write(action: &Element, ctx: &WriteCtx<'_>) -> Option<Element> {
    let id = read_action_id(action)?;
    let label = read_string(action, "label")?;
    let guid1 = uuid_prop(action, "axis1-guid")?;
    let axis1 = axis_prop(action, "axis1-axis")?;
    let guid2 = uuid_prop(action, "axis2-guid")?;
    let axis2 = axis_prop(action, "axis2-axis")?;
    let operation = read_string(action, "operation")?;
    let operation = gremlin_core::pytext::lower(&operation);
    let operation = OPERATIONS.iter().find(|o| **o == operation)?;
    let children = child_ids(action, "actions", ctx)?;
    let mut node = action_node("merge-axis", &id);
    push_all(
        &mut node,
        [
            string_prop("label", &label),
            guid1,
            axis1,
            guid2,
            axis2,
            string_prop("operation", operation),
        ],
    );
    node.children
        .push(Node::Element(action_ids_node("actions", &children)));
    Some(node)
}
