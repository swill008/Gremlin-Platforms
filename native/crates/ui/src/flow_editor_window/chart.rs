// SPDX-License-Identifier: GPL-3.0-only

//! The chart (16 S67-S76, S99-S103): `chart_json`, made from LAYOUT's `lay_out` of the open
//! profile, SUMMARY's gates and the registry. Every place is a point on the chart's one world
//! plane in chart units (R4, D-16-WORLD-CANVAS); every word is made here (the band titles, the
//! inherited chip, the points' labels, the marks), QML only lays them out.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use gremlin_actions::action_feedback::unknown_note;
use gremlin_actions::condition::mode_test;
use gremlin_core::action_registry;
use gremlin_core::binding_summary::{self, gates_in};
use gremlin_core::event::InputType;
use gremlin_core::flow::{self, FlowGraph, Gate, Lane, Place, StartRef};
use gremlin_core::flow_insert::lacks::lacks;
use gremlin_core::flow_insert::plan_facts::PlanFacts;
use gremlin_core::flow_layout::{
    self, Laid, LayoutInput, Shown, Size, BOX, CHIP, CHIP_BELOW_ZOOM, LEFT, ZOOM_MAX, ZOOM_MIN,
};
use gremlin_core::health::{self, Facts};
use gremlin_core::modules::{Claim, Kind};
use gremlin_core::profile_model::{box_name, normalize_uuid, ProfileModel};
use gremlin_core::profile_xml::{Binding, Element, Input, Profile};
use gremlin_core::usages::{self, UsageFacts};
use gremlin_core::wiring::LogicalDevice;
use serde_json::{json, Map, Value};

use super::box_lines::{self, UsedBy};
use super::central_json;
use super::setup::{control_label, device_name};
use super::View;
use crate::action_editor_backend::box_values::{self, ValueFacts};
use crate::action_editors::curve;
use crate::backends::flow_editor::FlowRunState;

/// A box on a loop with no Wait box (3.14, 01 S270's hover).
pub const LOOP_TEXT: &str = "These boxes loop without a Wait box, so the profile leaves them out.";
/// The mark of a box reached from bindings of two modes (16 S69).
pub const SHARED_TEXT: &str = "shared";

/// What the chart reads besides the profile, asked before the profile's lock (R7).
pub struct Known {
    pub facts: Option<Arc<dyn UsageFacts + Send + Sync>>,
    pub run: FlowRunState,
    /// What a box's value lines read (16 S67, S324; `box_values`): asked once per chart.
    pub values: ValueFacts,
}

impl Known {
    /// The program's facts, or none known yet (no device is plugged in, nothing is claimed):
    /// the usage facts, so a name made from them is the row chips' (`summarize_action`).
    pub fn facts(&self) -> &dyn UsageFacts {
        match &self.facts {
            Some(facts) => &**facts,
            None => &NothingKnown,
        }
    }
}

/// The facts while the program has none to give (before its devices are read).
struct NothingKnown;

impl Facts for NothingKnown {
    fn plugged(&self, _: &str, _: &str) -> bool {
        false
    }
    fn device_name(&self, _: &str, held: &str) -> String {
        held.to_owned()
    }
    fn vjoy_off(&self, _: u32) -> bool {
        false
    }
    fn vjoy_claim(&self, _: u32) -> Claim {
        Claim::default()
    }
    fn vjoy_driver_ids(&self, _: u32, _: Kind) -> BTreeSet<u32> {
        BTreeSet::new()
    }
    fn xbox_pad_count(&self) -> u32 {
        0
    }
    fn xbox_pad_label(&self, _: u32) -> String {
        String::new()
    }
    fn xbox_available(&self) -> bool {
        false
    }
    fn osc_target_ids(&self) -> Vec<String> {
        Vec::new()
    }
    fn osc_output_enabled(&self) -> bool {
        false
    }
    fn osc_input(&self, _: &str) -> Option<(InputType, i64)> {
        None
    }
    fn file_accessible(&self, _: &str) -> bool {
        false
    }
    fn logical(&self) -> LogicalDevice {
        LogicalDevice::new(Vec::new())
    }
    fn key_name(&self, _: u32, _: bool) -> String {
        String::new()
    }
}

impl UsageFacts for NothingKnown {}

/// A built chart: its JSON, its layout (to turn drawn places into saved ones, R4) and what it
/// draws.
pub struct Chart {
    pub json: Value,
    pub laid: Laid,
    /// Every drawn item that can be selected and moved: boxes, starts, gates and inherited
    /// chips, by item id (`flow::items`, D-16-MOVE-ANY).
    pub drawn: HashSet<String>,
    /// Each drawn item's drawn place and size, in the order drawn (select_area, Align).
    pub items: Vec<(String, Place, Size)>,
    /// The boxes, starts and inherited chips the chart laid out for the first time (no saved
    /// place and none the model kept before), each with the saved place it was drawn at (16 S99:
    /// laid out once).
    pub fresh: Vec<(String, Place)>,
    /// The drawn starts, in the profile's order.
    pub starts: Vec<StartRef>,
    /// Each box's and control box's height on the chart (`lines_of_boxes`, 16 S324), the ones
    /// its layout took: Tidy lays out with them too, so its rows are the bands' rows (16 S100).
    pub heights: HashMap<String, i32>,
    /// The Run's mode and pause its gates were made for (R8).
    made_for: (String, bool),
}

