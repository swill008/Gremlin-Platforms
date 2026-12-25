// SPDX-License-Identifier: GPL-3.0-only

//! What the control pages say about a binding (with the row summary of the Sensitivity shape,
//! 05 S14, S43, S121, S142, S155-S160): an action's type label and destination, the leaves of a
//! binding (walking through the boxes that only route, up to the action that ends each way),
//! one row per binding of an input, the bindings' Notes, whether a binding is one plain map, the
//! Type box's names, the Sensitivity window's pieces recognised on an axis binding, the rows'
//! small paths ([`row_paths`], 16 S116-S122) and the gates of a path ([`gates`], 16 S70-S75).
//!
//! A binding is a start (`<binding id>`, the control's box) and the boxes its connections
//! reach (16 S1, S2); every walk goes through [`FlowGraph`], the one walker, with its
//! seen-set (06 S200). What a kind does comes from the registry ([`action_registry`]).
//!
//! Over the open profile's document (`profile_xml::Profile`, held by the app's profile
//! owner) and what the program knows (`usages::UsageFacts`); the destinations are
//! `usages::actions::summarize`'s (the Bindings text Search shows). The edit lock
//! (`editing_locked`, `run_scope.running()`) is the run state's: the profile owner's env
//! answers it.

mod central;
mod gates;
mod path;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_central;
#[cfg(test)]
mod tests_paths;

use std::collections::{HashMap, HashSet};

use crate::action_registry::{self, Heading, Points};
use crate::event::InputType;
use crate::flow::{FlowGraph, OUT};
use crate::modules::{guid_key, UUID_OSC};
use crate::profile_model::normalize_uuid;
use crate::profile_xml::{Binding, Element, Input, Profile};
use crate::references::{input_to_ui_string, IdKey};
use crate::usages::actions::{label_of, prop, prop_bool, prop_int, prop_type, tag_of};
use crate::usages::UsageFacts;

pub use crate::usages::actions::{CHIP_JOINER, LINE_JOINER};
pub use central::{central_words, holding_gate, CentralTop, CentralWords};
pub use gates::{gates, gates_in, GateText, Gates};
pub use path::{row_paths, PathBranch, PathTag, RowPaths, SmallPath};

/// One action of an input: (tag, type label, destination).
pub type Leaf = (String, String, String);

/// One row per binding: (binding index, type label, destination).
pub type SequenceRow = (usize, String, String);

/// A stick's own name for one of its inputs (`DeviceDatabase().get_mapping_by_uuid(guid)
/// .input_name((type, id))`), None when the device has no names (the condition's
/// `device_lookup` is None).
pub type InputName<'a> = &'a dyn Fn(&str, InputType, i64) -> Option<String>;

/// The Type box, in order: (filter key, the action tag it picks).
const TYPE_FILTERS: [(&str, &str); 8] = [
    ("all", ""),
    ("vjoy", "map-to-vjoy"),
    ("keyboard", "map-to-keyboard"),
    ("mouse", "map-to-mouse"),
    ("xbox", "map-to-xbox"),
    ("macro", "macro"),
    ("mode", "change-mode"),
    ("other", ""),
];

/// The kind of a box that only holds a text: it does nothing, so it is no leaf.
const NOTE_BOX: &str = "description";

/// `type_filter_names()`: the Type box's entries, in order.
pub fn type_filter_names() -> Vec<String> {
    TYPE_FILTERS
        .iter()
        .map(|(key, tag)| match *key {
            "all" => "All types".to_owned(),
            "other" => "Other".to_owned(),
            _ => action_registry::shown_name(tag),
        })
        .collect()
}

/// `summarize_action(action)`: (type label, destination) of a leaf action.
pub fn summarize_action(facts: &dyn UsageFacts, action: &Element) -> (String, String) {
    crate::usages::actions::summarize(facts, action)
}

/// Where a leaf action sends, its parts joined by `joiner`: [`CHIP_JOINER`] for the row chips
/// (what [`summarize_action`] gives), [`LINE_JOINER`] for the Binding Flow Editor's status line
/// (16 S112). The one naming of an output, whichever joiner.
pub fn action_destination(facts: &dyn UsageFacts, action: &Element, joiner: &str) -> String {
    crate::usages::actions::destination(facts, action, joiner)
}

