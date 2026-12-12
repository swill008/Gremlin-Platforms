// SPDX-License-Identifier: GPL-3.0-only

//! `dual-axis-deadzone`: what Python's `_from_xml` then `_to_xml` make of this action
//! (action_plugins/dual_axis_deadzone/__init__.py), for the `.gmap` wires
//! (RUST-GMAP-DIFFS).

use gremlin_core::action_write::{
    action_ids_node, action_node, float_prop, push_all, read_action_id, read_float, read_string,
    string_prop,
};
use gremlin_core::profile_model::WriteCtx;
use gremlin_core::profile_xml::{Element, Node};

use super::merge_axis::{axis_prop, child_ids, uuid_prop};

/// Flip to true when `write` is done and its golden cases pass.
pub(super) const DONE: bool = true;

/// The node `_to_xml` returns (no `action-label` / `activation-mode`: the core adds them);
/// None: Python could not load or write this action.
pub(super) fn write(action: &Element, ctx: &WriteCtx<'_>) -> Option<Element> {
    let id = read_action_id(action)?;
    let label = read_string(action, "label")?;
    let inner = read_float(action, "inner-deadzone")?;
    let outer = read_float(action, "outer-deadzone")?;
    let guid1 = uuid_prop(action, "axis1-guid")?;
    let axis1 = axis_prop(action, "axis1-axis")?;
    let guid2 = uuid_prop(action, "axis2-guid")?;
    let axis2 = axis_prop(action, "axis2-axis")?;
    let first = child_ids(action, "output1-actions", ctx)?;
    let second = child_ids(action, "output2-actions", ctx)?;
    let mut node = action_node("dual-axis-deadzone", &id);
    push_all(
        &mut node,
        [
            string_prop("label", &label),
            float_prop("inner-deadzone", inner),
            float_prop("outer-deadzone", outer),
            guid1,
            axis1,
            guid2,
            axis2,
        ],
    );
    for (name, ids) in [("output1-actions", first), ("output2-actions", second)] {
        node.children
            .push(Node::Element(action_ids_node(name, &ids)));
    }
    Some(node)
}
