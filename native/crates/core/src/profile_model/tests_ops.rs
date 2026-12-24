// SPDX-License-Identifier: GPL-3.0-only

//! What a save leaves out, input snapshots, `change` rollback, the vJoy outputs used, OSC
//! refresh and script editing of the profile model, on version 17 profiles (boxes, connections,
//! places, lanes). The box drafts of a settings dialog are tested in `box_drafts/tests.rs`.

use std::sync::Mutex;

use super::*;
use crate::flow::xml::{connections_of, lane_of};
use crate::profile_xml::{parse_element, Mode, Node};

const ACTIONS_ALL: &str = include_str!("../../../../../test/golden_files/profile/actions_all.xml");
const DEVICES_MIXED: &str =
    include_str!("../../../../../test/golden_files/profile/devices_mixed.xml");
const STICK: &str = "11111111-1111-4111-8111-111111111111";

/// Tests that read the global part of the edit count run one at a time.
pub(super) static GLOBAL_COUNT: Mutex<()> = Mutex::new(());

fn value_blank(action: &Element, name: &str) -> bool {
    action
        .elements()
        .filter(|e| e.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))
        .and_then(|p| p.child("value"))
        .and_then(Element::text)
        .is_none_or(|t| t.trim().is_empty())
}

/// The rules the scenario needs (the real ones are in the actions crate).
fn mini_rules() -> Arc<ActionRules> {
    let mut rules = ActionRules::new();
    rules.register("play-sound", "Play Sound", |a| {
        if value_blank(a, "filename") {
            vec!["Choose a sound file.".to_owned()]
        } else {
            Vec::new()
        }
    });
    rules.register("text-to-speech", "Text to Speech", |a| {
        if value_blank(a, "text") {
            vec!["The text field is empty. Type some text.".to_owned()]
        } else {
            Vec::new()
        }
    });
    rules.register("run-command", "Run Command", |a| {
        if value_blank(a, "executable") {
            vec!["Choose the program to run.".to_owned()]
        } else {
            Vec::new()
        }
    });
    rules.register("dual-axis-deadzone", "Dual Axis Deadzone", |a| {
        let number = |name: &str| {
            a.elements()
                .filter(|e| e.tag == "property")
                .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))
                .and_then(|p| p.child("value"))
                .and_then(Element::text)
                .and_then(|t| t.trim().parse::<f64>().ok())
                .unwrap_or(0.0)
        };
        if (number("outer-deadzone") - number("inner-deadzone")).abs() < 0.01 {
            vec!["Outer and inner deadzone are too close to each other.".to_owned()]
        } else {
            Vec::new()
        }
    });
    Arc::new(rules)
}

fn ctx() -> LoadContext {
    LoadContext {
        rules: Some(mini_rules()),
        ..LoadContext::default()
    }
}

/// A box id: `aaaaaaaa-0000-4000-8000-<n>`.
fn fid(n: u32) -> String {
    format!("aaaaaaaa-0000-4000-8000-{n:012}")
}

/// A binding start's id.
fn sid(n: u32) -> String {
    format!("5aaaaaaa-0000-4000-8000-{n:012}")
}

/// A connection's id.
fn cid(n: u32) -> String {
    format!("caaaaaaa-0000-4000-8000-{n:012}")
}

fn prop(kind: &str, name: &str, value: &str) -> String {
    format!("<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>")
}

fn connect(n: u32, point: &str, to: u32) -> String {
    format!(
        "<connect id=\"{}\" point=\"{point}\" to=\"{}\"/>",
        cid(n),
        fid(to)
    )
}

/// A start of `behavior` with its connections (`(connection, box)`).
fn start(n: u32, behavior: &str, to: &[(u32, u32)]) -> String {
    let connects: String = to
        .iter()
        .map(|(c, b)| format!("<connect id=\"{}\" to=\"{}\"/>", cid(*c), fid(*b)))
        .collect();
    format!(
        "<binding id=\"{}\"><behavior>{behavior}</behavior>{connects}</binding>",
        sid(n)
    )
}

fn input(kind: &str, number: u32, mode: &str, starts: &str) -> String {
    format!(
        "<input><device-id>{STICK}</device-id><input-type>{kind}</input-type><mode>{mode}</mode>\
         <input-id>{number}</input-id>{starts}</input>"
    )
}

fn a_box(n: u32, kind: &str, rest: &str) -> String {
    format!("<action id=\"{}\" type=\"{kind}\">{rest}</action>", fid(n))
}

fn vjoy(n: u32, kind: &str, number: u32) -> String {
    a_box(
        n,
        "map-to-vjoy",
        &[
            prop("int", "vjoy-device-id", "1"),
            prop("string", "vjoy-input-type", kind),
            prop("int", "vjoy-input-id", &number.to_string()),
        ]
        .concat(),
    )
}

fn profile(modes: &[&str], inputs: &str, library: &str) -> String {
    let modes: String = modes.iter().map(|m| format!("<mode>{m}</mode>")).collect();
    format!(
        "<profile version=\"17\"><inputs>{inputs}</inputs><settings>\
         <startup-mode>Default</startup-mode><macro-default-delay>0.05</macro-default-delay>\
         <macro-delay-source>options</macro-delay-source></settings><library>{library}</library>\
         <modes>{modes}</modes><scripts/><devices/></profile>"
    )
}

