// SPDX-License-Identifier: GPL-3.0-only

use super::*;
use serde_json::json;

#[test]
fn stored_text_numbers_are_read_as_python() {
    assert_eq!(py_float(&json!("1_0.5")), Some(10.5));
    assert_eq!(py_int_or_zero(Some(&json!("1_0"))), 10);
    assert_eq!(py_int_or_zero(Some(&json!("\u{ff17}"))), 7);
}
