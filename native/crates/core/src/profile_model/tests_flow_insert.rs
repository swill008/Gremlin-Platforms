// SPDX-License-Identifier: GPL-3.0-only

//! The model's insert of a saved flow and its one Undo step (16 S188, S190-S193, S196, S198,
//! S199, S146; contract D 3.4, 5.1, 5.2). Every test but the pin fails on the A head
//! (`s2/a-store`): `insert_flow`, `make_modes_for_insert` and `copy_for_insert` don't exist, so
//! the test build fails. `other_steps_still_leave_their_modes_on_undo` is a pin of Stage 1's
//! `Capture` (no modes) and passes on the A head by design.

use std::collections::{BTreeMap, HashSet};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use super::refusal::Refusal;
use super::undo_list::{StepKind, StepPlace, UndoOutcome};
use super::*;
use crate::action_library::{read_gflow, ActionLibrary, FlowLevel, NameClash, OpenEnd, SavedFlow};
use crate::action_registry;
use crate::clock::VirtualClock;
use crate::event::InputType;
use crate::file_refs::Places;
use crate::flow::{self, FlowGraph, Lane, Place, OUT};
use crate::flow_insert::{InsertAt, InsertChoices};
use crate::flow_layout::{self, LayoutInput, Shown};
use crate::profile_xml::{parse_element, Binding, Element, Input, Mode};

const STICK: &str = "11111111-1111-4111-8111-111111111111";
const DEFAULT: &str = "Default";
const GOLDEN: &str = include_str!("../../../../../test/golden_files/flows/short_long_press.gflow");
const MODEL: std::result::Result<Option<UndoOutcome>, Refusal> = Ok(Some(UndoOutcome::Model));

/// A's golden "Short / long press": b1 Tempo at (0, 60) (short -> b2, long -> b3), b2 Map to
/// vJoy at (220, 0), b3 Map to vJoy with no place; open end 1 into b1. `vjoy` is the vJoy its
/// two boxes send to (the golden's is 1).
fn press(vjoy: u32) -> SavedFlow {
    let text = GOLDEN.replace(
        "<name>vjoy-device-id</name>\n                <value>1</value>",
        &format!("<name>vjoy-device-id</name>\n                <value>{vjoy}</value>"),
    );
    read_gflow(&text).unwrap().0
}

fn element(xml: &str) -> Element {
    parse_element(xml).unwrap()
}

/// A flow of these boxes and open ends.
fn a_flow(name: &str, boxes: &[&str], open_ends: &[(u32, &str)]) -> SavedFlow {
    SavedFlow {
        name: name.to_owned(),
        description: String::new(),
        level: FlowLevel::Advanced,
        boxes: boxes.iter().map(|b| element(b)).collect(),
        open_ends: open_ends
            .iter()
            .map(|(n, to)| OpenEnd {
                n: *n,
                to: (*to).to_owned(),
            })
            .collect(),
        osc_targets: Vec::new(),
        osc_inputs: Vec::new(),
        stick: None,
        texts: None,
    }
}

/// Two open ends: b1 Tempo (short -> b2), and b3, which nothing in the flow reaches.
fn two_ends() -> SavedFlow {
    a_flow(
        "Two ends",
        &[
            r#"<action id="b1" type="tempo"><place x="0" y="0"/><connect id="c1" point="short" to="b2"/></action>"#,
            r#"<action id="b2" type="map-to-vjoy"><place x="200" y="0"/></action>"#,
            r#"<action id="b3" type="map-to-vjoy"><place x="0" y="100"/></action>"#,
        ],
        &[(1, "b1"), (2, "b3")],
    )
}

/// A Condition that tests the mode Landing (true -> b2), and a Map to vJoy box sending to `vjoy`.
fn landing(vjoy: u32) -> SavedFlow {
    a_flow(
        "Landing check",
        &[
            r#"<action id="b1" type="condition"><condition><property type="string"><name>condition-type</name><value>current_mode</value></property><modes><mode>Landing</mode></modes></condition><place x="0" y="0"/><connect id="c1" point="true" to="b2"/></action>"#,
            &format!(
                r#"<action id="b2" type="map-to-vjoy"><property type="int"><name>vjoy-device-id</name><value>{vjoy}</value></property><property type="int"><name>vjoy-input-id</name><value>1</value></property><property type="input_type"><name>vjoy-input-type</name><value>button</value></property><place x="220" y="0"/></action>"#
            ),
        ],
        &[(1, "b1")],
    )
}

