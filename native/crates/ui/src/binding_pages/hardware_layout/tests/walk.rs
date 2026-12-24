// SPDX-License-Identifier: GPL-3.0-only

//! Journey j11 on Rust: seeded random walks over the Device Bindings page (see `random_walk.rs`).

use std::cell::RefCell;
use std::rc::Rc;

use super::*;
use crate::binding_pages::random_walk::{exact, run_all};
use crate::binding_pages::testkit::Log;

#[test]
fn random_walk_hardware() {
    let g = golden();
    let setup = g.data["scenarios"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"] == "edits_and_undo")
        .unwrap()["setup"]
        .clone();
    let counts = run_all(
        "Device Bindings",
        || {
            let log: Log = Rc::new(RefCell::new(Vec::new()));
            let mut m = ControlLayout::new(HardwarePage::new(HFake::new(&setup, log)));
            m.page.b.base.state.strict_library = true;
            // The page shows the scenario's device, as the golden's first step does: a layout
            // is held for a device, and an Undo reads it back from there (B1).
            m.set_device(DEV, "Stick A");
            m.rebuild();
            m
        },
        |_m, _rng| {
            // The Device Bindings page has no Add: its inputs come with the device.
            Ok(())
        },
        exact,
    );
    assert!(counts.steps >= 5 * crate::binding_pages::random_walk::STEPS / 5);
}
