// SPDX-License-Identifier: GPL-3.0-only

//! Journey j11 on Rust: seeded random walks over the Keyboard page (see `random_walk.rs`).

use std::cell::RefCell;
use std::rc::Rc;

use super::*;
use crate::binding_pages::random_walk::{exact, run_all};
use crate::binding_pages::testkit::Log;

#[test]
fn random_walk_keyboard() {
    let g = golden();
    let setup = g["scenarios"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"] == "edits_and_undo")
        .unwrap()["setup"]
        .clone();
    // Every key the profile has is on the layout's list, as Add Key leaves it. (A key only the
    // profile lists vanishes at Redo of its last action's Delete: the library's restore of
    // "no actions" drops the input, as Python's does. Reported, not changed here.)
    let mut setup = setup;
    let mut order: Vec<Value> = setup["layout"]["order"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    for input in setup["inputs"].as_array().unwrap() {
        let code = input["code"].as_array().unwrap();
        let key = format!(
            "key:{}",
            key_id(code[0].as_i64().unwrap(), code[1].as_bool().unwrap())
        );
        if !order.iter().any(|o| o.as_str() == Some(&key)) {
            order.push(json!(key));
        }
    }
    setup["layout"]["order"] = Value::Array(order);
    let counts = run_all(
        "Keyboard",
        || {
            let log: Log = Rc::new(RefCell::new(Vec::new()));
            let mut m = ControlLayout::new(KeyboardPage::new(KFake::new(&setup, log)));
            m.page.b.merge_names = true;
            m.page.b.base.state.strict_library = true;
            m.page.load();
            m
        },
        |m, rng| {
            let keys = setup["keys"].as_array().unwrap();
            let k = &keys[rng.below(keys.len())];
            let code = [
                k["scan"].as_i64().unwrap(),
                i64::from(k["ext"].as_bool().unwrap()),
            ];
            m.add_key(&code, "").map(|_| ())
        },
        exact,
    );
    assert!(counts.steps >= 5 * crate::binding_pages::random_walk::STEPS / 5);
}
