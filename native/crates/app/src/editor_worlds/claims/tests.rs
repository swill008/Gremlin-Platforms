// SPDX-License-Identifier: GPL-3.0-only

//! The first-claimed-output rule over a fake claim source, and over the test-mode engine
//! (fake vJoy driver, the behaviour suite's vJoy 1 output module).

use std::collections::BTreeSet;
use std::fs;
use std::sync::Arc;

use gremlin_core::event::InputType;
use gremlin_core::modules::{Claim, Kind};
use gremlin_core::profile_model::VjoyInput;

use super::*;

fn claim(buttons: &[u32], axes: &[u32], hats: &[u32]) -> Claim {
    Claim {
        buttons: buttons.iter().copied().collect(),
        axes: axes.iter().copied().collect(),
        hats: hats.iter().copied().collect(),
        ..Claim::default()
    }
}

struct Fake {
    modules: Vec<(u32, Claim)>,
    outputs: Vec<u32>,
    /// (axes, buttons, hats) the driver has of every device.
    driver: (u32, u32, u32),
}

impl ClaimSource for Fake {
    fn modules(&self) -> Vec<(u32, Claim)> {
        self.modules.clone()
    }

    fn outputs(&self) -> Vec<u32> {
        self.outputs.clone()
    }

    fn driver_ids(&self, _vjoy_id: u32, kind: Kind) -> BTreeSet<u32> {
        let count = match kind {
            Kind::Axis => self.driver.0,
            Kind::Button => self.driver.1,
            Kind::Hat => self.driver.2,
            Kind::Key => 0,
        };
        (1..=count).collect()
    }
}

fn used(vjoy_id: i64, input_type: InputType, input_id: i64) -> VjoyInput {
    VjoyInput {
        vjoy_id,
        input_type,
        input_id,
    }
}

fn rule(fake: Fake) -> AppOutputClaims {
    AppOutputClaims::new(Arc::new(fake))
}

const BUTTON: InputType = InputType::JoystickButton;
const AXIS: InputType = InputType::JoystickAxis;
const HAT: InputType = InputType::JoystickHat;

// output.py first_claimed_output: "modules by vJoy number, kinds in the order given, ids
// ascending".
#[test]
fn the_first_claim_is_by_vjoy_number_then_the_kind_asked_first_then_the_lowest_id() {
    let claims = rule(Fake {
        modules: vec![
            (1, claim(&[], &[], &[])),
            (2, claim(&[5, 3], &[2], &[1])),
            (3, claim(&[1], &[], &[])),
        ],
        outputs: vec![1, 2, 3],
        driver: (8, 32, 4),
    });
    assert_eq!(
        claims.first_claimed_output(&[BUTTON, AXIS, HAT], &[]),
        Some((2, BUTTON, 3)),
        "vJoy 1 claims nothing; vJoy 2's lowest button"
    );
    assert_eq!(
        claims.first_claimed_output(&[AXIS, BUTTON], &[]),
        Some((2, AXIS, 2)),
        "the kind asked first wins"
    );
    assert_eq!(claims.first_claimed_output(&[HAT], &[]), Some((2, HAT, 1)));
}

// "Only vJoy devices used as outputs and only ids the driver has."
#[test]
fn only_outputs_and_ids_the_driver_has_count() {
    let claims = rule(Fake {
        modules: vec![
            (1, claim(&[1, 2], &[], &[])),
            (2, claim(&[7, 40], &[], &[])),
        ],
        outputs: vec![2],
        driver: (8, 10, 2),
    });
    assert_eq!(
        claims.first_claimed_output(&[BUTTON], &[]),
        Some((2, BUTTON, 7)),
        "vJoy 1 is not an output"
    );
    assert_eq!(
        claims.first_claimed_output(&[BUTTON], &[used(2, BUTTON, 7)]),
        None,
        "40 is past the driver's 10 buttons"
    );
}

#[test]
fn an_excluded_output_is_passed_over_and_a_key_has_no_output() {
    let claims = rule(Fake {
        modules: vec![(1, claim(&[1, 2], &[], &[]))],
        outputs: vec![1],
        driver: (8, 10, 2),
    });
    let skip = [used(1, BUTTON, 1)];
    assert_eq!(
        claims.first_claimed_output(&[BUTTON], &skip),
        Some((1, BUTTON, 2))
    );
    // The exclusion is by device, kind and id: an axis 1 stays free.
    let other_kind = [used(1, AXIS, 1), used(2, BUTTON, 1)];
    assert_eq!(
        claims.first_claimed_output(&[BUTTON], &other_kind),
        Some((1, BUTTON, 1))
    );
    assert_eq!(
        claims.first_claimed_output(&[InputType::Keyboard], &[]),
        None
    );
    assert_eq!(claims.first_claimed_output(&[], &[]), None);
}

use crate::editor_worlds::testkit::{DEVICE, MODULE};

fn engine_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("gremlin-actworlds-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let folder = dir.join("modules").join("vJoy 1");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("module.json"), MODULE).unwrap();
    fs::write(folder.join("device.json"), DEVICE).unwrap();
    dir
}

// The output module of the test-mode engine: vJoy 1 claims 128 buttons, 8 axes and hats 1-4;
// the fake driver has 2 hats (the hats 3 and 4 are not offered).
#[test]
fn the_engines_output_module_gives_the_first_claim_over_the_fake_driver() {
    let dir = engine_dir("claims");
    let engine = Engine::new(&dir).unwrap();
    let claims = AppOutputClaims::new(Arc::new(EngineClaims::new(&engine)));
    assert_eq!(
        claims.first_claimed_output(&[BUTTON, AXIS, HAT], &[]),
        Some((1, BUTTON, 1))
    );
    assert_eq!(
        claims.first_claimed_output(&[BUTTON], &[used(1, BUTTON, 1)]),
        Some((1, BUTTON, 2))
    );
    assert_eq!(
        claims.first_claimed_output(&[AXIS], &[]),
        Some((1, AXIS, 1))
    );
    let both_hats = [used(1, HAT, 1), used(1, HAT, 2)];
    assert_eq!(
        claims.first_claimed_output(&[HAT], &both_hats),
        None,
        "hats 3 and 4 are claimed but the driver has 2"
    );
    // The program's device list has vJoy 1 as an output.
    assert_eq!(EngineClaims::new(&engine).outputs(), [1]);
    let _ = fs::remove_dir_all(&dir);
}

// An engine that is gone has nothing to offer.
#[test]
fn a_dropped_engine_offers_nothing() {
    let dir = engine_dir("claims-gone");
    let source = {
        let engine = Engine::new(&dir).unwrap();
        EngineClaims::new(&engine)
    };
    let claims = AppOutputClaims::new(Arc::new(source));
    assert_eq!(claims.first_claimed_output(&[BUTTON], &[]), None);
    let _ = fs::remove_dir_all(&dir);
}
