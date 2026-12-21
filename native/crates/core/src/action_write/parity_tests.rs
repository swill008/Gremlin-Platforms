// SPDX-License-Identifier: GPL-3.0-only

//! Parity with the old program's `util.parse_bool(value, False)`: what it answers, or an error
//! (`ProfileError`, or `ValueError` for a "numeric" text `int()` cannot read).

use super::parse_bool;

fn golden() -> serde_json::Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/parity_helpers_expected.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).expect("parity_helpers_expected.json"))
        .expect("valid JSON")
}

#[test]
fn parse_bool_is_what_python_answered() {
    let golden = golden();
    let rows = golden["bools"].as_array().expect("bools");
    assert!(rows.len() > 30);
    for row in rows {
        let text = row[0].as_str().expect("text");
        let want = row[1].as_bool();
        assert_eq!(parse_bool(Some(text)), want, "{row}");
    }
}
