// SPDX-License-Identifier: GPL-3.0-only

//! The Sensitivity window's Save and Remove (05 S156, S159; piece C of
//! `claude/plans/rust-port-sensitivity-backend.md`; the old
//! `_SensitivityBackend.c_save_write`, `c_remove_write`, `_write`, `_new_piece`, `_ours`).
//!
//! Each axis is one step on the profile's one Undo list (05 S127, S156; 16 S88): the write
//! records `record_step(DeviceBindings, Wiring, "Sensitivity of <axis>")` itself on the model
//! the world lends it and announces the change once the profile's lock is let go (16 S120).
//! The edit finds the window's pieces on the axis's start (`SummaryView::recognise`), puts the
//! new ones first and takes the old ones off:
//!
//! - Precision off: start -> an Axis Sensitivity or a Response Curve (Normal) -> the axis's
//!   other boxes, in order, from its `out` point.
//! - Precision on: start -> a Condition testing the button, its `true` point to the Precision
//!   piece and its `false` point to the Normal piece, and the `out` point of each to the
//!   axis's other boxes, in order (they run once, 05 S80a).
//!
//! The start's own later connections stay on the start (they get the value as it came, 16
//! S17). A start with no pieces of the window's keeps what it had as the other boxes: they
//! follow the pieces, as the old actions did. Every selected axis gets its own pieces with
//! the same settings (a Condition and a piece with boxes after it keep their own memory, 16
//! S16); the boxes of an axis's old pieces another start still reaches stay.
//!
//! The functions are free functions over [`WriteEnv`] so the backend struct (piece B) plugs
//! them in: `save_write` and `remove_write` are the calls of the same names. Nothing inside
//! the profile's lock asks the program (R7): the facts, the page and the private curves are
//! read first.

use std::sync::Arc;

use serde_json::{json, Value};

use gremlin_core::binding_summary::SummaryView;
use gremlin_core::event::InputType;
use gremlin_core::flow::{self, FlowGraph, Lane, OUT};
use gremlin_core::layout_world::LayoutWorld;
use gremlin_core::profile_model::{
    CreateEnv, InputKey, ProfileModel, Refusal, StepKind, StepPlace,
};
use gremlin_core::profile_xml::Element;
use gremlin_core::usages::UsageFacts;

use crate::action_editor_backend::condition::{cond_element, insert_condition};
use crate::action_editor_backend::fields::{set_label, set_property};
use crate::action_editor_backend::response_curve::write_data;
use crate::action_editors::curve::Curve;
use crate::backends::sensitivity::{PageItem, PANE_OPEN};
use crate::editor_error::EditorError;

/// `_SENS_NORMAL_LABEL`, `_SENS_PRECISION_LABEL`, `_SENS_CONDITION_LABEL`.
const NORMAL_LABEL: &str = "Normal";
const PRECISION_LABEL: &str = "Precision";
const CONDITION_LABEL: &str = "Precision";
/// Why a write waits for the program's facts.
const FACTS_NOT_READY: &str = "The program's facts are not ready";

/// What the write asks of the Device Bindings page (the layout asks of the golden's `layout`
/// lists). The window's page world implements it over the page model (`itemInfo`,
/// `deviceUuid`, `layoutState`); the page takes no part in the step.
pub trait WritePage {
    /// `itemInfo(key)`: None for no such item, or no page.
    fn item_info(&self, key: &str) -> Option<PageItem>;
    /// `deviceUuid()`.
    fn device_uuid(&self) -> String;
    /// `layoutState()`'s mode (`"Default"` when none).
    fn mode(&self) -> String;
}

/// The precision button as the Condition tests it: `kind` is the condition's type
/// (`"joystick"` or `"keyboard"`), `state` its one input (`{"k": "joy", "guid", "t": "button",
/// "input"}` or `{"k": "key", "scan", "ext"}`).
#[derive(Clone, Debug)]
pub struct ButtonInput {
    pub kind: &'static str,
    pub state: Value,
}

