// SPDX-License-Identifier: GPL-3.0-only

//! Parity with the old program's `util.clamp`.

use super::clamp;

fn golden() -> serde_json::Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/parity_helpers_expected.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).expect("parity_helpers_expected.json"))
        .expect("valid JSON")
}

#[test]
fn clamp_is_what_python_answered() {
    let golden = golden();
    for row in golden["clamps"].as_array().expect("clamps") {
        let n = |i: usize| row[i].as_f64().expect("number");
        assert_eq!(clamp(n(0), n(1), n(2)), n(3), "{row}");
    }
}
