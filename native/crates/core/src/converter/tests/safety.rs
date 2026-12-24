// SPDX-License-Identifier: GPL-3.0-only

//! ONE-TIME (OT-8): nothing of an old file is lost and the check sees every loss (16 S292,
//! S314; box review part E, E-1, E-4, E-5, E-6, E-16): the root's plugin command, an input's
//! name and OSC uid, actions no binding reaches, each point's ordered list, each place's own
//! memory, and the same ids each time the same old text is read.

use serde_json::json;

use super::*;
use crate::converter::{convert_profile_text, convert_wires, same_meaning};
use crate::flow::{lane_of, Lane, OUT};
use crate::history_profile::old_entry::{profile_in_new_layout, snapshot_in_new_layout};
use crate::profile_model::InputSnapshot;

/// An `<input>` with one binding, a name and an OSC uid.
fn named_input(id: &str, root: &str, name: &str, uid: &str) -> String {
    format!(
        "<input><device-id>{STICK}</device-id><input-type>button</input-type><mode>Default</mode>\
         <input-id>{id}</input-id><osc-uid>{uid}</osc-uid><action-configuration>\
         <root-action>{root}</root-action><behavior>button</behavior></action-configuration>\
         <action-name>{name}</action-name></input>"
    )
}

/// A root action with a label, its list and a plugin command.
fn linked_root(id: &str, children: &[&str], command: &str) -> String {
    action(
        id,
        "root",
        &format!(
            "{}{}{}{}",
            list("actions", children),
            prop("string", "action-label", "Fire"),
            prop("string", "plugin-command", command),
            prop("activation-mode", "activation-mode", "disallowed")
        ),
    )
}

/// `text` without the box `id` (a box holds no `<action>` inside it).
fn without_box(text: &str, id: &str) -> String {
    let at = text
        .find(&format!("<action id=\"{id}\""))
        .expect("the box is there");
    let end = at + text[at..].find("</action>").expect("its end") + "</action>".len();
    format!("{}{}", &text[..at], &text[end..])
}

/// E-1, contract 3.2 and 3.13: the old root's `plugin-command` property becomes the start's
/// `plugin-command` attribute (15 S10); an empty one is none.
#[test]
fn a_root_carrying_a_plugin_command_keeps_it_on_its_start() {
    let old = profile(
        16,
        &[
            input("button", "1", "Default", &["r1"]),
            input("button", "2", "Default", &["r2"]),
        ],
        &[
            linked_root("r1", &["v1"], " demo-plugin:fire-gear "),
            linked_root("r2", &["v1"], "  "),
            vjoy("v1", 1),
        ],
    );
    let (done, new) = converted(&old);
    assert_eq!(
        new.inputs[0].bindings[0].plugin_command.as_deref(),
        Some("demo-plugin:fire-gear")
    );
    assert!(done
        .text
        .contains("<binding id=\"r1\" plugin-command=\"demo-plugin:fire-gear\">"));
    assert_eq!(
        new.inputs[1].bindings[0].plugin_command, None,
        "empty: none"
    );
    same_meaning(&old, &done.text).expect("same meaning");
}

/// E-1: a converted file that lost the plugin command fails the check.
#[test]
fn the_check_refuses_a_file_that_lost_the_plugin_command() {
    let old = profile(
        16,
        &[input("button", "1", "Default", &["r1"])],
        &[
            linked_root("r1", &["v1"], "demo-plugin:fire-gear"),
            vjoy("v1", 1),
        ],
    );
    let (done, _) = converted(&old);
    let lost = done
        .text
        .replace(" plugin-command=\"demo-plugin:fire-gear\"", "");
    assert_ne!(lost, done.text);
    let why = same_meaning(&old, &lost).expect_err("the link is gone");
    assert!(why.contains("plugin command"), "{why}");
}