/// Button 1: a Tempo (placed) whose short point reaches Map to vJoy 2 and whose long point
/// reaches an unfinished Play Sound 3; an unfinished Text to Speech 8 sits in its lane. Button 2:
/// the same Map to vJoy 2 and a finished Play Sound 4. Axis 1: an unfinished Dual Axis Deadzone 5
/// whose points reach Map to vJoy 6 and a Response Curve 7. Run Command 9 (unfinished) is held
/// only for Undo: nothing reaches it and it has no lane.
fn ops_text() -> String {
    let inputs = [
        input("button", 1, "Default", &start(1, "button", &[(1, 1)])),
        input(
            "button",
            2,
            "Default",
            &start(2, "button", &[(2, 2), (3, 4)]),
        ),
        input("axis", 1, "Default", &start(3, "axis", &[(4, 5)])),
    ]
    .concat();
    let library = [
        a_box(
            1,
            "tempo",
            &format!(
                "{}<place x=\"40\" y=\"120\"/>{}{}",
                prop("string", "action-label", "Fire"),
                connect(5, "short", 2),
                connect(6, "long", 3)
            ),
        ),
        vjoy(2, "button", 5),
        a_box(3, "play-sound", &prop("string", "filename", "")),
        a_box(4, "play-sound", &prop("string", "filename", "x.wav")),
        a_box(
            5,
            "dual-axis-deadzone",
            &format!(
                "{}{}{}{}",
                prop("float", "inner-deadzone", "0.5"),
                prop("float", "outer-deadzone", "0.5"),
                connect(7, "first", 6),
                connect(8, "second", 7)
            ),
        ),
        vjoy(6, "axis", 1),
        a_box(7, "response-curve", &prop("string", "action-label", "")),
        a_box(
            8,
            "text-to-speech",
            &format!(
                "{}<lane mode=\"Default\" binding=\"{}\"/>",
                prop("string", "text", ""),
                sid(1)
            ),
        ),
        a_box(9, "run-command", &prop("string", "executable", "")),
    ]
    .concat();
    profile(&["Default"], &inputs, &library)
}

fn ops() -> ProfileModel {
    let mut model = ProfileModel::load(&ops_text(), None, &ctx()).unwrap();
    // Run Command 9 stands for a box only Undo holds. A load keeps a box nothing reaches and no
    // lane holds, in the first mode's lane (F4, post-C batch 1), so its lane is taken off here,
    // in memory, as an edit would leave it, and the profile counts as saved as before.
    let nine = model
        .doc
        .library
        .iter()
        .position(|a| a.attribute("id") == Some(fid(9).as_str()))
        .unwrap();
    crate::flow::set_lane(&mut model.doc.library[nine], None);
    let text = model.xml_text();
    model.set_saved(text);
    model.load_warnings = LoadWarnings::default();
    python_ids(&mut model, 1);
    model
}

/// Ids as the old program made them: `00000000-0000-4000-8000-<n>` from `first`.
fn python_ids(model: &mut ProfileModel, first: u64) {
    let mut n = first;
    model.set_id_source(move || {
        let id = format!("00000000-0000-4000-8000-{n:012}");
        n += 1;
        id
    });
}

fn button(n: i64) -> InputKey {
    InputKey::new(STICK, InputType::JoystickButton, n, "Default")
}

fn same_text(name: &str, got: &str, want: &str) {
    if got == want {
        return;
    }
    let at = got
        .lines()
        .zip(want.lines())
        .position(|(a, b)| a != b)
        .unwrap_or_else(|| got.lines().count().min(want.lines().count()));
    panic!(
        "{name}: line {} differs\n got: {:?}\nwant: {:?}",
        at + 1,
        got.lines().nth(at),
        want.lines().nth(at)
    );
}

/// Sets the box's `action-label` property.
fn relabel(action: &mut Element, text: &str) {
    for node in &mut action.children {
        let Node::Element(p) = node else { continue };
        let named = p.child("name").and_then(Element::text).as_deref() == Some("action-label");
        if p.tag == "property" && named {
            for inner in &mut p.children {
                if let Node::Element(value) = inner {
                    if value.tag == "value" {
                        value.set_text(text);
                    }
                }
            }
        }
    }
}

fn set_label(model: &mut ProfileModel, id: &str, text: &str) {
    model
        .edit_action(id, |action| relabel(action, text))
        .unwrap();
}

/// The points of a box's connections, in order.
fn points_of_box(model: &ProfileModel, n: u32) -> Vec<(String, String)> {
    connections_of(model.action(&fid(n)).unwrap())
        .into_iter()
        .map(|c| (c.point, c.to))
        .collect()
}

// ---- what a save leaves out (04 S11, S12; 05 S34, S65, S66) ------------------------------

#[test]
fn unfinished_boxes_are_left_out_of_the_text_but_stay_in_the_open_profile() {
    // 04 S11; 05 S65: the file gets every box a start or a lane reaches, unfinished ones left
    // out with the connections into them; the boxes after an unfinished box are still written.
    let model = ops();
    let text = model.xml_text();
    for gone in [3, 5, 8, 9] {
        assert!(
            !text.contains(&fid(gone)),
            "box {gone} is not written: {text}"
        );
    }
    for kept in [1, 2, 4, 6, 7] {
        assert!(text.contains(&fid(kept)), "box {kept} is written: {text}");
    }
    for held in [3, 5, 8, 9] {
        assert!(
            model.action(&fid(held)).is_some(),
            "box {held} is still open"
        );
    }
}