impl Chart {
    /// The gates were made for this run state.
    pub fn made_for(&self, run: &FlowRunState) -> bool {
        self.made_for.0 == run.mode && self.made_for.1 == run.paused
    }
}

/// The start whose binding the view of one control shows in `mode`, by its device and
/// control: the starts of that input in that mode.
fn starts_of_control<'a>(
    graph: &'a FlowGraph,
    device: &str,
    control: &str,
    mode: &str,
) -> Vec<&'a StartRef> {
    graph
        .starts()
        .iter()
        .filter(|s| {
            normalize_uuid(&s.device) == device
                && start_control(s) == control
                && (mode.is_empty() || s.mode == mode)
        })
        .collect()
}

/// A start's control in R5's form ("button 3", "key 284").
pub fn start_control(start: &StartRef) -> String {
    format!("{} {}", start.input_type.trim(), start.input_id.trim())
}

/// The device as the profile spells it (LAYOUT compares the text as read).
fn profile_spelling(profile: &Profile, device: &str) -> String {
    profile
        .inputs
        .iter()
        .map(|input| input.device_id.as_str())
        .find(|id| normalize_uuid(id) == device)
        .map_or_else(|| device.to_owned(), str::to_owned)
}

/// LAYOUT's view of what the window shows.
pub fn shown_of(profile: &Profile, view: &View) -> Shown {
    match view {
        View::Everything => Shown::Everything,
        View::Control { device, control } => Shown::Control {
            device: profile_spelling(profile, device),
            control: control.clone(),
        },
    }
}

/// The places a layout keeps (16 S96, S99): the saved ones, then the places items were first
/// laid out at (the model's, `ProfileModel::first_places`) for the items still without one.
pub fn kept_places(model: &ProfileModel) -> HashMap<String, Place> {
    let mut placed = flow_layout::places_of(model.document());
    for (id, place) in model.first_places() {
        placed.entry(id.clone()).or_insert(*place);
    }
    placed
}

/// The layout of what the window shows, every box `BOX.h` high (the tests' plain layout).
#[cfg(test)]
pub fn lay_out(model: &ProfileModel, view: &View) -> (FlowGraph, Laid) {
    let graph = FlowGraph::of(model.document());
    let laid = lay_out_graph(model, view, &graph, &HashMap::new());
    (graph, laid)
}

/// The layout of `graph`, each box as tall as `heights` says (16 S324; a box not named is
/// `BOX.h`): a band's row step is its tallest box plus the gap.
fn lay_out_graph(
    model: &ProfileModel,
    view: &View,
    graph: &FlowGraph,
    heights: &HashMap<String, i32>,
) -> Laid {
    let doc = model.document();
    let placed = kept_places(model);
    let lanes = flow_layout::lanes_of(doc);
    flow_layout::lay_out(&LayoutInput {
        graph,
        modes: model.mode_list(),
        shown: shown_of(doc, view),
        placed: &placed,
        lanes: &lanes,
        heights,
    })
}

/// Each drawn box's lines, values and height (16 S67, S324; contract edit-on-the-chart 3.5) and
/// each control box's (3.11), made once per chart before the layout, which takes the heights.
fn lines_of_boxes(
    graph: &FlowGraph,
    names: &Names,
    known: &Known,
) -> HashMap<String, (Value, i32)> {
    let doc = names.profile;
    let mut used_by = UsedBy::new(doc, known.facts());
    let mut out = HashMap::new();
    for id in graph.boxes() {
        let Some(action) = doc.action(id) else {
            continue;
        };
        let device = graph
            .starts_reaching(id)
            .into_iter()
            .next()
            .map(|s| s.device);
        let own = box_values::Own {
            profile: doc,
            device: device.as_deref(),
        };
        let made = box_lines::box_lines_json(&known.values, action, own, &mut used_by);
        out.insert(id.clone(), made);
    }
    for start in graph.starts() {
        if let Some((input, binding)) = names.start(&start.start) {
            out.insert(
                start.start.clone(),
                box_lines::control_lines_json(input, binding),
            );
        }
    }
    out
}

/// A `<property>`'s value by its name.
pub fn property(action: &Element, name: &str) -> Option<String> {
    action
        .elements()
        .filter(|e| e.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))
        .map(|p| p.child("value").and_then(Element::text).unwrap_or_default())
}

/// The box's settings line (16 S67): the Wait box's "200 ms · Hold" (glossary row 284), an
/// output's destination, else the box's own settings ([`settings_line`]); never its title
/// again. `own` is the binding's control the box is drawn for (its device and the profile).
fn box_line(facts: &dyn UsageFacts, action: &Element, own: Own<'_>) -> String {
    if action.attribute("type") == Some(action_registry::WAIT) {
        let ms = property(action, "wait-ms").unwrap_or_default();
        let repeat = property(action, "repeat-mode").unwrap_or_default();
        let mut word: Vec<char> = repeat.trim().chars().collect();
        if let Some(first) = word.first_mut() {
            *first = first.to_ascii_uppercase();
        }
        let word: String = word.into_iter().collect();
        return if word.is_empty() {
            format!("{} ms", ms.trim())
        } else {
            format!("{} ms · {word}", ms.trim())
        };
    }
    let (name, line) = binding_summary::summarize_action(facts, action);
    // The summary falls back to the kind's name or the box's Label for a box with no
    // destination: that is the title already, never the settings line (16 S67).
    if line != name && line != box_name(action) {
        return line;
    }
    settings_line(facts, action, own)
}

