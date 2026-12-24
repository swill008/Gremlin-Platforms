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
    let setup = g.data["scenarios"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"] == "edits_and_undo")
        .unwrap()["setup"]
        .clone();
    // A key only the profile lists stays on the page, empty, after its last action's Delete,
    // Undo and Redo (KBD-REDO-LAST-ACTION): the setup is the golden's as it is, but for its
    // module file's layout, read as the program reads it (`HeldLayouts::layout_for`
    // normalises), since an Undo reads the held layout back (B1).
    let mut setup = setup;
    setup["layout"] = gremlin_core::held_layouts::normalize_layout(&setup["layout"]).to_value();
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
