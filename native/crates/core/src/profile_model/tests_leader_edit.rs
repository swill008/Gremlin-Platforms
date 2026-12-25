// SPDX-License-Identifier: GPL-3.0-only

//! The model's leader edits (to-do 272; 16 S2, S8, S9, S68, S78, S80, S93; L2, L5, L6, L14).
//! Every test fails on the old code: there were no loose leaders, no looks and none of these
//! calls, so a line could only be a connection, made whole or refused whole.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use super::leader_edit::{no_leader, Drawn, NO_BOX_END, NO_OUTPUT};
use super::refusal::Refusal;
use super::*;
use crate::flow::{
    self, End, FlowGraph, Head, InEnd, LeaderLook, LookChange, OutEnd, Place, Shape, OUT,
};
use crate::profile_xml::{Binding, Element, Input};

const STICK: &str = "11111111-1111-4111-8111-111111111111";
const AT: Place = Place { x: 600, y: 340 };

fn a_box(id: &str, kind: &str) -> Element {
    let mut b = Element::new("action");
    b.set_attribute("id", id);
    b.set_attribute("type", kind);
    b
}

fn start(id: &str, behavior: &str) -> Binding {
    Binding {
        id: id.to_owned(),
        behavior: behavior.to_owned(),
        virtual_button: None,
        note: String::new(),
        plugin_command: None,
        place: None,
        gate_places: crate::flow::GatePlaces::default(),
        size: crate::flow::SavedSize::default(),
        gate_sizes: crate::flow::GateSizes::default(),
        gate_leaders: crate::flow::GateLeaders::default(),
        connections: Vec::new(),
    }
}

/// A button start `s-btn` and an axis start `s-axis`, a Tempo, a keyboard and a vJoy box; new
/// ids are `new-1`, `new-2`...
fn model() -> ProfileModel {
    let mut m = ProfileModel::new();
    for (kind, n, s) in [
        ("button", 1, start("s-btn", "button")),
        ("axis", 2, start("s-axis", "axis")),
    ] {
        m.group_mut(STICK).push(Input {
            device_id: STICK.to_owned(),
            input_type: kind.to_owned(),
            mode: "Default".to_owned(),
            input_id: n.to_string(),
            osc_uid: None,
            bindings: vec![s],
            action_name: String::new(),
        });
    }
    m.doc.library = vec![
        a_box("tempo", "tempo"),
        a_box("key", "map-to-keyboard"),
        a_box("vjoy", "map-to-vjoy"),
    ];
    m.sync();
    let mut n = 0;
    m.set_id_source(move || {
        n += 1;
        format!("new-{n}")
    });
    m
}

fn connection_ids(m: &ProfileModel) -> Vec<String> {
    let graph = FlowGraph::of(&m.doc);
    let mut ids: Vec<String> = graph
        .starts()
        .iter()
        .map(|s| s.start.clone())
        .chain(graph.boxes().iter().cloned())
        .flat_map(|from| {
            graph
                .outs(&from)
                .into_iter()
                .map(|c| c.id.clone())
                .collect::<Vec<_>>()
        })
        .collect();
    ids.sort();
    ids
}

fn point(from: &str, point: &str) -> OutEnd {
    OutEnd::Point {
        from: from.to_owned(),
        point: point.to_owned(),
    }
}

fn thick() -> LeaderLook {
    LeaderLook {
        weight: 30,
        ..LeaderLook::default()
    }
}

#[test]
fn a_leader_drawn_between_two_points_that_fit_is_a_connection_with_its_look() {
    let mut m = model();
    let drawn = m
        .draw_leader(
            point("s-btn", OUT),
            InEnd::Box("tempo".into()),
            thick(),
            End::Input,
            AT,
        )
        .unwrap();
    assert_eq!(
        drawn,
        Drawn {
            id: "new-1".into(),
            refused: None
        }
    );
    assert_eq!(connection_ids(&m), ["new-1"]);
    assert_eq!(m.look_of("new-1").unwrap().weight, 30);
    assert!(m.loose_leaders().is_empty());
}