#[test]
fn unfinished_boxes_are_named_with_their_first_error_and_a_box_held_for_undo_is_not() {
    // 04 S11; 05 S66: every unfinished box the file would get, the laned one included, in the
    // library's order; Run Command 9 is not written, so it is not asked about.
    let model = ops();
    assert_eq!(
        model.unfinished_actions(),
        [
            "Play Sound: Choose a sound file.",
            "Dual Axis Deadzone: Outer and inner deadzone are too close to each other.",
            "Text to Speech: The text field is empty. Type some text.",
        ]
    );
}

#[test]
fn a_save_prunes_unfinished_boxes_with_their_connections_and_keeps_the_boxes_after() {
    // 04 S11: out of the file and out of the open profile, with their connections; a box reached
    // only through an unfinished box stays, in its lane, and is saved (16 S9).
    let mut model = ops();
    model.prune_for_save();
    for gone in [3, 5, 8] {
        assert!(model.action(&fid(gone)).is_none(), "box {gone} is pruned");
    }
    assert!(
        model.action(&fid(9)).is_some(),
        "a box held for Undo is not the save's"
    );
    assert_eq!(points_of_box(&model, 1), [("short".to_owned(), fid(2))]);
    let axis = InputKey::new(STICK, InputType::JoystickAxis, 1, "Default");
    let axis_start = &model.input(&axis).unwrap().bindings[0];
    assert!(axis_start.connections.is_empty());
    for after in [6, 7] {
        let lane = lane_of(model.action(&fid(after)).unwrap()).expect("a lane");
        assert_eq!(lane.mode, "Default");
    }
    let text = model.xml_text();
    assert!(text.contains(&fid(6)) && text.contains(&fid(7)), "{text}");

    let mut model = ops();
    let saved = model
        .save(Path::new("p.xml"), |_| None, |_, _| Ok(()))
        .unwrap();
    assert_eq!(saved.text, model.xml_text());
    assert!(!model.has_unsaved_changes());
}

#[test]
fn a_save_without_pruning_and_the_unsaved_check_delete_nothing() {
    // 04 S12: only an explicit save takes unfinished boxes out.
    let mut model = ops();
    let _ = model.has_unsaved_changes();
    for held in [3, 5, 8] {
        assert!(model.action(&fid(held)).is_some());
    }
    model
        .save_with(Path::new("p.xml"), false, |_| None, |_, _| Ok(()))
        .unwrap();
    for held in [3, 5, 8] {
        assert!(model.action(&fid(held)).is_some());
    }
    assert_eq!(points_of_box(&model, 1).len(), 2);
}

#[test]
fn a_save_leaves_open_settings_dialogs_as_they_are() {
    // 05 S34: a dialog whose input the pruning changed (Play Sound 3 goes from the Tempo's long
    // point) still accepts OK, and the box a dialog edits stays in the open profile; the file
    // leaves it out while it is unfinished.
    let mut model = ops();
    let tempo = model.open_box_draft(&fid(1)).unwrap();
    let mut settings = model.draft_settings(tempo).unwrap().clone();
    relabel(&mut settings, "Shoot");
    model.set_draft_settings(tempo, settings);
    model.prune_for_save();
    assert!(model.action(&fid(3)).is_none());
    assert_eq!(model.commit_box_draft(tempo), Ok(true));
    assert!(actions::et_tostring(model.action(&fid(1)).unwrap()).contains("Shoot"));

    let mut model = ops();
    let unfinished = model.open_box_draft(&fid(3)).unwrap();
    model.prune_for_save();
    assert!(model.action(&fid(3)).is_some(), "held by its dialog");
    assert!(model.action(&fid(5)).is_none());
    assert!(!model.xml_text().contains(&fid(3)));
    assert_eq!(model.draft_box(unfinished), Some(fid(3).as_str()));
}

// ---- snapshots (04 S73, S74; 05 S41; 13 S188) -------------------------------------------

#[test]
fn a_snapshot_carries_the_starts_boxes_connections_places_and_laned_boxes() {
    let model = ops();
    let snap = model.input_snapshot(&button(1)).unwrap();
    assert!(snap.input.contains(&sid(1)) && snap.input.contains(&cid(1)));
    let ids: Vec<String> = snap
        .actions
        .iter()
        .map(|a| {
            parse_element(a)
                .unwrap()
                .attribute("id")
                .unwrap()
                .to_owned()
        })
        .collect();
    assert_eq!(
        ids,
        [fid(1), fid(2), fid(3), fid(8)],
        "reach order, then the lane"
    );
    assert!(snap.actions[0].contains("<place x=\"40\" y=\"120\" />"));
    assert!(snap.actions[0].contains(&cid(6)));
    assert!(snap.actions[3].contains("<lane mode=\"Default\""));
}

#[test]
fn putting_an_input_back_removes_no_box() {
    // 13 S188 and the one removal rule: putting "none" back takes the input out and leaves its
    // boxes; putting the snapshot back gives the same input and boxes.
    let mut model = ops();
    let snap = model.input_snapshot(&button(2)).unwrap();
    let four = model.action(&fid(4)).unwrap().clone();
    model.put_input(&button(2), None, false).unwrap();
    assert!(model.input(&button(2)).is_none());
    assert_eq!(model.action(&fid(4)), Some(&four), "the box stays");
    model.put_input(&button(2), Some(&snap), false).unwrap();
    assert_eq!(model.input(&button(2)).unwrap().bindings[0].id, sid(2));
    assert_eq!(model.action(&fid(4)), Some(&four));
}