/// A box's settings line with no profile around it (the Action Library's How it flows, 16 S163).
// TEMP (TMP-1254): removed at merge step 3 (How it flows to box_lines)
pub fn lone_box_line(facts: &dyn UsageFacts, action: &Element) -> String {
    box_line(
        facts,
        action,
        Own {
            profile: &Profile::default(),
            device: None,
        },
    )
}

/// What a box's line knows of the binding it is drawn for: the profile, and its control's
/// device (a Condition's test of that device names the control alone, as picture 03 does).
#[derive(Clone, Copy)]
struct Own<'a> {
    profile: &'a Profile,
    device: Option<&'a str>,
}

/// The settings line of a box that sends nowhere (16 S67), from its own settings: Tempo's
/// threshold, Smart Toggle's one memory, a Condition's test in core's words ("Button 5
/// held?", the words its stop reason says false, 16 S109), a Response Curve's curve type in
/// its form's words; else nothing. The kinds are listed here: a known gap, each kind declaring
/// its own line is the clean owner.
fn settings_line(facts: &dyn UsageFacts, action: &Element, own: Own<'_>) -> String {
    match action.attribute("type").unwrap_or_default() {
        "tempo" => property(action, "threshold")
            .and_then(|t| t.trim().parse::<f64>().ok())
            .map(|s| format!("{} ms", (s * 1000.0).round()))
            .unwrap_or_default(),
        "smart-toggle" => "one memory".to_owned(),
        "condition" => {
            let facts: &dyn Facts = facts;
            let tests = usages::condition_tests(facts, action, Some(own.profile), own.device);
            let word = match property(action, "logical-operator")
                .as_deref()
                .map(str::trim)
            {
                Some("any") => "any of",
                _ => "all of",
            };
            match tests.as_slice() {
                [] => String::new(),
                [Some(test)] => test.asks.clone(),
                [None] => "1 test".to_owned(),
                many => format!("{word} {} tests", many.len()),
            }
        }
        "response-curve" => property(action, "curve-type")
            .map(|stored| curve_words(stored.trim()))
            .unwrap_or_default(),
        _ => String::new(),
    }
}

/// A Response Curve's stored curve type ("CubicSpline") in its form's words ("Cubic Spline",
/// `curve::Kind::name`): the file writes the form's name without its spaces.
fn curve_words(stored: &str) -> String {
    [
        curve::Kind::PiecewiseLinear,
        curve::Kind::CubicSpline,
        curve::Kind::CubicBezierSpline,
    ]
    .into_iter()
    .map(curve::Kind::name)
    .find(|name| name.replace(' ', "") == stored)
    .map_or_else(|| stored.to_owned(), str::to_owned)
}

/// The words of what a kind takes ("a button", "an axis", "a hat"), 16 S190 and 3.5.
pub fn type_words(input: InputType) -> &'static str {
    match input {
        InputType::JoystickAxis => "an axis",
        InputType::JoystickHat => "a hat",
        _ => "a button",
    }
}

/// Where each start of the profile is kept: its input and its binding.
pub fn starts_by_id(profile: &Profile) -> HashMap<&str, (&Input, &Binding)> {
    profile
        .inputs
        .iter()
        .flat_map(|input| {
            input
                .bindings
                .iter()
                .map(move |b| (b.id.as_str(), (input, b)))
        })
        .collect()
}

/// The mode's parent, None for a mode that inherits from none.
fn mode_parent(model: &ProfileModel, mode: &str) -> Option<String> {
    model
        .mode_list()
        .iter()
        .find(|m| m.name == mode)
        .and_then(|m| m.parent.clone())
        .filter(|p| !p.is_empty())
}

/// The lane's title (16 S69): "Mode <name>", or "Mode <name> · inherits from <parent>".
pub fn lane_heading(model: &ProfileModel, mode: &str) -> String {
    match mode_parent(model, mode) {
        Some(parent) => format!("Mode {mode} · inherits from {parent}"),
        None => format!("Mode {mode}"),
    }
}

/// The names of the boxes and starts of one profile, for labels and step names.
pub struct Names<'a> {
    pub profile: &'a Profile,
    pub facts: &'a dyn UsageFacts,
    starts: HashMap<&'a str, (&'a Input, &'a Binding)>,
}

impl<'a> Names<'a> {
    pub fn new(profile: &'a Profile, facts: &'a dyn UsageFacts) -> Self {
        Self {
            profile,
            facts,
            starts: starts_by_id(profile),
        }
    }

    /// The start's input and binding.
    pub fn start(&self, id: &str) -> Option<(&'a Input, &'a Binding)> {
        self.starts.get(id).copied()
    }

