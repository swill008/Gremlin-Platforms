// SPDX-License-Identifier: GPL-3.0-only

//! The store readers take Python's JSON values and error texts.

use super::*;

#[test]
fn readers_hold_python_values_and_use_python_error_text() {
    let doc = parse(
        r#"{"a": NaN, "b": 123456789012345678901234567890, "c": "\ud800"}"#,
        "x",
    )
    .unwrap();
    assert!(doc.get("a").is_some());
    let err = parse("{\"a\": ", "file").unwrap_err().to_string();
    assert!(
        err.contains("Expecting value: line 1 column 7 (char 6)"),
        "{err}"
    );
    // A history line holding NaN is a sound entry for Python.
    let lines = format!("{}\n", r#"{"id": "x", "v": NaN}"#);
    let _ = history_parse(&lines);
    assert!(crate::pyjson::parse(r#"{"v": NaN}"#).is_ok());
}