#[test]
fn putting_back_an_input_that_shares_a_box_keeps_one_box() {
    // 04 S74; 05 S41: the restored settings go into the one box both inputs reach.
    let mut model = ops();
    let snap = model.input_snapshot(&button(2)).unwrap();
    set_label(&mut model, &fid(2), "changed");
    model.put_input(&button(2), Some(&snap), false).unwrap();
    let copies = model
        .library()
        .iter()
        .filter(|a| a.attribute("id") == Some(fid(2).as_str()))
        .count();
    assert_eq!(copies, 1);
    assert!(!actions::et_tostring(model.action(&fid(2)).unwrap()).contains("changed"));
    assert_eq!(points_of_box(&model, 1)[0], ("short".to_owned(), fid(2)));
}

#[test]
fn a_snapshot_keeping_empty_is_none_only_for_an_input_that_is_not_there() {
    // `Library.snapshot(item, keep_empty=True)` (the pages' Undo steps, KBD-REDO-LAST-ACTION).
    let mut model = ops();
    let held = button(1);
    let snap = model.input_snapshot_keeping_empty(&held).unwrap();
    assert!(!snap.actions.is_empty());
    assert_eq!(model.input_snapshot(&held), Some(snap));
    let empty = button(9);
    model.get_or_create_input(&empty);
    assert!(model.input_snapshot(&empty).is_none());
    let kept = model.input_snapshot_keeping_empty(&empty).unwrap();
    assert!(kept.actions.is_empty());
    assert!(kept.input.contains("<input-id>9</input-id>"));
    assert!(model.input_snapshot_keeping_empty(&button(77)).is_none());
    // Putting it back keeps the input; putting back "none" takes it out.
    model.put_input(&empty, Some(&kept), false).unwrap();
    assert!(model.input(&empty).is_some());
    model.put_input(&empty, None, false).unwrap();
    assert!(model.input(&empty).is_none());
}

#[test]
fn the_same_blocks_added_twice_get_new_box_start_and_connection_ids() {
    // A Device Pack or History entry added again: every id the profile has is given a new one,
    // starts and connections included, so no two starts or connections share an id.
    let mut model = ops();
    let snap = model.input_snapshot(&button(2)).unwrap();
    let again = snap
        .input
        .replace("<input-id>2</input-id>", "<input-id>12</input-id>");
    let keys = model
        .add_inputs(STICK, &[again], &snap.actions, &HashSet::new())
        .unwrap()
        .keys;
    assert_eq!(keys, [button(12)]);
    let added = &model.input(&button(12)).unwrap().bindings[0];
    assert_ne!(added.id, sid(2));
    let targets: Vec<&str> = added.connections.iter().map(|c| c.to.as_str()).collect();
    assert_eq!(targets.len(), 2);
    for (connection, old) in added.connections.iter().zip([cid(2), cid(3)]) {
        assert_ne!(connection.id, old);
        assert!(model.action(&connection.to).is_some());
    }
    assert!(!targets.contains(&fid(2).as_str()) && !targets.contains(&fid(4).as_str()));
    assert_eq!(model.input(&button(2)).unwrap().bindings[0].id, sid(2));
}

// ---- Library.change ----------------------------------------------------------------------

#[test]
fn a_failed_change_puts_everything_back() {
    // The library, inputs and their starts, the modes, the open box drafts and the device list.
    let mut model = ops();
    model.remember_device(STICK, "Stick");
    let before = model.xml_text();
    let library = model.entries();
    let result: Result<()> = model.change(|m| {
        m.add_mode("Extra")?;
        m.remember_device("33333333-3333-4333-8333-333333333333", "Other");
        m.drop_inputs(STICK, &[button(2)]);
        m.open_box_draft(&fid(4)).ok();
        m.doc
            .library
            .retain(|a| a.attribute("id") != Some(fid(1).as_str()));
        Err(profile_error("undo"))
    });
    assert_eq!(result.unwrap_err().to_string(), "undo");
    assert_eq!(model.xml_text(), before);
    assert_eq!(model.entries(), library);
    assert!(model.draft_held().is_empty());
    assert!(!model.settings_open);
    assert!(model.input(&button(2)).is_some());
    assert!(!model.mode_exists("Extra"));
}

#[test]
fn a_failed_change_keeps_a_box_edited_in_place() {
    // Library.change keeps the list's objects: a box edited in place keeps the edit, a deleted
    // box and one replaced by another object come back as they were.
    let mut model = ops();
    let three = model.action(&fid(3)).unwrap().clone();
    let five = model.action(&fid(5)).unwrap().clone();
    let result: Result<()> = model.change(|m| {
        set_label(m, &fid(1), "edited in place");
        m.add_action(
            parse_element(&format!("<action id=\"{}\" type=\"description\"/>", fid(3))).unwrap(),
        );
        m.doc
            .library
            .retain(|a| a.attribute("id") != Some(fid(5).as_str()));
        Err(profile_error("undo"))
    });
    assert!(result.is_err());
    assert!(actions::et_tostring(model.action(&fid(1)).unwrap()).contains("edited in place"));
    assert_eq!(model.action(&fid(3)), Some(&three));
    assert_eq!(model.action(&fid(5)), Some(&five));
    let ids: Vec<&str> = model
        .library()
        .iter()
        .filter_map(|a| a.attribute("id"))
        .collect();
    assert_eq!(ids.iter().position(|i| *i == fid(5)), Some(4));
}

