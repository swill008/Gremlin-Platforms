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

// ---- review-c-cleanup (P1): the side put back, and the profile each step will meet -----------
// Each test but the first fails on the rules before this pass.

/// The fact the review asked to settle (04 S46 names only the **current mode is …** tests;
/// BF-G21 the rename): deleting a mode leaves a Change Mode box whose target is that mode as it
/// is, when another mode's binding still reaches the box: its target still names the deleted
/// mode. It pins today's behaviour (a separate finding for the lead), so an Undo step on such a
/// box meets it unchanged.
#[test]
fn a_mode_delete_leaves_a_change_mode_target_to_it_as_it_is() {
    let mut m = ProfileModel::new();
    m.add_mode("Fight").unwrap();
    m.doc.library.push(change_mode("Fight"));
    let one = Input {
        bindings: vec![a_start("s1", &["cm"])],
        ..an_input(1, "Default", "one")
    };
    m.group_mut(STICK).push(one);
    m.sync();
    let deleted = m.delete_mode("Fight").unwrap();
    assert_eq!(m.doc.action("cm").cloned(), Some(change_mode("Fight")));
    assert!(deleted.boxes.is_empty());
    assert!(deleted.tests.is_empty(), "the delete changed no box");
}

/// Blocker 1, shape (a): a Change Mode box a Default binding reaches is retargeted from Landing
/// to Fight, then Fight is deleted. Only the side the Undo puts back counts: it targets Landing,
/// which exists, and the delete didn't change the box, so the step stays and its Undo gives
/// Landing back (the natural fix of the warning). Fails on the old rule: the after side named
/// Fight, so the part and the step went.
#[test]
fn a_change_mode_retargeted_to_a_deleted_mode_keeps_its_undo() {
    with_mode_kinds(|| {
        let mut m = ProfileModel::new();
        m.add_mode("Landing").unwrap();
        m.add_mode("Fight").unwrap();
        m.doc.library.push(change_mode("Landing"));
        let one = Input {
            bindings: vec![a_start("s1", &["cm"])],
            ..an_input(1, "Default", "one")
        };
        m.group_mut(STICK).push(one);
        m.sync();
        m.record_step(StepPlace::FlowEditor, StepKind::Settings, "Retarget", |m| {
            m.doc.library[0] = change_mode("Fight");
            Ok(())
        })
        .unwrap();
        m.delete_mode("Fight").unwrap();
        assert_eq!(m.binding_undo_label().as_deref(), Some("Retarget"));
        assert_eq!(m.binding_undo(), MODEL);
        assert_eq!(m.doc.action("cm").cloned(), Some(change_mode("Landing")));
    });
}

/// Blocker 1, shape (b): a Change Mode box targeting Fight is added after box d (d's connection
/// to it in the same step), then Fight is deleted; the box stays (the Default binding reaches it
/// through d). The Undo puts back nothing that names Fight, so the whole step stays and takes
/// the box away with d's connection: no half step, no box left that nothing holds. Fails on the
/// old rule: the Change Mode part went, and the Undo left it in the library with nothing
/// holding it.
#[test]
fn an_added_change_mode_box_to_a_deleted_mode_is_taken_away_by_its_undo() {
    with_mode_kinds(|| {
        let mut m = ProfileModel::new();
        m.add_mode("Fight").unwrap();
        m.doc.library.push(a_box("d"));
        let one = Input {
            bindings: vec![a_start("s1", &["d"])],
            ..an_input(1, "Default", "one")
        };
        m.group_mut(STICK).push(one);
        m.sync();
        m.record_step(StepPlace::FlowEditor, StepKind::Wiring, "Add cm", |m| {
            m.doc.library.push(change_mode("Fight"));
            add_connection(&mut m.doc.library[0], "d-cm", OUT, "cm", None);
            Ok(())
        })
        .unwrap();
        m.delete_mode("Fight").unwrap();
        assert!(
            m.doc.action("cm").is_some(),
            "the Default binding reaches it"
        );
        assert_eq!(m.binding_undo_label().as_deref(), Some("Add cm"));
        assert_eq!(m.binding_undo(), MODEL);
        assert!(m.doc.action("cm").is_none());
        assert!(connections_of(m.doc.action("d").unwrap()).is_empty());
    });
}

