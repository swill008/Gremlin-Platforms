// SPDX-License-Identifier: GPL-3.0-only

//! List 5 (05 S105): a stick is unplugged and its axes read centred; a Merge Axis or Dual Axis
//! Deadzone that reads it works its output out again, also inside a container, and nothing
//! else in the binding runs.

use crate::testkit::{action, axis, factory, ids, probe, prop, root, wiring, STICK};
use gremlin_core::output::{Recorder, VJoyWrite, Write};
use gremlin_core::profile_xml::read;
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
                ids("actions", &["p1"]),
            ),
        ),
        probe("p1", 1, "both"),
        // Beside the container: it must not run at the unplug.
        probe("p2", 2, "both"),
    ]
}

/// A binding on the stick's axis 3 whose root holds `children`; the library is the merge, the
/// probes and `more`.
fn rig(children: &[&str], more: Vec<String>) -> (Wiring, Recorder, InputStateTable) {
    let mut library = vec![root("r", children)];
    library.extend(merge());
    library.extend(more);
    let mut xml = String::from("<profile version=\"16\"><inputs>");
    xml.push_str(&format!(
        "<input><device-id>{STICK}</device-id><input-type>axis</input-type><mode>Default</mode>\
         <input-id>3</input-id><action-configuration><root-action>r</root-action>\
         <behavior>axis</behavior></action-configuration></input>"
    ));
    xml.push_str("</inputs><library>");
    library.iter().for_each(|a| xml.push_str(a));
    xml.push_str("</library><modes><mode>Default</mode></modes></profile>");
    let (mut w, rec) = wiring(
        &read(&xml).unwrap(),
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

/// The merge directly in the root: only it is worked out again, not its sibling.
#[test]
fn only_the_reader_is_worked_out_not_its_siblings() {
    let (mut w, rec, table) = rig(&["m", "p2"], Vec::new());
    let got = unplug(&mut w, &rec, &table);
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(got[0].0, 1, "the merged output only: {got:?}");
    assert!(got[0].1.abs() < 0.001, "{got:?}");
}

#[test]
fn a_merge_inside_a_chain_is_found_and_worked_out() {
    let chain = action(
        "c",
        "chain",
        &format!(
            "{}{}{}",
            prop("activation-mode", "activation-mode", "both"),
            prop("float", "timeout", "0"),
            ids("chain-0", &["m", "p2"])
        ),
    );
    let (mut w, rec, table) = rig(&["c"], vec![chain]);
    let got = unplug(&mut w, &rec, &table);
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(got[0].0, 1, "not the sibling in the chain: {got:?}");
    assert!(got[0].1.abs() < 0.001, "{got:?}");
}

#[test]
fn a_merge_inside_a_split_axis_is_found_and_worked_out() {
    let split = action(
        "s",
        "split-axis",
        &format!(
            "{}{}{}{}",
            prop("activation-mode", "activation-mode", "both"),
            ids("lower-actions", &["m", "p2"]),
            ids("upper-actions", &[]),
            prop("float", "split-value", "0.5")
        ),
    );
    let (mut w, rec, table) = rig(&["s"], vec![split]);
    let got = unplug(&mut w, &rec, &table);
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(got[0].0, 1, "{got:?}");
}

/// A Condition on stick button 1 pressed: true runs the merge, false the sibling probe.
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
            ids("true-actions", &["m"]),
            ids("false-actions", &["p2"]),
            prop("activation-mode", "activation-mode", "both")
        ),
    )
}

/// A Condition: only the list its test picks now has its reader worked out.
#[test]
fn a_merge_inside_a_condition_is_worked_out_only_in_the_picked_list() {
    let (mut w, rec, table) = rig(&["c"], vec![condition()]);
    table.set(&crate::testkit::button(STICK, 1, true));
    let got = unplug(&mut w, &rec, &table);
    assert_eq!(got.len(), 1, "true list: {got:?}");
    assert_eq!(got[0].0, 1);
    // Not pressed: the false list holds no reader, so nothing is written.
    let (mut w, rec, table) = rig(&["c"], vec![condition()]);
    let got = unplug(&mut w, &rec, &table);
    assert!(got.is_empty(), "false list has no reader: {got:?}");
}

/// Every action file that builds child actions says whether they read a stick: a new
/// container that doesn't forward `reads_axes_of` fails here, so a Merge Axis or Dual Axis
/// Deadzone inside it can't be missed at the unplug.
#[test]
fn every_container_forwards_reads_axes_of() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut missing = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.extension().is_none_or(|e| e != "rs") || name == "unplug_tests.rs" {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let code = text.split("#[cfg(test)]").next().unwrap();
        let holds_children = [
            "build_ids",
            "Children",
            "ActionSequence",
            "Vec<Box<dyn Action>>",
        ]
        .iter()
        .any(|marker| code.contains(marker));
        if code.contains("impl Action for") && holds_children && !code.contains("fn reads_axes_of")
        {
            missing.push(name);
        }
    }
    assert!(
        missing.is_empty(),
        "these actions hold child actions and don't forward reads_axes_of: {missing:?}"
    );
}
