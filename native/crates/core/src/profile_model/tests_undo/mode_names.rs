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
// Each test fails on the code before it (the fact test, P1's pin, flipped with 04 S46's target rule).

/// 04 S46 (as the user approved it, mem/tools 0ad6d2bc8): deleting a mode takes it out of every
/// Change Mode box's targets, as it takes it out of every **current mode is …** test. The box
/// is found by its kind's declared modes; a target naming another mode stays. The delete records
/// the box as one it changed (so the Undo list's rules see it changed). Fails on the code before:
/// the box kept its target to the deleted mode.
#[test]
fn a_mode_delete_takes_the_mode_out_of_change_mode_targets() {
    with_mode_kinds(|| {
        let mut m = ProfileModel::new();
        m.add_mode("Fight").unwrap();
        m.doc.library.push(two_targets("Fight", "Default"));
        let one = Input {
            bindings: vec![a_start("s1", &["cm"])],
            ..an_input(1, "Default", "one")
        };
        m.group_mut(STICK).push(one);
        m.sync();
        let deleted = m.delete_mode("Fight").unwrap();
        let cm = m.doc.action("cm").unwrap();
        assert_eq!(crate::action_registry::modes_named(cm), ["Default"]);
        assert_eq!(deleted.tests.len(), 1, "the delete changed the box");
        assert_eq!(deleted.tests[0].0, two_targets("Fight", "Default"));
        assert!(deleted.boxes.is_empty());
    });
}

/// 04 S46: one Undo of Delete Mode (Manage Modes) puts the mode back and the target it took out
/// of the Change Mode box. Fails on the code before: the delete took no target (the box came out
/// unchanged), so there was nothing to put back; with the target taken and not put back, the
/// box would stay without it.
#[test]
fn one_undo_of_a_mode_delete_puts_back_the_mode_and_the_change_mode_target() {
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
        m.edit_modes(&ModeEdit::Delete {
            name: "Fight".to_owned(),
            led_to: None,
        })
        .unwrap();
        let cm = m.doc.action("cm").unwrap();
        assert!(
            crate::action_registry::modes_named(cm).is_empty(),
            "no target left"
        );
        m.undo_modes().unwrap().1.unwrap();
        assert!(m.mode_exists("Fight"));
        assert_eq!(m.doc.action("cm").cloned(), Some(change_mode("Fight")));
    });
}

/// A Change Mode box `cm` with two targets.
fn two_targets(first: &str, second: &str) -> Element {
    let target = |mode: &str| {
        format!(
            "<target-mode><property type=\"string\"><name>name</name><value>{mode}</value>\
             </property></target-mode>"
        )
    };
    parse_element(&format!(
        "<action id=\"cm\" type=\"change-mode\">{}{}</action>",
        target(first),
        target(second)
    ))
    .unwrap()
}

/// Blocker 1, shape (a), under 04 S46 as approved (the delete takes the mode out of Change Mode
/// targets): a Change Mode box a Default binding reaches is retargeted from Landing to Fight,
/// then Fight is deleted. The delete takes the Fight target out, so the box is no longer as the
/// step left it: its part is one the delete changed, it goes, and the step with it (its Undo
/// could only be refused). One Undo of the delete (Manage Modes) puts the target back. Fails on
/// the code before: the delete left the target, so the step stayed.
#[test]
fn a_change_mode_retargeted_to_a_deleted_mode_loses_its_step_to_the_delete() {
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
        let cm = m.doc.action("cm").unwrap();
        assert!(crate::action_registry::modes_named(cm).is_empty());
        assert!(!m.can_binding_undo(), "the delete changed the box");
    });
}

