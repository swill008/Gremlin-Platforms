// SPDX-License-Identifier: GPL-3.0-only

//! The Sensitivity window's Save and Remove over a real model (05 S156, S157, S159; 16 S88):
//! what each write connects, that every axis written is one step on the profile's one Undo list,
//! and that what a write made reads back as the window's pieces. The golden's 10 writes are
//! replayed through the backend in `../tests.rs`.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::{json, Value};

use gremlin_core::binding_summary::{Shape, SummaryView};
use gremlin_core::flow::FlowGraph;
use gremlin_core::library_profiles::OpenProfile;
use gremlin_core::profile_model::ProfileModel;
use gremlin_core::profile_xml::Element;

use super::*;
use crate::action_editor_backend::response_curve::read_data_as_stored;
use crate::backends::layout_profile::test_world::TestWorld;
use crate::backends::sensitivity::{read, Button};

const GUID: &str = "11111111-1111-4111-8111-111111111111";

/// An open profile that counts the announcements (16 S120).
struct Counted {
    inner: Arc<TestWorld>,
    announced: AtomicUsize,
}

impl OpenProfile for Counted {
    fn with(&self, f: &mut dyn FnMut(Option<&mut ProfileModel>)) {
        self.inner.with(f);
    }

    fn announce(&self) {
        self.announced.fetch_add(1, Ordering::SeqCst);
    }
}

impl LayoutWorld for Counted {
    fn editing_locked(&self) -> bool {
        self.inner.editing_locked()
    }

    fn facts(&self) -> Option<Arc<dyn UsageFacts + Send + Sync>> {
        self.inner.facts()
    }

    fn show_notification(&self, title: &str, text: &str) {
        self.inner.show_notification(title, text);
    }

    fn actions_changed(&self) {
        self.inner.actions_changed();
    }

    fn active_mode(&self) -> String {
        self.inner.active_mode()
    }

    fn paused(&self) -> bool {
        self.inner.paused()
    }

    fn logical_uids(&self) -> Vec<(InputType, i64, String)> {
        self.inner.logical_uids()
    }
}

/// X Axis with `tags` connected from its start, in order: the axis's other boxes.
fn world_with(tags: &[&str]) -> Arc<Counted> {
    let golden = json!({"guid": GUID, "mode": "Default"});
    Arc::new(Counted {
        inner: crate::backends::sensitivity::tests::start_world(&golden, tags),
        announced: AtomicUsize::new(0),
    })
}

const SETUP: [&str; 4] = crate::backends::sensitivity::tests::SETUP;

/// The page: three axes of the stick.
struct FakePage;

impl WritePage for FakePage {
    fn item_info(&self, key: &str) -> Option<PageItem> {
        [(1, "X Axis"), (2, "Y Axis"), (3, "Z Axis")]
            .into_iter()
            .map(|(id, label)| PageItem {
                kind: InputType::JoystickAxis,
                id,
                choice_label: label.to_owned(),
            })
            .find(|item| item.key() == key)
    }

    fn device_uuid(&self) -> String {
        GUID.to_owned()
    }

    fn mode(&self) -> String {
        "Default".to_owned()
    }
}

fn key_of(axis: i64) -> InputKey {
    InputKey::new(GUID, InputType::JoystickAxis, axis, "Default")
}

fn button() -> Button {
    Button::Stick {
        device: GUID.to_owned(),
        input_id: 1,
    }
}

/// The window's `save_write` state: Basic Normal 0/100 and Precision 10/40 unless advanced.
fn state(precision_on: bool, advanced: bool, works: &str) -> Value {
    let kind = if advanced { "advanced" } else { "basic" };
    json!({
        "precision_on": precision_on,
        "button": precision_on.then(|| button().ident()),
        "works": works,
        "shape": "center",
        "gentle_end": "start",
        "normal": [0, 100],
        "precision": [10, 40],
        "kind": {"normal": kind, "precision": kind},
    })
}

fn save(
    world: &Arc<Counted>,
    keys: &[&str],
    state: &Value,
    data: &HashMap<String, CurveData>,
) -> Result<bool, EditorError> {
    let data_of = |slot: &str| data.get(slot).cloned();
    let button_of = |ident: &str| ButtonInput::of_ident(ident);
    let env = WriteEnv {
        world: world.clone(),
        page: &FakePage,
        data: &data_of,
        button: &button_of,
    };
    let keys: Vec<String> = keys.iter().map(|k| (*k).to_owned()).collect();
    save_write(&env, &keys, state)
}