#[test]
fn a_change_that_works_is_kept() {
    let mut model = ops();
    model
        .change(|m| {
            m.add_mode("Extra")?;
            m.open_box_draft(&fid(4))
                .map_err(|refusal| profile_error(refusal.0))
        })
        .unwrap();
    assert!(model.mode_exists("Extra"));
    assert_eq!(model.draft_held().len(), 1);
}

#[test]
fn a_panic_in_a_change_also_puts_everything_back() {
    // Any panic in the change is caught.
    let mut model = ops();
    let before = model.xml_text();
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = model.change(|m| -> Result<()> {
            m.add_mode("Extra")?;
            panic!("stop");
        });
    }));
    assert!(caught.is_err());
    assert_eq!(model.xml_text(), before);
}

#[test]
fn change_guards_put_back_what_the_model_doesnt_hold() {
    // A rollback restores OSC's rows: OSC's and the
    // Logical Device's rows come back with the profile.
    let rows = Arc::new(Mutex::new(vec!["/keep".to_owned()]));
    let mut model = ops();
    let held = Arc::clone(&rows);
    model.add_change_guard(move || {
        let saved = held.lock().unwrap().clone();
        let held = Arc::clone(&held);
        Box::new(move || *held.lock().unwrap() = saved)
    });
    let gone: Result<()> = model.change(|_| {
        rows.lock().unwrap().push("/gone".to_owned());
        Err(profile_error("undo"))
    });
    assert!(gone.is_err());
    assert_eq!(*rows.lock().unwrap(), ["/keep"]);
    model
        .change(|_| {
            rows.lock().unwrap().push("/kept".to_owned());
            Ok(())
        })
        .unwrap();
    assert_eq!(*rows.lock().unwrap(), ["/keep", "/kept"]);
}

// ---- the edit count ----------------------------------------------------------------------

#[test]
fn edits_outside_the_profile_move_its_count_too() {
    // The count is global: the Logical Device's and OSC's edits
    // reach the open profile's "*" check and recovery tick.
    let _lock = GLOBAL_COUNT.lock().unwrap_or_else(|e| e.into_inner());
    let mut model = ops();
    assert!(!model.looks_unsaved());
    model.doc.modes.push(Mode {
        name: "Sneaky".into(),
        parent: None,
    });
    assert!(!model.looks_unsaved(), "no edit noted: the cached answer");
    let before = model.edit_count();
    note_outside_edit();
    assert_eq!(model.edit_count(), before + 1);
    assert!(
        model.looks_unsaved(),
        "an outside edit asks the question again"
    );
}

#[test]
fn an_unnoted_edit_notes_nothing() {
    // Macro's step lists: a change to the list notes no edit.
    let _one_at_a_time = GLOBAL_COUNT.lock().unwrap_or_else(|e| e.into_inner());
    let mut model = ops();
    let before = model.edit_count();
    assert!(model.edit_action_unnoted(&fid(4), |_| ()).is_some());
    assert_eq!(model.edit_count(), before);
    assert!(model.edit_action(&fid(4), |_| ()).is_some());
    assert_eq!(model.edit_count(), before + 1);
}

// ---- vJoy outputs used -------------------------------------------------------------------

#[test]
fn vjoy_outputs_used_follow_the_connections_once_per_input() {
    // 05 S115; 08 Q7: every box an input's starts reach, through a Tempo and an unfinished box
    // too; a box two inputs reach counts for each.
    let model = ops();
    let used: Vec<String> = model
        .vjoy_outputs_used("Default")
        .iter()
        .map(|u| format!("{}/{}/{}", u.vjoy_id, u.input_type.name(), u.input_id))
        .collect();
    assert_eq!(used, ["1/button/5", "1/button/5", "1/axis/1"]);
    assert!(model.vjoy_outputs_used("Combat").is_empty());
}

/// 08 S98: the vJoy steps inside a Macro the connections reach count, as a Map to vJoy box does,
/// at any depth of the Macro's steps; a step with no vJoy, type or control number names no
/// output. Fails on 463e249a6: only Map to vJoy boxes counted, so the Macro's two steps were
/// left out and `used` was ["1/button/5"].
#[test]
fn vjoy_outputs_used_count_a_macros_vjoy_steps() {
    let step = |vjoy: &str, kind: &str, number: &str| {
        format!(
            "<macro-action type=\"vjoy\">{}{}{}{}</macro-action>",
            prop("int", "vjoy-id", vjoy),
            prop("input_type", "input-type", kind),
            prop("int", "input-id", number),
            prop("bool", "value", "True")
        )
    };
    let steps = format!(
        "{}<group>{}</group>{}<macro-action type=\"pause\">{}</macro-action>",
        step("2", "button", "7"),
        step("3", "axis", "1"),
        step("", "button", "4"),
        prop("float", "duration", "0.1")
    );
    let library = [a_box(1, "macro", &steps), vjoy(2, "button", 5)].concat();
    let text = profile(
        &["Default"],
        &input(
            "button",
            1,
            "Default",
            &start(1, "button", &[(1, 1), (2, 2)]),
        ),
        &library,
    );
    let model = ProfileModel::load(&text, None, &ctx()).unwrap();
    let used: Vec<String> = model
        .vjoy_outputs_used("Default")
        .iter()
        .map(|u| format!("{}/{}/{}", u.vjoy_id, u.input_type.name(), u.input_id))
        .collect();
    assert_eq!(used, ["2/button/7", "3/axis/1", "1/button/5"]);
}