/// E-5: an input keeps its name and OSC uid, and the check sees either one lost.
#[test]
fn an_inputs_name_and_osc_uid_are_kept_and_checked() {
    let old = profile(
        16,
        &[named_input("1", "r1", "Gear lever", "osc-7")],
        &[root("r1", "", &["v1"]), vjoy("v1", 1)],
    );
    let (done, new) = converted(&old);
    assert_eq!(new.inputs[0].action_name, "Gear lever");
    assert_eq!(new.inputs[0].osc_uid.as_deref(), Some("osc-7"));
    same_meaning(&old, &done.text).expect("same meaning");
    let no_uid = done.text.replace("<osc-uid>osc-7</osc-uid>", "");
    assert_ne!(no_uid, done.text);
    let why = same_meaning(&old, &no_uid).expect_err("the OSC uid is gone");
    assert!(why.contains("OSC"), "{why}");
    let renamed = done.text.replace("Gear lever", "Flaps");
    let why = same_meaning(&old, &renamed).expect_err("the name changed");
    assert!(why.contains("name"), "{why}");
}

/// E-5 (lead, answer b) and the ops_filter rule: an input whose bindings reach nothing is not
/// written in the new layout (04 S68), whether its lists were empty or named only actions the
/// file doesn't hold (05 Q3: they ran nothing). The version 17 writer decides, on what the old
/// file holds: the converter adds no connection of its own. Every input it drops is listed (16
/// S297: no silent drop): by its name, else by its control (usages_extra's button 3, D7); a pack's
/// blocks follow the same writer.
#[test]
fn an_input_the_new_layout_drops_is_listed_by_name() {
    let inputs = [
        named_input("1", "r1", "Gear lever", "osc-7"),
        input("button", "2", "Default", &["r2"]),
        input("button", "3", "Default", &["r3"]),
        named_input("4", "r4", "Flaps", "osc-8"),
    ];
    let actions = [
        root("r1", "", &[]),
        root("r2", "", &[]),
        root("r3", "", &["v1"]),
        vjoy("v1", 1),
        root("r4", "", &["gone"]),
    ];
    let old = profile(16, &inputs, &actions);
    let (done, new) = converted(&old);
    assert_eq!(new.inputs.len(), 1, "only the input that reaches something");
    assert_eq!(
        done.unused.inputs,
        [
            "Gear lever wasn't carried over, because none of its actions led anywhere.",
            "Button 2 in mode Default wasn't carried over, because none of its actions led anywhere.",
            "Flaps wasn't carried over, because none of its actions led anywhere.",
        ]
    );
    assert!(
        !done.text.contains("gone"),
        "no connection to an action the file lacks"
    );
    same_meaning(&old, &done.text).expect("same meaning");
    let wires = json!({"modes": [{"name": "Default", "inputs": inputs}], "actions": actions});
    let (new_wires, _) = convert_wires(&wires, &mut counter()).expect("converts");
    let blocks = new_wires["modes"][0]["inputs"]
        .as_array()
        .expect("the blocks");
    assert_eq!(blocks.len(), 1, "the same inputs in a pack");
    assert!(blocks[0]
        .as_str()
        .is_some_and(|b| b.contains("<binding id=\"r3\"")));
}

/// E-6: the check sees a list put on the wrong point (a Condition's true and false swapped).
#[test]
fn the_check_sees_a_list_on_the_wrong_point() {
    let condition = |t: &str, f: &str| {
        action(
            "k1",
            "condition",
            &format!(
                "{}{}",
                list("true-actions", &[t]),
                list("false-actions", &[f])
            ),
        )
    };
    let make = |t: &str, f: &str| {
        profile(
            16,
            &[input("button", "1", "Default", &["r1"])],
            &[
                root("r1", "", &["k1"]),
                condition(t, f),
                vjoy("v1", 1),
                vjoy("v2", 2),
            ],
        )
    };
    let (swapped, _) = converted(&make("v2", "v1"));
    let why = same_meaning(&make("v1", "v2"), &swapped.text).expect_err("swapped");
    assert!(why.contains("same actions"), "{why}");
}

/// E-6: the check sees a changed order on one point.
#[test]
fn the_check_sees_a_changed_order() {
    let make = |first: &str, second: &str| {
        profile(
            16,
            &[input("button", "1", "Default", &["r1"])],
            &[
                root("r1", "", &[first, second]),
                vjoy("v1", 1),
                vjoy("v2", 2),
            ],
        )
    };
    let (other_order, _) = converted(&make("v2", "v1"));
    let why = same_meaning(&make("v1", "v2"), &other_order.text).expect_err("reordered");
    assert!(why.contains("same actions"), "{why}");
}