fn remove(world: &Arc<Counted>, key: &str) -> Result<bool, EditorError> {
    let data_of = |_: &str| None;
    let button_of = |_: &str| None;
    let env = WriteEnv {
        world: world.clone(),
        page: &FakePage,
        data: &data_of,
        button: &button_of,
    };
    remove_write(&env, key, None)
}

fn run<T>(world: &Counted, f: impl FnOnce(&mut ProfileModel) -> T) -> T {
    world.inner.run_model(f).expect("a profile")
}

/// A box as the edges name it: its kind, with the label for the window's own boxes.
fn name_of(model: &ProfileModel, id: &str) -> String {
    let Some(action) = model.action(id) else {
        return "start".to_owned();
    };
    let tag = action.attribute("type").unwrap_or_default();
    if matches!(tag, "axis-sensitivity" | "response-curve" | "condition") {
        let label = action
            .elements()
            .filter(|e| e.tag == "property")
            .find(|p| p.child("name").and_then(Element::text).as_deref() == Some("action-label"))
            .and_then(|p| p.child("value").and_then(Element::text))
            .unwrap_or_default();
        format!("{tag}:{label}")
    } else {
        tag.to_owned()
    }
}

/// Every connection reached from the axis's starts, as "<from>.<point>#<order> -> <to>", sorted.
fn edges(world: &Counted, axis: i64) -> Vec<String> {
    run(world, |model| {
        let graph = FlowGraph::of(model.document());
        let starts = model.starts_of(&key_of(axis));
        let from: Vec<&str> = starts.iter().map(String::as_str).collect();
        let mut lines = Vec::new();
        for id in starts.iter().chain(&graph.reach(&from)) {
            for c in graph.outs(id) {
                lines.push(format!(
                    "{}.{}#{} -> {}",
                    name_of(model, &c.from),
                    c.point,
                    c.order,
                    name_of(model, &c.to)
                ));
            }
        }
        lines.sort();
        lines.dedup();
        lines
    })
}

fn sorted(lines: &[&str]) -> Vec<String> {
    let mut lines: Vec<String> = lines.iter().map(|l| (*l).to_owned()).collect();
    lines.sort();
    lines
}

/// The kinds of box in the library, with how many of each.
fn count_of(world: &Counted, tag: &str) -> usize {
    run(world, |model| {
        model
            .library()
            .iter()
            .filter(|a| a.attribute("type") == Some(tag))
            .count()
    })
}

/// The outputs the setup puts after the pieces, from one point, in the setup's order.
fn outputs_from(from: &str) -> Vec<String> {
    SETUP
        .iter()
        .enumerate()
        .map(|(at, tag)| format!("{from}.out#{} -> {tag}", at + 1))
        .collect()
}

fn with_outputs(mut lines: Vec<String>, from: &[&str]) -> Vec<String> {
    for from in from {
        lines.extend(outputs_from(from));
    }
    lines.sort();
    lines
}

/// What `recognise` finds on the axis's start, as the window's read does.
fn recognised<T>(world: &Counted, axis: i64, f: impl FnOnce(&Shape<'_>) -> T) -> T {
    let facts = world.facts().expect("the facts");
    run(world, |model| {
        let view = SummaryView::of(model.document());
        let start = &model.input(&key_of(axis)).expect("the input").bindings[0];
        let no_name = |_: &str, _: InputType, _: i64| -> Option<String> { None };
        let found = view
            .recognise(&*facts, start, &no_name)
            .expect("the window's pieces are recognised");
        f(&found)
    })
}

fn number(element: &Element, name: &str) -> String {
    element
        .elements()
        .filter(|e| e.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))
        .and_then(|p| p.child("value").and_then(Element::text))
        .unwrap_or_default()
}