/// A profile read for its bindings: its graph and its boxes by id, made once, so a page of
/// rows or a whole configuration is read in one pass.
pub struct SummaryView<'a> {
    profile: &'a Profile,
    graph: FlowGraph,
    /// Every box by its id as written and as [`normalize_uuid`] spells it.
    boxes: HashMap<String, &'a Element>,
}

impl<'a> SummaryView<'a> {
    pub fn of(profile: &'a Profile) -> Self {
        #[cfg(any(test, feature = "count-graph-builds"))]
        crate::flow::build_count::view_built();
        let mut boxes: HashMap<String, &'a Element> = HashMap::new();
        for element in &profile.library {
            let Some(id) = element.attribute("id") else {
                continue;
            };
            boxes.entry(id.to_owned()).or_insert(element);
            boxes.entry(normalize_uuid(id)).or_insert(element);
        }
        Self {
            profile,
            graph: FlowGraph::of(profile),
            boxes,
        }
    }

    pub fn profile(&self) -> &'a Profile {
        self.profile
    }

    pub fn graph(&self) -> &FlowGraph {
        &self.graph
    }

    /// The box with this id (any spelling).
    pub fn box_of(&self, id: &str) -> Option<&'a Element> {
        self.boxes
            .get(id)
            .or_else(|| self.boxes.get(&normalize_uuid(id)))
            .copied()
    }

    /// The boxes the connections leaving `point` of `from` lead to, lowest number first.
    fn out_boxes(&self, from: &str, point: &str) -> Vec<&'a Element> {
        let out = self.graph.out(from, point);
        out.iter().filter_map(|c| self.box_of(&c.to)).collect()
    }

    /// The boxes a start's connections lead to, in their order.
    fn start_boxes(&self, start: &Binding) -> Vec<&'a Element> {
        self.out_boxes(&start.id, OUT)
    }

    /// The leaves reached from these starts or boxes (a box in `from` counts), each once, in
    /// the order a press first reaches them (16 S19), up to the action that ends each way. A
    /// box that only routes (a timing or logic box with points, the Wait box included) and a
    /// note box are walked through; a box whose one **out** point passes its result on (a value
    /// changer, 16 S17, or Merge Axis, 16 S18) is a leaf and the walk goes on through that
    /// point; any other box is a leaf that ends the walk (an output, or a box whose named points
    /// hold what was inside it before: Split Axis, Hat Buttons, Axis Delta). Not Search's leaves
    /// (`usages::collect_leaves`, which walks past every box and leaves out its own list of
    /// routing kinds): the binding rows and the Library's Bindings tab stop at the action.
    pub fn leaf_boxes_up_to_actions(&self, from: &[&str]) -> Vec<&'a Element> {
        let mut seen: HashSet<String> = HashSet::new();
        let mut found = Vec::new();
        let mut stack: Vec<String> = from.iter().rev().map(|id| (*id).to_owned()).collect();
        while let Some(id) = stack.pop() {
            if !seen.insert(id.clone()) {
                continue;
            }
            let walk_on = match (self.graph.kind(&id), self.box_of(&id)) {
                (Some(kind), Some(element)) => {
                    let (leaf, on) = leaf_rule(kind);
                    if leaf {
                        found.push(element);
                    }
                    on
                }
                // A start (or an id no box has: its connections lead nowhere).
                _ => true,
            };
            if walk_on {
                for connection in self.graph.outs(&id).into_iter().rev() {
                    if !seen.contains(&connection.to) {
                        stack.push(connection.to.clone());
                    }
                }
            }
        }
        found
    }

    /// (tag, type label, destination) of the leaves reached from `from`, up to the action
    /// that ends each way ([`leaf_boxes_up_to_actions`](Self::leaf_boxes_up_to_actions)).
    pub fn leaves_up_to_actions(&self, facts: &dyn UsageFacts, from: &[&str]) -> Vec<Leaf> {
        self.leaf_boxes_up_to_actions(from)
            .into_iter()
            .map(|leaf| {
                let (label, dest) = summarize_action(facts, leaf);
                (tag_of(leaf).to_owned(), label, dest)
            })
            .collect()
    }

    /// One row per binding (index, type label, destination). The Sensitivity window's pieces
    /// give the row's detail, then where the binding's other actions go (05 S160).
    pub fn sequences_for_item(
        &self,
        facts: &dyn UsageFacts,
        item: &Input,
        input_name: InputName<'_>,
    ) -> Vec<SequenceRow> {
        let mut out: Vec<SequenceRow> = Vec::new();
        for (index, start) in item.bindings.iter().enumerate() {
            let leaves = self.leaves_up_to_actions(facts, &[start.id.as_str()]);
            match leaves.as_slice() {
                [(_, label, dest)] => out.push((index, label.clone(), dest.clone())),
                [] => {
                    let first = self.start_boxes(start).first().map(|k| label_of(k));
                    let label = first
                        .filter(|l| !l.is_empty())
                        .unwrap_or_else(|| "No actions".to_owned());
                    out.push((index, label, "No actions".to_owned()));
                    continue;
                }
                many => {
                    let dest: Vec<&str> = many
                        .iter()
                        .map(|(_, _, d)| d.as_str())
                        .filter(|d| !d.is_empty())
                        .collect();
                    out.push((index, format!("{} actions", many.len()), dest.join(", ")));
                }
            }
            let Some(found) = self.recognise(facts, start, input_name) else {
                continue;
            };
            let shaped = summary_of(&found);
            let dests: Vec<String> = self
                .leaves_up_to_actions(facts, &found.after_ids())
                .into_iter()
                .map(|(_, _, d)| d)
                .filter(|d| !d.is_empty())
                .collect();
            let detail = if dests.is_empty() {
                shaped
            } else {
                format!("{shaped} \u{b7} {}", dests.join(", "))
            };
            if let Some(last) = out.last_mut() {
                last.2 = detail;
            }
        }
        out
    }

    /// Every action of every binding of an input, in the words of `sequences_for_item`; a
    /// binding with nothing that acts is one row.
    pub fn item_does(
        &self,
        facts: &dyn UsageFacts,
        item: &Input,
        input_name: InputName<'_>,
    ) -> Vec<Does> {
        let mut out: Vec<Does> = Vec::new();
        for start in &item.bindings {
            let (leaves, mut shape) = match self.recognise(facts, start, input_name) {
                Some(found) => (
                    self.leaf_boxes_up_to_actions(&found.after_ids()),
                    summary_of(&found),
                ),
                None => (
                    self.leaf_boxes_up_to_actions(&[start.id.as_str()]),
                    String::new(),
                ),
            };
            if leaves.is_empty() {
                let action = if shape.is_empty() {
                    "No actions".to_owned()
                } else {
                    shape
                };
                out.push(Does {
                    action,
                    ..Does::default()
                });
                continue;
            }
            for leaf in leaves {
                let (action, output) = summarize_action(facts, leaf);
                out.push(Does {
                    output: if output == action {
                        String::new()
                    } else {
                        output
                    },
                    action,
                    shape: std::mem::take(&mut shape),
                    unlinked: crate::usages::actions::unlinked(leaf).is_some(),
                });
            }
        }
        out
    }

    /// `recognise(binding)`: the window's pieces on an axis binding (05 S157): its first
    /// connection goes to an Axis Sensitivity or a Response Curve, or to a Condition with one
    /// stick-button or key test whose true and false points each have one connection to an
    /// Axis Sensitivity or a Response Curve. None when the binding starts with neither.
    pub fn recognise(
        &self,
        facts: &dyn UsageFacts,
        start: &Binding,
        input_name: InputName<'_>,
    ) -> Option<Shape<'a>> {
        let starts = self.start_boxes(start);
        let (&first, beside) = starts.split_first()?;
        let beside = beside.to_vec();
        if let Some(normal_kind) = kind(first) {
            return Some(Shape {
                normal: first,
                precision: None,
                normal_kind,
                precision_kind: None,
                condition: None,
                condition_input: None,
                others: self.out_boxes(box_id(first), OUT),
                beside,
            });
        }
        if tag_of(first) != "condition" {
            return None;
        }
        let conditions = kept_conditions(first);
        let [condition] = conditions.as_slice() else {
            return None;
        };
        let tested = button_test(facts, condition, input_name);
        let precision = self.single_curve(first, "true");
        let normal = self.single_curve(first, "false");
        let (Some(tested), Some(precision), Some(normal)) = (tested, precision, normal) else {
            return None;
        };
        // The outputs both curves send to, each once (they run once, 05 S80a).
        let mut others = self.out_boxes(box_id(normal), OUT);
        for output in self.out_boxes(box_id(precision), OUT) {
            if !others.iter().any(|o| std::ptr::eq(*o, output)) {
                others.push(output);
            }
        }
        Some(Shape {
            normal,
            precision: Some(precision),
            normal_kind: kind(normal)?,
            precision_kind: kind(precision),
            condition: Some(first),
            condition_input: Some(tested),
            others,
            beside,
        })
    }

    /// `_single_curve`: the one Axis Sensitivity or Response Curve a Condition's `point` has
    /// one connection to.
    fn single_curve(&self, condition: &Element, point: &str) -> Option<&'a Element> {
        let found = self.out_boxes(box_id(condition), point);
        let [action] = found.as_slice() else {
            return None;
        };
        kind(action).map(|_| *action)
    }
}

