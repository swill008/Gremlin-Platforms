// SPDX-License-Identifier: GPL-3.0-only

//! The action registry: one list of the action kinds and the facts about each (16 S47-S50). The declaration type lives
//! here (the actions crate depends on core, never the reverse); each kind's own file in `actions/` declares its kind
//! and `actions::registry::install` hands the table over once, at the program's start.
//!
//! Every place that names a kind (the palette, the rows' small paths, Search, Health, the checker's hints, a refused
//! connection) asks this module; no other file keeps a list of kinds.

use std::cell::RefCell;
use std::sync::OnceLock;

use crate::event::InputType;
use crate::profile_xml::Element;

#[cfg(test)]
mod tests;

/// The palette heading a kind sits under.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Heading {
    MapTo,
    AxisAndHat,
    LogicAndTiming,
    Other,
}

impl Heading {
    /// The shown words of the heading.
    pub fn title(self) -> &'static str {
        match self {
            Heading::MapTo => "Map to",
            Heading::AxisAndHat => "Axis and Hat",
            Heading::LogicAndTiming => "Logic and Timing",
            Heading::Other => "Other",
        }
    }
}

/// The points a box of a kind has to connect from.
// No `PartialEq`: a fn pointer is not compared; tests compare `point_names`.
#[derive(Clone, Copy, Debug)]
pub enum Points {
    /// Nothing leaves the box.
    None,
    /// One point, "out".
    Out,
    /// Named points, in drawing order.
    Named(&'static [&'static str]),
    /// A number of points set by the box's own settings, declared in the kind's own file: `set` is the name the API
    /// and QML see ("steps" for the Chain, "directions" for Hat as Buttons); `names` reads the box's settings.
    FromSettings {
        set: &'static str,
        names: fn(&Element) -> Vec<String>,
    },
}