impl ButtonInput {
    /// The button an ident names (`["button", "<guid>", <id>, null]` or `["key", null, null,
    /// [scan, extended]]`, the text `make_button` answers).
    pub fn of_ident(ident: &str) -> Option<Self> {
        let parts: Value = serde_json::from_str(ident).ok()?;
        match parts.get(0)?.as_str()? {
            "key" => {
                let code = parts.get(3)?;
                Some(Self {
                    kind: "keyboard",
                    state: json!({
                        "k": "key",
                        "scan": code.get(0)?.as_i64()?,
                        "ext": code.get(1)?.as_bool()?,
                    }),
                })
            }
            "button" => Some(Self {
                kind: "joystick",
                state: json!({
                    "k": "joy",
                    "guid": parts.get(1)?.as_str()?,
                    "t": "button",
                    "input": parts.get(2)?.as_i64()?,
                }),
            }),
            _ => None,
        }
    }
}

/// A private Advanced curve and its deadzone (`ResponseCurveData`).
pub type CurveData = (Curve, [f64; 4]);

/// What the write needs from the window's backend and the program.
pub struct WriteEnv<'a> {
    /// The open profile, the facts `recognise` reads, and the announcement of a change.
    pub world: Arc<dyn LayoutWorld>,
    pub page: &'a dyn WritePage,
    /// The window's private Advanced curve of a slot (`"normal"`, `"precision"`): its curve
    /// and deadzone (`rec.data[slot]`).
    pub data: &'a dyn Fn(&str) -> Option<CurveData>,
    /// The button the window made for this ident (`rec.buttons.get(ident)`).
    pub button: &'a dyn Fn(&str) -> Option<ButtonInput>,
}

/// `save_write`'s `state`.
struct State {
    precision_on: bool,
    button: Option<String>,
    works: String,
    shape: String,
    gentle_end: String,
    normal: [i64; 2],
    precision: [i64; 2],
    normal_advanced: bool,
    precision_advanced: bool,
}

fn key_error(name: &str) -> EditorError {
    EditorError::NotFound(format!("'{name}'"))
}

fn pair(state: &Value, name: &str) -> Result<[i64; 2], EditorError> {
    let list = state.get(name).ok_or_else(|| key_error(name))?;
    let at = |i: usize| {
        list.get(i)
            .and_then(|v| v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)))
            .ok_or_else(|| key_error(name))
    };
    Ok([at(0)?, at(1)?])
}

fn text(state: &Value, name: &str) -> Result<String, EditorError> {
    state
        .get(name)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| key_error(name))
}

impl State {
    fn read(state: &Value) -> Result<Self, EditorError> {
        let kind = state.get("kind").ok_or_else(|| key_error("kind"))?;
        Ok(Self {
            precision_on: state
                .get("precision_on")
                .and_then(Value::as_bool)
                .ok_or_else(|| key_error("precision_on"))?,
            button: state
                .get("button")
                .and_then(Value::as_str)
                .filter(|b| !b.is_empty())
                .map(str::to_owned),
            works: text(state, "works")?,
            shape: text(state, "shape")?,
            gentle_end: text(state, "gentle_end")?,
            normal: pair(state, "normal")?,
            precision: pair(state, "precision")?,
            normal_advanced: text(kind, "normal")? == "advanced",
            precision_advanced: text(kind, "precision")? == "advanced",
        })
    }
}

/// One slot's curve as it is written: an Axis Sensitivity's two numbers (Basic) or a Response
/// Curve copied from the private data (Advanced). The selected kind only: a kept other side is
/// never written (S156).
enum Piece {
    Basic([i64; 2]),
    Advanced(Curve, [f64; 4]),
}

/// The Precision half of a Save: its curve, its button and what the button is tested for.
struct Precision {
    piece: Piece,
    button: ButtonInput,
    /// Toggled on (Toggle) rather than Pressed (Hold, S161).
    switched: bool,
}

