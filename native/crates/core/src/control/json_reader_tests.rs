// SPDX-License-Identifier: GPL-3.0-only

#[test]
fn requests_follow_python_json_loads() {
    // json.loads takes big ints and lone surrogates, parse_constant refuses NaN.
    let refused = crate::pyjson::parse_refusing_constants(r#"{"a": NaN}"#);
    assert_eq!(refused.unwrap_err(), "NaN is not valid JSON");
    assert!(crate::pyjson::parse_refusing_constants(
        r#"{"call": "t.text", "n": 123456789012345678901234567890, "s": "\ud800"}"#
    )
    .is_ok());
}
