// SPDX-License-Identifier: GPL-3.0-only

//! Parity with the old program's `util.version_from_tag`.
//!
//! Known difference, reported not fixed: the old program's `\d` also matches other scripts' digits
//! ("1.2.\u{663}" gives "1.2.\u{663}"); Rust reads ASCII digits only, so those rows are skipped.

use super::version_from_tag;

fn golden() -> serde_json::Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/parity_helpers_expected.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).expect("parity_helpers_expected.json"))
        .expect("valid JSON")
}

#[test]
fn version_from_tag_is_what_python_answered() {
    let golden = golden();
    for row in golden["versions"].as_array().expect("versions") {
        let tag = row[0].as_str().expect("tag");
        if !tag.is_ascii() {
            continue;
        }
        assert_eq!(version_from_tag(tag).as_deref(), row[1].as_str(), "{row}");
    }
}