/// What a Save writes on every selected axis, read once before any step.
struct Plan {
    shape: String,
    gentle_end: String,
    normal: Piece,
    /// Only with Precision on and its button.
    precision: Option<Precision>,
}

impl Plan {
    fn of(
        state: &State,
        button: Option<ButtonInput>,
        data: &dyn Fn(&str) -> Option<CurveData>,
    ) -> Self {
        let piece = |slot: &str| {
            let (advanced, values) = if slot == "normal" {
                (state.normal_advanced, state.normal)
            } else {
                (state.precision_advanced, state.precision)
            };
            match advanced.then(|| data(slot)).flatten() {
                Some((curve, deadzone)) => Piece::Advanced(curve, deadzone),
                None => Piece::Basic(values),
            }
        };
        Self {
            shape: state.shape.clone(),
            gentle_end: state.gentle_end.clone(),
            normal: piece("normal"),
            precision: match (button, state.precision_on) {
                (Some(button), true) => Some(Precision {
                    piece: piece("precision"),
                    button,
                    switched: state.works == "switched",
                }),
                _ => None,
            },
        }
    }
}

/// What one axis's write does.
enum Job<'a> {
    Save(&'a Plan),
    Remove,
}

/// The window's pieces on an input's starts (`_ours`): the start to write on (None: the input
/// has none), the boxes of the pieces to take off (the Condition, the Normal and the Precision
/// piece, when `recognise` finds them), the axis's other boxes in order, and, for a start
/// without the window's pieces, the connections of the start that move behind the new ones.
#[derive(Default)]
struct Ours {
    start: Option<String>,
    old: Vec<String>,
    others: Vec<String>,
    moved: Vec<String>,
}

fn id_of(element: &Element) -> String {
    element.attribute("id").unwrap_or_default().to_owned()
}

/// `_ours(real)`: the start whose first connection leads to the window's pieces, else the
/// input's first start with its connections as the other boxes.
fn ours(model: &ProfileModel, key: &InputKey, facts: &dyn UsageFacts) -> Ours {
    let Some(input) = model.input(key) else {
        return Ours::default();
    };
    let view = SummaryView::of(model.document());
    let no_name = |_: &str, _: InputType, _: i64| -> Option<String> { None };
    for start in &input.bindings {
        if let Some(found) = view.recognise(facts, start, &no_name) {
            return Ours {
                start: Some(start.id.clone()),
                old: [found.condition, Some(found.normal), found.precision]
                    .into_iter()
                    .flatten()
                    .map(id_of)
                    .collect(),
                others: found.others.into_iter().map(id_of).collect(),
                moved: Vec::new(),
            };
        }
    }
    let Some(first) = input.bindings.first() else {
        return Ours::default();
    };
    let links = view.graph().out(&first.id, OUT);
    Ours {
        start: Some(first.id.clone()),
        old: Vec::new(),
        others: links.iter().map(|c| c.to.clone()).collect(),
        moved: links.iter().map(|c| c.id.clone()).collect(),
    }
}

/// A new box of `tag` in `lane` with its settings set by `set` (`Library.create` and its first
/// edit): its place is the layout's own.
fn make(
    model: &mut ProfileModel,
    lane: &Lane,
    tag: &str,
    set: impl FnOnce(&mut Element),
) -> Result<String, Refusal> {
    let id = model.add_box(
        tag,
        InputType::JoystickAxis,
        lane.clone(),
        None,
        &CreateEnv::default(),
    )?;
    let mut settings = model
        .action(&id)
        .map(flow::settings_of)
        .ok_or_else(|| Refusal(format!("Unable to create an action of type {tag}")))?;
    set(&mut settings);
    model.set_box_settings(&id, &settings)?;
    Ok(id)
}