#[test]
fn a_refused_drop_leaves_the_let_go_end_free_and_says_why() {
    // Answer 88 a: the same fit check as today's drops; the leader is still made, loose.
    let mut m = model();
    let drawn = m
        .draw_leader(
            point("s-axis", OUT),
            InEnd::Box("tempo".into()),
            thick(),
            End::Input,
            AT,
        )
        .unwrap();
    assert_eq!(
        drawn.refused,
        Some(Refusal(
            "Not connected: Tempo takes a button, and Y Axis is an axis.".to_owned()
        ))
    );
    assert!(connection_ids(&m).is_empty(), "the Run never sees it");
    assert_eq!(m.loose_leaders().len(), 1);
    assert_eq!(m.loose_leaders()[0].into, InEnd::Free(AT));
    assert_eq!(m.loose_leaders()[0].look.weight, 30);
}

#[test]
fn a_leader_needs_a_box_end_and_an_end_box_has_no_output() {
    let mut m = model();
    assert_eq!(
        m.draw_leader(
            OutEnd::Free(AT),
            InEnd::Free(AT),
            LeaderLook::default(),
            End::Input,
            AT
        ),
        Err(Refusal(NO_BOX_END.to_owned()))
    );
    assert_eq!(
        m.draw_leader(
            point("vjoy", OUT),
            InEnd::Free(AT),
            LeaderLook::default(),
            End::Input,
            AT
        ),
        Err(Refusal(NO_OUTPUT.to_owned()))
    );
}

#[test]
fn detaching_an_end_makes_the_connection_loose_with_its_id_and_look_and_the_box_keeps_its_lane() {
    let mut m = model();
    let id = m.connect("s-btn", OUT, "key").unwrap();
    m.set_look(
        &[&id],
        &LookChange {
            head_end: Some(Head::Solid),
            ..LookChange::default()
        },
    )
    .unwrap();
    m.free_end(&id, End::Input, AT).unwrap();
    assert!(connection_ids(&m).is_empty());
    let loose = &m.loose_leaders()[0];
    assert_eq!(loose.id, id);
    assert_eq!(loose.out, point("s-btn", OUT));
    assert_eq!(loose.look.head_end, Head::Solid);
    assert!(
        m.action("key").and_then(flow::lane_of).is_some(),
        "kept, as disconnect keeps it"
    );
    // Attaching the end again makes the same connection.
    assert_eq!(m.attach_end(&id, End::Input, "key", None, None), Ok(None));
    assert_eq!(connection_ids(&m), std::slice::from_ref(&id));
    assert_eq!(m.look_of(&id).unwrap().head_end, Head::Solid);
    assert!(m.loose_leaders().is_empty());
}

#[test]
fn an_end_dragged_onto_a_box_that_does_not_fit_is_left_free_where_let_go() {
    let mut m = model();
    let id = m.connect("s-axis", OUT, "vjoy").unwrap();
    let refused = m
        .attach_end(&id, End::Input, "tempo", None, Some(AT))
        .unwrap();
    assert!(refused.is_some());
    assert!(connection_ids(&m).is_empty());
    assert_eq!(m.loose_leaders()[0].into, InEnd::Free(AT));
    // A menu row (no place): nothing moves.
    let refused = m.attach_end(&id, End::Input, "tempo", None, None).unwrap();
    assert!(refused.is_some());
    assert_eq!(m.loose_leaders()[0].into, InEnd::Free(AT));
}

#[test]
fn an_output_end_with_no_point_takes_the_first_point_that_fits() {
    let mut m = model();
    let drawn = m
        .draw_leader(
            OutEnd::Free(AT),
            InEnd::Box("key".into()),
            LeaderLook::default(),
            End::Output,
            AT,
        )
        .unwrap();
    m.connect("s-btn", OUT, "tempo").unwrap();
    assert_eq!(m.fitting_point("tempo", "key").as_deref(), Some("short"));
    assert_eq!(
        m.attach_end(&drawn.id, End::Output, "tempo", None, None),
        Ok(None)
    );
    let graph = FlowGraph::of(&m.doc);
    let out = graph.outs("tempo");
    assert_eq!(
        (out[0].id.as_str(), out[0].point.as_str()),
        (drawn.id.as_str(), "short")
    );
}

