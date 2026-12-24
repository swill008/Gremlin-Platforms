// SPDX-License-Identifier: GPL-3.0-only

//! Journey j11 on Rust: seeded random walks over the Control (shared engine) page (see `random_walk.rs`).

use std::cell::RefCell;
use std::rc::Rc;

use super::*;
use crate::binding_pages::random_walk::{exact, run_all};
use crate::binding_pages::testkit::Log;

#[test]
fn random_walk_control() {
    let g = golden();
    let setup = g.data["scenarios"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"] == "edits_and_undo")
        .unwrap()["setup"]
        .clone();
    let counts = run_all(
        "Control (shared engine)",
        || {
            let log: Log = Rc::new(RefCell::new(Vec::new()));
            let mut m = ControlLayout::new(FakePage::new(&setup, log));
            m.page.state.strict_library = true;
            m.rebuild();
            m
        },
        |m, rng| {
            // A page's add: the store gains a control in one Undo step.
            let id = 100 + rng.below(1000) as i64;
            let kind = ["button", "axis", "hat"][rng.below(3)];
            let name = format!("{kind} {id}");
            if m.page
                .items
                .iter()
                .any(|i| i["id"] == id && i["kind"] == kind)
            {
                return Ok(());
            }
            let item = serde_json::json!({"kind": kind, "id": id, "group": "", "system_name": name, "second_name": "", "label": "", "row_title": name, "choice_label": name});
            m.apply(&format!("Add {name}"), |page| {
                page.items.push(item);
                Ok(())
            })
            .map(|_| ())
        },
        exact,
    );
    assert!(counts.steps >= 5 * crate::binding_pages::random_walk::STEPS / 5);
}