    /// A start's control as it is shown ("Button 3", "X Axis"); a box's name; a gate's or a
    /// lane's inherited chip's ("Mode gate", "Claim gate", "inherited chip", for step names).
    pub fn name(&self, id: &str) -> String {
        match flow::item_of(id) {
            flow::Item::Gate {
                gate: Gate::Mode, ..
            } => return "Mode gate".to_owned(),
            flow::Item::Gate {
                gate: Gate::Claim, ..
            } => return "Claim gate".to_owned(),
            flow::Item::Chip { .. } => return "inherited chip".to_owned(),
            flow::Item::Free {
                device,
                input_type,
                input_id,
                ..
            } => {
                let kind = InputType::from_name(input_type).unwrap_or(InputType::Invalid);
                let number = input_id.trim().parse::<i64>().unwrap_or(0);
                return control_label(self.facts, device, kind, number);
            }
            flow::Item::Box(_) => {}
        }
        if let Some((input, _)) = self.start(id) {
            return self.input_label(input);
        }
        self.profile.action(id).map(box_name).unwrap_or_default()
    }

    /// An input's control as it is shown.
    pub fn input_label(&self, input: &Input) -> String {
        let kind = InputType::from_name(&input.input_type).unwrap_or(InputType::Invalid);
        let id = input.input_id.trim().parse::<i64>().unwrap_or(0);
        control_label(self.facts, &input.device_id, kind, id)
    }

    /// A box or start with its point when it has several ("Tempo (short)").
    pub fn with_point(&self, model: &ProfileModel, id: &str, point: &str) -> String {
        let name = self.name(id);
        if model.points_of(id).len() > 1 {
            format!("{name} ({point})")
        } else {
            name
        }
    }
}

/// The JSON of a lane's gates (3.9's `Gates`, as serialised).
fn gates_json(
    graph: &FlowGraph,
    profile: &Profile,
    start: &StartRef,
    known: &Known,
) -> (Value, bool) {
    let gates = gates_in(
        graph,
        profile,
        start,
        known.facts(),
        &known.run.mode,
        known.run.paused,
    );
    let claim = gates.claim.is_some();
    (serde_json::to_value(&gates).unwrap_or(Value::Null), claim)
}

pub(super) fn place_json(place: Place) -> Value {
    json!({"x": place.x, "y": place.y})
}

/// The chart of `view` (2.1's `chart_json`). `picked` is the mode a picked control with no
/// binding is drawn in (16 S63): its box with an empty out point, `pending`.
///
/// Its shape (D-16-WORLD-CANVAS): one world plane in chart units, its origin the top left of
/// the first band; every `place` is a point on it, a gate's too.
/// - `layout`: `box {w, h}`, `chip_below`, `zoom {min, max}`.
/// - `bounds {x, y, w, h}`: the world rectangle holding the origin, every band and every drawn
///   item, the gates drawn once included (`x` or `y` is below 0 only when an item was moved
///   above or left of the origin).
/// - `lanes`: the bands, top to bottom in Manage Modes' order (16 S69), each with all of its
///   bindings: `mode`, `parent`, `title`, `active`, `rect {x, y, w, h}` (its title row, chip
///   row and laid-out rows, as wide as `bounds`), `bindings`, `central`? (the gates drawn once,
///   `central_json`), and for a child mode `inherited {text, sub, id, place}`.
/// - a `bindings` entry: `start`, `n`, `control` (with its `lines`, `values`, `h`), `place`,
///   `placed`, `gates`, `gate_places {mode?, claim?, pause?}`, `through`?; a free control box:
///   `start` "", `pending`, `free` (its id), `control`, `place`, `placed`; a picked control with
///   no binding: `start` "", `pending`, `control`, `place`, `placed` false.
/// - `boxes`: `id`, `kind`, `name`, `lines`, `values`, `h`, `lane` (the band it lives in, an
///   index into `lanes`, wherever it is drawn), `binding`?, `place`, `placed`, `points`,
///   `keeps_running_while_paused`, `mark`?, `shared`?.
/// - `connections`: `id`, `from`, `point`, `to`, `order`, `loop_back`, `number`?.
/// - `frames` (D-16-FRAMES): `id`, `label`, `rect {x, y, w, h}`, `inside` (`frames.rs`).
/// - `guides` (D-16-NO-BANDS, 16 S339): the ruler guides, `{xs, ys}` in world chart units.
///
/// No item carries an `origin`: `flowEditor.box.move` takes an item's drawn `place` as it is, and
/// a gate's less its start's (13 S125, answer 3a). While paused every action box is drawn one
/// column right of its place (16 S75, a drawn offset); its `place` is where it is drawn, and the
/// move takes that column off when it saves (`Laid::saved_place`).
#[cfg(test)]
pub fn build(model: &ProfileModel, known: &Known, view: &View, picked: &str) -> Chart {
    build_with(model, known, view, picked, None)
}

