// SPDX-License-Identifier: GPL-3.0-only

//! The chart (16 S67-S76, S99-S103): `chart_json`, made from LAYOUT's `lay_out` of the open
//! profile, SUMMARY's gates and the registry. Every place is a point on the chart's one world
//! plane in chart units with no mode bands (R4, D-16-WORLD-CANVAS, D-16-NO-BANDS); every word is
//! made here (the mode tags, the inherited chip, the points' labels, the marks), QML only lays
//! them out.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use gremlin_actions::action_feedback::unknown_note;
use gremlin_actions::condition::mode_test;
use gremlin_core::action_registry;
use gremlin_core::binding_summary::{self, gates_in};
use gremlin_core::event::InputType;
use gremlin_core::flow::{self, FlowGraph, Gate, Place, SavedSize, StartRef};
use gremlin_core::flow_insert::lacks::lacks;
use gremlin_core::flow_insert::plan_facts::PlanFacts;
use gremlin_core::flow_layout::{
    self, Laid, LayoutInput, Picked, Shown, Size, BOX, CHIP, CHIP_BELOW_ZOOM, LEFT, ZOOM_MAX,
    ZOOM_MIN,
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
use super::setup::{control_label, device_name, held_name, owned_control};
use super::text_sizes::TextSizes;
use super::{gate_leaders, sizes, View};
use crate::action_editor_backend::box_values::{self, ValueFacts};
use crate::action_editors::curve;
use crate::backends::flow_editor::FlowRunState;
use crate::backends::hardware_layout::ControlNames;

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
    /// Options › Text Size (G10): the boxes are as tall as their text at these sizes.
    pub text: TextSizes,
    /// The rows each box's lines need as the screen measured them, by box or start id (16 S371,
    /// L24 a; `wraps.rs`): a wrapped box is as tall as they are.
    pub wraps: HashMap<String, usize>,
    /// The one owner of a control's own name (LG19): a control the person renamed is drawn by
    /// that name. None (a test's env): system names.
    pub names: Option<Arc<ControlNames>>,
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
    /// Every drawn item that can be selected and moved: boxes, starts, gates, inherited chips
    /// and Mode and Claim central boxes, by item id (`flow::items`, D-16-MOVE-ANY; 16 S72).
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
    /// its layout took: Tidy lays out with them too, so its rows are the chart's rows (16 S100).
    pub heights: HashMap<String, i32>,
    /// The ids of the items and connections drawn dim while a mode is chosen (`dim::apply`):
    /// Select All and Select Area skip them. Empty with All Modes.
    pub dim: HashSet<String>,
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

/// LAYOUT's view of what the window shows: the Overview's hidden parts in the profile's
/// spelling (contract 2.4).
pub fn shown_of(profile: &Profile, view: &View) -> Shown {
    match view {
        View::Overview { .. } if view.is_everything() => Shown::Everything,
        View::Overview { hidden } => Shown::Picked(Picked {
            devices: hidden
                .devices
                .iter()
                .map(|d| profile_spelling(profile, &normalize_uuid(d)))
                .collect(),
            controls: hidden
                .controls
                .iter()
                .map(|(d, c)| (profile_spelling(profile, &normalize_uuid(d)), c.clone()))
                .collect(),
            modes: hidden.modes.clone(),
            unbound_modes: hidden.unbound_modes.clone(),
        }),
        View::Control { device, control } => Shown::Control {
            device: profile_spelling(profile, device),
            control: control.clone(),
        },
    }
}

/// What the window adds to the layout of what it shows (65 a, 69 a): Show Unbound Items and the
/// Default Layout, read from the program's options. The read-only callers use the default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ViewOptions {
    pub unbound: bool,
    pub preset: flow_layout::Preset,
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
    let laid = lay_out_graph(model, view, &graph, &HashMap::new(), ViewOptions::default()).0;
    (graph, laid)
}