/// One value a box shows as text and edits in place (16 S67, S324; the user's answer 1, 2026-12-24). Declared in the
/// kind's own file, beside its other facts, so no list of kinds is kept anywhere else (chart.rs:234-235's gap).
#[derive(Clone, Copy, Debug)]
pub struct BoxValue {
    /// Its id in chart_json and the control API: "target", "address", "max", "output".
    pub key: &'static str,
    /// The field's words in the kind's form ("Max", "Address"): the status bar, the step name, the window.
    pub label: &'static str,
    /// The box's text line it sits on, 1 to 3, in this order on the line.
    pub line: u8,
    pub editor: ValueEditor,
    /// A shared item's value: a change changes every box that uses the item (answer 2, S325).
    pub shared: Option<SharedItem>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ValueEditor {
    /// A list of the form's own choices (C-5b, C-7).
    List,
    /// A number field: arrow keys change it by `step` (C-6), Page Up and Page Down by 10 steps; kept inside
    /// `min..=max`; shown with `decimals` after the point, `scale` times the stored value, then `unit`
    /// (Tempo stores seconds and shows "250 ms": scale 1000, unit " ms"). All the form's own numbers.
    Number {
        step: f64,
        min: f64,
        max: f64,
        decimals: u8,
        scale: f64,
        unit: &'static str,
    },
    /// A one-line text field (C-2).
    Text,
    /// Shown as a summary only; a click opens the settings window (E3).
    Card,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SharedItem {
    OscTarget,
    LogicalInput,
    Mode,
}

/// What one kind of action is, declared in the kind's own file.
#[derive(Clone, Debug)]
pub struct ActionDeclaration {
    pub tag: &'static str,
    /// The one shown name.
    pub name: &'static str,
    /// The kind's word on a zoomed-out chip ("Map" for Map to vJoy; 16 S102, 51 a, 52 a); "" shows the full name.
    pub short_name: &'static str,
    pub heading: Heading,
    /// The accepted inputs.
    pub inputs: &'static [InputType],
    pub points: Points,
    /// What every point passes when it is not the box's own input type.
    pub point_type: Option<InputType>,
    /// Its out point passes the changed value (16 S17).
    pub changes_value: bool,
    /// A press runs it while the profile is paused (16 S40, S49).
    pub runs_while_paused: bool,
    /// Its run object keeps something from one event to the next that a second control feeding it would mix: the
    /// converter's split rule (16 S307-S309).
    pub keeps_memory: bool,
    /// Its run object sends a state (`feedback_state`): test mode's screens and OSC Feedback's action sources.
    pub has_feedback_state: bool,
    pub is_timing_box: bool,
    /// One line for the Library's Plain actions (16 S49).
    pub what_it_does: &'static str,
    /// Its settings form, `action_plugins/<dir>/<Name>Action.qml`.
    pub form: &'static str,
    /// Its glyph.
    pub icon: &'static str,
    /// The modes its settings name (a Change Mode target, a Condition's **current mode is …** test), read from a
    /// box's element; None: its settings name no mode. The Undo list reads it through [`modes_named`] (16 S91,
    /// 04 S46). Not part of [`to_json`](Self::to_json).
    pub modes: Option<fn(&Element) -> Vec<String>>,
    /// The values its box shows as text and edits in place, in the order they sit on the box's lines (16 S324). Every
    /// kind declares at least one. Not part of [`to_json`](Self::to_json), so `actions.types` and the golden table
    /// stay as they are.
    pub box_values: &'static [BoxValue],
}

impl ActionDeclaration {
    /// The JSON form shared by `actions.types`, `kinds_json` and the golden table: `inputs` are `InputType::name()`
    /// words; `points` is `[]` for None, `["out"]` for Out, the names for Named, and `{"set": ...}` for FromSettings
    /// (13 S71); `point_type` is a word or null.
    pub fn to_json(&self) -> serde_json::Value {
        let points = match self.points {
            Points::None => serde_json::json!([]),
            Points::Out => serde_json::json!(["out"]),
            Points::Named(names) => serde_json::json!(names),
            Points::FromSettings { set, .. } => serde_json::json!({ "set": set }),
        };
        serde_json::json!({
            "tag": self.tag,
            "name": self.name,
            "heading": self.heading,
            "inputs": self.inputs.iter().map(|i| i.name()).collect::<Vec<_>>(),
            "points": points,
            "point_type": self.point_type.map(InputType::name),
            "changes_value": self.changes_value,
            "runs_while_paused": self.runs_while_paused,
            "keeps_memory": self.keeps_memory,
            "has_feedback_state": self.has_feedback_state,
            "is_timing_box": self.is_timing_box,
            "what_it_does": self.what_it_does,
            "form": self.form,
            "icon": self.icon,
        })
    }
}

/// The Wait kind's tag: the engine and the loop rule (16 S24) name it.
pub const WAIT: &str = "wait";

/// Today's Add Action Menu default order starts with these kinds.
pub const OFFERED_FIRST: [&str; 3] = ["map-to-vjoy", "macro", "response-curve"];

/// Map to vJoy is offered only when a vJoy output is set up.
const NEEDS_VJOY_OUTPUT: &str = "map-to-vjoy";

static INSTALLED: OnceLock<Vec<ActionDeclaration>> = OnceLock::new();

thread_local! {
    /// The stand-in table of [`with_declarations`], for this thread only.
    static STAND_IN: RefCell<Option<&'static [ActionDeclaration]>> = const { RefCell::new(None) };
}

/// Installs the table, from `actions::registry::install` (the start's first step). The first table stays; a later
/// call is ignored (many tests install it).
pub fn install(declarations: Vec<ActionDeclaration>) {
    let mut sorted = declarations;
    sorted.sort_by_key(|d| d.tag);
    let _ = INSTALLED.set(sorted);
}

/// The table in use: the thread's stand-in, else the installed table, else (core's own unit tests) the golden table.
fn table() -> &'static [ActionDeclaration] {
    if let Some(stand_in) = STAND_IN.with(|s| *s.borrow()) {
        return stand_in;
    }
    if let Some(installed) = INSTALLED.get() {
        return installed;
    }
    #[cfg(test)]
    {
        tests::golden()
    }
    #[cfg(not(test))]
    {
        &[]
    }
}

/// The declaration of a kind. An undeclared tag (the test builders' `test-holder`, `test-probe`, `rec`, `vjoy`,
/// `condition-axis`, `echo`, an unknown kind) is None.
pub fn get(tag: &str) -> Option<&'static ActionDeclaration> {
    table().iter().find(|d| d.tag == tag)
}

