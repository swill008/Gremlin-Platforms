// SPDX-License-Identifier: GPL-3.0-only

//! Parity with Python `gremlin.common.natural_key` for the keyboard layout's copy.

use super::natural_cmp;

fn golden() -> serde_json::Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/parity_helpers_expected.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).expect("parity_helpers_expected.json"))
        .expect("valid JSON")
}

#[test]
fn natural_cmp_sorts_as_python() {
    let golden = golden();
    let strings = |name: &str| -> Vec<String> {
        golden[name]
            .as_array()
            .expect(name)
            .iter()
            .map(|v| v.as_str().expect("text").to_owned())
            .collect()
    };
    let mut sorted = strings("natural_inputs");
    sorted.sort_by(|a, b| natural_cmp(a, b));
    assert_eq!(sorted, strings("natural_sorted"));
}