/// `_new_piece`: the slot's box, a Response Curve (Advanced) or an Axis Sensitivity (Basic).
fn make_piece(
    model: &mut ProfileModel,
    lane: &Lane,
    plan: &Plan,
    piece: &Piece,
    label: &str,
) -> Result<String, Refusal> {
    match piece {
        Piece::Basic(values) => make(model, lane, "axis-sensitivity", |action| {
            set_property(action, "shape", "string", &plan.shape);
            set_property(action, "gentle-end", "string", &plan.gentle_end);
            set_property(action, "curvature", "int", &values[0].to_string());
            set_property(action, "output-range", "int", &values[1].to_string());
            set_label(action, label);
        }),
        Piece::Advanced(curve, deadzone) => make(model, lane, "response-curve", |action| {
            write_data(action, Some(curve), deadzone);
            set_label(action, label);
        }),
    }
}

/// The Condition that tests the button (its true and false points are connected by the caller).
fn make_condition(
    model: &mut ProfileModel,
    lane: &Lane,
    precision: &Precision,
) -> Result<String, Refusal> {
    let test = if precision.switched {
        "switched"
    } else {
        "pressed"
    };
    let cond = cond_element(&json!({
        "kind": precision.button.kind,
        "comparator": {"type": "pressed", "is_pressed": true, "test": test},
        "states": [precision.button.state],
    }))
    .map_err(|e| Refusal(e.to_string()))?;
    make(model, lane, "condition", |action| {
        set_label(action, CONDITION_LABEL);
        insert_condition(action, cond);
    })
}

/// The old pieces leave the axis: their boxes are deleted, except those another start still
/// reaches (the old `release` kept an action another binding held), which only lose this
/// start's connection.
fn remove_old(model: &mut ProfileModel, start: &str, old: &[String]) -> Result<(), Refusal> {
    if old.is_empty() {
        return Ok(());
    }
    let graph = FlowGraph::of(model.document());
    let shared: Vec<&str> = old
        .iter()
        .map(String::as_str)
        .filter(|id| {
            graph
                .starts_reaching(id)
                .iter()
                .any(|reaching| reaching.start != start)
        })
        .collect();
    let doomed: Vec<&str> = old
        .iter()
        .map(String::as_str)
        .filter(|id| !shared.contains(id))
        .collect();
    let links: Vec<String> = graph
        .out(start, OUT)
        .iter()
        .filter(|c| shared.contains(&c.to.as_str()))
        .map(|c| c.id.clone())
        .collect();
    model.delete_boxes(&doomed, &[])?;
    for link in &links {
        model.disconnect(link)?;
    }
    Ok(())
}

/// One axis of a Save, inside its step: the new pieces first on the start, the other boxes
/// behind them, the old pieces off.
fn save_axis(
    model: &mut ProfileModel,
    key: &InputKey,
    ours: Ours,
    plan: &Plan,
) -> Result<(), Refusal> {
    let start = match &ours.start {
        Some(start) => start.clone(),
        None => model.add_start(key, InputType::JoystickAxis)?,
    };
    let lane = Lane {
        mode: key.mode.clone(),
        binding: Some(start.clone()),
    };
    let normal = make_piece(model, &lane, plan, &plan.normal, NORMAL_LABEL)?;
    let mut pieces = vec![normal.clone()];
    let mut condition = None;
    let top = match &plan.precision {
        None => normal.clone(),
        Some(precision) => {
            let piece = make_piece(model, &lane, plan, &precision.piece, PRECISION_LABEL)?;
            let cond = make_condition(model, &lane, precision)?;
            condition = Some((cond.clone(), piece.clone()));
            pieces.push(piece);
            cond
        }
    };
    model.connect_at(&start, OUT, &top, 1)?;
    if let Some((cond, precision)) = &condition {
        model.connect(cond, "true", precision)?;
        model.connect(cond, "false", &normal)?;
    }
    for piece in &pieces {
        for other in &ours.others {
            model.connect(piece, OUT, other)?;
        }
    }
    for link in &ours.moved {
        model.disconnect(link)?;
    }
    remove_old(model, &start, &ours.old)
}

