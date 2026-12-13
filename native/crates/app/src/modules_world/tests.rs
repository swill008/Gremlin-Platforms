// SPDX-License-Identifier: GPL-3.0-only

//! What Home's cards ask of the program, over the test-mode runtime (G6, TMP-319): the vJoy
//! "in use elsewhere" answer, the claimed values and the last-change rule, the typing check,
//! the saved divider and the last-line direction rule.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::path::PathBuf;

use gremlin_core::modules::Claim;
use gremlin_ui::backends::hardware_host::RustHardwareHost;
use gremlin_ui::backends::hidhide::PlacementSplits;
use gremlin_ui::backends::modules::ModulesWorld;
use gremlin_ui::window_placement::BackendStore;

use super::*;
use crate::program_screens::tests::{world, World};
use crate::program_screens::{
    install_device_names, install_hardware, install_owners, DeviceNames,
};
use crate::search_health;

struct Parts {
    w: World,
    profile: Arc<ProfileHost>,
    names: DeviceNames,
    owners: Arc<ProgramOwners>,
    hardware: Arc<RustHardwareHost>,
}

fn parts(tag: &str) -> Parts {
    let w = world(tag);
    let profile = search_health::install_program(
        &w.runtime,
        &w.config,
        &w.notices,
        Some(&w.folders),
        &w.clock,
    )
    .expect("the open profile");
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let names = install_device_names(&w.runtime, &w.config, &w.notices, &profile, &root)
        .expect("the device names");
    let owners = install_owners(&w.runtime, &w.notices, &profile).expect("the owners");
    let hardware = install_hardware(
        &w.runtime,
        &w.notices,
        &profile,
        &owners,
        &w.clock,
        &w.folders,
        &root,
        true,
    )
    .expect("the hardware host");
    Parts {
        w,
        profile,
        names,
        owners,
        hardware,
    }
}

/// A world with its own placement over the program's settings (as `install_modules` builds it).
fn make(p: &Parts, typing: bool) -> ProgramModulesWorld {
    let placement = crate::main_window::AppPlacement {
        config: Arc::clone(&p.w.config),
        main_window: Arc::default(),
    };
    ProgramModulesWorld::new(
        p.w.runtime.engine().expect("engine"),
        Arc::clone(p.w.runtime.devices().expect("devices")),
        Arc::clone(&p.profile),
        Arc::clone(&p.names.aliases),
        Arc::clone(&p.owners),
        Arc::clone(&p.w.notices),
        Arc::clone(p.w.runtime.activity().expect("activity")),
        Arc::clone(&p.hardware),
        p.w.dir.clone(),
        Seams {
            splits: Arc::new(PlacementSplits(Arc::new(BackendStore(Arc::new(placement))))),
            typing: Arc::new(move || typing),
        },
    )
}

/// Fails on old code: the divider was kept in the world's own memory, so a world built later
/// (the next start) read the default again.
#[test]
fn the_home_divider_is_kept_in_the_programs_settings() {
    let p = parts("split");
    assert_eq!(make(&p, false).split_ratio(0.5), 0.5);
    make(&p, false).save_split(0.37).unwrap();
    assert_eq!(make(&p, false).split_ratio(0.5), 0.37);
    p.w.finish();
}

/// Fails on old code: `typing_in_a_text_box` answered false whatever the window held.
#[test]
fn typing_in_a_text_box_asks_the_window_side() {
    let p = parts("typing");
    assert!(make(&p, true).typing_in_a_text_box());
    assert!(!make(&p, false).typing_in_a_text_box());
    p.w.finish();
}

/// Fails on old code: `last_from_hid` answered false for every direction, so an input card
/// never used the module events for its last line.
#[test]
fn only_an_output_card_never_reads_the_hardware_for_its_last_line() {
    let p = parts("direction");
    let w = make(&p, false);
    for direction in ["source", "", "Source", "both"] {
        assert!(w.last_from_hid(direction), "{direction:?}");
    }
    for direction in ["dest", "target", "output", " Output "] {
        assert!(!w.last_from_hid(direction), "{direction:?}");
    }
    p.w.finish();
}

/// Fails on old code: `vjoy_in_use_elsewhere` answered false, so "vJoy in use by another
/// program" never showed on a vJoy card.
#[test]
fn a_vjoy_another_program_holds_shows_on_its_card() {
    let p = parts("elsewhere");
    let w = make(&p, false);
    assert!(!w.vjoy_in_use_elsewhere(1));
    p.w.runtime
        .engine()
        .expect("engine")
        .test_fakes()
        .vjoy
        .set_busy(1, true);
    assert!(w.vjoy_in_use_elsewhere(1));
    // Not a vJoy number: no.
    assert!(!w.vjoy_in_use_elsewhere(-1));
    assert!(!w.vjoy_in_use_elsewhere(0));
    p.w.finish();
}

/// Fails on old code: `vjoy_state` answered null and `dest_last_change` none, so the line of
/// the last output change stayed empty. Nothing is held outside a Run, so the state is empty
/// (a viewer never opens a device); the snapshot's text is the triples `dest_poll` keeps.
#[test]
fn the_output_state_and_its_last_change_travel_as_triples() {
    let p = parts("state");
    let w = make(&p, false);
    let claim = Claim {
        buttons: [1].into(),
        axes: [1].into(),
        ..Claim::default()
    };
    assert_eq!(w.vjoy_state(1, &claim), json!([]));
    let before = state_json(&[(Kind::Axis, 1, 0.0), (Kind::Button, 1, 0.0)]);
    assert_eq!(before, json!([["axis", 1, 0.0], ["button", 1, 0.0]]));
    let after = state_json(&[(Kind::Axis, 1, 0.0), (Kind::Button, 1, 1.0)]);
    assert_eq!(
        w.dest_last_change(&before, &after),
        Some(("button".to_owned(), 1))
    );
    // `dest_poll` gives `{}` for no earlier snapshot: no change.
    assert_eq!(w.dest_last_change(&json!({}), &after), None);
    assert_eq!(w.dest_last_change(&after, &json!([])), None);
    p.w.finish();
}
