// SPDX-License-Identifier: GPL-3.0-only

//! Parity with Python `unknown_action.unknown_note`, the text of the Unknown Action's warning
//! (and of the editor's note, which has no Rust owner yet: the editor is still Python).

use super::unknown_note;

fn golden() -> serde_json::Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/parity_helpers_expected.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).expect("parity_helpers_expected.json"))
        .expect("valid JSON")
}

#[test]
fn unknown_note_is_what_python_wrote() {
    let golden = golden();
    for row in golden["unknown_notes"].as_array().expect("notes") {
        assert_eq!(
            unknown_note(row[0].as_str().expect("tag")),
            row[1].as_str().expect("text")
        );
    }
}
