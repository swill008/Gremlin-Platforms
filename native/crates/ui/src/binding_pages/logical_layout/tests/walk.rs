// SPDX-License-Identifier: GPL-3.0-only

//! Journey j11 on Rust: seeded random walks over the Logical Device page (see `random_walk.rs`).

use std::cell::RefCell;
use std::rc::Rc;

use super::*;
use crate::binding_pages::random_walk::{run_all, writers_by_count};
use crate::binding_pages::testkit::Log;

#[test]
fn random_walk_logical() {
    let g = golden();
    let setup = g.data["scenarios"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"] == "writers_and_axis_settings")
        .unwrap()["setup"]
        .clone();
    let counts = run_all(
        "Logical Device",
        || {
            let log: Log = Rc::new(RefCell::new(Vec::new()));
            let mut m = ControlLayout::new(LogicalPage::new(Fake::new(&setup, log)));
            m.page.b.base.state.strict_library = true;
            m.rebuild();
            m
        },
        |m, rng| {
            let kind = ["button", "axis", "hat"][rng.below(3)];
            let n = 1 + rng.below(3) as i64;
            m.add_many(kind, n, "", "")
        },
        writers_by_count,
    );
    assert!(
        counts.by_op.get("add").copied().unwrap_or(0) > 0,
        "{counts:?}"
    );
}
