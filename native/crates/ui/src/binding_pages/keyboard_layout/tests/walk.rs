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
    // A key only the profile lists stays on the page, empty, after its last action's Delete,
    // Undo and Redo (KBD-REDO-LAST-ACTION): the setup is the golden's as it is.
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

/// KBD-REDO-LAST-ACTION: a key only the profile lists (not in the layout's order) stays on the
/// page, empty, after the Delete of its last action; Undo brings the action back and Redo
/// gives exactly what the Delete gave. The library's snapshot of an input with no actions is
/// not "none" (that is an input that is not in the profile), or Redo's restore would drop it.
#[test]
fn a_profile_only_key_stays_after_its_last_actions_delete_undo_and_redo() {
    let g = golden();
    let mut setup = g["scenarios"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"] == "edits_and_undo")
        .unwrap()["setup"]
        .clone();
    let seq = setup["inputs"][0]["sequences"][0].clone();
    setup["layout"]["order"] = json!([]);
    setup["inputs"] = json!([{"code": [57, false], "mode": "Default", "sequences": [seq]}]);
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    let mut m = ControlLayout::new(KeyboardPage::new(KFake::new(&setup, log)));
    m.page.b.merge_names = true;
    m.page.b.base.state.strict_library = true;
    m.page.load();
    m.rebuild();
    m.set_mode("Default");
    let key = key_row((57, false));
    let listed = |m: &Model| m.rows().iter().any(|r| r.key == key);
    let seqs = |m: &Model| m.page.b.base.inputs[0].seqs.len();
    assert!(listed(&m));
    assert!(m.delete_action(&key, 0).unwrap());
    assert!(listed(&m), "the key stays after the Delete");
    assert_eq!(seqs(&m), 0);
    m.undo().unwrap();
    assert!(listed(&m));
    assert_eq!(seqs(&m), 1, "Undo brings the action back");
    m.redo().unwrap();
    assert!(listed(&m), "the key stays after Redo, as after the Delete");
    assert_eq!(
        m.page.b.base.inputs.len(),
        1,
        "the input is still in the profile"
    );
    assert_eq!(seqs(&m), 0);
}
