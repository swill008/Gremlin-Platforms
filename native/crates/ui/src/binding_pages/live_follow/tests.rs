// SPDX-License-Identifier: GPL-3.0-only

//! Against the real Python `gremlin.ui.live_follow` (golden.json, `testdata/gen_golden.py`).

use serde_json::{json, Value};

use super::*;

#[test]
fn live_inputs_match_python() {
    let g: Value = serde_json::from_str(include_str!("testdata/golden.json")).unwrap();
    let mut live: LiveInputs<String> = LiveInputs::new();
    for step in g["steps"].as_array().unwrap() {
        let c = step["call"].as_array().unwrap();
        let key = |i: usize| c[i].as_str().unwrap().to_owned();
        let got = match c[0].as_str().unwrap() {
            "index" => json!(live.index(&key(1), c[2].as_str().unwrap())),
            "known" => json!(live.known(&key(1))),
            "value_of" => json!(live.value_of(&key(1))),
            "kind_at" => json!(live.kind_at(c[1].as_i64().unwrap())),
            "value_at" => json!(live.value_at(c[1].as_i64().unwrap())),
            "set" => {
                live.set(&key(1), c[2].as_str().unwrap(), c[3].as_f64().unwrap());
                Value::Null
            }
            other => panic!("{other}"),
        };
        assert_eq!(got, step["ret"], "{c:?}");
    }
}

#[test]
fn follows_matches_python_over_the_whole_grid() {
    let g: Value = serde_json::from_str(include_str!("testdata/golden.json")).unwrap();
    let grid = g["grid"].as_array().unwrap();
    assert_eq!(grid.len(), 4 * 5 * 4 * 2 * 2 * 2 * 2);
    for row in grid {
        let r = row.as_array().unwrap();
        let state = FollowState {
            input_highlighting: r[4].as_bool().unwrap(),
            suspended: r[5].as_bool().unwrap(),
            runtime_active: r[6].as_bool().unwrap(),
        };
        let got = follows(
            r[0].as_str().unwrap(),
            r[1].as_f64().unwrap(),
            r[2].as_f64().unwrap(),
            r[3].as_bool().unwrap(),
            state,
        );
        assert_eq!(json!(got), r[7], "{r:?}");
    }
}
