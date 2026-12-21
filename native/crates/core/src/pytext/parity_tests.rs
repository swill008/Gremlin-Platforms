// SPDX-License-Identifier: GPL-3.0-only

//! Parity with the old program's `gremlin.common.natural_key`: sorting the golden's strings gives
//! the old program's order.

use crate::pytext::natural_key;

fn golden() -> serde_json::Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/parity_helpers_expected.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).expect("parity_helpers_expected.json"))
        .expect("valid JSON")
}

#[test]
fn natural_key_sorts_as_python() {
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
    sorted.sort_by_key(|s| natural_key(s));
    assert_eq!(sorted, strings("natural_sorted"));
}