/// The layout of `graph`, each box as tall as `heights` says (16 S324; a box not named is
/// `BOX.h`; a gate and a central box's head too, L24) and each item at the size the person gave
/// it (`flow_layout::sizes_of`, 31 a): a block's row step is its tallest drawn item plus the gap.
/// With it the view of everything it was made from, for another view
/// (`flow_layout::lay_out_views`).
fn lay_out_graph(
    model: &ProfileModel,
    view: &View,
    graph: &FlowGraph,
    heights: &HashMap<String, i32>,
    options: ViewOptions,
) -> (Laid, Option<Laid>) {
    let doc = model.document();
    let placed = kept_places(model);
    let lanes = flow_layout::lanes_of(doc);
    let central = flow_layout::central::joined_rects(graph, doc);
    let sizes = flow_layout::sizes_of(doc);
    flow_layout::lay_out_views(&LayoutInput {
        graph,
        modes: model.mode_list(),
        shown: shown_of(doc, view),
        placed: &placed,
        lanes: &lanes,
        heights,
        sizes: &sizes,
        central: &central,
        grid: model.new_item_grid(),
        preset: options.preset,
        unbound: options.unbound,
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
        let wrap = (&known.text, known.wraps.get(id).copied());
        let made = box_lines::box_lines_json(&known.values, action, own, &mut used_by, wrap);
        out.insert(id.clone(), made);
    }
    for start in graph.starts() {
        if let Some((input, binding)) = names.start(&start.start) {
            out.insert(
                start.start.clone(),
                box_lines::control_lines_json(
                    input,
                    binding,
                    (&known.text, known.wraps.get(&start.start).copied()),
                ),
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
pub(super) fn mode_parent(model: &ProfileModel, mode: &str) -> Option<String> {
    model
        .mode_list()
        .iter()
        .find(|m| m.name == mode)
        .and_then(|m| m.parent.clone())
        .filter(|p| !p.is_empty())
}

/// The names of the boxes and starts of one profile, for labels and step names.
pub struct Names<'a> {
    pub profile: &'a Profile,
    pub facts: &'a dyn UsageFacts,
    starts: HashMap<&'a str, (&'a Input, &'a Binding)>,
    /// The one owner of the controls' own names (LG19); None: system names only.
    own: Option<&'a ControlNames>,
    /// What the owner said of each control already, by device and control (it reads a file).
    asked: RefCell<HashMap<(String, InputType, i64), Option<String>>>,
}

impl<'a> Names<'a> {
    pub fn new(profile: &'a Profile, facts: &'a dyn UsageFacts) -> Self {
        Self {
            profile,
            facts,
            starts: starts_by_id(profile),
            own: None,
            asked: RefCell::default(),
        }
    }

    /// [`Names::new`] with the names the person gave the controls (LG19): a renamed control is
    /// called by that name in every title, chip and step name made from these.
    pub fn of(profile: &'a Profile, known: &'a Known) -> Self {
        Self {
            own: known.names.as_deref(),
            ..Self::new(profile, known.facts())
        }
    }

    /// The start's input and binding.
    pub fn start(&self, id: &str) -> Option<(&'a Input, &'a Binding)> {
        self.starts.get(id).copied()
    }

    /// A start's control as it is shown ("Button 3", "X Axis"); a box's name; a gate's or a
    /// mode's inherited chip's ("Mode gate", "Claim gate", "inherited chip", for step names).
    pub fn name(&self, id: &str) -> String {
        match flow::item_of(id) {
            flow::Item::Gate {
                gate: Gate::Mode, ..
            } => return "Mode gate".to_owned(),
            flow::Item::Gate {
                gate: Gate::Claim, ..
            } => return "Claim gate".to_owned(),
            flow::Item::Chip { .. } => return "inherited chip".to_owned(),
            // "Move Central Box" (the glossary's Undo name).
            flow::Item::Central { .. } => return "Central Box".to_owned(),
            flow::Item::Free {
                device,
                input_type,
                input_id,
                ..
            } => {
                let kind = InputType::from_name(input_type).unwrap_or(InputType::Invalid);
                let number = input_id.trim().parse::<i64>().unwrap_or(0);
                return self.shown_label(device, kind, number);
            }
            flow::Item::Box(_) => {}
        }
        if let Some((input, _)) = self.start(id) {
            return self.input_label(input);
        }
        self.profile.action(id).map(box_name).unwrap_or_default()
    }

    /// An input's control as it is shown: the name the person gave it, else its system name.
    pub fn input_label(&self, input: &Input) -> String {
        let (kind, id) = Self::kind_and_id(input);
        self.shown_label(&input.device_id, kind, id)
    }

    /// An input's control by its system name ("Button 3", "X Axis").
    pub fn system_label(&self, input: &Input) -> String {
        let (kind, id) = Self::kind_and_id(input);
        control_label(self.facts, &input.device_id, kind, id)
    }

    /// The name the person gave the input's control; None when it has none.
    pub fn own_label(&self, input: &Input) -> Option<String> {
        let (kind, id) = Self::kind_and_id(input);
        self.own_name(&input.device_id, kind, id)
    }

    /// The owner keeps a name for the input's control (a joystick control or a key; not the
    /// Logical Device's or OSC's).
    pub fn nameable(&self, input: &Input) -> bool {
        let (kind, id) = Self::kind_and_id(input);
        owned_control(&input.device_id, "", kind, id, "").is_some()
    }

    fn kind_and_id(input: &Input) -> (InputType, i64) {
        (
            InputType::from_name(&input.input_type).unwrap_or(InputType::Invalid),
            input.input_id.trim().parse::<i64>().unwrap_or(0),
        )
    }

    fn shown_label(&self, device: &str, kind: InputType, id: i64) -> String {
        self.own_name(device, kind, id)
            .unwrap_or_else(|| control_label(self.facts, device, kind, id))
    }

    /// What the one owner of names says of the control (its waiting name, else its file's).
    fn own_name(&self, device: &str, kind: InputType, id: i64) -> Option<String> {
        let own = self.own?;
        let guid = normalize_uuid(device);
        let at = (guid.clone(), kind, id);
        if let Some(known) = self.asked.borrow().get(&at) {
            return known.clone();
        }
        let shown = device_name(self.facts, &guid, &held_name(self.profile, &guid));
        let system = control_label(self.facts, &guid, kind, id);
        let name = owned_control(&guid, &shown, kind, id, &system)
            .map(|c| own.name(&c))
            .filter(|n| !n.is_empty());
        self.asked.borrow_mut().insert(at, name.clone());
        name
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

/// The JSON of a binding's gates (3.9's `Gates`, as serialised).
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
/// Its shape (D-16-WORLD-CANVAS, D-16-NO-BANDS): one blank world plane in chart units with no
/// mode bands, its origin (0, 0) the top left of the map (the first row's top is
/// `flow_layout::TOP`, the first column's left `LEFT`); every `place` is a point `{x, y}` (ints)
/// on it, a gate's and a central gate's too. Any point is a world point, a negative one too.
/// - `layout`: `box {w, h}` (ints), `chip_below` (number, the zoom below which a box is a chip),
///   `zoom {min, max}` (ints, percent). Unchanged.
/// - `bounds {x, y, w, h}` (ints): the world rectangle holding the origin and every drawn item
///   (boxes, control boxes, gates, chips, the gates drawn once, the Pause gates) and every
///   frame (`frames.rs` `grow_bounds`); `x` or `y` is below 0 only when an item or a frame is
///   above or left of the origin.
/// - `modes`: the modes in Manage Modes' order (16 S69; a mode a binding or a `<lane mode>`
///   names that the list doesn't, after them), each `{mode, parent, inherited?}`: `mode` (text,
///   its name), `parent` (text, "" for none); for a child mode that runs bindings of its parents,
///   `inherited {text, sub, id, place, tag}`: the dashed chip (16 S74), `text` ("Button 2 ·
///   inherited from Default"), `sub` ("they run Default's paths"), `id` (its item id,
///   `inherited/<mode>`), `place` (its drawn point), `tag` (as below). A mode entry is NOT a
///   strip: it has no `title`, `rect`, `active`, `bindings` or `central`.
/// - `bindings` (top level; the drawn order: the modes in order, in each its bindings in the
///   walk's order, then its free control boxes, then a pending one). Every entry has `mode` (int,
///   an index into `modes`) and `tag` (text). A binding: `{mode, tag, start, n, control, place,
///   placed, gates, gate_places {mode?, claim?, pause?}, through?, joinable?}`: `start` (its
///   start id), `n` (int), `control` (`device`, `device_name`, `control`, `label`,
///   `treat_as`?, `lines`, `values`, `h`), `place` (the control box's drawn point), `placed`
///   (bool: it has a saved place), `gates` (the gates' words), `gate_places` (drawn points of its
///   own gates; a gate joined into a central gate is left out), `through` (the gates drawn once
///   it passes: `{kind, gate (int, an index into the top-level central), number, left, right}`),
///   `joinable` (["mode", "claim"]: what Make a Central Box can join). A free control box:
///   `{mode, tag, start "", n 0, pending true, free (its item id), control, place, placed
///   true}`. A picked control with no binding (16 S63): `{mode, tag, start "", n 0, pending
///   true, control, place (= `Laid::next_row`, the next free row below the lowest item), placed
///   false}`.
/// - `tag` (text): the mode's name ("Combat") when the profile has more than one mode
///   (`ProfileModel::mode_list` holds 2 or more), else "". Made here; QML draws the tag only when
///   it is not "". On every control box (binding, free, pending) and on the chip.
/// - `central` (top level, one flat list; a profile with no gate drawn once has `[]`): each gate
///   drawn once `{id, kind, device, gate, mode, place, size {w, h}, title, state {text, state},
///   count, tip, rows}`: `gate` (int, its index in this list), `mode` (int, an index into
///   `modes`: the mode whose paths it joins), `rows` each `{start, number, left, right, state,
///   label, tip}` (`central_json`).
/// - `boxes`: `{id, kind, name, lines, values, h, mode, binding?, place, placed, points,
///   keeps_running_while_paused, mark?, shared?}`: `mode` (int, an index into `modes`: the mode
///   it lives in, wherever it is drawn; was `lane`), `binding` (the start whose block it was laid
///   out in), `place` (its drawn point).
/// - `leaders` (to-do 272; was `connections`): `{id, from, to, loose, order, number?, loop_back,
///   first, spines, style, dim?}`: `from` is `{box, point}` or a free end `{x, y}`, `to` is
///   `{box}` or `{x, y}`; `loose` (a free end: layout only, the Run ignores it), `order` (its
///   number on its point, null when loose), `first` (the shape of the segment leaving the output
///   end), `spines` (`{x, y, shape}`, world chart units), `style` (`{weight, color, outline,
///   head_start, head_end}`). The connections between drawn boxes first, then the loose leaders
///   whose box ends are drawn (`leaders.rs`).
///   Gates design pass (contract 2.5): the gate leaders (`gate_leaders.rs`) follow them, each also
///   `{gate, start, cut}` with ids `<start>/into-mode`, `<start>/into-claim`; every leader has
///   `elbow_x`. Every box, binding (the control box) and free control box has `size {w, h, saved}`
///   and `chip`; a binding also `gate_sizes`, `gate_rows` and `gates_fold`; each `central` entry
///   `size`, `head_rows`, `trunk {left, right}` and per-row `cut` (`sizes.rs`, `central_json.rs`).
/// - `frames` (D-16-FRAMES): `{id, label, rect {x, y, w, h}, inside}` (`frames.rs`).
/// - `guides`: `{xs, ys}`, the ruler guides in world chart units (the grid's, 16 S339).
/// - `modeFocus` (text): the mode chosen in View > Show Only a Mode, "" for All Modes. With one
///   chosen, `"dim": true` is on every `bindings[]`, `boxes[]`, `central[]`, `modes[i].inherited` and
///   `leaders[]` entry that belongs to no binding of that mode (`dim.rs`; D-16-MODE-DIM).
///
/// Gone (D-16-NO-BANDS): `lanes` (now `modes`), a lane's `title`, `active` and `rect`, the
/// per-lane `bindings` and `central` (now top level), `boxes[].lane` (now `mode`).
///
/// No item carries an `origin`: `flowEditor.box.move` takes an item's drawn `place` as it is, and
/// a gate's less its start's (13 S125, answer 3a). While paused every action box is drawn one
/// column right of its place (16 S75, a drawn offset); its `place` is where it is drawn, and the
/// move takes that column off when it saves (`Laid::saved_place`).
#[cfg(test)]
pub fn build(model: &ProfileModel, known: &Known, view: &View, picked: &str) -> Chart {
    build_with(
        model,
        known,
        view,
        picked,
        None,
        "",
        &ViewOptions::default(),
    )
}

/// An unfinished box's first problem (its rule's first error, 04 S11); None for a finished box or
/// with no rules installed.
fn unfinished_first(model: &ProfileModel, action: &Element) -> Option<String> {
    model
        .rules()
        .and_then(|rules| rules.errors(action).into_iter().next())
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
    mode_focus: &str,
    options: &ViewOptions,
) -> Chart {
    let doc = model.document();
    let graph = FlowGraph::of(doc);
    let first = model.first_places();
    let names = Names::of(doc, known);
    let mut lines = lines_of_boxes(&graph, &names, known);
    let mut heights: HashMap<String, i32> =
        lines.iter().map(|(id, (_, h))| (id.clone(), *h)).collect();
    // A gate and a central box's head wrap their text as the boxes do (L24).
    sizes::add_item_heights(&mut heights, &graph, doc, &known.wraps, &known.text);
    let saved_sizes = flow_layout::sizes_of(doc);
    let (mut laid, everything) = lay_out_graph(model, view, &graph, &heights, *options);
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
    // The size an item is drawn at (contract 2.4): its saved sides, else the automatic ones.
    let drawn_size = |id: &str| {
        laid.sizes.get(id).copied().unwrap_or(Size {
            w: BOX.w,
            h: heights.get(id).copied().unwrap_or(BOX.h),
        })
    };
    let mut members: Vec<(&String, &Place)> = laid.places.iter().collect();
    members.sort_by(|a, b| a.0.cmp(b.0));
    for (id, place) in members {
        items.push((id.clone(), *place, drawn_size(id)));
        if everything.is_none() && !saved.contains_key(id) && !first.contains_key(id) {
            if let Some(kept) = laid.saved_place(id, *place) {
                fresh.push((id.clone(), kept));
            }
        }
    }
    // A Mode or Claim central box is selected and moved like any box, at its own size (16 S72,
    // question 37 a: "a click selects it, area select and Align include it"); its Pause box
    // follows its Claim box and is no item.
    for gate in &laid.central {
        if gate.kind != flow_layout::GateKind::Pause {
            let id = flow::central_id(&gate.id);
            drawn.insert(id.clone());
            items.push((id, gate.place, gate.size));
        }
    }
    // Laid out once (16 S99): in the view of one control, every item the view of everything laid
    // out, shown or not, keeps the place it was given, so what the view leaves out doesn't move
    // when the shown items get theirs (D-16-NO-BANDS: one layout).
    if let Some(all) = &everything {
        let mut ids: Vec<(&String, &Place)> = all.places.iter().collect();
        ids.sort_by(|a, b| a.0.cmp(b.0));
        for (id, place) in ids {
            if !saved.contains_key(id) && !first.contains_key(id) {
                if let Some(kept) = all.saved_place(id, *place) {
                    fresh.push((id.clone(), kept));
                }
            }
        }
        for group in &all.modes {
            let id = flow::chip_id(&group.mode);
            if let Some(place) = group.inherited_place {
                if !saved.contains_key(&id) && !first.contains_key(&id) {
                    fresh.push((id, place));
                }
            }
        }
    }

    // 16 S63, S99 (D-16-NO-BANDS): where a picked control with no binding waits, the next free
    // row below everything (the view of everything's, as its binding will be laid out), made only
    // when one is drawn (the view of one control).
    let next_row = || {
        everything
            .as_ref()
            .unwrap_or(&laid)
            .next_row(model.new_item_grid())
    };
    // 16 S69, D-16-NO-BANDS: a control box shows its mode's name when the profile has 2+ modes.
    let tagged = model.mode_list().len() > 1;
    let tag_of = |mode: &str| {
        if tagged {
            mode.to_owned()
        } else {
            String::new()
        }
    };
    let mut modes_json = Vec::new();
    let mut bindings = Vec::new();
    let mut starts = Vec::new();
    for (index, group) in laid.modes.iter().enumerate() {
        let tag = tag_of(&group.mode);
        for start in graph.starts().iter().filter(|s| {
            laid.members
                .get(&s.start)
                .is_some_and(|m| m.mode == index && m.binding.as_deref() == Some(s.start.as_str()))
        }) {
            starts.push(start.clone());
            let mut entry = binding_json(
                model,
                &graph,
                &laid,
                &names,
                known,
                (&saved, &saved_sizes),
                start,
            );
            entry["mode"] = json!(index);
            entry["tag"] = json!(tag);
            let through = entry
                .get_mut("gate_places")
                .and_then(Value::as_object_mut)
                .and_then(|places| central.binding(&start.start, places));
            if let Some(through) = through {
                entry["through"] = through;
            }
            // 39 a: the gates fold into one chip only while they are plain (after the central
            // box took the gates it joins out of `gate_places`).
            if let Some((_, binding)) = names.start(&start.start) {
                entry["gates_fold"] = json!(gate_leaders::gates_fold(
                    &entry,
                    &binding.gate_leaders,
                    &saved,
                    &saved_sizes
                ));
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
                        let size = drawn_size(&id);
                        items.push((id, at, size));
                    }
                }
            }
            if let Some(joinable) = central.joinable(&start.start) {
                entry["joinable"] = joinable;
            }
            bindings.push(entry);
        }
        // The mode's free control boxes (16 S63, D-16-FREE-CONTROL): drawn as a picked control
        // with no binding is, at their own places, each an item.
        let mut free: Vec<(&String, &Place)> = laid
            .free
            .iter()
            .filter(|(id, _)| free_mode(id) == Some(group.mode.as_str()))
            .collect();
        free.sort_by(|a, b| a.0.cmp(b.0));
        for (id, place) in free {
            let size = drawn_size(id);
            if let Some(mut entry) = free_json(&names, id, *place) {
                entry["mode"] = json!(index);
                entry["tag"] = json!(tag);
                entry["size"] = sizes::size_json(size, saved_sizes.get(id));
                drawn.insert(id.clone());
                items.push((id.clone(), *place, size));
                bindings.push(entry);
            }
        }
        if let Some(mut pending) =
            pending_json(model, &graph, &next_row, &group.mode, &names, view, picked)
        {
            pending["mode"] = json!(index);
            pending["tag"] = json!(tag);
            bindings.push(pending);
        }
        // The mode's parent ("" for none): a control box of a child mode is the mode's own
        // (picture 03, "Combat's own"); a root mode's has no own words (L22).
        let parent = mode_parent(model, &group.mode).unwrap_or_default();
        let mut entry = json!({
            "mode": group.mode,
            "parent": parent,
        });
        if let (false, Some(place)) = (group.inherited.is_empty(), group.inherited_place) {
            entry["inherited"] = inherited_json(&names, &group.inherited);
            // The chip is an item (D-16-MOVE-ANY): its id, its place and its mode's tag. Laid
            // out once, it stays there as the boxes do (16 S99).
            let id = flow::chip_id(&group.mode);
            entry["inherited"]["id"] = json!(id);
            entry["inherited"]["place"] = place_json(place);
            entry["inherited"]["tag"] = json!(tag);
            if everything.is_none() && !saved.contains_key(&id) && !first.contains_key(&id) {
                fresh.push((id.clone(), place));
            }
            drawn.insert(id.clone());
            items.push((id, place, CHIP));
        }
        modes_json.push(entry);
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
            mode: member.mode,
            binding: member.binding.as_deref(),
            // Its drawn point (while paused one column right of its place, 16 S75).
            place: laid.places.get(id).copied(),
            placed: saved.contains_key(id),
            size: drawn_size(id),
            saved_size: saved_sizes.get(id),
            looped: looped.contains(id),
            lacks,
        }));
    }

    // Leaders (to-do 272): the connections between drawn boxes, then the loose leaders.
    let mut leaders = super::leaders::chart_leaders(
        &graph,
        doc,
        &drawn,
        loop_backs,
        matches!(view, View::Overview { .. }),
    );
    // The gate leaders (35 a) are leaders like any other; every leader gets its `elbow_x`.
    leaders.extend(gate_leaders::chart_gate_leaders(&graph, doc, &drawn));
    gate_leaders::put_elbows(&mut leaders, &bindings, &central.all());

    // FRAMES hook (pf9/frames, D-16-FRAMES): the canvas holds every frame too.
    let bounds = super::frames::grow_bounds(bounds_of(&laid, &items), &doc.frames);
    // ... and every spine and free end of a leader.
    let bounds = super::leaders::grow_bounds(bounds, &leaders);
    let mut json = json!({
        "layout": {
            "box": {"w": BOX.w, "h": BOX.h},
            // Options › Text Size (G10): each kind of map text's size, in chart units.
            "text": known.text.json(),
            "chip_below": CHIP_BELOW_ZOOM,
            "zoom": {"min": (ZOOM_MIN * 100.0).round() as i32, "max": (ZOOM_MAX * 100.0).round() as i32},
        },
        "bounds": {"x": bounds.0, "y": bounds.1, "w": bounds.2, "h": bounds.3},
        "modes": modes_json,
        "bindings": bindings,
        "central": central.all(),
        "boxes": boxes,
        "leaders": leaders,
        // FRAMES hook (pf9/frames): the labelled frames, drawn behind everything.
        "frames": super::frames::chart_frames(&doc.frames, &items),
        // GRID hook (D-16-NO-BANDS, 16 S339): the ruler guides, `{xs, ys}` world chart units.
        "guides": doc.guides,
        // Show Only a Mode (D-16-MODE-DIM): the chosen mode, "" for All Modes.
        "modeFocus": mode_focus,
    });
    let dim = dim::apply(&mut json, &graph, mode_focus);
    Chart {
        json,
        dim,
        laid,
        drawn,
        items,
        fresh,
        starts,
        heights,
        made_for: (known.run.mode.clone(), known.run.paused),
    }
}

/// The world rectangle (x, y, w, h) that holds the origin and every drawn item (each box as tall
/// as `heights` says, the gates drawn once included): the canvas grows to wherever its items are
/// (16 S104, D-16-WORLD-CANVAS, D-16-NO-BANDS).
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
    (left, top, right - left, bottom - top)
}