/// (it is a leaf, the walk goes on past it) for a box of this kind: a box with one **out**
/// point passes its result on along it (16 S17, S18), so the walk goes on through it.
fn leaf_rule(kind: &str) -> (bool, bool) {
    if kind == NOTE_BOX {
        return (false, true);
    }
    let Some(declared) = action_registry::get(kind) else {
        // A kind this program doesn't know carries nothing on (16 S5).
        return (true, false);
    };
    let routes =
        declared.heading == Heading::LogicAndTiming && !matches!(declared.points, Points::None);
    if routes {
        (false, true)
    } else {
        (true, matches!(declared.points, Points::Out))
    }
}

fn box_id(element: &Element) -> &str {
    element.attribute("id").unwrap_or_default()
}

/// The box a connection names (a loaded profile has one spelling of every id: the other
/// spellings are looked for after it).
fn find_action<'a>(profile: &'a Profile, id: &str) -> Option<&'a Element> {
    profile.action(id).or_else(|| {
        let wanted = normalize_uuid(id);
        profile.library.iter().find(|a| {
            a.attribute("id")
                .is_some_and(|i| normalize_uuid(i) == wanted)
        })
    })
}

/// The binding pages' leaves (the Python pages called it `collect_leaves(id)`): (tag, type
/// label, destination) of the leaves reached from a start or a box (the box counts), walking
/// through the boxes that route, up to the action that ends each way
/// ([`SummaryView::leaf_boxes_up_to_actions`]). Not Search's `usages::collect_leaves`, which
/// walks past every box.
pub fn leaves_up_to_actions(facts: &dyn UsageFacts, profile: &Profile, from: &str) -> Vec<Leaf> {
    SummaryView::of(profile).leaves_up_to_actions(facts, &[from])
}

