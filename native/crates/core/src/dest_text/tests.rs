// SPDX-License-Identifier: GPL-3.0-only

use std::cell::RefCell;

use serde_json::Value;

use super::*;

fn golden() -> Value {
    crate::pyjson::parse(include_str!("testdata/golden.json")).unwrap()
}

struct Fake {
    g: Value,
    logged: RefCell<Vec<String>>,
}

impl DestFacts for Fake {
    fn vjoy_module_name(&self, vjoy_id: i64) -> String {
        self.g["modules"][vjoy_id.to_string()]["name"]
            .as_str()
            .unwrap_or("")
            .to_owned()
    }
    fn vjoy_claim(&self, vjoy_id: i64) -> Value {
        let index = self.g["modules"][vjoy_id.to_string()]["claim"]
            .as_u64()
            .unwrap_or(0);
        self.g["claims"][usize::try_from(index).unwrap()].clone()
    }
    fn gremlin_error(&self, text: &str) {
        self.logged.borrow_mut().push(text.to_owned());
    }
}

fn expect(case: &Value, got: Result<Value, PyRaise>) {
    match got {
        Ok(v) => assert_eq!(
            Some(&v),
            case.get("ids").or_else(|| case.get("text")),
            "{case}"
        ),
        Err(e) => assert_eq!(
            case["raised"],
            serde_json::json!([e.class, e.text]),
            "{case}"
        ),
    }
}

#[test]
fn claim_ids_match_python() {
    let g = golden();
    let cases = g["claim_ids"].as_array().unwrap();
    assert!(cases.len() > 60);
    for case in cases {
        let claim = &g["claims"][usize::try_from(case["claim"].as_u64().unwrap()).unwrap()];
        let kind = case["kind"].as_str().unwrap();
        let got =
            claim_ids(claim, kind).map(|v| Value::Array(v.into_iter().map(int_json).collect()));
        expect(case, got);
    }
}

#[test]
fn a_bare_number_bucket_raises_type_error() {
    let claim = serde_json::json!({"buttons": 5});
    let err = claim_ids(&claim, "button").unwrap_err();
    assert_eq!(err.class, "TypeError");
    assert_eq!(err.text, "'int' object is not iterable");
}

#[test]
fn vjoy_dest_short_matches_python() {
    let g = golden();
    let fake = Fake {
        g: g.clone(),
        logged: RefCell::default(),
    };
    for case in g["vjoy"].as_array().unwrap() {
        let got = vjoy_dest_short(
            &fake,
            case["id"].as_i64().unwrap(),
            case["type"].as_i64().unwrap(),
            case["control"].as_i64().unwrap(),
        );
        expect(case, got.map(Value::String));
    }
    assert!(fake.logged.borrow().is_empty());
}

#[test]
fn xbox_dest_short_matches_python_and_logs_unknown_targets() {
    let g = golden();
    let fake = Fake {
        g: g.clone(),
        logged: RefCell::default(),
    };
    for case in g["xbox"].as_array().unwrap() {
        fake.logged.borrow_mut().clear();
        let text = xbox_dest_short(
            &fake,
            case["pad"].as_i64().unwrap(),
            case["target"].as_str().unwrap(),
        );
        assert_eq!(Value::String(text), case["text"], "{case}");
        assert_eq!(
            serde_json::json!(*fake.logged.borrow()),
            case["logged"],
            "{case}"
        );
    }
}

#[test]
fn int_of_str_reads_like_python() {
    assert_eq!(int_of_str(" 4 "), Some(4));
    assert_eq!(int_of_str("1_0"), Some(10));
    assert_eq!(int_of_str("1__1"), None);
    assert_eq!(int_of_str("_1"), None);
    assert_eq!(int_of_str("-3"), Some(-3));
    assert_eq!(int_of_str("\u{663}"), Some(3));
    assert_eq!(
        int_of_str("123456789012345678901234"),
        Some(123_456_789_012_345_678_901_234)
    );
    assert_eq!(int_of_str("x"), None);
    assert_eq!(int_of_str(""), None);
}