/// 08 S98: in every mode, the Map to vJoy boxes behind others count, and so do a Macro's vJoy
/// steps. `testdata/vjoy_used.txt` is the old program's answer given again by this program (U1 a):
/// it differs only by the Macro's button 3, axis 2 and hat 1 after the first two, which the old
/// program left out.
#[test]
fn vjoy_outputs_used_in_every_mode_match_the_saved_answer() {
    let model = ProfileModel::load(ACTIONS_ALL, None, &LoadContext::default()).unwrap();
    let want = include_str!("testdata/vjoy_used.txt");
    let got: Vec<String> = ["Default", "Combat", "Landing", "Nope"]
        .iter()
        .map(|mode| {
            let used: Vec<String> = model
                .vjoy_outputs_used(mode)
                .iter()
                .map(|u| format!("{}/{}/{}", u.vjoy_id, u.input_type.name(), u.input_id))
                .collect();
            format!("{mode}: {}", used.join(","))
        })
        .collect();
    same_text("vjoy_used", &got.join("\n"), want);
    assert!(want.contains("1/button/12"), "the scenario uses something");
}

// ---- OSC ---------------------------------------------------------------------------------

const OSC_UID: &str = "osc-uid-1";

fn osc_profile(uid: Option<&str>, number: i64) -> String {
    let uid_node = uid.map_or(String::new(), |u| format!("<osc-uid>{u}</osc-uid>"));
    format!(
        "<?xml version=\"1.0\" ?><profile version=\"17\"><inputs><input><device-id>{}</device-id><input-type>button</input-type><mode>Default</mode><input-id>{number}</input-id>{uid_node}{}</input></inputs><settings><startup-mode>Last Active</startup-mode><macro-default-delay>0.05</macro-default-delay><macro-delay-source>options</macro-delay-source></settings><library><action id=\"{}\" type=\"description\"/></library><modes><mode>Default</mode></modes><scripts/><devices/></profile>",
        crate::modules::UUID_OSC,
        start(1, "button", &[(1, 1)]),
        fid(1)
    )
}

/// OSC's rows as `resolve_osc_reference` sees them: (uid, kind, number).
fn osc_rows(rows: Arc<Mutex<Vec<(String, InputType, i64)>>>) -> OscLookup {
    OscLookup::new(move |uid, kind, number| {
        let rows = rows.lock().unwrap();
        if let Some(uid) = uid.filter(|u| !u.is_empty()) {
            let ident = rows.iter().find(|r| r.0 == uid).map(|r| (r.1, r.2));
            return (ident, Some(uid.to_owned()));
        }
        let (Some(kind), Some(number)) = (kind, number) else {
            return (None, None);
        };
        match rows.iter().find(|r| r.1 == kind && r.2 == number) {
            Some(r) => (Some((r.1, r.2)), Some(r.0.clone())),
            None => (None, None),
        }
    })
}

#[test]
fn osc_inputs_follow_their_uid_and_missing_ones_are_kept() {
    // A binding on a deleted input never fires on its number.
    let rows = Arc::new(Mutex::new(vec![(
        OSC_UID.to_owned(),
        InputType::JoystickButton,
        3,
    )]));
    let ctx = LoadContext {
        osc: Some(osc_rows(Arc::clone(&rows))),
        ..LoadContext::default()
    };
    // Saved with an old number: the uid's current number is taken on load.
    let mut model = ProfileModel::load(&osc_profile(Some(OSC_UID), 9), None, &ctx).unwrap();
    let key = InputKey::new(
        crate::modules::UUID_OSC,
        InputType::JoystickButton,
        3,
        "Default",
    );
    let input = model.input(&key).unwrap();
    assert_eq!(input.osc_uid.as_deref(), Some(OSC_UID));
    assert!(!model.is_osc_missing(&key));
    assert!(model.load_warnings().is_empty());

    // Deleted; a new input takes the same number: the binding stays on its uid (missing)
    // and is kept in the file.
    *rows.lock().unwrap() = vec![("osc-uid-2".to_owned(), InputType::JoystickButton, 3)];
    model.refresh_osc_items();
    assert!(model.is_osc_missing(&key));
    assert_eq!(model.input(&key).unwrap().osc_uid.as_deref(), Some(OSC_UID));
    assert!(model.xml_text().contains("<osc-uid>osc-uid-1</osc-uid>"));

    // The row comes back under another number: the input follows.
    *rows.lock().unwrap() = vec![(OSC_UID.to_owned(), InputType::JoystickButton, 7)];
    let before = model.edit_count();
    model.refresh_osc_items();
    assert!(model.edit_count() > before);
    let moved = InputKey::new(
        crate::modules::UUID_OSC,
        InputType::JoystickButton,
        7,
        "Default",
    );
    assert!(model.input(&moved).is_some());
    assert!(!model.is_osc_missing(&moved));
}

#[test]
fn a_missing_osc_input_is_named_in_the_load_warning() {
    // Profile._warn_missing_osc
    let rows = Arc::new(Mutex::new(Vec::new()));
    let ctx = LoadContext {
        osc: Some(osc_rows(rows)),
        ..LoadContext::default()
    };
    let model = ProfileModel::load(&osc_profile(Some(OSC_UID), 3), None, &ctx).unwrap();
    assert_eq!(
        model.load_warnings(),
        ["1 binding in this profile is on OSC inputs that no longer exist; they are kept but do nothing."]
    );
}