/// [`build`], with what this PC and the program have for the boxes (`lacks`, read before the
/// lock): a box that names a missing mode it tests, Logical Device input, OSC input or target,
/// or a sound this PC lacks is marked red with the core's one-line reason (16 S196, S197;
/// D-Q12 a). A box whose output can't be sent keeps that mark first (one mark per box).
pub fn build_with(
    model: &ProfileModel,
    known: &Known,
    view: &View,
    picked: &str,
    lacks: Option<&PlanFacts>,
) -> Chart {
    let doc = model.document();
    let graph = FlowGraph::of(doc);
    let first = model.first_places();
    let names = Names::new(doc, known.facts());
    let mut lines = lines_of_boxes(&graph, &names, known);
    let heights: HashMap<String, i32> = lines.iter().map(|(id, (_, h))| (id.clone(), *h)).collect();
    let mut laid = lay_out_graph(model, view, &graph, &heights);
    // 16 S70-S75 (the central box): the gates drawn once, and while paused the Pause column.
    let central = central_json::build(model, &graph, &mut laid, &names, known);
    let usage = known.facts();
    let saved = flow_layout::places_of(doc);
    let loop_backs = &laid.loop_backs;
    let looped: HashSet<String> = graph.loops_without_wait().into_iter().flatten().collect();
    let start_ids: HashSet<&str> = graph.starts().iter().map(|s| s.start.as_str()).collect();
    let mut drawn: HashSet<String> = laid.members.keys().cloned().collect();
    let mut items: Vec<(String, Place, Size)> = Vec::new();
    let mut fresh: Vec<(String, Place)> = Vec::new();
    let mut members: Vec<(&String, &Place)> = laid.places.iter().collect();
    members.sort_by(|a, b| a.0.cmp(b.0));
    for (id, place) in members {
        let height = heights.get(id).copied().unwrap_or(BOX.h);
        items.push((
            id.clone(),
            *place,
            Size {
                w: BOX.w,
                h: height,
            },
        ));
        if !saved.contains_key(id) && !first.contains_key(id) {
            if let Some(kept) = laid.saved_place(id, *place) {
                fresh.push((id.clone(), kept));
            }
        }
    }

    let mut lanes_json = Vec::new();
    let mut starts = Vec::new();
    for (index, lane) in laid.lanes.iter().enumerate() {
        let mut bindings = Vec::new();
        for start in graph.starts().iter().filter(|s| {
            laid.members
                .get(&s.start)
                .is_some_and(|m| m.lane == index && m.binding.as_deref() == Some(s.start.as_str()))
        }) {
            starts.push(start.clone());
            let mut entry = binding_json(model, &graph, &laid, &names, known, &saved, start);
            let through = entry
                .get_mut("gate_places")
                .and_then(Value::as_object_mut)
                .and_then(|places| central.binding(&start.start, places));
            if let Some(through) = through {
                entry["through"] = through;
            }
            // Its drawn gates are items too (D-16-MOVE-ANY): each only where it is drawn on this
            // binding (16 S71: the Claim gate only where the path has one). A gate joined into a
            // central box the person made (16 S70) is drawn once and has no item of its own: the
            // central box is the one item to select and move (the lead, 2026-12-24, after "make a
            // central box only when I choose it"); `central.binding` took it out of gate_places.
            if let Some((mode_at, claim_at)) = laid.gates.get(&start.start) {
                for (gate, at, key) in [
                    (Gate::Mode, *mode_at, "mode"),
                    (Gate::Claim, *claim_at, "claim"),
                ] {
                    if entry["gate_places"].get(key).is_some() {
                        let id = flow::gate_id(&start.start, gate);
                        drawn.insert(id.clone());
                        items.push((id, at, BOX));
                    }
                }
            }
            if let Some(joinable) = central.joinable(&start.start) {
                entry["joinable"] = joinable;
            }
            bindings.push(entry);
        }
        // The lane's free control boxes (16 S63, D-16-FREE-CONTROL): drawn as a picked control
        // with no binding is, at their own places, each an item.
        let mut free: Vec<(&String, &Place)> = laid
            .free
            .iter()
            .filter(|(id, _)| free_mode(id) == Some(lane.mode.as_str()))
            .collect();
        free.sort_by(|a, b| a.0.cmp(b.0));
        for (id, place) in free {
            if let Some(entry) = free_json(&names, id, *place) {
                drawn.insert(id.clone());
                items.push((id.clone(), *place, BOX));
                bindings.push(entry);
            }
        }
        if let Some(pending) = pending_json(model, &graph, lane, &names, view, picked) {
            bindings.push(pending);
        }
        let heading = lane_heading(model, &lane.mode);
        // The mode's parent ("" for none): a control box in a child's lane is the mode's own
        // (picture 03, "Combat's own"), in a root's lane "your control".
        let parent = mode_parent(model, &lane.mode).unwrap_or_default();
        let mut entry = json!({
            "mode": lane.mode,
            "parent": parent,
            "title": heading,
            "active": lane.mode == known.run.mode,
            "bindings": bindings,
        });
        if !lane.inherited.is_empty() {
            entry["inherited"] = inherited_json(&names, &lane.inherited);
            // The chip is an item (D-16-MOVE-ANY): its id and its place. Laid out once, it stays
            // there as the boxes do (16 S99), whatever the bands above it gain.
            if let Some(place) = lane.inherited_place {
                let id = flow::chip_id(&lane.mode);
                entry["inherited"]["id"] = json!(id);
                entry["inherited"]["place"] = place_json(place);
                if !saved.contains_key(&id) && !first.contains_key(&id) {
                    fresh.push((id.clone(), place));
                }
                drawn.insert(id.clone());
                items.push((id, place, CHIP));
            }
        }
        if let Some(gates) = central.lane(index) {
            entry["central"] = gates;
        }
        lanes_json.push(entry);
    }

    let mut boxes = Vec::new();
    for id in graph.boxes() {
        let Some(member) = laid.members.get(id) else {
            continue;
        };
        if start_ids.contains(id.as_str()) {
            continue;
        }
        let Some(action) = doc.action(id) else {
            continue;
        };
        boxes.push(box_json(BoxParts {
            model,
            graph: &graph,
            names: &names,
            facts: usage,
            lines: lines.remove(id.as_str()),
            id,
            action,
            lane: member.lane,
            binding: member.binding.as_deref(),
            // Its drawn point (while paused one column right of its place, 16 S75).
            place: laid.places.get(id).copied(),
            placed: saved.contains_key(id),
            looped: looped.contains(id),
            lacks,
        }));
    }

    let mut connections = Vec::new();
    let sources = graph
        .starts()
        .iter()
        .map(|s| s.start.clone())
        .chain(graph.boxes().iter().cloned())
        .filter(|id| drawn.contains(id));
    for from in sources {
        let outs = graph.outs(&from);
        for c in &outs {
            if !drawn.contains(&c.to) {
                continue;
            }
            let on_point = outs.iter().filter(|o| o.point == c.point).count();
            let mut entry = json!({
                "id": c.id,
                "from": c.from,
                "point": c.point,
                "to": c.to,
                "order": c.order,
                "loop_back": loop_backs.contains(&c.id),
            });
            if on_point >= 2 {
                entry["number"] = json!(c.order);
            }
            connections.push(entry);
        }
    }

    // FRAMES hook (pf9/frames, D-16-FRAMES): the canvas holds every frame too.
    let bounds = super::frames::grow_bounds(bounds_of(&laid, &items), &doc.frames);
    for (entry, lane) in lanes_json.iter_mut().zip(&laid.lanes) {
        entry["rect"] = json!({"x": bounds.0, "y": lane.top, "w": bounds.2, "h": lane.height});
    }
    let json = json!({
        "layout": {
            "box": {"w": BOX.w, "h": BOX.h},
            "chip_below": CHIP_BELOW_ZOOM,
            "zoom": {"min": (ZOOM_MIN * 100.0).round() as i32, "max": (ZOOM_MAX * 100.0).round() as i32},
        },
        "bounds": {"x": bounds.0, "y": bounds.1, "w": bounds.2, "h": bounds.3},
        "lanes": lanes_json,
        "boxes": boxes,
        "connections": connections,
        // FRAMES hook (pf9/frames): the labelled frames, drawn behind everything.
        "frames": super::frames::chart_frames(&doc.frames, &items),
        // GRID hook (D-16-NO-BANDS, 16 S339): the ruler guides, `{xs, ys}` world chart units.
        "guides": doc.guides,
    });
    Chart {
        json,
        laid,
        drawn,
        items,
        fresh,
        starts,
        heights,
        made_for: (known.run.mode.clone(), known.run.paused),
    }
}