/// One axis of a Remove (05 S159), inside its step: the other boxes connect from the start
/// where the pieces were, the pieces go, and a start with nothing left goes too.
fn remove_axis(model: &mut ProfileModel, ours: Ours) -> Result<(), Refusal> {
    let Some(start) = ours.start else {
        return Ok(());
    };
    if !ours.old.is_empty() {
        for (at, other) in ours.others.iter().enumerate() {
            let order = u32::try_from(at + 1).unwrap_or(u32::MAX);
            model.connect_at(&start, OUT, other, order)?;
        }
        remove_old(model, &start, &ours.old)?;
    }
    if FlowGraph::of(model.document()).out(&start, OUT).is_empty() {
        model.remove_start(&start)?;
    }
    Ok(())
}

/// `_write`: one step on the one list for the axis `key` names; false when the page or the
/// profile lacks the input.
fn write(env: &WriteEnv<'_>, key: &str, label: &str, job: &Job<'_>) -> Result<bool, EditorError> {
    let Some(item) = env.page.item_info(key) else {
        return Ok(false);
    };
    let real = InputKey::new(
        &env.page.device_uuid(),
        item.kind,
        item.id,
        &env.page.mode(),
    );
    // The program's facts are asked before the profile's lock (R7).
    let facts = env.world.facts();
    let mut outcome: Option<Result<(), Refusal>> = None;
    env.world.with(&mut |model| {
        let Some(model) = model else {
            return;
        };
        let Some(facts) = facts.as_deref().map(|f| f as &dyn UsageFacts) else {
            // Not a spec sentence: logged, and nothing is written (as for a missing page).
            log::info!(target: "system", "Sensitivity: not written: {FACTS_NOT_READY}");
            return;
        };
        outcome = Some(model.record_step(
            StepPlace::DeviceBindings,
            StepKind::Wiring,
            label,
            |model| {
                if model.box_drafts_have_edits() {
                    return Err(Refusal(PANE_OPEN.to_owned()));
                }
                let found = ours(model, &real, facts);
                match job {
                    Job::Save(plan) => save_axis(model, &real, found, plan),
                    Job::Remove => remove_axis(model, found),
                }
            },
        ));
    });
    match outcome {
        None => Ok(false),
        Some(Err(refusal)) => Err(EditorError::Refused(refusal.0)),
        Some(Ok(())) => {
            // Every page follows the change (16 S120), the lock let go.
            env.world.announce();
            Ok(true)
        }
    }
}

/// The page's item, or the error the old program gave for a missing one.
fn item_of(env: &WriteEnv<'_>, key: &str) -> Result<PageItem, EditorError> {
    env.page
        .item_info(key)
        .ok_or_else(|| EditorError::NoSuchPart("the page has no input for that key".into()))
}

/// `save_write(keys, state)`: writes the axis and each selected "Also use for" axis, one Undo
/// step each (S156); the outputs stay after the pieces, in order.
pub fn save_write(env: &WriteEnv<'_>, keys: &[String], state: &Value) -> Result<bool, EditorError> {
    let state = State::read(state)?;
    let button = state
        .button
        .as_deref()
        .and_then(|ident| (env.button)(ident));
    // The data is read now, before any step.
    let plan = Plan::of(&state, button, env.data);
    let mut done = true;
    for key in keys {
        let item = item_of(env, key)?;
        let ok = write(
            env,
            key,
            &format!("Sensitivity of {}", item.choice_label),
            &Job::Save(&plan),
        )?;
        done = ok && done;
    }
    Ok(done)
}

/// `remove_write(key, label)`: takes the window's pieces off the axis, keeps the rest (S159).
/// Without a label it is the old program's own: asked of the page's item.
pub fn remove_write(
    env: &WriteEnv<'_>,
    key: &str,
    label: Option<&str>,
) -> Result<bool, EditorError> {
    let label = match label.filter(|l| !l.is_empty()) {
        Some(label) => label.to_owned(),
        None => format!("Remove sensitivity of {}", item_of(env, key)?.choice_label),
    };
    write(env, key, &label, &Job::Remove)
}

#[cfg(test)]
pub(super) mod tests;
