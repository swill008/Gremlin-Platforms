// SPDX-License-Identifier: GPL-3.0-only

//! The dump `test/unit/test_flow_value_steps.py` pins against the forms (16 S324; contract 3.2, 5.7): every declared
//! `ValueEditor::Number` of the registry as `native/crates/app/tests/data/box_values.json`,
//!
//! `{"values": [{"kind", "key", "step", "min", "max", "decimals", "scale"}, ...]}`
//!
//! `step`, `min` and `max` are the stored units the form's field uses (Tempo's seconds: `scale` does not enter),
//! `decimals` the places the box shows in its shown units, `scale` the shown units per stored unit (1000 for a
//! number shown in ms): the pin converts the form's places by it. The file is written when it differs, so a changed declaration shows up in
//! the next commit, and read back so the writing is checked.

use std::path::PathBuf;

use serde_json::{json, Value};

use gremlin_actions::registry;
use gremlin_core::action_registry::ValueEditor;

fn dump() -> Value {
    let values: Vec<Value> = registry::declarations()
        .iter()
        .flat_map(|d| {
            d.box_values.iter().filter_map(move |v| match v.editor {
                ValueEditor::Number {
                    step,
                    min,
                    max,
                    decimals,
                    scale,
                    ..
                } => Some(json!({
                    "kind": d.tag,
                    "key": v.key,
                    "step": step,
                    "min": min,
                    "max": max,
                    "decimals": decimals,
                    "scale": scale,
                })),
                _ => None,
            })
        })
        .collect();
    json!({ "values": values })
}

/// Fails on the old code: no test wrote the dump, so `test_flow_value_steps.py` had nothing to read.
#[test]
fn every_declared_number_is_dumped_for_the_form_pin() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../app/tests/data/box_values.json");
    let want = dump();
    assert_eq!(
        want["values"].as_array().map(Vec::len),
        Some(16),
        "the contract declares 16 numbers (3.2)"
    );
    let mut text = serde_json::to_string_pretty(&want).unwrap_or_default();
    text.push('\n');
    let same = std::fs::read_to_string(&path).is_ok_and(|have| have.replace("\r\n", "\n") == text);
    if !same {
        std::fs::write(&path, &text).unwrap_or_else(|e| panic!("writing {}: {e}", path.display()));
    }
    let back: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap_or_default())
        .unwrap_or(Value::Null);
    assert_eq!(back, want);
}
