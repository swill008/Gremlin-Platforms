// SPDX-License-Identifier: GPL-3.0-only

//! A step names the modes its boxes' settings name, and goes with them on a mode delete (16 S91, 04 S46).

use super::*;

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

/// The hardware layout's "Delete actions of Button 1" as D1 found it with the registry
/// installed: the step holds Button 1 (Default) and the boxes it deleted, a Double Tap whose
/// point leads to a Tempo and to a Change Mode box targeting Fight. On Delete Mode "Fight" the
/// Change Mode part goes (it names Fight), then the Double Tap and the input (they would connect
/// to it); the Tempo names no mode and connects to nothing, so it was kept. Undo would put back a
/// lone Tempo nothing holds, so it goes too and the step with it (the lead, job 61 follow-up: a
/// box part no kept part's start reaches goes). Fails on the rule before: the Tempo part stayed.
#[test]
fn a_lone_tempo_left_after_its_change_mode_and_input_go_takes_the_step_with_it() {
    with_mode_kinds(|| {
        let mut m = ProfileModel::new();
        m.add_mode("Fight").unwrap();
        let mut tempo = a_box("t");
        tempo.set_attribute("type", "tempo");
        let mut tap = a_box("dt");
        tap.set_attribute("type", "double-tap");
        add_connection(&mut tap, "dt-t", OUT, "t", None);
        add_connection(&mut tap, "dt-cm", OUT, "cm", None);
        m.doc.library.extend([tempo, tap, change_mode("Fight")]);
        let one = Input {
            bindings: vec![a_start("s1", &["dt"])],
            ..an_input(1, "Default", "one")
        };
        m.group_mut(STICK).push(one);
        m.sync();
        m.record_step(
            StepPlace::DeviceBindings,
            StepKind::Wiring,
            "Delete actions of Button 1",
            |m| {
                for id in ["t", "dt", "cm"] {
                    m.delete_action(id);
                }
                Ok(())
            },
        )
        .unwrap();
        assert!(m.doc.library.is_empty());
        m.delete_mode("Fight").unwrap();
        assert!(!m.can_binding_undo(), "no lone Tempo is left to put back");
        assert_eq!(m.binding_undo(), Ok(None));
    });
}