/// 05 S156, S157: Precision on writes a Condition testing the button on the start, its true
/// point to the Precision piece and its false point to the Normal piece, and the out point of
/// each to the axis's other boxes in order; the window reads the same state back. Fails on the
/// old code: it wrote `true-actions` and `false-actions` lists in a Root.
#[test]
fn save_writes_a_condition_with_true_and_false_connections_and_reads_them_back() {
    let world = world_with(&SETUP);
    assert_eq!(
        save(
            &world,
            &["parent:axis:1"],
            &state(true, false, "held"),
            &HashMap::new()
        ),
        Ok(true)
    );
    let mut want = vec![
        "start.out#1 -> condition:Precision".to_owned(),
        "condition:Precision.true#1 -> axis-sensitivity:Precision".to_owned(),
        "condition:Precision.false#1 -> axis-sensitivity:Normal".to_owned(),
    ];
    want = with_outputs(
        want,
        &["axis-sensitivity:Normal", "axis-sensitivity:Precision"],
    );
    assert_eq!(edges(&world, 1), want);
    // The window's read: the same pieces, the button, the outputs.
    recognised(&world, 1, |found| {
        assert_eq!(found.normal_kind, "basic");
        assert_eq!(found.precision_kind, Some("basic"));
        assert_eq!(number(found.normal, "curvature"), "0");
        assert_eq!(
            number(
                found.precision.expect("the Precision piece"),
                "output-range"
            ),
            "40"
        );
        let tested = found.condition_input.as_ref().expect("the test");
        assert_eq!((tested.kind, tested.test.as_str()), ("button", "pressed"));
        assert_eq!(
            Button::from_condition(found.condition.expect("the Condition")),
            Some(button())
        );
        let others: Vec<&str> = found
            .others
            .iter()
            .map(|e| e.attribute("type").unwrap_or_default())
            .collect();
        assert_eq!(others, SETUP);
        assert!(found.beside.is_empty());
    });
    assert_eq!(world.announced.load(Ordering::SeqCst), 1);
}

/// 05 S156: Precision off is no Condition: the start connects to one Axis Sensitivity and its
/// out point to the axis's other boxes, in order. What was on the start (here the four boxes)
/// moves behind the piece, as it followed the pieces before. Fails on the old code: it
/// inserted the piece first in a Root's list.
#[test]
fn precision_off_connects_the_normal_piece_then_the_outputs() {
    let world = world_with(&SETUP);
    assert_eq!(
        save(
            &world,
            &["parent:axis:1"],
            &state(false, false, "held"),
            &HashMap::new()
        ),
        Ok(true)
    );
    let want = with_outputs(
        vec!["start.out#1 -> axis-sensitivity:Normal".to_owned()],
        &["axis-sensitivity:Normal"],
    );
    assert_eq!(edges(&world, 1), want);
    assert_eq!(count_of(&world, "condition"), 0);
    assert_eq!(count_of(&world, "axis-sensitivity"), 1);
    // A Precision piece with no button is never made (nothing would hold it).
    let world = world_with(&SETUP);
    let mut no_button = state(true, false, "held");
    no_button["button"] = Value::Null;
    assert_eq!(
        save(&world, &["parent:axis:1"], &no_button, &HashMap::new()),
        Ok(true)
    );
    assert_eq!(count_of(&world, "axis-sensitivity"), 1);
    assert_eq!(count_of(&world, "condition"), 0);
}

/// 05 S153, S156: an Advanced curve is a Response Curve box with the private curve and its
/// deadzone, in either slot; a slot kept Advanced with no data written falls back to Basic.
#[test]
fn an_advanced_curve_is_written_as_a_response_curve_box() {
    let adv = |kind: &str, points: Value| {
        read::curve_of_adv(&json!({
            "deadzone": [-1.0, 0.0, 0.0, 1.0], "kind": kind,
            "points": points, "symmetric": false,
        }))
        .expect("the curve")
    };
    let mut data: HashMap<String, CurveData> = HashMap::new();
    data.insert(
        "normal".to_owned(),
        adv(
            "PiecewiseLinear",
            json!([[-1.0, -1.0], [0.0, 0.5], [1.0, 1.0]]),
        ),
    );
    data.insert(
        "precision".to_owned(),
        adv(
            "PiecewiseLinear",
            json!([[-1.0, -1.0], [0.0, 0.25], [1.0, 1.0]]),
        ),
    );
    let world = world_with(&SETUP);
    assert_eq!(
        save(
            &world,
            &["parent:axis:1"],
            &state(true, true, "switched"),
            &data
        ),
        Ok(true)
    );
    assert_eq!(count_of(&world, "response-curve"), 2);
    assert_eq!(count_of(&world, "axis-sensitivity"), 0);
    let mut want = vec![
        "start.out#1 -> condition:Precision".to_owned(),
        "condition:Precision.true#1 -> response-curve:Precision".to_owned(),
        "condition:Precision.false#1 -> response-curve:Normal".to_owned(),
    ];
    want = with_outputs(want, &["response-curve:Normal", "response-curve:Precision"]);
    assert_eq!(edges(&world, 1), want);
    recognised(&world, 1, |found| {
        assert_eq!(found.normal_kind, "advanced");
        assert_eq!(found.precision_kind, Some("advanced"));
        assert_eq!(
            found.condition_input.as_ref().map(|t| t.test.as_str()),
            Some("switched")
        );
        let (curve, deadzone) = read_data_as_stored(found.normal).expect("the data");
        assert_eq!(deadzone, [-1.0, 0.0, 0.0, 1.0]);
        assert_eq!(curve.points.len(), 3);
        assert_eq!(curve.points[1].y.v, 0.5);
        let (curve, _) = read_data_as_stored(found.precision.expect("Precision")).expect("data");
        assert_eq!(curve.points[1].y.v, 0.25);
    });
    // Advanced chosen but no data held: the Basic numbers are written instead.
    let world = world_with(&SETUP);
    assert_eq!(
        save(
            &world,
            &["parent:axis:1"],
            &state(false, true, "held"),
            &HashMap::new()
        ),
        Ok(true)
    );
    assert_eq!(count_of(&world, "axis-sensitivity"), 1);
    assert_eq!(count_of(&world, "response-curve"), 0);
}

