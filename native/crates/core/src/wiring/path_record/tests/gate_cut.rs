// SPDX-License-Identifier: GPL-3.0-only

//! A binding whose leader into a gate is detached (a cut) runs nothing and says why (16 S70, S109;
//! 13 S147 `binding.explain`). Each test fails without the cut: the Run followed the connections
//! whatever the gate leaders were, and `Reason::GateDetached` did not exist.

use super::{factory, profile, vjoy_button, Reason, Wiring, STICK};
use crate::flow::{Gate, GateCut};
use crate::profile_xml::Profile;

/// Button 1 in Default and in Other (a child of Default), each into its own Map to vJoy.
fn two_modes() -> Profile {
    let mut p = profile(
        STICK,
        &[
            ("button", "Default", 1, &[("s1", &[("c1", "p1")])]),
            ("button", "Other", 1, &[("s2", &[("c2", "p2")])]),
        ],
        &[vjoy_button("p1"), vjoy_button("p2")],
    );
    p.modes[1].parent = Some("Default".to_owned());
    p
}

fn cut(p: &mut Profile, input: usize, gate: Gate) {
    p.inputs[input].bindings[0].gate_leaders.get_mut(gate).cut = Some(GateCut::Gone);
}

#[test]
fn a_whole_binding_runs_and_a_cut_one_says_which_gate() {
    for gate in Gate::ALL {
        let mut p = two_modes();
        let mut w = Wiring::build(&p, &factory()).unwrap();
        w.start("Default");
        let whole = w.explain(STICK, "button 1", None).unwrap();
        let own = whole.bindings.iter().find(|b| b.binding.mode == "Default");
        assert_eq!(own.map(|b| &b.why), Some(&Reason::Ran), "{whole:?}");
        assert_eq!(whole.outputs.len(), 1, "{whole:?}");
        cut(&mut p, 0, gate);
        let mut w = Wiring::build(&p, &factory()).unwrap();
        w.start("Default");
        let record = w.explain(STICK, "button 1", None).unwrap();
        let own = record
            .bindings
            .iter()
            .find(|b| b.binding.mode == "Default")
            .unwrap();
        assert!(!own.ran, "{record:?}");
        assert_eq!(own.why, Reason::GateDetached { gate }, "{record:?}");
        assert!(
            record.steps.is_empty() && record.outputs.is_empty(),
            "{record:?}"
        );
    }
}

#[test]
fn the_reason_words_and_json_name_the_gate() {
    let claim = Reason::GateDetached { gate: Gate::Claim };
    assert_eq!(claim.words(), "the leader into its Claim gate is detached");
    assert_eq!(claim.stop_words(), claim.words());
    let mode = Reason::GateDetached { gate: Gate::Mode };
    assert_eq!(mode.words(), "the leader into its Mode gate is detached");
    let json = serde_json::to_value(&claim).unwrap();
    assert_eq!(json["kind"], "gate_detached");
    assert_eq!(json["gate"], "claim");
}

/// 38 a: a child mode's cut binding is the child's own binding of the control, so it keeps the
/// parent's binding out (nothing runs in the child), and the parent's own still runs in Default.
#[test]
fn a_cut_child_binding_keeps_the_parents_out() {
    let mut p = two_modes();
    cut(&mut p, 1, Gate::Mode);
    let mut w = Wiring::build(&p, &factory()).unwrap();
    w.start("Other");
    let record = w.explain(STICK, "button 1", None).unwrap();
    assert!(record.bindings.iter().all(|b| !b.ran), "{record:?}");
    let child = record
        .bindings
        .iter()
        .find(|b| b.binding.mode == "Other")
        .unwrap();
    assert_eq!(child.why, Reason::GateDetached { gate: Gate::Mode });
    let parent = record
        .bindings
        .iter()
        .find(|b| b.binding.mode == "Default")
        .unwrap();
    assert_eq!(
        parent.why,
        Reason::AnotherMode {
            mode: "Default".to_owned()
        }
    );
    assert!(record.outputs.is_empty(), "{record:?}");
}
