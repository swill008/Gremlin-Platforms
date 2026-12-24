// SPDX-License-Identifier: GPL-3.0-only

//! List 5 (05 S105): a stick is unplugged and its axes read centred; a Merge Axis or Dual Axis
//! Deadzone that reads it works its output out again, wherever a connection leads to it, and nothing
//! else in the binding runs.

use crate::testkit::{action, axis, connects, factory, probe, profile, prop, root, wiring, STICK};
use gremlin_core::output::{Recorder, VJoyWrite, Write};
use gremlin_core::wiring::{ActionFactory, InputStateTable, LogicalDevice, Wiring};

fn register(f: &mut ActionFactory) {
    crate::merge_axis::register(f);
    crate::chain::register(f);
    crate::split_axis::register(f);
    crate::condition::register(f);
}

/// Merge Axis "sum" of the stick's axes 1 and 2 with a probe to vJoy axis 1 inside.
fn merge() -> Vec<String> {
    vec![
        action(
            "m",
            "merge-axis",
            &format!(
                "{}{}{}{}{}{}{}{}",
                prop("activation-mode", "activation-mode", "both"),
                prop("string", "label", "Merge"),
                prop("uuid", "axis1-guid", STICK),
                prop("int", "axis1-axis", "1"),
                prop("uuid", "axis2-guid", STICK),
                prop("int", "axis2-axis", "2"),
                prop("string", "operation", "sum"),
                connects("m", "out", &["p1"]),
            ),
        ),
        probe("p1", 1, "both"),
        // Beside the merge: it must not run at the unplug.
        probe("p2", 2, "both"),
    ]
}

/// A binding on the stick's axis 3 whose start connects to `children`; the library is the merge, the
/// probes and `more`.
fn rig(children: &[&str], more: Vec<String>) -> (Wiring, Recorder, InputStateTable) {
    let mut library = vec![root("r", children)];
    library.extend(merge());
    library.extend(more);
    let (mut w, rec) = wiring(
        &profile(&[(STICK, "axis", "3", "r")], &library),
        &factory(&[register]),
        LogicalDevice::default(),
    );
    let table = InputStateTable::new();
    w.set_input_state(Box::new(table.clone()));
    (w, rec, table)
}

fn axes(rec: &Recorder) -> Vec<(u32, f64)> {
    rec.take()
        .into_iter()
        .filter_map(|write| match write {
            Write::VJoy(1, VJoyWrite::Axis(n, v)) => Some((n, v)),
            _ => None,
        })
        .collect()
}

/// Moves the stick's axes, then unplugs it; what the unplug wrote.
fn unplug(w: &mut Wiring, rec: &Recorder, table: &InputStateTable) -> Vec<(u32, f64)> {
    table.set(&axis(STICK, 1, 0.5));
    table.set(&axis(STICK, 2, 0.25));
    let event = axis(STICK, 3, 0.9);
    table.set(&event);
    w.process_event(event);
    rec.take();
    table.centre_axes(STICK);
    w.centre_readers(STICK);
    axes(rec)
}

/// The merge directly after the start: only it is worked out again, not its sibling.
#[test]
fn only_the_reader_is_worked_out_not_its_siblings() {
    let (mut w, rec, table) = rig(&["m", "p2"], Vec::new());
    let got = unplug(&mut w, &rec, &table);
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(got[0].0, 1, "the merged output only: {got:?}");
    assert!(got[0].1.abs() < 0.001, "{got:?}");
}

#[test]
fn a_merge_after_a_chain_step_is_found_and_worked_out() {
    let chain = action(
        "c",
        "chain",
        &format!(
            "{}{}{}{}",
            prop("activation-mode", "activation-mode", "both"),
            prop("float", "timeout", "0"),
            prop("int", "steps", "1"),
            connects("c", "1", &["m", "p2"])
        ),
    );
    let (mut w, rec, table) = rig(&["c"], vec![chain]);
    let got = unplug(&mut w, &rec, &table);
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(got[0].0, 1, "not the sibling in the chain: {got:?}");
    assert!(got[0].1.abs() < 0.001, "{got:?}");
}

#[test]
fn a_merge_after_a_split_axis_point_is_found_and_worked_out() {
    let split = action(
        "s",
        "split-axis",
        &format!(
            "{}{}{}",
            prop("activation-mode", "activation-mode", "both"),
            prop("float", "split-value", "0.5"),
            connects("s", "lower", &["m", "p2"])
        ),
    );
    let (mut w, rec, table) = rig(&["s"], vec![split]);
    let got = unplug(&mut w, &rec, &table);
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(got[0].0, 1, "{got:?}");
}

/// A Condition on stick button 1 pressed: its true point connects to the merge, its false point to the sibling probe.
fn condition() -> String {
    let check = format!(
        "<condition>{}<comparator>{}{}</comparator><input>{}{}{}</input></condition>",
        prop("string", "condition-type", "joystick"),
        prop("string", "comparator-type", "pressed"),
        prop("bool", "is-pressed", "True"),
        prop("uuid", "device-guid", STICK),
        prop("input_type", "input-type", "button"),
        prop("int", "input-id", "1"),
    );
    action(
        "c",
        "condition",
        &format!(
            "{}{check}{}{}{}",
            prop("string", "logical-operator", "all"),
            prop("activation-mode", "activation-mode", "both"),
            connects("c", "true", &["m"]),
            connects("c", "false", &["p2"])
        ),
    )
}

/// A Condition: its reader is worked out whichever way its test goes, as a connection leads to it (05 S105; the old
/// rule worked out only the list the test picked).
#[test]
fn a_merge_after_a_condition_is_worked_out_whatever_its_test_says() {
    let (mut w, rec, table) = rig(&["c"], vec![condition()]);
    table.set(&crate::testkit::button(STICK, 1, true));
    let got = unplug(&mut w, &rec, &table);
    assert_eq!(got.len(), 1, "test true: {got:?}");
    assert_eq!(got[0].0, 1);
    let (mut w, rec, table) = rig(&["c"], vec![condition()]);
    let got = unplug(&mut w, &rec, &table);
    assert_eq!(got.len(), 1, "test false: {got:?}");
    assert_eq!(got[0].0, 1);
}