/// `sequences_for_item(item)`: one row per binding (index, type label, destination).
pub fn sequences_for_item(
    facts: &dyn UsageFacts,
    profile: &Profile,
    item: &Input,
    input_name: InputName<'_>,
) -> Vec<SequenceRow> {
    SummaryView::of(profile).sequences_for_item(facts, item, input_name)
}

/// One action of an input, as the Device Library's Bindings tab lists it (10 S79).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Does {
    pub action: String,
    /// Where it goes; "" when that says no more than `action`.
    pub output: String,
    /// The binding's sensitivity (`shape_summary`), on its first action.
    pub shape: String,
    /// A program or profile that waits to be linked.
    pub unlinked: bool,
}

/// Every action of every binding of an input ([`SummaryView::item_does`]).
pub fn item_does(
    facts: &dyn UsageFacts,
    profile: &Profile,
    item: &Input,
    input_name: InputName<'_>,
) -> Vec<Does> {
    SummaryView::of(profile).item_does(facts, item, input_name)
}

/// `binding_note(binding)`: the binding's Note, "" when none was given.
pub fn binding_note(binding: Option<&Binding>) -> String {
    binding.map_or_else(String::new, |b| crate::pytext::strip(&b.note).to_owned())
}

/// `item_note(item, indices)`: the Notes of an input's bindings (only those in `indices`,
/// when given), each once, ", "-joined.
pub fn item_note(_profile: &Profile, item: &Input, indices: Option<&[usize]>) -> String {
    let mut notes: Vec<String> = Vec::new();
    for (index, start) in item.bindings.iter().enumerate() {
        if indices.is_some_and(|wanted| !wanted.contains(&index)) {
            continue;
        }
        let note = binding_note(Some(start));
        if !note.is_empty() && !notes.contains(&note) {
            notes.push(note);
        }
    }
    notes.join(", ")
}