/// SF1, the box-held rule: an older step is judged against the profile it will meet, the
/// profile the newer steps' Undo leaves. P leads to T; Default I1 leads to P, Fight I2 to T.
/// Step A deletes T; step N then disconnects I1 from P (P gets a Default lane). Fight is
/// deleted: A loses its I2 part. Undo N puts I1's connection back, so when A is undone P and T
/// are held again: A stays and plays. Fails on the old rule: A was judged against the profile
/// now (I1 not connected), so P and T were "held by nothing" and A went.
#[test]
fn an_older_step_is_judged_against_the_profile_the_newer_undo_leaves() {
    let mut m = ProfileModel::new();
    m.add_mode("Fight").unwrap();
    let mut p = a_box("p");
    add_connection(&mut p, "p-t", OUT, "t", None);
    m.doc.library.extend([p, a_box("t")]);
    let one = Input {
        bindings: vec![a_start("s1", &["p"])],
        ..an_input(1, "Default", "one")
    };
    let two = Input {
        bindings: vec![a_start("s2", &["t"])],
        ..an_input(2, "Fight", "two")
    };
    m.group_mut(STICK).extend([one, two]);
    m.sync();
    m.record_step(StepPlace::FlowEditor, StepKind::Wiring, "Delete t", |m| {
        m.delete_action("t");
        Ok(())
    })
    .unwrap();
    m.record_step(
        StepPlace::FlowEditor,
        StepKind::Wiring,
        "Disconnect p",
        |m| {
            m.group_mut(STICK)[0].bindings[0].connections.clear();
            let lane = Lane {
                mode: "Default".to_owned(),
                binding: Some("s1".to_owned()),
            };
            set_lane(&mut m.doc.library[0], Some(lane));
            Ok(())
        },
    )
    .unwrap();
    m.delete_mode("Fight").unwrap();
    assert_eq!(m.binding_undo(), MODEL, "Disconnect p");
    assert_eq!(m.binding_undo_label().as_deref(), Some("Delete t"));
    assert_eq!(m.binding_undo(), MODEL, "Delete t");
    let to: Vec<String> = connections_of(m.doc.action("p").unwrap())
        .into_iter()
        .map(|c| c.to)
        .collect();
    assert_eq!(to, ["t"]);
    assert!(m.doc.action("t").is_some());
}

/// SF1, the connection rule: Default I1 leads to Y, Y to X; Fight I2 leads to Y; Default I3 to
/// X. Step A deletes Y; step N then deletes X. Fight is deleted: A loses its I2 part. Undo N
/// puts X back, so A's Undo, which reconnects Y to X, meets X: A stays and plays. Fails on the
/// old rule: X was not in the profile now, so Y's part, then I1's, then A went.
#[test]
fn an_older_step_meets_the_box_a_newer_undo_puts_back() {
    let mut m = ProfileModel::new();
    m.add_mode("Fight").unwrap();
    let mut y = a_box("y");
    add_connection(&mut y, "y-x", OUT, "x", None);
    m.doc.library.extend([y, a_box("x")]);
    let one = Input {
        bindings: vec![a_start("s1", &["y"])],
        ..an_input(1, "Default", "one")
    };
    let two = Input {
        bindings: vec![a_start("s2", &["y"])],
        ..an_input(2, "Fight", "two")
    };
    let three = Input {
        bindings: vec![a_start("s3", &["x"])],
        ..an_input(3, "Default", "three")
    };
    m.group_mut(STICK).extend([one, two, three]);
    m.sync();
    for (label, id) in [("Delete y", "y"), ("Delete x", "x")] {
        m.record_step(StepPlace::FlowEditor, StepKind::Wiring, label, |m| {
            m.delete_action(id);
            Ok(())
        })
        .unwrap();
    }
    m.delete_mode("Fight").unwrap();
    assert_eq!(m.binding_undo(), MODEL, "Delete x");
    assert_eq!(m.binding_undo_label().as_deref(), Some("Delete y"));
    assert_eq!(m.binding_undo(), MODEL, "Delete y");
    let to: Vec<String> = connections_of(m.doc.action("y").unwrap())
        .into_iter()
        .map(|c| c.to)
        .collect();
    assert_eq!(to, ["x"]);
}

/// SF2: a step that doesn't name the deleted mode loses a part whose Undo would connect to a
/// box the delete took. Default I1 and Fight I2 both lead to S; step N (Default) disconnects I1
/// from S; deleting Fight takes S. N's one part would put back I1's connection to S, so it goes,
/// and N with it. Fails on the old rule: N named only Default and stayed whole, an Undo that is
/// always refused.
#[test]
fn a_step_not_naming_the_mode_loses_a_connection_to_a_box_the_delete_took() {
    let mut m = ProfileModel::new();
    m.add_mode("Fight").unwrap();
    m.doc.library.push(a_box("s"));
    let one = Input {
        bindings: vec![a_start("s1", &["s"])],
        ..an_input(1, "Default", "one")
    };
    let two = Input {
        bindings: vec![a_start("s2", &["s"])],
        ..an_input(2, "Fight", "two")
    };
    m.group_mut(STICK).extend([one, two]);
    m.sync();
    m.record_step(StepPlace::FlowEditor, StepKind::Wiring, "Disconnect", |m| {
        m.group_mut(STICK)[0].bindings[0].connections.clear();
        m.sync();
        Ok(())
    })
    .unwrap();
    m.delete_mode("Fight").unwrap();
    assert!(
        m.doc.action("s").is_none(),
        "only Fight's binding reached s"
    );
    assert!(!m.can_binding_undo(), "its one part would connect to s");
    assert_eq!(m.binding_undo(), Ok(None));
}
