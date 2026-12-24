// SPDX-License-Identifier: GPL-3.0-only

//! Journey j11 on Rust over the OSC page's real owners: seeded random walks
//! (`binding_pages/random_walk.rs`) through the page's rules over this backend, with OSC's rows
//! in the rows owner, the feedback rows in the file owner and Add made on the owner as the OSC
//! management window makes it (an edit the page turns into an Undo step).

use super::*;
use crate::binding_pages::control_layout::ControlLayout;
use crate::binding_pages::osc_layout::OscPage;
use crate::binding_pages::random_walk::{exact, run_all, STEPS};

#[test]
fn random_walk_osc_over_the_real_owners() {
    let counts = run_all(
        "OSC (Rust backend)",
        || ControlLayout::new(OscPage::new(Rig::walking().backend)),
        |m, rng| {
            // `add_input`, then the edit note and `oscDeviceModified` (changed).
            let mode = ["button", "axis", "encoder"][rng.below(3)];
            let address = format!("/walk{}", rng.below(30));
            let settings = json!({"address": address, "mode": mode});
            let device = Arc::clone(m.page.b.device());
            let (row, error) = device.add_input(settings.as_object().unwrap());
            if row.is_some() && error.is_empty() {
                device.announce("Add input");
                m.on_osc_modified();
            }
            Ok(())
        },
        exact,
    );
    assert!(counts.steps >= 5 * STEPS, "{counts:?}");
    assert!(
        counts.by_op.get("add").copied().unwrap_or(0) > 0,
        "the seeds added inputs: {counts:?}"
    );
}

/// The same walk with the program's own notices coming between the steps: the file read
/// again, OSC's rows changed, a feedback write, the Logical Device changed.
#[test]
fn random_walk_osc_with_the_program_s_notices_between_steps() {
    let counts = run_all(
        "OSC (Rust backend, notices)",
        || ControlLayout::new(OscPage::new(Rig::walking().backend)),
        |m, rng| {
            match rng.below(4) {
                0 => m.on_file_read(),
                1 => m.on_feedback_changed(),
                2 => m.on_logical_changed(),
                _ => m.on_osc_modified(),
            }
            Ok(())
        },
        exact,
    );
    assert!(counts.steps >= 5 * STEPS, "{counts:?}");
}

/// The walk with the page's profile questions answered by PG-P's real `RustLayoutProfile`
/// over an open profile (its shared test world), not the scenario fake.
#[test]
fn random_walk_osc_over_the_real_layout_profile() {
    use crate::backends::layout_profile::test_world::{repo_file, TestWorld};
    let xml = repo_file("test/golden_files/profile/devices_mixed.xml");
    let counts = run_all(
        "OSC (Rust backend, real profile)",
        || {
            let world = TestWorld::from_xml(&xml);
            let rig = Rig::walking();
            // The program's wiring (app install.rs): the backend's restore is kept first (B1).
            let profile = world.profile(UUID_OSC);
            crate::backends::osc_layout::keep_restore(&profile, &rig.parts);
            let backend = rig.backend_over(profile);
            ControlLayout::new(OscPage::new(backend))
        },
        |m, rng| {
            let mode = ["button", "axis"][rng.below(2)];
            let address = format!("/walk{}", rng.below(30));
            let settings = json!({"address": address, "mode": mode});
            let device = Arc::clone(m.page.b.device());
            let (row, error) = device.add_input(settings.as_object().unwrap());
            if row.is_some() && error.is_empty() {
                device.announce("Add input");
                m.on_osc_modified();
            }
            Ok(())
        },
        exact,
    );
    assert!(counts.steps >= 5 * STEPS, "{counts:?}");
}