/// The world rectangle (x, y, w, h) that holds the origin, every band and every drawn item (each
/// box as tall as `heights` says, the gates drawn once included): the canvas grows to wherever
/// its items are (16 S104 removed, D-16-WORLD-CANVAS).
fn bounds_of(laid: &Laid, items: &[(String, Place, Size)]) -> (i32, i32, i32, i32) {
    let (mut left, mut top, mut right, mut bottom) = (0, 0, 0, 0);
    // Every drawn item, the gates drawn once at their own sizes and a device's one path's Pause
    // gate.
    let drawn = items.iter().map(|(_, place, size)| (*place, *size));
    let central = laid.central.iter().map(|g| (g.place, g.size));
    let pause = laid.pause_gates.values().map(|p| (*p, BOX));
    for (place, size) in drawn.chain(central).chain(pause) {
        left = left.min(place.x);
        top = top.min(place.y);
        right = right.max(place.x.saturating_add(size.w));
        bottom = bottom.max(place.y.saturating_add(size.h));
    }
    for lane in &laid.lanes {
        top = top.min(lane.top);
        bottom = bottom.max(lane.top.saturating_add(lane.height));
    }
    (left, top, right - left, bottom - top)
}

/// Starts as the chip names them: buttons first, then axes, hats and the rest, each by number
/// ("Button 2, Button 3, X Axis", 16 S74), not the order the lane drew them in. The type is read
/// as everywhere else ([`InputType::from_name`]).
fn in_control_order(starts: &[StartRef]) -> Vec<&StartRef> {
    let rank = |start: &StartRef| match InputType::from_name(start.input_type.trim()) {
        Ok(InputType::JoystickButton) => 0,
        Ok(InputType::JoystickAxis) => 1,
        Ok(InputType::JoystickHat) => 2,
        _ => 3,
    };
    let mut sorted: Vec<&StartRef> = starts.iter().collect();
    sorted.sort_by_key(|s| {
        (
            rank(s),
            s.input_id.trim().parse::<i64>().unwrap_or(i64::MAX),
        )
    });
    sorted
}