/// The modes a box's settings name, by its kind's [`ActionDeclaration::modes`]; an undeclared kind, or one that
/// declares none, names none.
pub fn modes_named(action: &Element) -> Vec<String> {
    action
        .attribute("type")
        .and_then(get)
        .and_then(|d| d.modes)
        .map(|modes| modes(action))
        .unwrap_or_default()
}

/// Every declaration, sorted by tag.
pub fn all() -> &'static [ActionDeclaration] {
    table()
}

/// The kind's shown name, else the tag itself.
pub fn shown_name(tag: &str) -> String {
    get(tag).map_or_else(|| tag.to_owned(), |d| d.name.to_owned())
}

/// The kind's word on a chip: its own short name, else its full shown name (a plugin kind that declares none).
pub fn chip_name(tag: &str) -> String {
    get(tag)
        .filter(|d| !d.short_name.is_empty())
        .map_or_else(|| shown_name(tag), |d| d.short_name.to_owned())
}

/// Whether a kind accepts the input. An undeclared tag accepts every input.
pub fn accepts(tag: &str, input: InputType) -> bool {
    get(tag).is_none_or(|d| d.inputs.contains(&input))
}

/// The names of a box's points, in drawing order. `settings` is the box's element: FromSettings reads its settings;
/// an undeclared tag has the distinct `point`s of its `<connect>`s, in file order (a `<connect>` with no `point`
/// leaves from "out").
pub fn point_names(tag: &str, settings: &Element) -> Vec<String> {
    match get(tag).map(|d| d.points) {
        Some(Points::None) => Vec::new(),
        Some(Points::Out) => vec!["out".to_owned()],
        Some(Points::Named(names)) => names.iter().map(|n| (*n).to_owned()).collect(),
        Some(Points::FromSettings { names, .. }) => names(settings),
        None => {
            let mut found: Vec<String> = Vec::new();
            for connect in settings.elements().filter(|e| e.tag == "connect") {
                let point = connect.attribute("point").unwrap_or("out");
                if !found.iter().any(|p| p == point) {
                    found.push(point.to_owned());
                }
            }
            found
        }
    }
}

/// The tags in the order a new install offers them: [`OFFERED_FIRST`], then the rest by shown name.
pub fn offered_order() -> Vec<&'static str> {
    let table = table();
    let mut rest: Vec<&ActionDeclaration> = table
        .iter()
        .filter(|d| !OFFERED_FIRST.contains(&d.tag))
        .collect();
    rest.sort_by_key(|d| d.name);
    OFFERED_FIRST
        .iter()
        .copied()
        .filter(|tag| table.iter().any(|d| d.tag == *tag))
        .chain(rest.into_iter().map(|d| d.tag))
        .collect()
}

/// The kinds that accept `input`, in today's `plugin_table::actions_for` order (by tag); Map to vJoy only when a
/// vJoy output is set up. The Add Action Menu sorts this list, stably, by the person's own order, so a kind that
/// order doesn't hold (Wait, on every existing install) stays where this puts it. [`offered_order`] is only what
/// a new install's own order starts as.
pub fn offered_for(input: InputType, vjoy_output: bool) -> Vec<&'static ActionDeclaration> {
    table()
        .iter()
        .filter(|d| d.inputs.contains(&input) && (vjoy_output || d.tag != NEEDS_VJOY_OUTPUT))
        .collect()
}

/// Runs `f` with `declarations` as this thread's table (tests). The table is kept for the rest of the run.
pub fn with_declarations<R>(declarations: Vec<ActionDeclaration>, f: impl FnOnce() -> R) -> R {
    let mut sorted = declarations;
    sorted.sort_by_key(|d| d.tag);
    let leaked: &'static [ActionDeclaration] = Box::leak(sorted.into_boxed_slice());
    let before = STAND_IN.with(|s| s.replace(Some(leaked)));
    // Puts the earlier table back even when `f` panics.
    struct Restore(Option<&'static [ActionDeclaration]>);
    impl Drop for Restore {
        fn drop(&mut self) {
            STAND_IN.with(|s| *s.borrow_mut() = self.0);
        }
    }
    let _restore = Restore(before);
    f()
}