/// `sequence_is_simple(item, index)`: the binding is empty or one plain map (vJoy,
/// keyboard, mouse) with nothing after it; an index out of range is simple.
pub fn sequence_is_simple(profile: &Profile, item: &Input, index: i64) -> bool {
    let Some(start) = usize::try_from(index)
        .ok()
        .and_then(|i| item.bindings.get(i))
    else {
        return true;
    };
    match start.connections.as_slice() {
        [] => true,
        [only] => find_action(profile, &only.to).is_some_and(|kid| {
            matches!(
                tag_of(kid),
                "map-to-vjoy" | "map-to-keyboard" | "map-to-mouse"
            ) && crate::flow::connections_of(kid).is_empty()
        }),
        _ => false,
    }
}

/// The Device Bindings page's `sequence_leaves`: the leaves of one binding; `None` where
/// there is no binding at `index`.
pub fn binding_leaves(
    facts: &dyn UsageFacts,
    profile: &Profile,
    item: &Input,
    index: usize,
) -> Option<Vec<Leaf>> {
    let start = item.bindings.get(index)?;
    Some(SummaryView::of(profile).leaves_up_to_actions(facts, &[start.id.as_str()]))
}

/// `item_leaves(item)`: every action of every binding of an input. A page that asks it for
/// many inputs makes one [`SummaryView`] and asks [`SummaryView::item_leaves`] for each.
pub fn item_leaves(facts: &dyn UsageFacts, profile: &Profile, item: &Input) -> Vec<Leaf> {
    SummaryView::of(profile).item_leaves(facts, item)
}

impl SummaryView<'_> {
    /// [`item_leaves`] over this view's graph.
    pub fn item_leaves(&self, facts: &dyn UsageFacts, item: &Input) -> Vec<Leaf> {
        item.bindings
            .iter()
            .flat_map(|start| self.leaves_up_to_actions(facts, &[start.id.as_str()]))
            .collect()
    }
}

/// `binding_targets(leaves)`: one target text per action; an action with no target has
/// no box (it still counts in the row's number).
pub fn binding_targets(leaves: &[Leaf]) -> Vec<String> {
    leaves
        .iter()
        .filter(|l| !l.2.is_empty())
        .map(|l| l.2.clone())
        .collect()
}

/// `action_types(leaves)`: each action name of the leaves once, in order.
pub fn action_types(leaves: &[Leaf]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for leaf in leaves {
        if !names.contains(&leaf.1) {
            names.push(leaf.1.clone());
        }
    }
    names
}

// ---- the Sensitivity window's pieces (the Sensitivity shape) ------------------------------

/// "basic" (Axis Sensitivity) or "advanced" (Response Curve) for an action that fills a
/// curve slot.
fn kind(action: &Element) -> Option<&'static str> {
    match tag_of(action) {
        "axis-sensitivity" => Some("basic"),
        "response-curve" => Some("advanced"),
        _ => None,
    }
}

/// The tested input of a Precision condition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tested {
    /// "button" or "key".
    pub kind: &'static str,
    pub name: String,
    /// "pressed" or "switched".
    pub test: String,
}

/// What `recognise` finds on an axis binding.
#[derive(Debug, Clone)]
pub struct Shape<'a> {
    pub normal: &'a Element,
    pub precision: Option<&'a Element>,
    pub normal_kind: &'static str,
    pub precision_kind: Option<&'static str>,
    pub condition: Option<&'a Element>,
    pub condition_input: Option<Tested>,
    /// The axis's outputs: the boxes the curves' out points connect to, in order (05 S156).
    pub others: Vec<&'a Element>,
    /// The boxes of the binding's later connections: they get the value as it came (16 S17).
    pub beside: Vec<&'a Element>,
}