#[test]
fn looks_spines_and_loose_leaders_work_while_running_and_wiring_does_not() {
    let mut m = model();
    let id = m.connect("s-btn", OUT, "key").unwrap();
    let loose = m
        .draw_leader(
            point("tempo", "short"),
            InEnd::Free(AT),
            LeaderLook::default(),
            End::Input,
            AT,
        )
        .unwrap()
        .id;
    let running = Arc::new(AtomicBool::new(true));
    let flag = Arc::clone(&running);
    m.set_edit_lock(Some(Box::new(move || flag.load(Ordering::SeqCst))));
    assert_eq!(
        m.add_spine(&id, 0, Place { x: 1, y: 2 }, Shape::Curved),
        Ok(0)
    );
    m.move_spine(&id, 0, Place { x: 3, y: 4 }).unwrap();
    m.set_look(
        &[&id, &loose],
        &LookChange {
            weight: Some(8),
            ..LookChange::default()
        },
    )
    .unwrap();
    m.free_end(&loose, End::Input, Place { x: 9, y: 9 })
        .unwrap();
    assert_eq!(m.free_end(&id, End::Input, AT), Err(Refusal::running()));
    assert_eq!(m.delete_leaders(&[&id]), Err(Refusal::running()));
    m.delete_leaders(&[&loose]).unwrap();
    assert_eq!(connection_ids(&m), std::slice::from_ref(&id));
    let look = m.look_of(&id).unwrap();
    assert_eq!(
        (look.weight, look.spines.len(), look.spines[0].x),
        (8, 1, 3)
    );
}

#[test]
fn spines_split_segments_and_unknown_ids_are_refused() {
    let mut m = model();
    let id = m.connect("s-btn", OUT, "key").unwrap();
    assert_eq!(
        m.add_spine(&id, 0, Place { x: 1, y: 1 }, Shape::Straight),
        Ok(0)
    );
    assert_eq!(
        m.add_spine(&id, 1, Place { x: 2, y: 2 }, Shape::Curved),
        Ok(1)
    );
    let look = m.look_of(&id).unwrap();
    assert_eq!(look.first, Shape::Straight);
    assert_eq!(look.shape_of(1), Some(Shape::Curved));
    assert_eq!(look.shape_of(2), Some(Shape::Curved));
    assert!(m.add_spine(&id, 5, AT, Shape::Curved).is_err());
    assert_eq!(
        m.delete_spine(&id, 3),
        Err(Refusal("That leader has no spine 3.".to_owned()))
    );
    m.delete_spine(&id, 0).unwrap();
    m.clear_spines(&[&id]).unwrap();
    assert!(m.look_of(&id).unwrap().spines.is_empty());
    assert_eq!(m.delete_leaders(&["c9"]), Err(no_leader("c9")));
    assert_eq!(m.look_of("c9"), None);
}

#[test]
fn deleting_a_box_takes_the_loose_leaders_on_it() {
    // 16 S9: a box's delete takes the leaders attached to it.
    let mut m = model();
    m.draw_leader(
        point("tempo", "short"),
        InEnd::Free(AT),
        LeaderLook::default(),
        End::Input,
        AT,
    )
    .unwrap();
    m.draw_leader(
        OutEnd::Free(AT),
        InEnd::Box("key".into()),
        LeaderLook::default(),
        End::Output,
        AT,
    )
    .unwrap();
    m.delete_boxes(&["tempo"], &[]).unwrap();
    assert_eq!(m.loose_leaders().len(), 1);
    assert_eq!(m.loose_leaders()[0].into, InEnd::Box("key".into()));
}

