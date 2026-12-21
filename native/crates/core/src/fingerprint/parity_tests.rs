// SPDX-License-Identifier: GPL-3.0-only

//! Parity with the old program's `device_class.device_kind` (id and name, no module file) over the
//! built-in ids, the fixed names, vJoy and Xbox output names, and the live vJoy list.

use super::device_kind;

fn golden() -> serde_json::Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/parity_helpers_expected.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).expect("parity_helpers_expected.json"))
        .expect("valid JSON")
}

#[test]
fn device_kind_is_what_python_answered() {
    let golden = golden();
    let live = golden["live_vjoy"].as_str().expect("live").to_owned();
    let is_live = |key: &str| key == live;
    let rows = golden["device_kinds"].as_array().expect("rows");
    assert!(rows.len() > 200);
    for row in rows {
        let guid = row["guid"].as_str().unwrap_or("");
        let name = row["name"].as_str().expect("name");
        assert_eq!(
            device_kind(guid, name, &is_live),
            row["kind"].as_str().expect("kind"),
            "{row}"
        );
    }
}