/// An axis flow (S190's example): a Response curve box takes only an axis.
fn axis_curve() -> SavedFlow {
    a_flow(
        "Axis curve (gentle center)",
        &[r#"<action id="b1" type="response-curve"><place x="0" y="0"/></action>"#],
        &[(1, "b1")],
    )
}

fn start(id: &str, to: &[(&str, &str)]) -> Binding {
    Binding {
        id: id.to_owned(),
        behavior: "button".to_owned(),
        virtual_button: None,
        note: String::new(),
        plugin_command: None,
        place: None,
        gate_places: flow::GatePlaces::default(),
        size: flow::SavedSize::default(),
        gate_sizes: flow::GateSizes::default(),
        gate_leaders: flow::GateLeaders::default(),
        connections: to
            .iter()
            .zip(1u32..)
            .map(|((connection, to), order)| flow::BoxConnection {
                id: (*connection).to_owned(),
                from: id.to_owned(),
                point: OUT.to_owned(),
                to: (*to).to_owned(),
                order,
                look: flow::LeaderLook::default(),
            })
            .collect(),
    }
}

fn button(n: i64, mode: &str, starts: Vec<Binding>) -> Input {
    Input {
        device_id: STICK.to_owned(),
        input_type: "button".to_owned(),
        mode: mode.to_owned(),
        input_id: n.to_string(),
        osc_uid: None,
        bindings: starts,
        action_name: String::new(),
    }
}

fn key(n: i64, mode: &str) -> InputKey {
    InputKey::new(STICK, InputType::JoystickButton, n, mode)
}

/// The modes Default and Combat; Button 4 in Default has the start `s4` connected to the box
/// `old`; new ids are UUIDs from a counter (as `random_uuid` gives them).
fn model() -> ProfileModel {
    let mut m = ProfileModel::new();
    m.doc.modes.push(Mode {
        name: "Combat".to_owned(),
        parent: None,
    });
    let item = button(4, DEFAULT, vec![start("s4", &[("s4-old", "old")])]);
    m.group_mut(STICK).push(item);
    m.doc.library = vec![element(
        r#"<action id="old" type="map-to-vjoy"><property type="int"><name>vjoy-device-id</name><value>1</value></property></action>"#,
    )];
    m.sync();
    let mut n = 0;
    m.set_id_source(move || {
        n += 1;
        format!("7c1e09a2-0000-4000-8000-{n:012}")
    });
    m
}

fn lane(mode: &str) -> Lane {
    Lane {
        mode: mode.to_owned(),
        binding: None,
    }
}

fn on_chart(mode: &str, x: i32, y: i32) -> InsertAt {
    InsertAt::Chart {
        lane: lane(mode),
        place: Place { x, y },
    }
}

/// The insert's step as the editor makes it (16 S198): the modes, the copy and the insert in one
/// `record_step` labelled "Insert <name>".
fn insert_step(
    m: &mut ProfileModel,
    flow: &SavedFlow,
    choices: &InsertChoices,
    at: &InsertAt,
) -> std::result::Result<crate::flow_insert::InsertedFlow, Refusal> {
    let label = format!("Insert {}", flow.name);
    m.record_step(StepPlace::FlowEditor, StepKind::Wiring, &label, |m| {
        m.make_modes_for_insert(&choices.make_modes)?;
        let copied = m.copy_for_insert(flow, choices, &BTreeMap::new(), at);
        m.insert_flow(copied, at)
    })
}

fn insert(m: &mut ProfileModel, flow: &SavedFlow, at: &InsertAt) -> Vec<String> {
    let copied = m.copy_for_insert(flow, &InsertChoices::default(), &BTreeMap::new(), at);
    m.insert_flow(copied, at).unwrap().boxes
}

fn place(m: &ProfileModel, id: &str) -> Option<Place> {
    m.action(id).and_then(flow::place_of)
}

fn lane_of(m: &ProfileModel, id: &str) -> Option<Lane> {
    m.action(id).and_then(flow::lane_of)
}

/// The connections leaving a start or box: (point, to, order).
fn outs(m: &ProfileModel, from: &str) -> Vec<(String, String, u32)> {
    m.flow_graph()
        .outs(from)
        .into_iter()
        .map(|c| (c.point.clone(), c.to.clone(), c.order))
        .collect()
}

fn laid(m: &mut ProfileModel) -> flow_layout::Laid {
    m.sync();
    let graph = m.flow_graph();
    let placed = flow_layout::places_of(&m.doc);
    let lanes = flow_layout::lanes_of(&m.doc);
    let modes = m.mode_list().to_vec();
    flow_layout::lay_out(&LayoutInput {
        graph: &graph,
        modes: &modes,
        shown: Shown::Everything,
        placed: &placed,
        lanes: &lanes,
        heights: &Default::default(),
        sizes: &Default::default(),
        central: &[],
        grid: None,
        preset: crate::flow_layout::Preset::LeftToRight,
        unbound: false,
    })
}

fn mode_names(m: &ProfileModel) -> Vec<String> {
    m.mode_list().iter().map(|mode| mode.name.clone()).collect()
}

fn parent(m: &ProfileModel, name: &str) -> Option<String> {
    m.mode_list()
        .iter()
        .find(|mode| mode.name == name)
        .and_then(|mode| mode.parent.clone())
}

/// The registry with Condition declaring the modes its **current mode is …** tests name (the
/// actions crate's reader is `mode_test::modes_named`; core's golden table declares none), as
/// `tests_undo/mode_names.rs` sets it.
fn with_mode_tests<R>(f: impl FnOnce() -> R) -> R {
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
    let declarations = action_registry::all()
        .iter()
        .cloned()
        .map(|mut d| {
            if d.tag == "condition" {
                d.modes = Some(tested);
            }
            d
        })
        .collect();
    action_registry::with_declarations(declarations, f)
}

// ---- the copy in the profile (5.1) ------------------------------------------------------

#[test]
fn saved_places_keep_their_shape_with_the_top_left_at_the_drop() {
    let mut m = model();
    let ids = insert(&mut m, &press(1), &on_chart(DEFAULT, 400, 80));
    // The golden's places are b1 (0, 60), b2 (220, 0): its top left (0, 0) lands at the drop.
    assert_eq!(place(&m, &ids[0]), Some(Place { x: 400, y: 140 }));
    assert_eq!(place(&m, &ids[1]), Some(Place { x: 620, y: 80 }));
    assert_eq!(place(&m, &ids[2]), None);
}

#[test]
fn a_box_with_no_saved_place_is_laid_out() {
    let mut m = model();
    let ids = insert(&mut m, &press(1), &on_chart(DEFAULT, 400, 80));
    assert_eq!(place(&m, &ids[2]), None);
    // When the chart is drawn, the layout gives it a place (16 S99), and the placed ones keep theirs.
    let laid = laid(&mut m);
    assert!(laid.places.contains_key(&ids[2]));
    let b1 = laid.places[&ids[0]];
    assert_eq!(
        laid.saved_place(&ids[0], b1),
        Some(Place { x: 400, y: 140 })
    );
}

#[test]
fn a_connected_insert_puts_the_first_box_after_the_control() {
    // Where the layout puts a new box after Button 4's binding: a twin profile with one box
    // connected from `s4`, laid out.
    let mut twin = model();
    let mut probe = element(r#"<action id="probe" type="tempo"/>"#);
    flow::set_lane(&mut probe, Some(lane(DEFAULT)));
    twin.add_action(probe);
    twin.connect("s4", OUT, "probe").unwrap();
    let laid_twin = laid(&mut twin);
    let drawn = laid_twin.places["probe"];
    let after = laid_twin.saved_place("probe", drawn).unwrap();

    let mut m = model();
    let ids = insert(
        &mut m,
        &press(1),
        &InsertAt::Control {
            key: key(4, DEFAULT),
        },
    );
    assert_eq!(place(&m, &ids[0]), Some(after));
    // b2 keeps its saved distance from b1: (220, 0) - (0, 60).
    assert_eq!(
        place(&m, &ids[1]),
        Some(Place {
            x: after.x + 220,
            y: after.y - 60
        })
    );
    assert_eq!(place(&m, &ids[2]), None);
}

#[test]
fn inserting_twice_gives_two_sets_each_with_its_own_memory() {
    let mut m = model();
    let first = insert(&mut m, &press(1), &on_chart(DEFAULT, 400, 80));
    let second = insert(&mut m, &press(1), &on_chart(DEFAULT, 400, 300));
    assert_eq!(first.len() + second.len(), 6);
    let all: HashSet<&String> = first.iter().chain(&second).collect();
    assert_eq!(all.len(), 6);
    assert_eq!(m.doc.library.len(), 7);
    // Each box is its own object (06: one box, one memory).
    let generations: HashSet<u64> = first
        .iter()
        .chain(&second)
        .map(|id| m.obj_gen[id])
        .collect();
    assert_eq!(generations.len(), 6);
}

#[test]
fn inserting_replaces_and_removes_nothing() {
    let mut m = model();
    m.sync();
    let before_boxes = m.doc.library.clone();
    let before_inputs = m.doc.inputs.clone();
    insert(&mut m, &press(1), &on_chart(DEFAULT, 400, 80));
    m.sync();
    for b in &before_boxes {
        assert!(m.doc.library.contains(b), "{b:?} is gone or changed");
    }
    assert_eq!(m.doc.inputs, before_inputs);
    // Connected to Button 4, its old connection stays first and the old box is as it was.
    let mut m = model();
    insert(
        &mut m,
        &press(1),
        &InsertAt::Control {
            key: key(4, DEFAULT),
        },
    );
    assert_eq!(outs(&m, "s4")[0], ("out".to_owned(), "old".to_owned(), 1));
    assert_eq!(m.action("old"), Some(&before_boxes[0]));
}

#[test]
fn open_end_1_connects_from_the_controls_first_binding_numbered_last() {
    let mut m = model();
    let copied = m.copy_for_insert(
        &two_ends(),
        &InsertChoices::default(),
        &BTreeMap::new(),
        &InsertAt::Control {
            key: key(4, DEFAULT),
        },
    );
    let done = m
        .insert_flow(
            copied,
            &InsertAt::Control {
                key: key(4, DEFAULT),
            },
        )
        .unwrap();
    assert_eq!(done.connected_from.as_deref(), Some("s4"));
    assert_eq!(
        outs(&m, "s4"),
        vec![
            ("out".to_owned(), "old".to_owned(), 1),
            ("out".to_owned(), done.boxes[0].clone(), 2),
        ]
    );
    // Open end 2 stays open: nothing connects into b3.
    assert!(m.flow_graph().ins(&done.boxes[2]).is_empty());
}

#[test]
fn a_control_with_no_binding_gets_one_in_the_step() {
    let mut m = model();
    m.sync();
    let before = m.xml_text();
    assert!(m.starts_of(&key(5, DEFAULT)).is_empty());
    let done = insert_step(
        &mut m,
        &press(1),
        &InsertChoices::default(),
        &InsertAt::Control {
            key: key(5, DEFAULT),
        },
    )
    .unwrap();
    let starts = m.starts_of(&key(5, DEFAULT));
    assert_eq!(starts.len(), 1);
    assert_eq!(done.connected_from.as_ref(), Some(&starts[0]));
    assert_eq!(
        outs(&m, &starts[0]),
        vec![("out".to_owned(), done.boxes[0].clone(), 1)]
    );
    // One Undo takes back the binding and the insert (S146).
    assert_eq!(m.binding_undo(), MODEL);
    assert!(m.starts_of(&key(5, DEFAULT)).is_empty());
    assert_eq!(m.xml_text(), before);
    assert_eq!(m.binding_undo(), Ok(None));
}

#[test]
fn open_ends_nobody_connects_stay_and_are_saved() {
    let mut m = model();
    let copied = m.copy_for_insert(
        &two_ends(),
        &InsertChoices::default(),
        &BTreeMap::new(),
        &InsertAt::Control {
            key: key(4, DEFAULT),
        },
    );
    let done = m
        .insert_flow(
            copied,
            &InsertAt::Control {
                key: key(4, DEFAULT),
            },
        )
        .unwrap();
    let lonely = &done.boxes[2];
    // The box open end 2 leads into keeps the drop's lane, so the file holds it (S193).
    assert_eq!(
        lane_of(&m, lonely),
        Some(Lane {
            mode: DEFAULT.to_owned(),
            binding: Some("s4".to_owned()),
        })
    );
    // The reached ones lost it (04 S14).
    assert_eq!(lane_of(&m, &done.boxes[0]), None);
    m.sync();
    let held: HashSet<String> = FlowGraph::of(&m.doc).held().into_iter().collect();
    assert!(held.contains(lonely));
    assert!(m.action(lonely).is_some());
    assert!(m.xml_text().contains(lonely.as_str()));
}

#[test]
fn dropped_on_empty_chart_nothing_is_connected() {
    let mut m = model();
    m.sync();
    let inputs = m.doc.inputs.clone();
    let copied = m.copy_for_insert(
        &two_ends(),
        &InsertChoices::default(),
        &BTreeMap::new(),
        &on_chart(DEFAULT, 0, 0),
    );
    let done = m.insert_flow(copied, &on_chart(DEFAULT, 0, 0)).unwrap();
    assert_eq!(done.connected_from, None);
    m.sync();
    assert_eq!(m.doc.inputs, inputs);
    for id in &done.boxes {
        assert!(m.flow_graph().starts_reaching(id).is_empty());
    }
    // Use in Flow Editor with everything shown (InsertAt::Lane) connects nothing either.
    let copied = m.copy_for_insert(
        &two_ends(),
        &InsertChoices::default(),
        &BTreeMap::new(),
        &InsertAt::Lane {
            lane: lane(DEFAULT),
        },
    );
    let done = m
        .insert_flow(
            copied,
            &InsertAt::Lane {
                lane: lane(DEFAULT),
            },
        )
        .unwrap();
    assert_eq!(done.connected_from, None);
    m.sync();
    assert_eq!(m.doc.inputs, inputs);
}

#[test]
fn every_box_lands_in_the_lane_of_the_drop_mode() {
    let mut m = model();
    let ids = insert(&mut m, &press(1), &on_chart("Combat", 40, 40));
    for id in &ids {
        assert_eq!(lane_of(&m, id), Some(lane("Combat")));
    }
}

#[test]
fn a_flow_that_doesnt_fit_is_refused_and_changes_nothing() {
    let mut m = model();
    m.sync();
    let before = m.xml_text();
    let modes = mode_names(&m);
    // An axis flow on Button 4: refused with the check's own words (the S190 sentence is the
    // editor's, the lead's D-2), nothing changed, no step.
    let copied = m.copy_for_insert(
        &axis_curve(),
        &InsertChoices::default(),
        &BTreeMap::new(),
        &InsertAt::Control {
            key: key(4, DEFAULT),
        },
    );
    let refused = m
        .insert_flow(
            copied,
            &InsertAt::Control {
                key: key(4, DEFAULT),
            },
        )
        .unwrap_err();
    assert!(
        refused.0.contains("Response Curve takes an axis"),
        "{refused}"
    );
    assert_eq!(m.xml_text(), before);
    assert_eq!(m.binding_undo_label(), None);
    // On a control with no binding, no binding is made either; and the modes the same step
    // made go with the refusal (S190: nothing changes).
    let choices = InsertChoices {
        make_modes: vec!["Landing".to_owned()],
        ..InsertChoices::default()
    };
    let refused = insert_step(
        &mut m,
        &axis_curve(),
        &choices,
        &InsertAt::Control {
            key: key(5, DEFAULT),
        },
    );
    assert!(refused.is_err());
    assert_eq!(m.xml_text(), before);
    assert_eq!(mode_names(&m), modes);
    assert!(m.starts_of(&key(5, DEFAULT)).is_empty());
    assert_eq!(m.binding_undo_label(), None);
    // A flow fits only when every open end's box takes what the control passes (A's `fits`):
    // open end 1 into a Tempo takes a button, but open end 2 into a Response curve doesn't.
    let mixed = a_flow(
        "Mixed",
        &[
            r#"<action id="b1" type="tempo"><place x="0" y="0"/></action>"#,
            r#"<action id="b2" type="response-curve"><place x="0" y="100"/></action>"#,
        ],
        &[(1, "b1"), (2, "b2")],
    );
    let copied = m.copy_for_insert(
        &mixed,
        &InsertChoices::default(),
        &BTreeMap::new(),
        &InsertAt::Control {
            key: key(4, DEFAULT),
        },
    );
    let refused = m
        .insert_flow(
            copied,
            &InsertAt::Control {
                key: key(4, DEFAULT),
            },
        )
        .unwrap_err();
    assert!(
        refused.0.contains("Response Curve takes an axis"),
        "{refused}"
    );
    assert_eq!(m.xml_text(), before);
    assert_eq!(m.binding_undo_label(), None);
    // What fits a button is not refused.
    assert!(insert_step(
        &mut m,
        &press(1),
        &choices,
        &InsertAt::Control {
            key: key(4, DEFAULT)
        }
    )
    .is_ok());
}

#[test]
fn insert_is_refused_while_the_profile_is_running() {
    let mut m = model();
    m.sync();
    let before = m.xml_text();
    let running = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let lock = Arc::clone(&running);
    m.set_edit_lock(Some(Box::new(move || lock.load(Ordering::SeqCst))));
    let copied = m.copy_for_insert(
        &press(1),
        &InsertChoices::default(),
        &BTreeMap::new(),
        &on_chart(DEFAULT, 0, 0),
    );
    for at in [
        on_chart(DEFAULT, 0, 0),
        InsertAt::Control {
            key: key(4, DEFAULT),
        },
        InsertAt::Lane {
            lane: lane(DEFAULT),
        },
    ] {
        assert_eq!(m.insert_flow(copied.clone(), &at), Err(Refusal::running()));
    }
    assert_eq!(
        m.make_modes_for_insert(&["Landing".to_owned()]),
        Err(Refusal::running())
    );
    assert_eq!(m.xml_text(), before);
    assert!(!m.mode_exists("Landing"));
    assert_eq!(m.binding_undo_label(), None);
    running.store(false, Ordering::SeqCst);
    assert!(m.insert_flow(copied, &on_chart(DEFAULT, 0, 0)).is_ok());
}

/// A store over a new folder under the system's temporary folder (removed at the end).
struct Store {
    dir: std::path::PathBuf,
    lib: ActionLibrary,
}

impl Store {
    fn new(tag: &str) -> Store {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let n = COUNT.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!(
            "gremlin-flow-insert-{tag}-{}-{n}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let clock = VirtualClock::new(
            SystemTime::UNIX_EPOCH + Duration::from_secs(1_766_577_600),
            Duration::from_secs(100),
        );
        let lib = ActionLibrary::new(
            dir.join("action library"),
            "2.0.7".to_owned(),
            Places::new(r"C:\Users\Zed", r"C:\Users\Zed\Documents\Gremlin\profiles"),
            Vec::new(),
            Arc::new(|_: &str| {}),
            Arc::new(|| {}),
            Arc::new(clock),
        );
        Store { dir, lib }
    }
}

impl Drop for Store {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn the_library_item_and_the_profile_never_follow_each_other() {
    let store = Store::new("s188");
    let item = store.lib.save_to_mine(press(1), NameClash::Ask).unwrap();
    let saved = store.lib.get(&item).unwrap().flow;
    let mut m = model();
    let ids = insert(&mut m, &saved, &on_chart(DEFAULT, 400, 80));
    m.sync();
    let inserted = m.xml_text();
    // The item changed and then deleted: the profile is as it was after the insert.
    store.lib.describe(&item, "Changed.").unwrap();
    let item = store.lib.rename(&item, "Renamed").unwrap();
    assert_eq!(m.xml_text(), inserted);
    store.lib.delete(&item).unwrap();
    assert!(store.lib.get(&item).is_none());
    assert_eq!(m.xml_text(), inserted);
    // An edit of an inserted box never reaches the library item.
    let again = store.lib.save_to_mine(press(1), NameClash::Ask).unwrap();
    let kept = store.lib.get(&again).unwrap().flow;
    let ids2 = insert(&mut m, &kept, &on_chart(DEFAULT, 0, 300));
    m.move_boxes(&[(ids2[0].as_str(), Place { x: 9, y: 9 })])
        .unwrap();
    m.delete_boxes(&[ids[1].as_str()], &[]).unwrap();
    assert_eq!(store.lib.get(&again).unwrap().flow, kept);
    // Nothing in the profile names the item.
    assert!(!m.xml_text().contains("file:"));
}

// ---- the step (5.2) ---------------------------------------------------------------------

#[test]
fn one_insert_is_one_step_named_insert_name() {
    let mut m = model();
    m.sync();
    let before = m.xml_text();
    insert(
        &mut m,
        &press(1),
        &InsertAt::Control {
            key: key(4, DEFAULT),
        },
    );
    assert_eq!(
        m.binding_undo_label().as_deref(),
        Some("Insert Short / long press")
    );
    assert_eq!(m.binding_undo(), MODEL);
    assert_eq!(m.xml_text(), before);
    assert_eq!(m.binding_undo(), Ok(None));
    // Inside the editor's own step it makes none of its own: still one step.
    insert_step(
        &mut m,
        &press(1),
        &InsertChoices::default(),
        &InsertAt::Control {
            key: key(4, DEFAULT),
        },
    )
    .unwrap();
    assert_eq!(
        m.binding_undo_label().as_deref(),
        Some("Insert Short / long press")
    );
    assert_eq!(m.binding_undo(), MODEL);
    assert_eq!(m.binding_undo(), Ok(None));
}

#[test]
fn undo_takes_back_boxes_connections_and_made_modes_and_redo_puts_them_back() {
    with_mode_tests(undo_and_redo_of_made_modes);
}

fn undo_and_redo_of_made_modes() {
    let mut m = model();
    m.sync();
    let before = m.xml_text();
    let choices = InsertChoices {
        make_modes: vec!["Landing".to_owned()],
        ..InsertChoices::default()
    };
    let done = insert_step(
        &mut m,
        &landing(1),
        &choices,
        &InsertAt::Control {
            key: key(4, DEFAULT),
        },
    )
    .unwrap();
    assert_eq!(done.made_modes, ["Landing"]);
    assert!(m.mode_exists("Landing"));
    let after = m.xml_text();
    assert_eq!(m.binding_undo(), MODEL);
    assert!(!m.mode_exists("Landing"));
    for id in &done.boxes {
        assert!(m.action(id).is_none());
    }
    assert_eq!(outs(&m, "s4").len(), 1);
    assert_eq!(m.xml_text(), before);
    assert_eq!(m.binding_redo(), MODEL);
    assert!(m.mode_exists("Landing"));
    assert_eq!(parent(&m, "Landing").as_deref(), Some(DEFAULT));
    assert_eq!(outs(&m, "s4").len(), 2);
    assert_eq!(m.xml_text(), after);
}

#[test]
fn undo_holds_with_and_without_the_before_box() {
    // Without the box: nothing to choose.
    let mut m = model();
    m.sync();
    let before = m.xml_text();
    insert_step(
        &mut m,
        &press(1),
        &InsertChoices::default(),
        &InsertAt::Control {
            key: key(4, DEFAULT),
        },
    )
    .unwrap();
    let after = m.xml_text();
    assert_eq!(m.binding_undo(), MODEL);
    assert_eq!(m.xml_text(), before);
    assert_eq!(m.binding_redo(), MODEL);
    assert_eq!(m.xml_text(), after);
    // With the box: vJoy 4 sent to vJoy 1 and Landing made, given at once with Insert.
    let mut m = model();
    m.sync();
    let before = m.xml_text();
    let choices = InsertChoices {
        outputs: BTreeMap::from([("vJoy 4".to_owned(), "vJoy 1".to_owned())]),
        make_modes: vec!["Landing".to_owned()],
        ..InsertChoices::default()
    };
    let done = insert_step(
        &mut m,
        &landing(4),
        &choices,
        &InsertAt::Control {
            key: key(4, DEFAULT),
        },
    )
    .unwrap();
    let sent = m.action(&done.boxes[1]).unwrap();
    assert!(crate::profile_model::actions::et_tostring(sent).contains("<value>1</value>"));
    let after = m.xml_text();
    assert_eq!(m.binding_undo(), MODEL);
    assert_eq!(m.xml_text(), before);
    assert!(!m.mode_exists("Landing"));
    assert_eq!(m.binding_redo(), MODEL);
    assert_eq!(m.xml_text(), after);
    assert!(m.mode_exists("Landing"));
}

#[test]
fn a_made_mode_goes_under_default() {
    let mut m = model();
    m.record_step(StepPlace::FlowEditor, StepKind::Wiring, "Insert", |m| {
        m.make_modes_for_insert(&["Landing".to_owned()])
    })
    .unwrap();
    assert_eq!(parent(&m, "Landing").as_deref(), Some(DEFAULT));
    // With no mode called Default it is made at the top.
    let mut m = model();
    m.doc.modes.retain(|mode| mode.name != DEFAULT);
    m.make_modes_for_insert(&["Landing".to_owned()]).unwrap();
    assert!(m.mode_exists("Landing"));
    assert_eq!(parent(&m, "Landing"), None);
    // A mode the profile has is not made again.
    assert_eq!(
        m.make_modes_for_insert(&["Combat".to_owned()]),
        Ok(Vec::new())
    );
}

#[test]
fn a_cleared_create_leaves_the_test_as_it_is() {
    with_mode_tests(cleared_create);
}

fn cleared_create() {
    let mut m = model();
    let done = insert_step(
        &mut m,
        &landing(1),
        &InsertChoices::default(),
        &InsertAt::Control {
            key: key(4, DEFAULT),
        },
    )
    .unwrap();
    assert!(done.made_modes.is_empty());
    assert!(!m.mode_exists("Landing"));
    let condition = m.action(&done.boxes[0]).unwrap();
    assert_eq!(action_registry::modes_named(condition), ["Landing"]);
}

#[test]
fn a_mode_renamed_after_the_insert_still_goes_with_undo() {
    let mut m = model();
    let choices = InsertChoices {
        make_modes: vec!["Landing".to_owned()],
        ..InsertChoices::default()
    };
    insert_step(
        &mut m,
        &landing(1),
        &choices,
        &InsertAt::Control {
            key: key(4, DEFAULT),
        },
    )
    .unwrap();
    m.rename_mode("Landing", "Approach").unwrap();
    assert!(m.mode_exists("Approach"));
    assert_eq!(m.binding_undo(), MODEL);
    assert!(!m.mode_exists("Approach"));
    assert!(!m.mode_exists("Landing"));
    // Redo makes it again under its new name.
    assert_eq!(m.binding_redo(), MODEL);
    assert!(m.mode_exists("Approach"));
}

#[test]
fn a_made_mode_something_names_after_the_undo_stays() {
    // "Only when nothing names them then": a binding of Landing made later keeps the mode.
    let mut m = model();
    let choices = InsertChoices {
        make_modes: vec!["Landing".to_owned()],
        ..InsertChoices::default()
    };
    insert_step(
        &mut m,
        &landing(1),
        &choices,
        &InsertAt::Control {
            key: key(4, DEFAULT),
        },
    )
    .unwrap();
    m.group_mut(STICK).push(button(7, "Landing", Vec::new()));
    m.sync();
    assert_eq!(m.binding_undo(), MODEL);
    assert!(m.mode_exists("Landing"));
}

#[test]
fn a_redo_into_the_lane_of_a_made_mode_is_not_refused() {
    // can_put_back: a mode the step made itself is there for its Redo (the Redo puts it back
    // first), so "The mode 'Landing' isn't in the profile." never refuses it.
    let mut m = model();
    let choices = InsertChoices {
        make_modes: vec!["Landing".to_owned()],
        ..InsertChoices::default()
    };
    let done = insert_step(&mut m, &press(1), &choices, &on_chart("Landing", 0, 0)).unwrap();
    assert_eq!(lane_of(&m, &done.boxes[0]), Some(lane("Landing")));
    let after = m.xml_text();
    assert_eq!(m.binding_undo(), MODEL);
    assert!(!m.mode_exists("Landing"));
    assert_eq!(m.binding_redo(), MODEL);
    assert!(m.mode_exists("Landing"));
    assert_eq!(m.xml_text(), after);
}

#[test]
fn a_captured_insert_carries_its_made_modes() {
    // The lead's D-4: the control API's journal and the plugin Applier play the same rule.
    let mut m = model();
    m.sync();
    let before = m.xml_text();
    let (done, mut change) = m.capture_change(|m| {
        m.make_modes_for_insert(&["Landing".to_owned()])?;
        let copied = m.copy_for_insert(
            &landing(1),
            &InsertChoices::default(),
            &BTreeMap::new(),
            &InsertAt::Control {
                key: key(4, DEFAULT),
            },
        );
        m.insert_flow(
            copied,
            &InsertAt::Control {
                key: key(4, DEFAULT),
            },
        )
    });
    let done = done.unwrap();
    assert_eq!(done.made_modes, ["Landing"]);
    assert_eq!(m.binding_undo_label(), None);
    let after = m.xml_text();
    m.play_journal_change(&mut change, true).unwrap();
    assert!(!m.mode_exists("Landing"));
    assert_eq!(m.xml_text(), before);
    m.play_journal_change(&mut change, false).unwrap();
    assert!(m.mode_exists("Landing"));
    assert_eq!(parent(&m, "Landing").as_deref(), Some(DEFAULT));
    assert_eq!(m.xml_text(), after);
}

#[test]
fn other_steps_still_leave_their_modes_on_undo() {
    // Pin of Stage 1's `Capture` (no modes): a step that adds a mode without
    // `make_modes_for_insert` keeps it after its Undo.
    let mut m = model();
    m.record_step(StepPlace::FlowEditor, StepKind::Wiring, "Add", |m| {
        m.add_mode("Landing").map_err(|e| Refusal(e.to_string()))?;
        let mut b = parse_element(r#"<action id="extra" type="map-to-vjoy"/>"#).unwrap();
        flow::set_lane(&mut b, Some(lane("Landing")));
        m.add_action(b);
        Ok(())
    })
    .unwrap();
    assert_eq!(m.binding_undo(), MODEL);
    assert!(m.action("extra").is_none());
    assert!(m.mode_exists("Landing"));
}

#[test]
fn an_insert_on_a_control_tests_that_controls_stick_where_open_end_1s_did() {
    // The user's Q3 a through the model: `copy_for_insert` takes the stick from the drop's
    // control; a drop on the chart changes no stick.
    let own = "97b77b40-07d8-11f0-8028-444553540000";
    let mut flow = a_flow(
        "Stick test",
        &[&format!(
            r#"<action id="b1" type="condition"><condition><property type="string"><name>condition-type</name><value>joystick</value></property><input><property type="uuid"><name>device-guid</name><value>{own}</value></property><property type="input_type"><name>input-type</name><value>button</value></property><property type="int"><name>input-id</name><value>3</value></property></input></condition></action>"#
        )],
        &[(1, "b1")],
    );
    flow.stick = Some(own.to_owned());
    let mut m = model();
    let on_button = InsertAt::Control {
        key: key(4, DEFAULT),
    };
    let ids = insert(&mut m, &flow, &on_button);
    let text = crate::profile_model::actions::et_tostring(m.action(&ids[0]).unwrap());
    assert!(text.contains(STICK) && !text.contains(own), "{text}");
    let ids = insert(&mut m, &flow, &on_chart(DEFAULT, 0, 300));
    let text = crate::profile_model::actions::et_tostring(m.action(&ids[0]).unwrap());
    assert!(text.contains(own) && !text.contains(STICK), "{text}");
}

/// Open end 1's stick, `own`, tested by box b1 (a Condition on Button 3).
fn own_stick_flow(own: &str) -> SavedFlow {
    let mut flow = a_flow(
        "Stick test",
        &[&format!(
            r#"<action id="b1" type="condition"><condition><property type="string"><name>condition-type</name><value>joystick</value></property><input><property type="uuid"><name>device-guid</name><value>{own}</value></property><property type="input_type"><name>input-type</name><value>button</value></property><property type="int"><name>input-id</name><value>3</value></property></input></condition></action>"#
        )],
        &[(1, "b1")],
    );
    flow.stick = Some(own.to_owned());
    flow
}

#[test]
fn a_drop_on_a_keyboard_logical_device_osc_or_vjoy_control_leaves_the_stick_ids_alone() {
    // Review s2 finding 1, the lead: "A drop on a Keyboard, LD, OSC or vJoy control leaves the
    // stick ids alone" (flow::is_stick; a vJoy known by the profile's name for it).
    use crate::device_class::{UUID_KEYBOARD, UUID_LOGICAL_DEVICE, UUID_OSC};
    let own = "97b77b40-07d8-11f0-8028-444553540000";
    let vjoy = "44444444-4444-4444-8444-444444444444";
    let flow = own_stick_flow(own);
    let mut m = model();
    m.remember_device(vjoy, "vJoy Device");
    for (device, input_type) in [
        (UUID_KEYBOARD, InputType::Keyboard),
        (UUID_LOGICAL_DEVICE, InputType::JoystickButton),
        (UUID_OSC, InputType::JoystickButton),
        (vjoy, InputType::JoystickButton),
    ] {
        let at = InsertAt::Control {
            key: InputKey::new(device, input_type, 5, DEFAULT),
        };
        let copied = m.copy_for_insert(&flow, &InsertChoices::default(), &BTreeMap::new(), &at);
        let text = crate::profile_model::actions::et_tostring(&copied.boxes[0]);
        assert!(
            text.contains(own) && !text.contains(device),
            "{device}: {text}"
        );
    }
}

#[test]
fn an_insert_never_makes_a_mode_that_differs_only_in_capitals() {
    // Review s2 finding 4, the lead: modes match case-blind, as the profile's own mode check
    // does, so the unapproved "Attempting to add an already existing mode ..." is unreachable
    // from an insert: a mode the profile has in other capitals (or asked twice) is not made.
    let mut m = model();
    let before = m.mode_list().to_vec();
    let made = m.make_modes_for_insert(&["combat".to_owned(), "DEFAULT".to_owned()]);
    assert_eq!(made, Ok(Vec::new()));
    assert_eq!(m.mode_list(), before);
    let made = m.make_modes_for_insert(&["Approach".to_owned(), "approach".to_owned()]);
    assert_eq!(made, Ok(vec!["Approach".to_owned()]));
    // The editor's whole step, with Create on for a mode in other capitals.
    let flow = a_flow(
        "Plain",
        &[r#"<action id="b1" type="tempo"/>"#],
        &[(1, "b1")],
    );
    let at = on_chart(DEFAULT, 0, 300);
    let step = m.record_step(
        StepPlace::FlowEditor,
        StepKind::Wiring,
        "Insert Plain",
        |m| {
            m.make_modes_for_insert(&["COMBAT".to_owned()])?;
            let copied = m.copy_for_insert(&flow, &InsertChoices::default(), &BTreeMap::new(), &at);
            m.insert_flow(copied, &at)
        },
    );
    assert!(step.is_ok(), "{step:?}");
    assert!(!m.mode_list().iter().any(|mode| mode.name == "COMBAT"));
}

/// The lead's Q4 b: an insert run inside a capture (the control API's journal, the plugin Applier) takes its outside
/// part (place FlowEditor) into the captured change, so the journal's Undo hands the restore `before` and its Redo
/// `after`, as the person's Undo does. Fails on f8c8078d3: inside a capture `record` dropped the page part.
#[test]
fn a_captured_insert_takes_its_outside_part_with_the_journals_undo_and_redo() {
    let mut m = model();
    let seen: Arc<std::sync::Mutex<Vec<serde_json::Value>>> = Arc::default();
    let into = Arc::clone(&seen);
    m.set_page_restore(
        StepPlace::FlowEditor,
        Some(Box::new(move |state: &serde_json::Value| {
            into.lock().unwrap().push(state.clone());
        })),
    );
    let part = super::PagePart {
        device: None,
        modes: Vec::new(),
        before: serde_json::json!({"made": false, "logical": [{"uid": "u3"}]}),
        after: serde_json::json!({"made": true, "logical": [{"uid": "u3"}]}),
    };
    let at = InsertAt::Control {
        key: key(4, DEFAULT),
    };
    let (done, mut change) = m.capture_change(|m| {
        m.record_step_with_page(
            StepPlace::FlowEditor,
            StepKind::Wiring,
            "Insert Press",
            part.clone(),
            |m| {
                let copied =
                    m.copy_for_insert(&press(1), &InsertChoices::default(), &BTreeMap::new(), &at);
                m.insert_flow(copied, &at)
            },
        )
    });
    done.unwrap();
    assert_eq!(
        m.binding_undo_label(),
        None,
        "the journal's change, no step"
    );
    assert!(seen.lock().unwrap().is_empty());
    m.play_journal_change(&mut change, true).unwrap();
    assert_eq!(*seen.lock().unwrap(), std::slice::from_ref(&part.before));
    m.play_journal_change(&mut change, false).unwrap();
    assert_eq!(
        *seen.lock().unwrap(),
        [part.before.clone(), part.after.clone()]
    );
}

/// The lead's Q4 b keeps Stage 1's rule for every other place: a binding page's layout part inside a capture is
/// still no part of the captured change (a pin; it passes on f8c8078d3 too).
#[test]
fn a_captured_page_step_of_another_place_still_keeps_no_page_part() {
    let mut m = model();
    let seen: Arc<std::sync::Mutex<Vec<serde_json::Value>>> = Arc::default();
    let into = Arc::clone(&seen);
    m.set_page_restore(
        StepPlace::DeviceBindings,
        Some(Box::new(move |state: &serde_json::Value| {
            into.lock().unwrap().push(state.clone());
        })),
    );
    let part = super::PagePart {
        device: None,
        modes: Vec::new(),
        before: serde_json::json!({"order": 1}),
        after: serde_json::json!({"order": 2}),
    };
    let at = on_chart(DEFAULT, 0, 0);
    let (done, mut change) = m.capture_change(|m| {
        m.record_step_with_page(
            StepPlace::DeviceBindings,
            StepKind::Wiring,
            "Delete",
            part,
            |m| {
                let copied =
                    m.copy_for_insert(&press(1), &InsertChoices::default(), &BTreeMap::new(), &at);
                m.insert_flow(copied, &at)
            },
        )
    });
    done.unwrap();
    m.play_journal_change(&mut change, true).unwrap();
    m.play_journal_change(&mut change, false).unwrap();
    assert!(seen.lock().unwrap().is_empty());
}