/// E-6, 16 S307: the check sees a memory box shared by two places (each place had its own).
#[test]
fn the_check_sees_a_memory_box_shared_by_two_places() {
    let old = profile(
        16,
        &[
            input("button", "1", "Default", &["r1"]),
            input("button", "2", "Default", &["r2"]),
        ],
        &[
            root("r1", "", &["t1"]),
            root("r2", "", &["t1"]),
            tempo("t1", &["v1"], &[]),
            vjoy("v1", 1),
        ],
    );
    let (done, _) = converted(&old);
    let copy = copies_of(&done, "t1")[1].clone();
    let merged = without_box(&done.text, &copy).replace(&format!("to=\"{copy}\""), "to=\"t1\"");
    assert!(!merged.contains(&copy));
    let why = same_meaning(&old, &merged).expect_err("the memory is shared");
    assert!(why.contains("memory"), "{why}");
}

/// E-4 (lead): an old action no binding reaches is kept as a box nothing reaches, with the
/// lane of the profile's first mode and no binding; what it held follows it; the report lists
/// them; the check sees one lost.
#[test]
fn an_action_no_binding_reaches_is_kept_as_a_box_nothing_reaches() {
    let old = profile(
        16,
        &[input("button", "1", "Default", &["r1"])],
        &[
            root("r1", "", &["v1"]),
            tempo("u1", &["v2"], &[]),
            vjoy("v1", 1),
            vjoy("v2", 2),
        ],
    );
    let (done, new) = converted(&old);
    let kept = new.action("u1").expect("kept");
    assert_eq!(
        lane_of(kept),
        Some(Lane {
            mode: "Default".to_owned(),
            binding: None
        })
    );
    assert_eq!(outs(&new, "u1", "short")[0].to, "v2");
    assert!(FlowGraph::of(&new).ins("u1").is_empty());
    assert_eq!(done.unused.kept, ["tempo", "map-to-vjoy"]);
    same_meaning(&old, &done.text).expect("same meaning");
    let lost = without_box(&done.text, "u1");
    let why = same_meaning(&old, &lost).expect_err("the unused Tempo is gone");
    assert!(why.contains("no binding"), "{why}");
}

/// E-4 (lead): a Root no input uses is not a box (Root is not a kind, 16 S310); it is listed as
/// left out, and its list is kept as boxes nothing reaches.
#[test]
fn a_root_no_input_uses_is_listed_and_its_list_kept() {
    let old = profile(
        16,
        &[input("button", "1", "Default", &["r1"])],
        &[
            root("r1", "", &["v1"]),
            root("r9", "Old", &["v2"]),
            vjoy("v1", 1),
            vjoy("v2", 2),
        ],
    );
    let (done, new) = converted(&old);
    assert!(new.action("r9").is_none());
    assert!(new.action("v2").and_then(lane_of).is_some(), "v2 is kept");
    assert_eq!(done.unused.kept, ["map-to-vjoy"]);
    assert_eq!(done.unused.left_out.len(), 1);
    assert_eq!(done.unused.left_out[0].0, "root");
    same_meaning(&old, &done.text).expect("same meaning");
}

/// E-16: the same old text gives the same ids each time it is read (History compares entries;
/// PACK's goldens), through HISTORY's own calls.
#[test]
fn the_same_old_text_gives_the_same_ids_each_time() {
    let old = profile(
        16,
        &[input("button", "1", "Default", &["r1"])],
        &[
            root("r1", "", &["t1", "v2"]),
            tempo("t1", &["v1"], &[]),
            vjoy("v1", 1),
            vjoy("v2", 2),
        ],
    );
    let first = profile_in_new_layout(&old).expect("converts");
    assert_eq!(profile_in_new_layout(&old).expect("converts"), first);
    let entry = InputSnapshot {
        input: input("button", "1", "Default", &["r1"]),
        actions: vec![
            root("r1", "", &["t1", "v2"]),
            tempo("t1", &["v1"], &[]),
            vjoy("v1", 1),
            vjoy("v2", 2),
        ],
    };
    let once = snapshot_in_new_layout(&entry).expect("converts");
    assert_eq!(snapshot_in_new_layout(&entry).expect("converts"), once);
    let by_hand = convert_profile_text(&old, &mut crate::converter::ids_from(&old))
        .expect("converts")
        .text;
    assert_eq!(by_hand, first, "HISTORY uses the content ids");
    let (_, new) = converted(&old);
    assert_eq!(outs(&new, "r1", OUT).len(), 2);
}
