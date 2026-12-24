// SPDX-License-Identifier: GPL-3.0-only

//! A held step and a mode rename, `ModelChange::inputs`, and the steps naming the modes boxes' settings name.

use super::*;

/// 04 S44: the public whole-box rename (`modes::rename_mode_in_whole_box`, which the user's own
/// rename hands the Undo list's copies and which the control API's journal uses) renames a
/// Change Mode target too, so a held step renamed with it lets Undo find the box as the rename
/// left it and put back its settings with the new target. No behaviour change: the function was
/// the private wrapper in `modes.rs` under another name, so on the old code this test does not
/// compile; API's `a_journal_steps_change_mode_target_follows_a_rename` is the one that fails.
#[test]
fn a_held_step_s_change_mode_target_follows_a_rename() {
    let mut m = ProfileModel::new();
    m.doc.library.push(change_mode("Combat"));
    m.record_step(StepPlace::FlowEditor, StepKind::Settings, "Edit", |m| {
        m.doc.library[0].set_attribute("gain", "2");
        Ok(())
    })
    .unwrap();
    let rename_box = |b: &mut Element| {
        modes::rename_mode_in_whole_box(b, "Combat", "Air");
    };
    rename_box(&mut m.doc.library[0]);
    m.rename_mode_in_binding_steps("Combat", "Air", &rename_box);
    assert_eq!(m.binding_undo(), MODEL);
    let text = actions::et_tostring(&m.doc.library[0]);
    assert!(text.contains("<value>Air</value>"), "{text}");
    assert_eq!(m.doc.library[0].attribute("gain"), None);
}

/// 13 S7: a change names the inputs it changed and those whose starts reach a box it changed,
/// before or after, each once; an input reaching only boxes it left alone is not named. Fails on
/// the old code: there was no `ModelChange::inputs`.
#[test]
fn model_change_inputs_lists_a_reaching_input() {
    let mut m = ProfileModel::new();
    let mut c = a_box("c");
    add_connection(&mut c, "ce", OUT, "e", None);
    m.doc.library.extend([a_box("d"), c, a_box("e")]);
    let one = Input {
        bindings: vec![a_start("s1", &["d"])],
        ..an_input(1, "Default", "one")
    };
    let two = Input {
        bindings: vec![a_start("s2", &["c"])],
        ..an_input(2, "Default", "two")
    };
    m.group_mut(STICK)
        .extend([one, two, an_input(3, "Default", "three")]);
    m.sync();
    let ((), change) = m.capture_change(|m| {
        "renamed".clone_into(&mut m.groups[0].1[2].action_name);
        // Two reaches e only before: c no longer connects to it.
        assert!(remove_connection(&mut m.doc.library[1], "ce"));
        m.doc.library[2].set_attribute("gain", "2");
    });
    assert_eq!(change.inputs(), [key(3, "Default"), key(2, "Default")]);
    let mut renamed = change.clone();
    renamed.rename_mode("Default", "Air", &|_: &mut Element| {});
    assert_eq!(renamed.inputs(), [key(3, "Air"), key(2, "Air")]);
}

/// 13 S7: an input that reaches a changed box only before the change (a deleted box) or only
/// after it (an added box) is named, the old profile's first; one reaching a box left alone is
/// not. None of them changed. Fails on the old code: there was no `ModelChange::inputs`; and a
/// `between` that read only one side would miss one of the two.
#[test]
fn model_change_inputs_lists_inputs_reaching_a_deleted_or_added_box() {
    let mut m = ProfileModel::new();
    m.doc.library.extend([a_box("d"), a_box("e")]);
    let to = |n: i64, start: &str, target: &str| Input {
        bindings: vec![a_start(start, &[target])],
        ..an_input(n, "Default", "button")
    };
    m.group_mut(STICK)
        .extend([to(1, "s1", "d"), to(2, "s2", "f"), to(3, "s3", "e")]);
    m.sync();
    let ((), change) = m.capture_change(|m| {
        // One's start still connects to d, which is gone; two's to f, which comes.
        m.doc.library.remove(0);
        m.doc.library.push(a_box("f"));
    });
    assert_eq!(change.inputs(), [key(1, "Default"), key(2, "Default")]);
}

/// 3.5: a mode delete drops only the parts of a step that name the mode, side tables included: the
/// kept step, played again, writes no `made_types` entry for a box it no longer puts back. Fails
/// on the old code: the dropped box's entry stayed in the step and came back on Redo.
#[test]
fn a_kept_step_after_a_mode_delete_writes_no_side_table_entry_for_a_dropped_box() {
    let mut m = ProfileModel::new();
    m.add_mode("Combat").unwrap();
    m.record_step(StepPlace::FlowEditor, StepKind::Wiring, "Add two", |m| {
        m.doc.library.push(a_box("kept"));
        m.doc.library.push(in_lane("gone", "Combat"));
        m.made_types.insert("kept".to_owned(), InputType::Keyboard);
        m.made_types.insert("gone".to_owned(), InputType::Keyboard);
        Ok(())
    })
    .unwrap();
    m.forget_mode_in_binding_steps("Combat");
    assert_eq!(m.binding_undo(), MODEL);
    assert!(!m.made_types.contains_key("kept"));
    m.made_types.remove("gone");
    assert_eq!(m.binding_redo(), MODEL);
    assert!(m.made_types.contains_key("kept"));
    assert!(!m.made_types.contains_key("gone"));
}