/// 05 S127, S156: each axis written is one step with its own label on the profile's one Undo
/// list (16 S88), announced once after its lock is let go; Undo takes them back newest first,
/// boxes and connections with them. Fails on the old code: the step belonged to the page,
/// recorded through the page's pending edit.
#[test]
fn save_is_one_undo_step_per_axis_in_the_one_list() {
    let world = world_with(&SETUP);
    let before = (edges(&world, 1), edges(&world, 2), library_ids(&world));
    assert_eq!(
        save(
            &world,
            &["parent:axis:1", "parent:axis:2"],
            &state(true, false, "held"),
            &HashMap::new()
        ),
        Ok(true)
    );
    assert_eq!(world.announced.load(Ordering::SeqCst), 2, "once per axis");
    // Each axis made its own pieces.
    assert_eq!(count_of(&world, "condition"), 2);
    assert_eq!(count_of(&world, "axis-sensitivity"), 4);
    let written = (edges(&world, 1), edges(&world, 2));
    assert_eq!(written.1.len(), 3, "Y has no other boxes: {:?}", written.1);
    let label = |world: &Counted| run(world, |m| m.binding_undo_label());
    assert_eq!(label(&world), Some("Sensitivity of Y Axis".to_owned()));
    // Undo: Y's step, then X's.
    assert!(run(&world, |m| m.binding_undo()).expect("undo").is_some());
    assert_eq!(label(&world), Some("Sensitivity of X Axis".to_owned()));
    assert_eq!(edges(&world, 1), written.0, "X is untouched by Y's Undo");
    assert_eq!(edges(&world, 2), before.1);
    assert!(run(&world, |m| m.binding_undo()).expect("undo").is_some());
    assert_eq!(label(&world), None, "two steps, no more");
    assert_eq!(
        (edges(&world, 1), edges(&world, 2), library_ids(&world)),
        before
    );
    // Redo plays them again.
    assert!(run(&world, |m| m.binding_redo()).expect("redo").is_some());
    assert_eq!(edges(&world, 1), written.0);
    assert_eq!(edges(&world, 2), before.1);
}

/// The ids of the library's boxes, sorted.
fn library_ids(world: &Counted) -> Vec<String> {
    let mut ids: Vec<String> = run(world, |m| {
        m.library()
            .iter()
            .map(|a| a.attribute("id").unwrap_or_default().to_owned())
            .collect()
    });
    ids.sort();
    ids
}