/// Starts as the chip names them: buttons first, then axes, hats and the rest, each by number
/// ("Button 2, Button 3, X Axis", 16 S74), not the order the chart drew them in. The type is read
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
/// inherited from Default", "they run Default's paths".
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
        "sub": format!("they run {parents}'s paths"),
    })
}

/// A control's shown parts: R5's device and control, the device's and control's names, and
/// "axis as button" when its Treat as is not its own kind (16 S85). With its binding, also its
/// lines, values and height at the chosen text sizes (G10).
fn control_json(
    names: &Names,
    input: &Input,
    binding: Option<(&Binding, (&TextSizes, Option<usize>))>,
) -> Value {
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
    // LG19: a control the person renamed is drawn by that name; its system name and its device
    // go on the smaller line under it.
    if names.own_label(input).is_some() {
        out["renamed"] = json!(true);
        out["system_label"] = json!(names.system_label(input));
    }
    if !names.nameable(input) {
        out["nameable"] = json!(false);
    }
    if let Some((binding, text)) = binding {
        let behavior = binding.behavior.trim();
        if !behavior.is_empty() && behavior != input.input_type.trim() {
            out["treat_as"] = json!(format!("{} as {behavior}", input.input_type.trim()));
        }
        // 3.11: its lines, values and height, binding.control.{lines, values, h} (S4).
        super::box_lines::put(
            &mut out,
            super::box_lines::control_lines_json(input, binding, text),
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
    (saved, saved_sizes): (&HashMap<String, Place>, &HashMap<String, SavedSize>),
    start: &StartRef,
) -> Value {
    let doc = model.document();
    let control = match names.start(&start.start) {
        Some((input, binding)) => {
            let wrap = (&known.text, known.wraps.get(&start.start).copied());
            control_json(names, input, Some((binding, wrap)))
        }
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
    // The drawn sizes (contract 2.5): the control box's, each gate's with the rows its lines got.
    let drawn = |id: &str| laid.sizes.get(id).copied().unwrap_or(BOX);
    let mut gate_sizes = Map::new();
    let mut gate_rows = Map::new();
    for (gate, key) in [(Gate::Mode, "mode"), (Gate::Claim, "claim")] {
        if gate == Gate::Claim && !has_claim {
            continue;
        }
        let id = flow::gate_id(&start.start, gate);
        gate_sizes.insert(
            key.into(),
            sizes::size_json(drawn(&id), saved_sizes.get(&id)),
        );
        gate_rows.insert(
            key.into(),
            json!(sizes::gate_rows(&known.wraps, &start.start, gate)),
        );
    }
    json!({
        "start": start.start,
        "n": start.n,
        "control": control,
        "place": place_json(place),
        "placed": saved.contains_key(&start.start),
        "size": sizes::size_json(drawn(&start.start), saved_sizes.get(&start.start)),
        "chip": names.name(&start.start),
        "gates": gates,
        "gate_places": Value::Object(gate_places),
        "gate_sizes": Value::Object(gate_sizes),
        "gate_rows": Value::Object(gate_rows),
    })
}

/// A picked control with no binding in the picked mode (16 S63): its box with an empty out
/// point, in that mode, on the next free row below the lowest item of the view of everything
/// (`next_row`: `Laid::next_row`, on the grid while Snap to Grid is on). `mode` is the mode whose
/// entries are being made.
fn pending_json(
    model: &ProfileModel,
    graph: &FlowGraph,
    next_row: &dyn Fn() -> Place,
    mode: &str,
    names: &Names,
    view: &View,
    picked: &str,
) -> Option<Value> {
    let View::Control { device, control } = view else {
        return None;
    };
    if control.is_empty() || mode != picked {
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
        "place": place_json(next_row()),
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
        "chip": names.name(id),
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
    mode: usize,
    binding: Option<&'a str>,
    place: Option<Place>,
    placed: bool,
    /// Its drawn size (contract 2.5) and the one the person gave it.
    size: Size,
    saved_size: Option<&'a SavedSize>,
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
        "mode": p.mode,
        "place": place_json(p.place.unwrap_or(Place { x: LEFT, y: 0 })),
        "placed": p.placed,
        "size": sizes::size_json(p.size, p.saved_size),
        // LG5 (47 a): the chip's one line, never cut.
        "chip": box_lines::chip_of(p.facts, p.action),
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
    } else if let Some(first) = unfinished_first(p.model, p.action) {
        // An unfinished box is saved as it is and does nothing in the Run (04 S11, 05 S99): its
        // first problem is the mark's text.
        entry["mark"] = json!({"kind": "error", "text": first});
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

/// The starts of one control in one mode, in order (16 S21).
pub fn control_starts(graph: &FlowGraph, device: &str, control: &str, mode: &str) -> Vec<StartRef> {
    starts_of_control(graph, device, control, mode)
        .into_iter()
        .cloned()
        .collect()
}

mod dim;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_loop;
#[cfg(test)]
mod tests_modes;
#[cfg(test)]
mod tests_unfinished;
#[cfg(test)]
mod tests_unknown;
