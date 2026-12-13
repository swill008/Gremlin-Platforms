// SPDX-License-Identifier: GPL-3.0-only

//! Parity with Python `gremlin.log_level.normalize_level` over a wider list than the debug
//! golden (Unicode case and white space edges).

use super::normalize_level;

fn golden() -> serde_json::Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/parity_helpers_expected.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).expect("parity_helpers_expected.json"))
        .expect("valid JSON")
}

#[test]
fn normalize_level_is_what_python_answered() {
    let golden = golden();
    let rows = golden["levels"].as_array().expect("levels");
    assert!(rows.len() > 30);
    for row in rows {
        assert_eq!(
            normalize_level(row[0].as_str()),
            row[1].as_str().expect("want"),
            "{row}"
        );
    }
}
