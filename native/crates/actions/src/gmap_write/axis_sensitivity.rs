// SPDX-License-Identifier: GPL-3.0-only

//! `axis-sensitivity`: what Python's `_from_xml` then `_to_xml` make of this action
//! (action_plugins/axis_sensitivity/__init__.py), for the `.gmap` wires (RUST-GMAP-DIFFS).

use gremlin_core::action_write::{
    action_node, int_prop, push_all, read_action_id, read_int_or, read_string_or, string_prop,
    PyInt,
};
use gremlin_core::profile_model::WriteCtx;
use gremlin_core::profile_xml::Element;

/// Flip to true when `write` is done and its golden cases pass.
pub(super) const DONE: bool = true;

/// `axis_shaping.clamp_curvature` / `clamp_output_range` of an int: the nearest whole
/// number in range (`math.isnan(int)` raises for an int too large for a float).
fn clamp(value: &PyInt, low: i64, high: i64) -> Option<PyInt> {
    value.as_f64()?;
    Some(PyInt::from_i64(value.clamp(low, high)))
}

/// The node `_to_xml` returns (no `action-label` / `activation-mode`: the core adds them);
/// None: Python could not load or write this action.
pub(super) fn write(action: &Element, _ctx: &WriteCtx<'_>) -> Option<Element> {
    let id = read_action_id(action)?;
    let shape = read_string_or(action, "shape", "center")?;
    let shape = if ["center", "one-end"].contains(&shape.as_str()) {
        shape
    } else {
        "center".to_owned()
    };
    let gentle = read_string_or(action, "gentle-end", "start")?;
    let gentle = if ["start", "end"].contains(&gentle.as_str()) {
        gentle
    } else {
        "start".to_owned()
    };
    let curvature = clamp(
        &read_int_or(action, "curvature", PyInt::from_i64(0))?,
        -100,
        100,
    )?;
    let range = clamp(
        &read_int_or(action, "output-range", PyInt::from_i64(100))?,
        10,
        100,
    )?;
    let mut node = action_node("axis-sensitivity", &id);
    push_all(
        &mut node,
        [
            string_prop("shape", &shape),
            string_prop("gentle-end", &gentle),
            int_prop("curvature", &curvature),
            int_prop("output-range", &range),
        ],
    );
    Some(node)
}
