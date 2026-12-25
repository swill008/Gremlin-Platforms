// SPDX-License-Identifier: GPL-3.0-only

//! The dump `test/unit/test_flow_value_steps.py` pins against the forms (16 S324; contract 3.2, 5.7): every declared
//! `ValueEditor::Number` of the registry as `native/crates/app/tests/data/box_values.json`,
//!
//! `{"values": [{"kind", "key", "step", "min", "max", "decimals", "scale"}, ...]}`
//!
//! `step`, `min` and `max` are the stored units the form's field uses (Tempo's seconds: `scale` does not enter),
//! `decimals` the places the box shows in its shown units, `scale` the shown units per stored unit (1000 for a
//! number shown in ms): the pin converts the form's places by it. The test only READS the committed file and compares it with the registry;
//! the ignored `write_box_values_pin` tool regenerates it, so a changed declaration shows up in the next commit.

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

fn pin_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../app/tests/data/box_values.json")
}

/// The pin file's text as the regenerate step writes it.
fn pin_text() -> String {
    let mut text = serde_json::to_string_pretty(&dump()).unwrap_or_default();
    text.push('\n');
    text
}

fn number_id(v: &Value) -> String {
    format!(
        "{}.{}",
        v["kind"].as_str().unwrap_or("?"),
        v["key"].as_str().unwrap_or("?")
    )
}

/// The registry's declared numbers equal the COMMITTED pin file, which this test only reads: a number
/// missing from the pin, one the pin has and the registry no longer declares, or a changed value fails
/// and is named. Regenerate the pin with the separate `write_box_values_pin` tool below.
///
/// Fails on the old code: before `box_values.json` was committed there was nothing to compare with, and
/// with a number taken out of the committed file the missing number is named.
#[test]
fn every_declared_number_is_dumped_for_the_form_pin() {
    let path = pin_path();
    let want = dump();
    assert_eq!(
        want["values"].as_array().map(Vec::len),
        Some(16),
        "the contract declares 16 numbers (3.2)"
    );
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "the pin {} is not committed ({e}); regenerate it with `cargo test -p gremlin_actions --test box_values_dump -- --ignored write_box_values_pin`",
            path.display()
        )
    });
    let have: Value = serde_json::from_str(&text)
        .unwrap_or_else(|e| panic!("the pin {} is not JSON: {e}", path.display()));
    let have_rows = have["values"].as_array().cloned().unwrap_or_default();
    let want_rows = want["values"].as_array().cloned().unwrap_or_default();
    let mut problems = Vec::new();
    for w in &want_rows {
        match have_rows.iter().find(|h| number_id(h) == number_id(w)) {
            None => problems.push(format!(
                "{} is declared but missing from the pin",
                number_id(w)
            )),
            Some(h) if h != w => {
                problems.push(format!("{} differs: pin {h}, registry {w}", number_id(w)));
            }
            Some(_) => {}
        }
    }
    for h in &have_rows {
        if !want_rows.iter().any(|w| number_id(w) == number_id(h)) {
            problems.push(format!(
                "{} is in the pin but no longer declared",
                number_id(h)
            ));
        }
    }
    assert!(
        problems.is_empty(),
        "box_values.json is out of date: {}",
        problems.join("; ")
    );
    assert_eq!(have, want);
    assert_eq!(
        text.replace("\r\n", "\n"),
        pin_text(),
        "the pin's text differs from what the regenerate step writes"
    );
}

/// The regenerate step (the `write_action_ids` pattern in `app/tests/action_guard.rs`): rewrites the pin
/// from the registry. Run it by hand when a declaration changes, then commit the file.
#[test]
#[ignore = "a tool: rewrites crates/app/tests/data/box_values.json"]
fn write_box_values_pin() {
    let path = pin_path();
    std::fs::write(&path, pin_text()).unwrap_or_else(|e| panic!("writing {}: {e}", path.display()));
}