impl Shape<'_> {
    /// The ids of the outputs and of the boxes beside them: the binding's other actions.
    fn after_ids(&self) -> Vec<&str> {
        self.others
            .iter()
            .chain(&self.beside)
            .map(|e| box_id(e))
            .collect()
    }
}

/// The conditions a Condition keeps (an unknown condition type is not kept; the mode test
/// is no input test).
fn kept_conditions(action: &Element) -> Vec<&Element> {
    action
        .elements()
        .filter(|e| e.tag == "condition")
        .filter(|e| {
            matches!(
                prop(e, "condition-type").as_deref(),
                Some("current_input" | "joystick" | "keyboard" | "vjoy" | "logical_device")
            )
        })
        .collect()
}

/// `_button_test(condition)`: the tested stick button or key of a condition that tests
/// exactly one of them for Pressed / Switched on (S157), else None.
fn button_test(
    facts: &dyn UsageFacts,
    condition: &Element,
    input_name: InputName<'_>,
) -> Option<Tested> {
    let comparator = condition.child("comparator")?;
    if prop(comparator, "comparator-type").as_deref() != Some("pressed") {
        return None;
    }
    let states: Vec<&Element> = condition.elements().filter(|e| e.tag == "input").collect();
    let [state] = states.as_slice() else {
        return None;
    };
    if !prop_bool(comparator, "is-pressed") {
        return None;
    }
    // `PressedComparator.from_xml`: a test it doesn't know (or none) reads as Pressed.
    let test = prop(comparator, "test")
        .filter(|t| t == "switched")
        .unwrap_or_else(|| "pressed".to_owned());
    match prop(condition, "condition-type").as_deref() {
        Some("joystick") => {
            let input_type = prop_type(state, "input-type")?;
            if input_type != InputType::JoystickButton {
                return None;
            }
            let guid = prop(state, "device-guid")?;
            if guid_key(&guid) == guid_key(UUID_OSC) {
                return None;
            }
            let id = prop_int(state, "input-id")?;
            let name = input_name(&guid, input_type, id)
                .or_else(|| input_to_ui_string(facts, input_type, &IdKey::Num(id)))
                .unwrap_or_default();
            Some(Tested {
                kind: "button",
                name,
                test,
            })
        }
        Some("keyboard") => {
            let scan = prop_int(state, "scan-code")?;
            let name = facts.key_name(u32::try_from(scan).ok()?, prop_bool(state, "is-extended"));
            if name.is_empty() {
                return None;
            }
            Some(Tested {
                kind: "key",
                name,
                test,
            })
        }
        _ => None,
    }
}

/// `recognise(binding)` over the whole profile ([`SummaryView::recognise`]).
pub fn recognise<'a>(
    facts: &dyn UsageFacts,
    profile: &'a Profile,
    start: &'a Binding,
    input_name: InputName<'_>,
) -> Option<Shape<'a>> {
    SummaryView::of(profile).recognise(facts, start, input_name)
}

/// `summary(binding)`: "Sensitivity", "Sensitivity · Precision: <button> (hold)" or
/// "... (toggle)", each slot followed by " (Advanced)" when it holds a Response Curve; ""
/// for any other binding.
pub fn shape_summary(
    facts: &dyn UsageFacts,
    profile: &Profile,
    start: &Binding,
    input_name: InputName<'_>,
) -> String {
    recognise(facts, profile, start, input_name).map_or_else(String::new, |s| summary_of(&s))
}

fn summary_of(found: &Shape<'_>) -> String {
    let mark = |kind: Option<&str>| {
        if kind == Some("advanced") {
            " (Advanced)"
        } else {
            ""
        }
    };
    let normal = format!("Sensitivity{}", mark(Some(found.normal_kind)));
    let (Some(_), Some(tested)) = (found.precision, &found.condition_input) else {
        return normal;
    };
    let works = if tested.test == "switched" {
        "toggle"
    } else {
        "hold"
    };
    format!(
        "{normal} \u{b7} Precision{}: {} ({works})",
        mark(found.precision_kind),
        tested.name
    )
}
