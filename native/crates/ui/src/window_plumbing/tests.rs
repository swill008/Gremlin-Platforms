// SPDX-License-Identifier: GPL-3.0-only

//! The rules against the real Python modules (golden.json, written by
//! `testdata/gen_golden.py` over the frozen copies in `testdata/`).

use serde_json::Value;

use super::*;

fn golden() -> Value {
    serde_json::from_str(include_str!("testdata/golden.json")).expect("golden.json")
}

fn s(v: &Value) -> &str {
    v.as_str().expect("text")
}

#[test]
fn titles_match_python() {
    let g = golden();
    let t = &g["titles"];
    assert_eq!(s(&t["program"]), titles::PROGRAM);
    let rows = t["format"].as_array().expect("rows");
    assert!(rows.len() > 20);
    for row in rows {
        assert_eq!(
            titles::format_title(s(&row[0]), s(&row[1])),
            s(&row[2]),
            "format_title({:?}, {:?})",
            row[0],
            row[1]
        );
    }
    assert_eq!(
        titles::program_title("1.0.30"),
        "Gremlin-Platforms R2 1.0.30"
    );
}