#[test]
fn an_osc_input_without_a_uid_gets_one_at_a_save() {
    // InputItem.to_xml: the uid is looked up by type and number when the input has none.
    let rows = Arc::new(Mutex::new(vec![(
        OSC_UID.to_owned(),
        InputType::JoystickButton,
        3,
    )]));
    let ctx = LoadContext {
        osc: Some(osc_rows(rows)),
        ..LoadContext::default()
    };
    let model = ProfileModel::load(&osc_profile(None, 3), None, &ctx).unwrap();
    assert!(model.xml_text().contains("<osc-uid>osc-uid-1</osc-uid>"));
}

// ---- scripts -----------------------------------------------------------------------------

fn scripts_ctx() -> LoadContext {
    LoadContext {
        scripts_dir: Some(r"C:\GremlinTest\scripts".to_owned()),
        ..LoadContext::default()
    }
}

#[test]
fn a_script_in_the_scripts_folder_is_saved_relative_through_the_load_context() {
    // 04 S86 / D-04-S86-RELATIVE: the profile the window edits gets the folder from the
    // LoadContext of its load (File > New: `new_in`), not from a later setter.
    let mut loaded = ProfileModel::load(DEVICES_MIXED, None, &scripts_ctx()).unwrap();
    let mut fresh = ProfileModel::new_in(&scripts_ctx());
    for model in [&mut loaded, &mut fresh] {
        model
            .add_script(r"C:\GremlinTest\scripts\example.py", Vec::new())
            .unwrap();
        model
            .add_script(r"C:\Elsewhere\outside.py", Vec::new())
            .unwrap();
        let xml = model.xml_text();
        assert!(xml.contains("<value>example.py</value>"), "{xml}");
        assert!(
            xml.contains(r"<value>C:\Elsewhere\outside.py</value>"),
            "{xml}"
        );
        assert!(!xml.contains(r"GremlinTest\scripts\example.py"), "{xml}");
    }
}

#[test]
fn scripts_follow_python() {
    // ScriptManager: add (named "Instance n"), order by (path, name), rename, remove.
    let mut model = ProfileModel::load(DEVICES_MIXED, None, &scripts_ctx()).unwrap();
    python_ids(&mut model, 1);
    for path in [
        r"C:\Scripts\golden_a.py",
        r"C:\Scripts\aaa.py",
        r"C:\Scripts\aaa.py",
        "inside.py",
    ] {
        model.add_script(path, Vec::new()).unwrap();
    }
    same_text(
        "scripts_1",
        &model.xml_text(),
        include_str!("testdata/scripts_1.xml"),
    );
    model
        .rename_script(r"C:\Scripts\aaa.py", "Instance 2", "Zed")
        .unwrap();
    // A name the file already has: nothing happens.
    model
        .rename_script(r"C:\Scripts\aaa.py", "Instance 1", "Zed")
        .unwrap();
    let removed = model
        .remove_script(r"C:\Scripts\golden_a.py", "Instance 2")
        .unwrap();
    assert!(!removed.is_empty());
    assert_eq!(
        model
            .script_position(r"C:\Scripts\aaa.py", "Zed")
            .unwrap()
            .to_string(),
        include_str!("testdata/scripts_index.txt")
    );
    same_text(
        "scripts_2",
        &model.xml_text(),
        include_str!("testdata/scripts_2.xml"),
    );
    assert!(model.script_position(r"C:\Scripts\gone.py", "x").is_err());
    assert!(model
        .rename_script(r"C:\Scripts\gone.py", "x", "y")
        .is_err());
    assert!(model.remove_script(r"C:\Scripts\gone.py", "x").is_none());
}

#[test]
fn script_settings_are_set_and_counted_as_an_edit() {
    let mut model = ProfileModel::new_in(&scripts_ctx());
    model.add_script("inside.py", Vec::new()).unwrap();
    let variable = parse_element(
        "<variable type=\"bool\"><property type=\"string\"><name>name</name><value>flag</value></property><property type=\"bool\"><name>value</name><value>True</value></property></variable>",
    )
    .unwrap();
    model.mark_clean();
    let before = model.edit_count();
    model
        .set_script_variables(
            r"C:\GremlinTest\scripts\inside.py",
            "Instance 1",
            vec![variable],
        )
        .unwrap();
    assert!(model.edit_count() > before);
    assert!(model.has_unsaved_changes());
    assert!(model.xml_text().contains("<value>flag</value>"));
    let scripts = model.scripts();
    assert_eq!(scripts.len(), 1);
    assert_eq!(scripts[0].path, r"C:\GremlinTest\scripts\inside.py");
    assert_eq!(scripts[0].name, "Instance 1");
}

