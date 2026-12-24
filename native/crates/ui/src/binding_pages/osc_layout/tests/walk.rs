// SPDX-License-Identifier: GPL-3.0-only

//! Journey j11 on Rust: seeded random walks over the OSC page (see `random_walk.rs`).

use std::cell::RefCell;
use std::rc::Rc;

use super::*;
use crate::binding_pages::random_walk::{exact, run_all};
use crate::binding_pages::testkit::Log;

#[test]
fn random_walk_osc() {
    let g = golden();
    let setup = g.data["scenarios"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"] == "layout_edits_and_undo")
        .unwrap()["setup"]
        .clone();
    let counts = run_all(
        "OSC",
        || {
            let log: Log = Rc::new(RefCell::new(Vec::new()));
            ControlLayout::new(OscPage::new(OFake::new(&setup, log)))
        },
        |_m, _rng| {
            // OSC inputs are added by the OSC device management model, not this page.
            Ok(())
        },
        exact,
    );
    assert!(counts.steps >= 5 * crate::binding_pages::random_walk::STEPS / 5);
}