/// The dashed chip of a child's inherited bindings (16 S74): "Button 2, Button 3, X Axis ·
/// inherited from Default", "they run Default's paths above".
fn inherited_json(names: &Names, inherited: &[StartRef]) -> Value {
    let mut controls: Vec<String> = Vec::new();
    let mut parents: Vec<String> = Vec::new();
    for start in in_control_order(inherited) {
        let label = names.name(&start.start);
        if !controls.contains(&label) {
            controls.push(label);
        }
        if !parents.contains(&start.mode) {
            parents.push(start.mode.clone());
        }
    }
    let parents = parents.join(", ");
    json!({
        "text": format!("{} · inherited from {parents}", controls.join(", ")),
        "sub": format!("they run {parents}'s paths above"),
    })
}

/// A control's shown parts: R5's device and control, the device's and control's names, and
/// "axis as button" when its Treat as is not its own kind (16 S85).
fn control_json(names: &Names, input: &Input, binding: Option<&Binding>) -> Value {
    let device = normalize_uuid(&input.device_id);
    let held = names
        .profile
        .devices
        .iter()
        .find(|d| normalize_uuid(&d.device_id) == device)
        .map(|d| d.device_name.as_str())
        .unwrap_or_default();
    let mut out = json!({
        "device": device,
        "device_name": device_name(names.facts, &device, held),
        "control": format!("{} {}", input.input_type.trim(), input.input_id.trim()),
        "label": names.input_label(input),
    });
    if let Some(binding) = binding {
        let behavior = binding.behavior.trim();
        if !behavior.is_empty() && behavior != input.input_type.trim() {
            out["treat_as"] = json!(format!("{} as {behavior}", input.input_type.trim()));
        }
        // 3.11: its lines, values and height, binding.control.{lines, values, h} (S4).
        super::box_lines::put(
            &mut out,
            super::box_lines::control_lines_json(input, binding),
        );
    }
    out
}

fn binding_json(
    model: &ProfileModel,
    graph: &FlowGraph,
    laid: &Laid,
    names: &Names,
    known: &Known,
    saved: &HashMap<String, Place>,
    start: &StartRef,
) -> Value {
    let doc = model.document();
    let control = match names.start(&start.start) {
        Some((input, binding)) => control_json(names, input, Some(binding)),
        None => Value::Null,
    };
    let (gates, has_claim) = gates_json(graph, doc, start, known);
    let mut gate_places = Map::new();
    if let Some((mode, claim)) = laid.gates.get(&start.start) {
        gate_places.insert("mode".into(), place_json(*mode));
        if has_claim {
            gate_places.insert("claim".into(), place_json(*claim));
        }
    }
    let place = laid
        .places
        .get(&start.start)
        .copied()
        .unwrap_or(Place { x: LEFT, y: 0 });
    json!({
        "start": start.start,
        "n": start.n,
        "control": control,
        "place": place_json(place),
        "placed": saved.contains_key(&start.start),
        "gates": gates,
        "gate_places": Value::Object(gate_places),
    })
}

/// A picked control with no binding in the picked mode (16 S63): its box with an empty out
/// point, in that mode's lane, below the lane's bindings.
fn pending_json(
    model: &ProfileModel,
    graph: &FlowGraph,
    lane: &flow_layout::LaneBox,
    names: &Names,
    view: &View,
    picked: &str,
) -> Option<Value> {
    let View::Control { device, control } = view else {
        return None;
    };
    if control.is_empty() || lane.mode != picked {
        return None;
    }
    if !starts_of_control(graph, device, control, picked).is_empty() {
        return None;
    }
    let (kind, id) = super::setup::parse_control(control)?;
    // A control with a free control box in that mode is drawn there instead (16 S63).
    let key = gremlin_core::profile_model::InputKey::new(device, kind, id, picked);
    if model.free_control_of(&key).is_some() {
        return None;
    }
    let input = Input {
        device_id: profile_spelling(model.document(), device),
        input_type: kind.name().to_owned(),
        mode: picked.to_owned(),
        input_id: id.to_string(),
        osc_uid: None,
        bindings: Vec::new(),
        action_name: String::new(),
    };
    Some(json!({
        "start": "",
        "n": 0,
        "pending": true,
        "control": control_json(names, &input, None),
        // GRID hook (D-16-NO-BANDS, 16 S340): on the grid while Snap to Grid is on.
        // NOBANDS merge: next_row owns this
        "place": place_json(flow::grid::on_grid(
            Place {
                x: LEFT,
                y: lane.rest_top,
            },
            model.new_item_grid(),
        )),
        "placed": false,
    }))
}

/// The mode of a free control box's id; None for any other id.
fn free_mode(id: &str) -> Option<&str> {
    match flow::item_of(id) {
        flow::Item::Free { mode, .. } => Some(mode),
        _ => None,
    }
}