#[test]
fn dropping_an_input_takes_the_loose_leaders_on_its_starts() {
    // User 2026-12-25 (question 32 a, D-16-LEADERS-SWAP-BACKUP): a start that goes with its input
    // (a Library Make Active, a Device Pack import, a mode removed) takes its loose leaders, as
    // remove_start does; one on a start that stays is kept. Fails on the old code: drop_inputs left
    // the leader on a start the profile no longer has.
    let mut m = model();
    for from in ["s-btn", "s-axis"] {
        m.draw_leader(
            point(from, OUT),
            InEnd::Free(AT),
            LeaderLook::default(),
            End::Input,
            AT,
        )
        .unwrap();
    }
    let button = InputKey::new(STICK, InputType::JoystickButton, 1, "Default");
    m.drop_inputs(STICK, &[button]);
    assert_eq!(m.loose_leaders().len(), 1);
    assert_eq!(m.loose_leaders()[0].out, point("s-axis", OUT));
}

#[test]
fn a_loose_leader_from_a_start_is_saved_and_the_run_never_follows_it() {
    // L6: a free-ended leader carries nothing: the graph the Run builds from has no connection.
    let mut m = model();
    m.draw_leader(
        point("s-btn", OUT),
        InEnd::Free(AT),
        LeaderLook::default(),
        End::Input,
        AT,
    )
    .unwrap();
    let text = crate::profile_xml::write(&m.doc);
    let again = crate::profile_xml::read(&text).unwrap();
    assert_eq!(again.leaders, m.doc.leaders);
    let graph = FlowGraph::of(&again);
    assert!(graph.outs("s-btn").is_empty());
    assert!(graph.reach(&["s-btn"]).is_empty());
}

#[test]
fn drawing_detaching_and_styling_a_leader_are_undone_one_step_each() {
    // Fails on the old code: an Undo step held no loose leaders, so Undo of a drawn loose leader
    // (or of a detach) left it on the chart.
    let mut m = model();
    assert_eq!(m.connect("s-btn", OUT, "key").unwrap(), "new-1");
    let step = |m: &mut ProfileModel,
                label: &str,
                f: &dyn Fn(&mut ProfileModel) -> std::result::Result<(), Refusal>| {
        m.record_step(StepPlace::FlowEditor, StepKind::Move, label, |m| f(m))
            .unwrap();
    };
    step(&mut m, "Draw leader", &|m| {
        m.draw_leader(
            point("tempo", "short"),
            InEnd::Free(AT),
            LeaderLook::default(),
            End::Input,
            AT,
        )
        .map(|_| ())
    });
    step(&mut m, "Detach input end", &|m| {
        m.free_end("new-1", End::Input, AT)
    });
    step(&mut m, "Leader weight", &|m| {
        m.set_look(
            &["new-1"],
            &LookChange {
                weight: Some(40),
                ..LookChange::default()
            },
        )
    });
    assert_eq!(m.loose_leaders().len(), 2);
    assert_eq!(m.binding_undo(), Ok(Some(UndoOutcome::Model)));
    assert_eq!(m.look_of("new-1").unwrap().weight, 15);
    assert_eq!(m.binding_undo(), Ok(Some(UndoOutcome::Model)));
    assert_eq!(connection_ids(&m), ["new-1"]);
    assert_eq!(m.loose_leaders().len(), 1);
    assert_eq!(m.binding_undo(), Ok(Some(UndoOutcome::Model)));
    assert!(m.loose_leaders().is_empty());
}

#[test]
fn arriving_boxes_bring_their_spines_along() {
    // Fails on the old code: a Device Pack or Library box moved onto this profile's world, but
    // its leader's spines kept the other profile's points, far off the boxes they join.
    let m = model();
    let text = r#"<action id="far" type="tempo"><place x="5000" y="7000"/><connect id="cf" point="short" to="far2"><look><spine x="5100" y="7050" shape="curved"/></look></connect></action>"#;
    let (_, actions) = m.place_arrivals(&[], &[text.to_owned()], &mut []).unwrap();
    let moved = crate::profile_xml::parse_element(&actions[0]).unwrap();
    let place = flow::place_of(&moved).unwrap();
    let spine = flow::connections_of(&moved)[0].look.spines[0];
    assert_ne!(place, Place { x: 5000, y: 7000 });
    assert_eq!((spine.x - place.x, spine.y - place.y), (100, 50));
}