/// Blocker 1, shape (b), under 04 S46 as approved: a Change Mode box targeting Fight is added
/// after box d (d's connection to it in the same step), then Fight is deleted. The delete takes
/// the Fight target out of the box, which stays (the Default binding reaches it through d), so
/// the box's part is one the delete changed and goes; d's part stays. The Undo takes d's
/// connection away, and the box, which nothing holds after that, goes too (16 S91, the user:
/// "a box nothing holds after the play goes"): the gesture is undone in full and no box is left
/// that nothing holds. Redo puts both back. Fails on the code before: the Undo left the box,
/// held by nothing.
#[test]
fn an_added_change_mode_box_to_a_deleted_mode_goes_with_its_undo_and_comes_back_on_redo() {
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
        let emptied = m
            .doc
            .action("cm")
            .cloned()
            .expect("the Default binding reaches it");
        assert!(crate::action_registry::modes_named(&emptied).is_empty());
        let to = |m: &ProfileModel| -> Vec<String> {
            connections_of(m.doc.action("d").unwrap())
                .into_iter()
                .map(|c| c.to)
                .collect()
        };
        assert_eq!(m.binding_undo_label().as_deref(), Some("Add cm"));
        assert_eq!(m.binding_undo(), MODEL);
        assert!(to(&m).is_empty(), "d's connection is taken away");
        assert!(m.doc.action("cm").is_none(), "nothing holds it: it goes");
        assert_eq!(m.binding_redo(), MODEL);
        assert_eq!(to(&m), ["cm"]);
        assert_eq!(
            m.doc.action("cm").cloned(),
            Some(emptied),
            "as the delete left it"
        );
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

// ---- review-undo-four (round 2): the let-go's scope, B1 ---------------------------------------

/// B1, the regression probe (review-undo-four F2a): Default I1 leads to x, x to c; Fight I2 to c;
/// Default I3 to d. Step O disconnects x from c (c keeps no lane: I2 holds it); step N connects
/// d to c. Fight is deleted: c stays (d holds it). Undo N takes d's connection away and leaves c
/// (no mode delete pruned it out of N), so Undo O, which puts x's connection to c back, plays.
/// Fails on 9ee50905f (the let-go took every box the play let go of): c went, and O was refused
/// on every try.
#[test]
fn an_older_step_plays_after_a_newer_undo_leaves_its_box() {
    let mut m = ProfileModel::new();
    m.add_mode("Fight").unwrap();
    let mut x = a_box("x");
    add_connection(&mut x, "x-c", OUT, "c", None);
    m.doc.library.extend([x, a_box("d"), a_box("c")]);
    let one = Input {
        bindings: vec![a_start("s1", &["x"])],
        ..an_input(1, "Default", "one")
    };
    let two = Input {
        bindings: vec![a_start("s2", &["c"])],
        ..an_input(2, "Fight", "two")
    };
    let three = Input {
        bindings: vec![a_start("s3", &["d"])],
        ..an_input(3, "Default", "three")
    };
    m.group_mut(STICK).extend([one, two, three]);
    m.sync();
    m.record_step(
        StepPlace::FlowEditor,
        StepKind::Wiring,
        "Disconnect x-c",
        |m| m.disconnect("x-c"),
    )
    .unwrap();
    m.record_step(
        StepPlace::FlowEditor,
        StepKind::Wiring,
        "Connect d to c",
        |m| {
            let at = m
                .doc
                .library
                .iter()
                .position(|b| b.attribute("id") == Some("d"));
            add_connection(&mut m.doc.library[at.unwrap()], "d-c", OUT, "c", None);
            Ok(())
        },
    )
    .unwrap();
    m.delete_mode("Fight").unwrap();
    assert!(m.doc.action("c").is_some(), "d reaches c");
    assert_eq!(m.binding_undo(), MODEL, "Connect d to c");
    assert!(
        m.doc.action("c").is_some(),
        "no mode delete pruned it: it stays"
    );
    assert_eq!(m.binding_undo(), MODEL, "Disconnect x-c plays");
    let to: Vec<String> = connections_of(m.doc.action("x").unwrap())
        .into_iter()
        .map(|c| c.to)
        .collect();
    assert_eq!(to, ["c"]);
}

/// S1 (review-undo-four F1), 04 S46: a box the let-go took names its modes in the step, so a
/// later delete of one of them judges that part, and Redo never puts back a target naming a
/// deleted mode. L is a Change Mode box targeting Land, held by Fight's I2. Step "Add c" adds
/// a Change Mode box c (targeting Fight) after Default's d, connected on to L. Delete Fight
/// takes c's target out (c's part is pruned); Undo takes d's connection away and lets c go,
/// and L, which only c held. Delete Land: the step's part on L names Land, so it goes, then the
/// parts that connect to it, and the step. Fails on the commit before: the step named only
/// Default, so Redo put L back targeting Land.
#[test]
fn redo_never_puts_back_a_let_go_target_naming_a_deleted_mode() {
    with_mode_kinds(|| {
        let mut m = ProfileModel::new();
        m.add_mode("Fight").unwrap();
        m.add_mode("Land").unwrap();
        let mut l = change_mode("Land");
        l.set_attribute("id", "l");
        m.doc.library.extend([a_box("d"), l]);
        let one = Input {
            bindings: vec![a_start("s1", &["d"])],
            ..an_input(1, "Default", "one")
        };
        let two = Input {
            bindings: vec![a_start("s2", &["l"])],
            ..an_input(2, "Fight", "two")
        };
        m.group_mut(STICK).extend([one, two]);
        m.sync();
        m.record_step(StepPlace::FlowEditor, StepKind::Wiring, "Add c", |m| {
            let mut c = change_mode("Fight");
            c.set_attribute("id", "c");
            add_connection(&mut c, "c-l", OUT, "l", None);
            m.doc.library.push(c);
            add_connection(&mut m.doc.library[0], "d-c", OUT, "c", None);
            Ok(())
        })
        .unwrap();
        m.delete_mode("Fight").unwrap();
        assert_eq!(m.binding_undo(), MODEL);
        assert!(
            m.doc.action("c").is_none() && m.doc.action("l").is_none(),
            "let go"
        );
        assert!(m.can_binding_redo());
        m.delete_mode("Land").unwrap();
        assert!(!m.can_binding_redo(), "the step went with Land");
        assert_eq!(m.binding_redo(), Ok(None));
        assert!(m.doc.action("l").is_none());
    });
}

// ---- review-undo-four S2: one owner for mode renames and deletes reaching outside lists -------

/// A list kept outside the profile, as the API journal is: the changes it holds (newest last)
/// and what it was told.
#[derive(Default)]
struct OutsideList {
    changes: Mutex<Vec<ModelChange>>,
    told: Mutex<Vec<String>>,
}

impl OutsideSteps for OutsideList {
    fn mode_renamed(&self, profile: u64, old: &str, new: &str) {
        lock(&self.told).push(format!("{profile}: {old} -> {new}"));
    }

    fn mode_deleted(&self, profile: u64, mode: &str, judge: &DeleteJudge<'_>) {
        lock(&self.told).push(format!("{profile}: {mode} deleted"));
        let mut changes = lock(&self.changes);
        let stays = judge.judge(changes.iter_mut().rev().map(Some).collect(), false);
        let mut stays = stays.into_iter().rev();
        changes.retain(|_| stays.next().unwrap_or(true));
    }
}

/// A model with Default's I1 and Fight's I2, both leading to box s, and its own outside list.
fn watched_model(list: &Arc<OutsideList>) -> ProfileModel {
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
    let weak: std::sync::Weak<dyn OutsideSteps> = Arc::downgrade(list) as _;
    m.watch_outside_steps(weak);
    m
}

/// S2 (review-undo-four F3), the lead: every mode rename and delete passes through the model,
/// which tells the list kept outside it (the API journal), and the list judges its steps by the
/// person's list's rule. Two models with their own lists in one process: each list hears only
/// its model. A delete of Fight drops the outside step on Fight's input (its side put back names
/// Fight) and the outside step whose Undo would reconnect Default's I1 to s, which the delete
/// took (SF2). A model no list took a step from has no watcher, and its rename and delete tell
/// nobody. Fails on the code before: no model told any outside list.
#[test]
fn a_mode_rename_or_delete_reaches_only_the_model_s_own_outside_list() {
    let (first, second) = (
        Arc::new(OutsideList::default()),
        Arc::new(OutsideList::default()),
    );
    let mut a = watched_model(&first);
    let mut b = watched_model(&second);
    let mut alone = ProfileModel::new();
    alone.add_mode("Fight").unwrap();
    assert!(
        alone.binding_undo.outside.is_none(),
        "no list took a step from it"
    );
    // The outside list's steps of `a`: the Fight input renamed, then I1 disconnected from s.
    let ((), renamed) = a.capture_change(|m| m.group_mut(STICK)[1].action_name = "x".to_owned());
    let ((), cut) = a.capture_change(|m| {
        m.group_mut(STICK)[0].bindings[0].connections.clear();
        m.sync();
    });
    lock(&first.changes).extend([renamed, cut]);
    b.rename_mode("Fight", "Air").unwrap();
    alone.rename_mode("Fight", "Air").unwrap();
    alone.delete_mode("Air").unwrap();
    a.delete_mode("Fight").unwrap();
    assert!(a.doc.action("s").is_none(), "only Fight's I2 reached s");
    let (a_id, b_id) = (a.id(), b.id());
    assert_eq!(*lock(&first.told), [format!("{a_id}: Fight deleted")]);
    assert_eq!(*lock(&second.told), [format!("{b_id}: Fight -> Air")]);
    assert!(lock(&first.changes).is_empty(), "both outside steps went");
}