/// 04 gap 22 (to-do 55): Undo Delete Mode after the mode its Change Mode names was renamed.
/// Every mode edit is one Manage Modes step, so Undo takes the rename back first and the
/// restored action names the mode as it is then; Redo and Undo again keep them in step.
/// Passes on today's code (the gap was checked, not fixed): a stale name needs a rename
/// outside Manage Modes' steps, and no program path makes one.
#[test]
fn undo_delete_mode_after_a_rename_names_the_mode_as_it_is() {
    let change = a_box(
        50,
        "change-mode",
        &format!(
            "{}<target-mode>{}</target-mode>{}{}",
            prop("string", "change-type", "Switch"),
            prop("string", "name", "Combat"),
            prop("string", "action-label", ""),
            prop("activation-mode", "activation-mode", "press")
        ),
    );
    let inputs = [
        input("button", 1, "Spare", &start(1, "button", &[(1, 50)])),
        input("button", 2, "Default", &start(2, "button", &[(2, 4)])),
    ]
    .concat();
    let library = [
        change,
        a_box(4, "play-sound", &prop("string", "filename", "x.wav")),
    ]
    .concat();
    let text = profile(&["Default", "Combat", "Spare"], &inputs, &library);
    let mut model = ProfileModel::load(&text, None, &ctx()).unwrap();
    let spare = InputKey::new(STICK, InputType::JoystickButton, 1, "Spare");
    assert!(model.input(&spare).is_some());

    model
        .edit_modes(&ModeEdit::Delete {
            name: "Spare".to_owned(),
            led_to: None,
        })
        .unwrap();
    model
        .edit_modes(&ModeEdit::Rename {
            old: "Combat".to_owned(),
            new: "Fight".to_owned(),
        })
        .unwrap();
    // Undo: the rename first, then the delete.
    model.undo_modes().unwrap().1.unwrap();
    assert!(model.mode_exists("Combat"));
    model.undo_modes().unwrap().1.unwrap();
    assert!(model.input(&spare).is_some(), "the mode's binding is back");
    let text = model.xml_text();
    assert!(text.contains("<value>Combat</value>"), "{text}");
    assert!(!text.contains("Fight"));
    // Redo both, then Undo both again: the restored action follows the rename.
    model.redo_modes().unwrap().1.unwrap();
    model.redo_modes().unwrap().1.unwrap();
    assert!(model.mode_exists("Fight") && !model.mode_exists("Spare"));
    model.undo_modes().unwrap().1.unwrap();
    model.undo_modes().unwrap().1.unwrap();
    let text = model.xml_text();
    assert!(model.input(&spare).is_some());
    assert!(
        text.contains("<value>Combat</value>") && !text.contains("Fight"),
        "{text}"
    );
}

#[test]
fn a_labelled_unfinished_box_is_named_by_its_label_in_the_window_and_in_the_api() {
    // 04 S11; 13 S61: one box name, the box's own label else its kind's shown name, in the
    // window's list (`unfinished_actions`) and in the API's (`unfinished_boxes`).
    let plain = a_box(3, "play-sound", &prop("string", "filename", ""));
    let labelled = a_box(
        3,
        "play-sound",
        &[
            prop("string", "action-label", "Alarm"),
            prop("string", "filename", ""),
        ]
        .concat(),
    );
    let text = ops_text();
    assert!(text.contains(&plain));
    let mut model = ProfileModel::load(&text.replace(&plain, &labelled), None, &ctx()).unwrap();
    python_ids(&mut model, 1);
    assert_eq!(
        model.unfinished_actions().first().map(String::as_str),
        Some("Alarm: Choose a sound file.")
    );
    let named = model.unfinished_boxes();
    assert!(
        named[0].starts_with("Alarm in ") && named[0].ends_with(": Choose a sound file."),
        "{named:?}"
    );
}

#[test]
fn a_plain_box_is_named_by_the_rules_name_in_the_window_and_in_the_api() {
    // 04 S11; 13 S61: no registry is installed, and the box has no label of its own: the
    // window's list (`unfinished_actions`) and the API's (`unfinished_boxes`, which `left_out`,
    // `busy` and `profile.get` all carry) both name it by the rules' own name, never by its tag.
    // Fails on the old code: `unfinished_boxes` named the box by `box_name` alone, which falls
    // back to the tag ("test-probe in ...") where the window said "Probe".
    let mut rules = ActionRules::new();
    rules.register(
        "test-probe",
        "Probe",
        |_| vec!["Fill the probe.".to_owned()],
    );
    let probe = a_box(3, "test-probe", "");
    let plain = a_box(3, "play-sound", &prop("string", "filename", ""));
    let text = ops_text();
    assert!(text.contains(&plain));
    let context = LoadContext {
        rules: Some(Arc::new(rules)),
        ..LoadContext::default()
    };
    let mut model = ProfileModel::load(&text.replace(&plain, &probe), None, &context).unwrap();
    python_ids(&mut model, 1);
    assert_eq!(
        model.unfinished_actions().first().map(String::as_str),
        Some("Probe: Fill the probe.")
    );
    let named = model.unfinished_boxes();
    assert!(
        named[0].starts_with("Probe in ") && named[0].ends_with(": Fill the probe."),
        "{named:?}"
    );
    assert!(!named.iter().any(|n| n.contains("test-probe")), "{named:?}");
}

#[test]
fn the_save_question_passes_unfinished_boxes_only_when_told_and_names_each_when_not() {
    // 04 S11; 13 S20, S61, S69: one check for every write.
    let boxes = vec![
        "Play Sound in Button 1 (Default): Choose a sound file.".to_owned(),
        "Run Command (Default): Choose a program.".to_owned(),
    ];
    assert_eq!(
        check_unfinished(boxes.clone(), true, "No", "", "save"),
        Ok(boxes.clone())
    );
    assert_eq!(
        check_unfinished(vec![], false, "No", "", "save"),
        Ok(vec![])
    );
    let text =
        check_unfinished(boxes, false, "The copy wasn't written", ", or x", "export").unwrap_err();
    assert_eq!(
        text,
        "The copy wasn't written: 2 boxes aren't finished and would be left out: Play Sound in \
         Button 1 (Default): Choose a sound file; Run Command (Default): Choose a program. \
         Finish them first, or give without_unfinished: true to export without them, or x."
    );
}