/// A free control box (16 S63, D-16-FREE-CONTROL): a control box with an empty out point, as a
/// picked control with no binding is drawn, at its place; `free` is its item id.
fn free_json(names: &Names, id: &str, place: Place) -> Option<Value> {
    let flow::Item::Free {
        device,
        input_type,
        input_id,
        mode,
    } = flow::item_of(id)
    else {
        return None;
    };
    let input = Input {
        device_id: device.to_owned(),
        input_type: input_type.to_owned(),
        mode: mode.to_owned(),
        input_id: input_id.to_owned(),
        osc_uid: None,
        bindings: Vec::new(),
        action_name: String::new(),
    };
    Some(json!({
        "start": "",
        "n": 0,
        "pending": true,
        "free": id,
        "control": control_json(names, &input, None),
        "place": place_json(place),
        "placed": true,
    }))
}

struct BoxParts<'a> {
    model: &'a ProfileModel,
    graph: &'a FlowGraph,
    names: &'a Names<'a>,
    facts: &'a dyn UsageFacts,
    /// Its lines, values and height (`lines_of_boxes`).
    lines: Option<(Value, i32)>,
    id: &'a str,
    action: &'a Element,
    lane: usize,
    binding: Option<&'a str>,
    place: Option<Place>,
    placed: bool,
    looped: bool,
    /// The facts for the red marks of 16 S197 (None: not known).
    lacks: Option<&'a PlanFacts>,
}

fn box_json(p: BoxParts) -> Value {
    let kind = p.action.attribute("type").unwrap_or_default();
    let points = p.model.points_of(p.id);
    let one_point = points.len() == 1;
    let points: Vec<Value> = points
        .iter()
        .map(|(name, count)| {
            let label = if one_point {
                String::new()
            } else {
                mode_test::point_label(p.action, name).unwrap_or_else(|| name.clone())
            };
            json!({"name": name, "label": label, "number_shown": *count >= 2})
        })
        .collect();
    let mut entry = json!({
        "id": p.id,
        "kind": kind,
        "name": p.names.name(p.id),
        "lane": p.lane,
        "place": place_json(p.place.unwrap_or(Place { x: LEFT, y: 0 })),
        "placed": p.placed,
        "points": points,
        "keeps_running_while_paused": action_registry::get(kind).is_some_and(|d| d.runs_while_paused),
    });
    if let Some(binding) = p.binding {
        entry["binding"] = json!(binding);
    }
    if let Some(lines) = p.lines {
        box_lines::put(&mut entry, lines);
    }
    let held = Some(p.names.profile);
    let cant_send = health::declared(p.action, p.facts, held)
        .into_iter()
        .find(|r| r.role == "sends-output" && !r.why.is_empty())
        .map(|r| r.why);
    let missing = || p.lacks.and_then(|facts| lacks(p.action, p.model, facts));
    // A box whose settings can't be read runs nothing (16 S5): that is the box's problem.
    if health::boxes::is_unreadable(p.model, p.action) {
        entry["mark"] = json!({"kind": "error", "text": health::boxes::UNREADABLE_WHY});
    } else if action_registry::get(kind).is_none() {
        // A kind this program doesn't have is kept as written and runs nothing (16 S5).
        entry["mark"] = json!({"kind": "error", "text": unknown_note(kind)});
    } else if let Some(text) = cant_send.or_else(missing) {
        entry["mark"] = json!({"kind": "error", "text": text});
    } else if p.looped {
        entry["mark"] = json!({"kind": "warning", "text": LOOP_TEXT});
    } else {
        // A Change Mode that names a mode the profile doesn't have (04 S46): its own sentence.
        let missing = gremlin_actions::change_mode::missing_modes(p.action, &p.model.mode_names());
        if !missing.is_empty() {
            entry["mark"] =
                json!({"kind": "warning", "text": health::boxes::missing_modes_text(&missing)});
        }
    }
    let modes: HashSet<String> = p
        .graph
        .starts_reaching(p.id)
        .into_iter()
        .map(|s| s.mode)
        .collect();
    if modes.len() > 1 {
        entry["shared"] = json!(SHARED_TEXT);
    }
    entry
}

/// The band a point on the world plane falls in (R4, 04 S14): a shown binding's rows (its
/// lane with that binding) or the lane's rest rows; the band nearest the point when it is above
/// the first or below the last. A box put there lives in that band, at that point.
pub fn band_at(laid: &Laid, drawn: Place) -> Option<Lane> {
    let index = laid
        .lanes
        .iter()
        .position(|l| drawn.y < l.top + l.height)
        .unwrap_or(laid.lanes.len().checked_sub(1)?);
    let lane = &laid.lanes[index];
    let binding = (drawn.y < lane.rest_top)
        .then(|| {
            laid.members
                .iter()
                .filter(|(id, m)| m.lane == index && m.binding.as_deref() == Some(id.as_str()))
                .filter(|(_, m)| m.band_top <= drawn.y)
                .max_by_key(|(_, m)| m.band_top)
                .map(|(start, _)| start.clone())
        })
        .flatten();
    Some(Lane {
        mode: lane.mode.clone(),
        binding,
    })
}

/// The starts of one control in one mode, in order (16 S21).
pub fn control_starts(graph: &FlowGraph, device: &str, control: &str, mode: &str) -> Vec<StartRef> {
    starts_of_control(graph, device, control, mode)
        .into_iter()
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_loop;
#[cfg(test)]
mod tests_modes;
#[cfg(test)]
mod tests_unknown;