// ---- a step names the modes its boxes' settings name (16 S91, 04 S46) -----------------------
// Both tests fail on the old code: the step named only Default and stayed after Delete Mode.

/// The registry with Change Mode and Condition declaring the modes their settings name (the
/// actions crate's own readers are `change_mode::target_modes` and `mode_test::modes_named`).
fn with_mode_kinds<R>(f: impl FnOnce() -> R) -> R {
    fn targets(action: &Element) -> Vec<String> {
        let mut out = Vec::new();
        let mut stack = vec![action];
        while let Some(e) = stack.pop() {
            if e.tag == "target-mode" {
                out.extend(crate::wiring::property_text(e, "name"));
            }
            stack.extend(e.elements());
        }
        out
    }
    fn tested(action: &Element) -> Vec<String> {
        let mut out = Vec::new();
        let mut stack = vec![action];
        while let Some(e) = stack.pop() {
            let test = e.tag == "condition"
                && crate::wiring::property_text(e, "condition-type").as_deref()
                    == Some("current_mode");
            if test {
                let modes = e.child("modes").into_iter().flat_map(Element::elements);
                out.extend(modes.filter_map(Element::text).map(|m| m.trim().to_owned()));
            }
            stack.extend(e.elements());
        }
        out
    }
    let declarations = crate::action_registry::all()
        .iter()
        .cloned()
        .map(|mut d| {
            d.modes = match d.tag {
                "change-mode" => Some(targets),
                "condition" => Some(tested),
                _ => d.modes,
            };
            d
        })
        .collect();
    crate::action_registry::with_declarations(declarations, f)
}

/// A step whose only part is a Change Mode box targeting Fight, made in Default, goes when Fight
/// is deleted: the part names Fight in its settings (the hardware layout's "Delete actions of
/// Button 1" after Delete Mode "Fight", cdiag-d1).
#[test]
fn a_step_on_a_change_mode_box_targeting_a_deleted_mode_goes() {
    with_mode_kinds(|| {
        let mut m = ProfileModel::new();
        m.add_mode("Fight").unwrap();
        let mut cm = change_mode("Fight");
        set_lane(
            &mut cm,
            Some(Lane {
                mode: "Default".to_owned(),
                binding: None,
            }),
        );
        m.doc.library.push(cm);
        m.record_step(StepPlace::FlowEditor, StepKind::Wiring, "Delete cm", |m| {
            m.delete_action("cm");
            Ok(())
        })
        .unwrap();
        assert!(m.can_binding_undo());
        m.delete_mode("Fight").unwrap();
        assert!(!m.can_binding_undo(), "the step's one part named Fight");
        assert_eq!(m.binding_undo(), Ok(None));
    });
}

/// A step on a Condition whose **current mode is …** test names Fight goes when Fight is deleted
/// (the delete takes Fight out of the test, 04 S46, so the part could not be put back).
#[test]
fn a_step_on_a_condition_testing_a_deleted_mode_goes() {
    with_mode_kinds(|| {
        let mut m = ProfileModel::new();
        m.add_mode("Fight").unwrap();
        let condition = parse_element(
            "<action id=\"cond\" type=\"condition\"><condition><property type=\"string\">\
             <name>condition-type</name><value>current_mode</value></property><modes>\
             <mode>Fight</mode><mode>Default</mode></modes></condition>\
             <lane mode=\"Default\"/></action>",
        )
        .unwrap();
        m.doc.library.push(condition);
        m.record_step(
            StepPlace::FlowEditor,
            StepKind::Settings,
            "Edit cond",
            |m| {
                m.doc.library[0].set_attribute("gain", "2");
                Ok(())
            },
        )
        .unwrap();
        m.delete_mode("Fight").unwrap();
        assert!(m.doc.action("cond").is_some());
        assert!(!m.can_binding_undo(), "the step's one part named Fight");
    });
}

/// The shape of the hardware layout's "Delete actions of Button 1" (cdiag-d1): the step took the
/// Change Mode box targeting Fight and the start's connection to it. On Delete Mode "Fight" the
/// box part names Fight and goes, so the input part, whose Undo would put back a connection to
/// that box, goes with it, and the step with no part left goes (the lead, job 61 follow-up: part
/// by part, a step is kept only while what it puts back is there). Fails on the rule before: the
/// input part (Default) stayed, and its Undo was refused (CANT_PUT_BACK).
#[test]
fn an_input_part_connected_to_a_dropped_change_mode_box_goes_with_it() {
    with_mode_kinds(|| {
        let mut m = ProfileModel::new();
        m.add_mode("Fight").unwrap();
        m.doc.library.push(change_mode("Fight"));
        let one = Input {
            bindings: vec![a_start("s1", &["cm"])],
            ..an_input(1, "Default", "one")
        };
        m.group_mut(STICK).push(one);
        m.sync();
        m.record_step(
            StepPlace::DeviceBindings,
            StepKind::Wiring,
            "Delete actions of Button 1",
            |m| {
                m.delete_action("cm");
                Ok(())
            },
        )
        .unwrap();
        assert!(m.inputs().next().unwrap().bindings[0]
            .connections
            .is_empty());
        m.delete_mode("Fight").unwrap();
        assert!(!m.can_binding_undo(), "both parts went with Fight");
        assert_eq!(m.binding_undo(), Ok(None));
    });
}
