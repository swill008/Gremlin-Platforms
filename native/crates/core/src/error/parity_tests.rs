// SPDX-License-Identifier: GPL-3.0-only

//! Parity with the old program's `gremlin/error.py`: each Rust variant is the old program class of the same
//! name (the vJoy family included) and shows the old program's `.value` text.
//! Golden: `test/golden_files/parity_helpers_expected.json` (saved answers, kept by hand).
//! Known difference: the old program's `str(error)` is `repr(value)` (quoted); Rust shows the bare text.

use crate::error::GremlinError;

fn golden() -> serde_json::Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/parity_helpers_expected.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).expect("parity_helpers_expected.json"))
        .expect("valid JSON")
}

fn make(class: &str, text: &str) -> GremlinError {
    let t = text.to_owned();
    match class {
        "GremlinError" => GremlinError::gremlin(t),
        "ProfileError" => GremlinError::profile(t),
        "KeyboardError" => GremlinError::keyboard(t),
        "MouseError" => GremlinError::mouse(t),
        "MissingImplementationError" => GremlinError::missing_implementation(t),
        "VJoyError" => GremlinError::vjoy(t),
        "VJoyBusyError" => GremlinError::VJoyBusy(t),
        "VJoyConcurrencyError" => GremlinError::vjoy_concurrency(t),
        "PluginError" => GremlinError::plugin(t),
        other => panic!("no Rust variant for {other}"),
    }
}

#[test]
fn every_python_error_class_has_a_variant_with_the_same_text_and_vjoy_family() {
    let golden = golden();
    let rows = golden["errors"].as_array().expect("errors");
    assert!(rows.len() >= 45);
    for row in rows {
        let class = row["class"].as_str().expect("class");
        let value = row["value"].as_str().expect("value");
        let error = make(class, value);
        assert_eq!(error.to_string(), value, "{class}");
        assert_eq!(
            error.is_vjoy(),
            row["is_vjoy"].as_bool().expect("flag"),
            "{class}"
        );
    }
}