/// 05 S159: Remove takes the window's pieces off and the other boxes connect from the start
/// where the pieces were, in order, before the start's own later connections; the pieces'
/// boxes are gone. Fails on the old code: it rebuilt a Root's list.
#[test]
fn remove_keeps_the_other_boxes_connected_from_the_start() {
    let world = world_with(&["description", "axis-delta", "split-axis"]);
    save(
        &world,
        &["parent:axis:1"],
        &state(true, false, "held"),
        &HashMap::new(),
    )
    .expect("the save");
    // A box beside the pieces: the start's own later connection.
    run(&world, |model| {
        let key = key_of(1);
        let start = model.starts_of(&key)[0].clone();
        let lane = Lane {
            mode: "Default".to_owned(),
            binding: Some(start.clone()),
        };
        let beside = model
            .add_box(
                "dual-axis-deadzone",
                InputType::JoystickAxis,
                lane,
                None,
                &CreateEnv::default(),
            )
            .expect("the box");
        model.connect(&start, "out", &beside).expect("beside");
    });
    assert_eq!(remove(&world, "parent:axis:1"), Ok(true));
    assert_eq!(
        edges(&world, 1),
        sorted(&[
            "start.out#1 -> description",
            "start.out#2 -> axis-delta",
            "start.out#3 -> split-axis",
            "start.out#4 -> dual-axis-deadzone",
        ])
    );
    assert_eq!(count_of(&world, "condition"), 0);
    assert_eq!(count_of(&world, "axis-sensitivity"), 0);
    assert_eq!(
        run(&world, |m| m.binding_undo_label()),
        Some("Remove sensitivity of X Axis".to_owned())
    );
}

/// 05 S159: a start with nothing left after the pieces go is removed with them; an axis the
/// window never wrote on is left as it is.
#[test]
fn remove_takes_the_start_when_nothing_is_left() {
    let world = world_with(&[]);
    save(
        &world,
        &["parent:axis:1"],
        &state(false, false, "held"),
        &HashMap::new(),
    )
    .expect("the save");
    assert_eq!(count_of(&world, "axis-sensitivity"), 1);
    assert_eq!(remove(&world, "parent:axis:1"), Ok(true));
    assert!(run(&world, |m| m.starts_of(&key_of(1))).is_empty());
    assert_eq!(count_of(&world, "axis-sensitivity"), 0);
    // Nothing of the window's on the axis (it has only its other boxes): no step, no change.
    let world = world_with(&SETUP);
    let before = edges(&world, 1);
    assert_eq!(remove(&world, "parent:axis:1"), Ok(true));
    assert_eq!(edges(&world, 1), before);
    assert_eq!(run(&world, |m| m.binding_undo_label()), None);
}

/// A piece another start still reaches stays when an axis is saved again (the old `release`
/// kept an action another binding held): only this start's connection to it goes.
#[test]
fn an_old_piece_another_start_still_reaches_stays() {
    let world = world_with(&[]);
    save(
        &world,
        &["parent:axis:1"],
        &state(false, false, "held"),
        &HashMap::new(),
    )
    .expect("the first save");
    // Y Axis's start connects to the same Axis Sensitivity box.
    run(&world, |model| {
        let shared = model.library()[0]
            .attribute("id")
            .unwrap_or_default()
            .to_owned();
        let y = model
            .add_start(&key_of(2), InputType::JoystickAxis)
            .expect("Y's start");
        model.connect(&y, "out", &shared).expect("shared");
    });
    assert_eq!(count_of(&world, "axis-sensitivity"), 1);
    // X is saved again with Precision: Y keeps the old piece, X has new ones.
    save(
        &world,
        &["parent:axis:1"],
        &state(true, false, "held"),
        &HashMap::new(),
    )
    .expect("the second save");
    assert_eq!(
        edges(&world, 2),
        sorted(&["start.out#1 -> axis-sensitivity:Normal"])
    );
    assert_eq!(count_of(&world, "axis-sensitivity"), 3);
    assert_eq!(count_of(&world, "condition"), 1);
    recognised(&world, 1, |found| assert!(found.condition.is_some()));
}

/// The page lacks the input, or the facts are not ready: nothing is written, nothing announced.
#[test]
fn a_write_without_its_input_or_facts_writes_nothing() {
    let world = world_with(&SETUP);
    assert_eq!(
        save(
            &world,
            &["parent:axis:9"],
            &state(false, false, "held"),
            &HashMap::new()
        ),
        Err(EditorError::NoSuchPart(
            "the page has no input for that key".to_owned()
        ))
    );
    assert_eq!(world.announced.load(Ordering::SeqCst), 0);
    *gremlin_core::sync::lock(&world.inner.facts) = None;
    assert_eq!(
        save(
            &world,
            &["parent:axis:1"],
            &state(false, false, "held"),
            &HashMap::new()
        ),
        Ok(false),
        "no facts: logged, nothing written"
    );
    assert_eq!(world.announced.load(Ordering::SeqCst), 0);
    assert_eq!(count_of(&world, "axis-sensitivity"), 0);
}
