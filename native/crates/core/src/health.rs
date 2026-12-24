// SPDX-License-Identifier: GPL-3.0-only

//! Health, UI-free: the four checks
//! over the rows of a profile, and the Health count the control API's `state` reports.
//!
//! The old program read the search index's rows (built
//! from what each action declares in `references()`). Here
//! [`rows_of`] builds the same rows from the profile document ([`profile_xml::Profile`]);
//! what each action type declares comes from the shared owners ([`crate::usages`],
//! [`crate::references`]: every action type, Map to Keyboard and Map to Mouse included).
//! What the program knows now (devices plugged in, vJoy devices and their claims, Xbox
//! pads, OSC targets, files, the Logical Device) is behind [`Facts`], so the owner of the
//! live state supplies it and tests fake it.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;

use crate::event::{InputType, UUID_KEYBOARD};
use crate::flow::FlowGraph;
use crate::modules::{guid_key, Claim, Kind};
use crate::profile_model::ProfileModel;
use crate::profile_xml::{Element, Input, Profile};
use crate::usages::Unlinked;
use crate::wiring::LogicalDevice;

/// The checks, in the order they are shown (`CHECKS`). "notLinked" is no fault: it is not in
/// the toolbar's number and the window's top line counts it by itself (01 S208).
pub const CHECKS: [&str; 9] = [
    "notFound",
    "usedTwice",
    "noBindings",
    "notPlugged",
    "notLinked",
    loops::CHECK,
    boxes::UNREADABLE,
    boxes::NO_MODE,
    boxes::MISSING_MODE,
];

/// A check's label (`LABELS`).
pub fn label(check: &str) -> &'static str {
    match check {
        "notFound" => "Binding output not found",
        "usedTwice" => "Used twice",
        "noBindings" => "No bindings",
        "notPlugged" => "Not plugged in",
        "notLinked" => "Not linked",
        loops::CHECK => loops::LABEL,
        boxes::UNREADABLE => boxes::UNREADABLE_LABEL,
        boxes::NO_MODE => boxes::NO_MODE_LABEL,
        boxes::MISSING_MODE => boxes::MISSING_MODE_LABEL,
        _ => "",
    }
}

/// What can be done, per check (`FIXES`; the Why panel).
pub fn fix(check: &str) -> &'static str {
    match check {
        "notFound" => {
            "Change the target to a vJoy you have, remove the binding, or set up the vJoy in Tools › Drivers."
        }
        "usedTwice" => {
            "Two inputs send to the same output, so they compete for it. Change the target of one binding, or remove the one you don't need."
        }
        "noBindings" => "Add an action to this input, or leave it if you don't need it.",
        "notPlugged" => {
            "Plug the device in, or move its bindings to a device you have. The bindings stay in the profile and work again when the device is plugged in."
        }
        "notLinked" => "You don't have to link it.",
        loops::CHECK => loops::FIX,
        boxes::UNREADABLE => boxes::UNREADABLE_FIX,
        boxes::NO_MODE => boxes::NO_MODE_FIX,
        boxes::MISSING_MODE => boxes::MISSING_MODE_FIX,
        _ => "",
    }
}

/// One problem on one row (`Finding`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub check: &'static str,
    pub why: String,
    pub fix: &'static str,
}

/// What a reference points at (the target shapes).
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Target {
    /// vJoy device, input type name, control number.
    Vjoy(i64, String, i64),
    /// Pad, control name.
    Xbox(i64, String),
    /// Device key, input type name, control id.
    Input(String, String, String),
    /// OSC target id, address.
    OscOut(String, String),
    /// A mouse control by its member name ("Left", "WheelUp") or "Motion".
    Mouse(String),
    /// A profile file's path.
    Profile(String),
}

/// One thing an action uses (`references.Reference`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reference {
    pub role: &'static str,
    pub target: Target,
    pub not_found: bool,
    /// The reason it can't be used (the cant_send text); it also makes it not found.
    pub why: String,
}

impl Reference {
    pub fn sends(target: Target) -> Self {
        Self {
            role: "sends-output",
            target,
            not_found: false,
            why: String::new(),
        }
    }

    /// Not found: flagged, or a reason given (`Reference.missing`).
    pub fn missing(&self) -> bool {
        self.not_found || !self.why.is_empty()
    }
}

/// One action of one binding, where it is and what it uses (`SearchRow`, the fields
/// Health reads).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// "open", "profile" or "library".
    pub source: String,
    pub source_name: String,
    pub source_path: String,
    pub device_guid: String,
    pub device_name: String,
    pub mode: String,
    pub input_type: String,
    pub input_id: String,
    pub binding_index: usize,
    pub action_tag: String,
    pub path: Vec<String>,
    /// The mode the binding is defined in, when this row is it seen from a child mode.
    pub inherited_from: String,
    /// Display text of each target.
    pub targets: Vec<String>,
    pub target_keys: Vec<Target>,
    pub references: Vec<Reference>,
    /// The program or profile the action waits to have linked (05 S184).
    pub unlinked: Option<Unlinked>,
}

/// The row's stable key (`row_key`).
pub fn row_key(row: &Row) -> String {
    [
        row.source.as_str(),
        row.source_path.as_str(),
        row.source_name.as_str(),
        &guid_key(&row.device_guid),
        row.mode.as_str(),
        row.input_type.as_str(),
        row.input_id.as_str(),
        &row.binding_index.to_string(),
        &row.path.join("\u{2}"),
        row.inherited_from.as_str(),
    ]
    .join("\u{1}")
}

/// A row and what is wrong with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowFindings {
    /// The row's place in the rows given.
    pub index: usize,
    pub key: String,
    pub findings: Vec<Finding>,
}

/// What the program knows now. The owner of the live state implements it; tests fake it.
/// A window, page, card or list build asks through one [`crate::usages::AskOnce`] made at
/// its top, which asks each question once for that build; a question added here needs its
/// override there (the guard `core/tests/ask_once_covers_facts.rs`).
pub trait Facts {
    /// The device is there now (`hardware.plugged_in`).
    fn plugged(&self, guid: &str, name: &str) -> bool;
    /// A device's shown name by the one rule (02 S151), any guid form. `held` is the name
    /// the profile holding the binding stored for it ("" when none, or no holding
    /// profile): the rule's stored-name step reads it first, then the open profile's.
    fn device_name(&self, guid: &str, held: &str) -> String;
    /// The driver doesn't list this vJoy (turned off, or no driver; `vjoy_turned_off`).
    fn vjoy_off(&self, vjoy_id: u32) -> bool;
    /// The claim of the output module that drives this vJoy.
    fn vjoy_claim(&self, vjoy_id: u32) -> Claim;
    /// The ids the vJoy driver has for this device and kind (axis, button, hat).
    fn vjoy_driver_ids(&self, vjoy_id: u32, kind: Kind) -> BTreeSet<u32>;
    /// How many Xbox pads are on (Xbox Setup, 1-4).
    fn xbox_pad_count(&self) -> u32;
    /// A pad as the Map to Xbox editor names it.
    fn xbox_pad_label(&self, pad: u32) -> String;
    /// ViGEm can be used.
    fn xbox_available(&self) -> bool;
    /// Xbox Setup's Xbox output switch is on (03 S161).
    fn xbox_output_on(&self) -> bool {
        true
    }
    /// The OSC targets' ids now.
    fn osc_target_ids(&self) -> Vec<String>;
    /// OSC's `output_enabled` setting.
    fn osc_output_enabled(&self) -> bool;
    /// The current type and number of the OSC input with this permanent id, or None when
    /// OSC's module file has no such input (`osc_rows().identifier_of_uid`).
    fn osc_input(&self, uid: &str) -> Option<(InputType, i64)>;
    /// The file exists and can be read (`util.file_exists_and_is_accessible`).
    fn file_accessible(&self, path: &str) -> bool;
    /// The Logical Device's controls.
    fn logical(&self) -> LogicalDevice;
    /// A key's name on this keyboard layout ("A"; "" when it has none).
    fn key_name(&self, scan_code: u32, extended: bool) -> String;
}

// ---- Texts (the `cant_send` texts) --------------------------------------------------------

/// `output._ranges`: [1..20, 25, 30..56] as "1–20, 25, 30–56".
fn ranges(ids: &[u32]) -> String {
    let sorted: BTreeSet<u32> = ids.iter().copied().collect();
    let mut parts: Vec<String> = Vec::new();
    let mut run: Option<(u32, u32)> = None;
    let close = |parts: &mut Vec<String>, (start, end): (u32, u32)| {
        parts.push(if start == end {
            start.to_string()
        } else {
            format!("{start}–{end}")
        });
    };
    for value in sorted {
        run = match run {
            Some((start, end)) if value == end + 1 => Some((start, value)),
            Some(done) => {
                close(&mut parts, done);
                Some((value, value))
            }
            None => Some((value, value)),
        };
    }
    if let Some(done) = run {
        close(&mut parts, done);
    }
    parts.join(", ")
}

/// `axis_names.long_name`.
fn axis_long_name(number: i64) -> String {
    const LONG: [&str; 8] = [
        "X Axis",
        "Y Axis",
        "Z Axis",
        "X Rotation",
        "Y Rotation",
        "Z Rotation",
        "Slider 1",
        "Slider 2",
    ];
    usize::try_from(number - 1)
        .ok()
        .and_then(|i| LONG.get(i))
        .map_or_else(|| format!("Axis {number}"), |name| (*name).to_owned())
}

/// The text with its first letter upper case and the rest lower case.
fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first
            .to_uppercase()
            .chain(chars.flat_map(char::to_lowercase))
            .collect()
    })
}

/// `references.input_label` for a control with no device database name: "X Axis",
/// "Button 3", "Hat 1".
fn input_label(input_type: &str, id: i64) -> String {
    if input_type == "axis" {
        axis_long_name(id)
    } else {
        format!("{} {id}", capitalize(input_type))
    }
}

/// The OSC rows' `uid_of(kind, number)` (`claim_friendly`'s OSC names); `|_, _| None` when no
/// OSC rows are known.
pub type UidOf<'a> = &'a dyn Fn(Kind, u32) -> Option<String>;

/// `output.control_label`: a vJoy control as the Map to vJoy drop-down names it. `None` is
/// a kind no claim covers: the plain "Button N".
pub fn control_label(claim: &Claim, kind: Option<Kind>, control: i64, uid_of: UidOf<'_>) -> String {
    let custom = kind
        .zip(u32::try_from(control).ok())
        .map(|(kind, id)| claim.friendly_with(kind, id, uid_of))
        .unwrap_or_default();
    if !custom.is_empty() {
        return custom;
    }
    match kind {
        Some(Kind::Axis) => axis_long_name(control),
        Some(Kind::Hat) => format!("Hat {control}"),
        _ => format!("Button {control}"),
    }
}

/// `output.cant_send_text` (vJoy): None when a Map to vJoy target can be sent, else why not.
pub fn vjoy_cant_send(facts: &dyn Facts, vjoy_id: i64, kind: Kind, control: i64) -> Option<String> {
    let id = u32::try_from(vjoy_id).ok();
    let off = id.is_none_or(|id| facts.vjoy_off(id));
    let claim = id.map(|id| facts.vjoy_claim(id)).unwrap_or_default();
    let ids: Vec<u32> = match id {
        Some(id) if !off => {
            // The claim cut to the driver's ids (keys have no driver ids: `driver_claim`).
            let driver = facts.vjoy_driver_ids(id, kind);
            claim
                .ids(kind)
                .into_iter()
                .filter(|i| kind == Kind::Key || driver.contains(i))
                .collect()
        }
        _ => Vec::new(),
    };
    vjoy_cant_send_words(vjoy_id, Some(kind), control, &claim, &ids, off, &|_, _| {
        None
    })
}

/// `output.cant_send_words`: the can't-be-sent text from what the drop-down lists (`ids`) and
/// whether the vJoy is turned off; the one wording for it.
pub fn vjoy_cant_send_words(
    vjoy_id: i64,
    kind: Option<Kind>,
    control: i64,
    claim: &Claim,
    ids: &[u32],
    off: bool,
    uid_of: UidOf<'_>,
) -> Option<String> {
    if off {
        return Some(format!("vJoy {vjoy_id} is not Found."));
    }
    if u32::try_from(control).is_ok_and(|c| ids.contains(&c)) {
        return None;
    }
    let words = match kind {
        Some(Kind::Axis) => "Axes",
        Some(Kind::Hat) => "Hats",
        Some(Kind::Key) => "key",
        Some(Kind::Button) => "Buttons",
        None => "",
    };
    let have = if ids.is_empty() {
        format!("has no {words}")
    } else {
        format!("has {words} {}", ranges(ids))
    };
    Some(format!(
        "vJoy {vjoy_id}'s {} is not Found (vJoy {vjoy_id} {have}).",
        control_label(claim, kind, control, uid_of)
    ))
}

/// `output.xbox_cant_send_text`: None when a Map to Xbox pad can be sent to, else why not.
pub fn xbox_cant_send(facts: &dyn Facts, pad: i64) -> Option<String> {
    if !facts.xbox_output_on() {
        // Every Map to Xbox, before the count check (05), as Send OSC says "OSC output is Off.".
        return Some("Xbox output is Off.".to_owned());
    }
    let label = |pad: i64| facts.xbox_pad_label(u32::try_from(pad).unwrap_or(0));
    if !(1..=4).contains(&pad) {
        return Some(format!("{} is not Found.", label(pad)));
    }
    let count = i64::from(facts.xbox_pad_count());
    if pad > count {
        let on = if count == 1 {
            "pad 1".to_owned()
        } else {
            format!("pads 1-{count}")
        };
        return Some(format!("{} is off in Xbox Setup ({on} on).", label(pad)));
    }
    if facts.xbox_available() {
        None
    } else {
        Some(format!("{} is not Found.", label(pad)))
    }
}

/// `output.osc_cant_send_text` (`name` is the action's saved target name).
pub fn osc_cant_send(facts: &dyn Facts, target_id: &str, name: &str) -> Option<String> {
    if target_id != "reply" && !facts.osc_target_ids().iter().any(|t| t == target_id) {
        let shown = if name.is_empty() { target_id } else { name };
        return Some(format!("OSC target {shown} is not Found."));
    }
    if !facts.osc_output_enabled() {
        return Some("OSC output is Off.".to_owned());
    }
    None
}

// ---- Declared references (what each action's references() says) ---------------------------

/// A `<property>` of an element: its value text (trimmed).
fn property(element: &Element, name: &str) -> Option<String> {
    element
        .elements()
        .filter(|e| e.tag == "property")
        .find(|p| {
            p.child("name")
                .and_then(Element::text)
                .as_deref()
                .map(str::trim)
                == Some(name)
        })
        .map(|p| {
            p.child("value")
                .and_then(Element::text)
                .unwrap_or_default()
                .trim()
                .to_owned()
        })
}

fn property_type(element: &Element, name: &str) -> Option<InputType> {
    InputType::from_name(&property(element, name)?).ok()
}

fn kind_of_type(input_type: InputType) -> Option<Kind> {
    crate::modules::kind_of(input_type)
}

fn collect<'a>(element: &'a Element, tag: &str, out: &mut Vec<&'a Element>) {
    for child in element.elements() {
        if child.tag == tag {
            out.push(child);
        }
        collect(child, tag, out);
    }
}

/// What one action declares it uses: the shared owner's references
/// ([`crate::usages::references_of`], devices named as `held` stores them) in Health's
/// shape. Mode and action-type targets are
/// not something Health checks.
pub fn declared(action: &Element, facts: &dyn Facts, held: Option<&Profile>) -> Vec<Reference> {
    use crate::references::Target as Shared;
    crate::usages::actions::references(facts, action, held)
        .into_iter()
        .filter_map(|r| {
            let target = match r.target {
                Shared::Vjoy(device, number, control) => {
                    Target::Vjoy(device, crate::references::type_name(number), control)
                }
                Shared::Xbox(pad, control) => Target::Xbox(pad, control),
                Shared::Input(guid, number, id) => {
                    Target::Input(guid, crate::references::type_name(number), id.to_string())
                }
                Shared::OscOut(id, address) => Target::OscOut(id, address),
                Shared::Mouse(control) => Target::Mouse(control),
                Shared::Profile(path) => Target::Profile(path),
                Shared::Mode(_) | Shared::Action(_) => return None,
            };
            Some(Reference {
                role: r.role,
                target,
                not_found: r.not_found,
                why: r.why,
            })
        })
        .collect()
}

// ---- Stick controls an action points at (swap_devices.device_references) -------------------

/// One stick control an action (or a script variable) refers to: what Swap moves with
/// the device (10 S27) and warns about. `label` is what holds it (an action's name).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceRef {
    pub label: String,
    /// The device id, a normalised UUID.
    pub device: String,
    /// "button", "axis" or "hat".
    pub kind: String,
    pub number: u128,
}

/// A control number as `int(input_id)` gave it: an integer, or a UUID saved
/// where an axis id may be one (Merge Axis, Macro steps), as the UUID's 128-bit number.
fn wide_number(text: &str) -> Option<u128> {
    if let Some(number) = crate::pyfloat::PyInt::parse(text) {
        return number.text().parse().ok();
    }
    let id = crate::profile_model::normalize_uuid(text);
    (id.len() == 36 && id.chars().all(|c| c == '-' || c.is_ascii_hexdigit()))
        .then(|| u128::from_str_radix(&id.replace('-', ""), 16).ok())
        .flatten()
}

/// The device, type and number a step, state or axis names through its properties
/// (`device-guid` / `input-type` / `input-id`, or the given names).
fn input_target(
    element: &Element,
    guid: &str,
    input_type: Option<&str>,
    id: &str,
) -> Option<(String, InputType, u128)> {
    let device = property(element, guid)?;
    let input_type = match input_type {
        Some(name) => property_type(element, name)?,
        None => InputType::JoystickAxis,
    };
    Some((device, input_type, wide_number(&property(element, id)?)?))
}

/// How deep the reflective walk of the old program went (`depth > 6` stops).
const WALK_DEPTH: usize = 6;

/// The stick controls an action keeps in its own data, each with how deep below the action
/// the walk finds the object that holds it: a Macro's joystick steps (action, list,
/// step), a Merge Axis' and Dual Axis Deadzone's two axes (action, `AxisRef`), a
/// Condition's input states (action, conditions, condition, states, state). Script
/// variables hold theirs in a device guid variable, which the walk does not read; they are listed
/// apart, after the action rows (`script_rows`).
fn own_inputs(action: &Element) -> Vec<(usize, String, InputType, u128)> {
    let mut found = Vec::new();
    match action.attribute("type").unwrap_or("") {
        "macro" => {
            let mut steps = Vec::new();
            collect(action, "macro-action", &mut steps);
            for step in steps {
                if step.attribute("type") == Some("joystick") {
                    if let Some((d, t, n)) =
                        input_target(step, "device-guid", Some("input-type"), "input-id")
                    {
                        found.push((2, d, t, n));
                    }
                }
            }
        }
        "merge-axis" | "dual-axis-deadzone" => {
            for number in ["axis1", "axis2"] {
                if let Some((d, t, n)) = input_target(
                    action,
                    &format!("{number}-guid"),
                    None,
                    &format!("{number}-axis"),
                ) {
                    found.push((1, d, t, n));
                }
            }
        }
        "condition" => {
            for condition in action.elements().filter(|e| e.tag == "condition") {
                for state in condition.elements().filter(|e| e.tag == "input") {
                    if let Some((d, t, n)) =
                        input_target(state, "device-guid", Some("input-type"), "input-id")
                    {
                        found.push((4, d, t, n));
                    }
                }
            }
        }
        _ => {}
    }
    found
}

/// The boxes of the library by id, for the walks that follow connections.
type Boxes<'a> = HashMap<&'a str, &'a Element>;

fn boxes_of(profile: &Profile) -> Boxes<'_> {
    profile
        .library
        .iter()
        .filter_map(|b| Some((b.attribute("id")?, b)))
        .collect()
}

/// The reference walk over one library box: its own controls and, through its connections
/// (two levels of objects each, as the old walk counted a child), theirs, as deep as the walk
/// goes.
fn walk_inputs(
    graph: &FlowGraph,
    boxes: &Boxes<'_>,
    action: &Element,
    depth: usize,
    seen: &mut HashSet<String>,
    found: &mut Vec<(String, String, u128)>,
) {
    if depth > WALK_DEPTH || !seen.insert(action.attribute("id").unwrap_or("").to_owned()) {
        return;
    }
    let own = |found: &mut Vec<(String, String, u128)>| {
        for (below, device, input_type, number) in own_inputs(action) {
            let Some(kind) = kind_of_type(input_type).filter(|k| *k != Kind::Key) else {
                continue;
            };
            if depth + below <= WALK_DEPTH && number > 0 {
                let id = crate::profile_model::normalize_uuid(&device);
                found.push((id, kind.name().to_owned(), number));
            }
        }
    };
    let children = |seen: &mut HashSet<String>, found: &mut Vec<(String, String, u128)>| {
        let id = action.attribute("id").unwrap_or("");
        for connection in graph.outs(id) {
            if let Some(child) = boxes.get(connection.to.as_str()) {
                walk_inputs(graph, boxes, child, depth + 2, seen, found);
            }
        }
    };
    // The order the old class set its attributes in: a Condition's true and false
    // actions come before its conditions; the others' own data comes first.
    if action.attribute("type") == Some("condition") {
        children(seen, found);
        own(found);
    } else {
        own(found);
        children(seen, found);
    }
}

/// The rows for script variables bound to a stick control (D-10-SWAP-SCRIPT-REFS), as
/// the old `device_references` made them: "Script <name>: <variable>", in the script
/// and variable order of the profile.
fn script_rows(profile: &ProfileModel) -> Vec<DeviceRef> {
    let mut out = Vec::new();
    for script in profile
        .document()
        .scripts
        .elements()
        .filter(|e| e.tag == "script")
    {
        let name = property(script, "name").unwrap_or_default();
        let label = format!("Script {name}").trim().to_owned();
        for variable in script
            .elements()
            .filter(|e| e.tag == "variable" && e.attribute("type") == Some("physical-input"))
        {
            let Some(shown) = property(variable, "name") else {
                continue;
            };
            let Some((device, input_type, number)) =
                input_target(variable, "device-guid", Some("input-type"), "input-id")
            else {
                continue;
            };
            let Some(kind) = kind_of_type(input_type).filter(|k| *k != Kind::Key) else {
                continue;
            };
            if number > 0 {
                out.push(DeviceRef {
                    label: format!("{label}: {shown}"),
                    device: crate::profile_model::normalize_uuid(&device),
                    kind: kind.name().to_owned(),
                    number,
                });
            }
        }
    }
    out
}

/// `swap_devices.device_references`: every button, axis and hat an action (the ones it
/// holds too) refers to, one row per action it is found through, once for each control;
/// then the script variables bound to a stick control.
pub fn device_references(profile: &ProfileModel) -> Vec<DeviceRef> {
    let mut out = Vec::new();
    let document = profile.document();
    let graph = FlowGraph::of(document);
    let boxes = boxes_of(document);
    for action in profile.library() {
        let label = match action.attribute("type") {
            Some(tag) if !tag.is_empty() => crate::action_registry::shown_name(tag),
            _ => String::new(),
        };
        let mut found = Vec::new();
        walk_inputs(&graph, &boxes, action, 0, &mut HashSet::new(), &mut found);
        let mut seen = HashSet::new();
        for (device, kind, number) in found {
            if seen.insert((device.clone(), kind.clone(), number)) {
                out.push(DeviceRef {
                    label: label.clone(),
                    device,
                    kind,
                    number,
                });
            }
        }
    }
    out.extend(script_rows(profile));
    out
}

/// A target as the results show it (`search_query.display`).
fn display(target: &Target, facts: &dyn Facts, held: &Profile) -> String {
    match target {
        Target::Vjoy(device, input_type, control) => {
            format!("vJoy {device} {}", input_label(input_type, *control))
        }
        Target::Xbox(pad, control) => {
            let name = if *pad == 1 {
                "Xbox 360 Controller".to_owned()
            } else {
                format!("Xbox 360 {pad}")
            };
            format!("{name} {control}")
        }
        Target::Input(guid, input_type, id) if *guid == guid_key(UUID_KEYBOARD) => {
            let mut parts = id.trim_matches(|c| c == '(' || c == ')').split(", ");
            let scan = parts.next().and_then(|n| n.parse().ok()).unwrap_or(0);
            let extended = parts.next() == Some("True");
            let name = facts.key_name(scan, extended);
            if name.is_empty() {
                format!("{input_type} {id}")
            } else {
                format!("Keyboard {name}")
            }
        }
        Target::Mouse(control) => format!("Mouse {control}"),
        Target::Input(guid, input_type, id) => {
            let name = crate::references::device_name(facts, guid, Some(held));
            format!(
                "{name} {}",
                input_label(input_type, id.parse().unwrap_or(0))
            )
        }
        Target::OscOut(target, address) => format!("OSC {target} {address}")
            .replace("  ", " ")
            .trim()
            .to_owned(),
        Target::Profile(path) => Path::new(path)
            .file_stem()
            .map_or_else(|| path.clone(), |s| s.to_string_lossy().into_owned()),
    }
}

// ---- Rows from a profile (usages.iter_usages + search_index.profile_rows) ---------------

/// Every action of every binding as rows (`search_index.profile_rows`): one per action,
/// with what it declares, then one more copy of each in every child mode that runs the
/// binding (`usages._inheriting`).
pub fn rows_of(
    profile: &Profile,
    source: &str,
    source_name: &str,
    source_path: &str,
    facts: &dyn Facts,
) -> Vec<Row> {
    let mut children: HashMap<&str, Vec<&str>> = HashMap::new();
    for mode in &profile.modes {
        if let Some(parent) = &mode.parent {
            children
                .entry(parent.as_str())
                .or_default()
                .push(&mode.name);
        }
    }
    // Per device: the modes in which each input has a binding.
    let mut bound: HashMap<(&str, &str, &str), HashSet<&str>> = HashMap::new();
    for item in profile.inputs.iter().filter(|i| !i.bindings.is_empty()) {
        bound
            .entry((&item.device_id, &item.input_type, &item.input_id))
            .or_default()
            .insert(&item.mode);
    }
    let graph = FlowGraph::of(profile);
    let boxes = boxes_of(profile);
    let mut rows = Vec::new();
    for item in &profile.inputs {
        let own = bound
            .get(&(
                item.device_id.as_str(),
                item.input_type.as_str(),
                item.input_id.as_str(),
            ))
            .cloned()
            .unwrap_or_default();
        let inheriting = inheriting(&item.mode, &children, &own);
        let mut seen: HashSet<String> = HashSet::new();
        for (index, binding) in item.bindings.iter().enumerate() {
            let first = rows.len();
            // Every box the binding reaches, each once: the graph's walk keeps a seen-set, so a
            // looped file ends (06 S200).
            for id in graph.reach(&[binding.id.as_str()]) {
                let Some(action) = boxes.get(id.as_str()) else {
                    continue;
                };
                if !seen.insert(id.clone()) {
                    continue;
                }
                let id_text = id;
                let tag = action.attribute("type").unwrap_or("");
                let declared = declared(action, facts, Some(profile));
                rows.push(row_for(
                    item,
                    profile,
                    facts,
                    (source, source_name, source_path),
                    index,
                    tag,
                    // A graph has no route of tags; the box's id keeps each row's key apart.
                    std::slice::from_ref(&id_text),
                    &declared,
                    crate::usages::actions::unlinked(action),
                ));
            }
            let own_rows: Vec<Row> = rows[first..].to_vec();
            for child in &inheriting {
                for row in &own_rows {
                    let mut copy = row.clone();
                    copy.mode = (*child).to_owned();
                    copy.inherited_from = row.mode.clone();
                    rows.push(copy);
                }
            }
        }
    }
    rows
}

/// The input's id as the old program held it: a keyboard key is (scan code, extended).
fn row_input_id(item: &Input) -> String {
    match (item.input_type.as_str(), item.input_id.parse::<u32>()) {
        ("key", Ok(id)) => format!(
            "({}, {})",
            id & 0xFF,
            if id >> 8 == 1 { "True" } else { "False" }
        ),
        _ => item.input_id.clone(),
    }
}

#[allow(clippy::too_many_arguments)]
fn row_for(
    item: &Input,
    profile: &Profile,
    facts: &dyn Facts,
    (source, source_name, source_path): (&str, &str, &str),
    index: usize,
    tag: &str,
    path: &[String],
    declared: &[Reference],
    unlinked: Option<Unlinked>,
) -> Row {
    let name = crate::references::device_name(facts, &item.device_id, Some(profile));
    Row {
        source: source.to_owned(),
        source_name: source_name.to_owned(),
        source_path: source_path.to_owned(),
        device_guid: item.device_id.clone(),
        device_name: name,
        mode: item.mode.clone(),
        input_type: item.input_type.clone(),
        input_id: row_input_id(item),
        binding_index: index,
        action_tag: tag.to_owned(),
        path: path.to_vec(),
        inherited_from: String::new(),
        targets: declared
            .iter()
            .map(|r| display(&r.target, facts, profile))
            .collect(),
        target_keys: declared.iter().map(|r| r.target.clone()).collect(),
        references: declared.to_vec(),
        unlinked,
    }
}

/// `usages._inheriting`: the modes that run this mode's binding of an input.
fn inheriting<'a>(
    mode: &str,
    children: &HashMap<&'a str, Vec<&'a str>>,
    has_own: &HashSet<&str>,
) -> Vec<&'a str> {
    let mut found: Vec<&str> = Vec::new();
    let mut pending: std::collections::VecDeque<&str> = children
        .get(mode)
        .map(|c| c.iter().copied().collect())
        .unwrap_or_default();
    while let Some(name) = pending.pop_front() {
        if has_own.contains(name) || found.contains(&name) {
            continue;
        }
        found.push(name);
        pending.extend(children.get(name).into_iter().flatten().copied());
    }
    found
}

// ---- The four rules ------------------------------------------------------------------------

type Hits = BTreeMap<usize, String>;

/// A reference the action declared as not there.
fn not_found(rows: &[Row]) -> Hits {
    let mut found = Hits::new();
    for (i, row) in rows.iter().enumerate() {
        let gone: Vec<&Reference> = row.references.iter().filter(|r| r.missing()).collect();
        if !gone.is_empty() {
            let why = gone
                .iter()
                .map(|r| r.why.as_str())
                .find(|w| !w.is_empty())
                .unwrap_or("The output this action sends to isn't there. Change its target or remove the action.");
            found.insert(i, why.to_owned());
        }
    }
    found
}

/// The same output in the same mode of the same source sent by 2+ different inputs.
fn used_twice(rows: &[Row]) -> Hits {
    type OutKey<'a> = (&'a str, &'a str, &'a str, &'a Target);
    type InKey = (String, String, String);
    let mut inputs: HashMap<OutKey, HashSet<InKey>> = HashMap::new();
    let mut sends: Vec<(usize, OutKey)> = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        for reference in row.references.iter().filter(|r| r.role == "sends-output") {
            let key = (
                row.source.as_str(),
                row.source_path.as_str(),
                row.mode.as_str(),
                &reference.target,
            );
            inputs.entry(key).or_default().insert((
                guid_key(&row.device_guid),
                row.input_type.clone(),
                row.input_id.clone(),
            ));
            sends.push((i, key));
        }
    }
    let mut found = Hits::new();
    for (i, key) in sends {
        let count = inputs[&key].len();
        if count > 1 && !found.contains_key(&i) {
            let row = &rows[i];
            let shown = row
                .target_keys
                .iter()
                .zip(&row.targets)
                .find(|(k, _)| *k == key.3)
                .map_or("this output", |(_, t)| t.as_str());
            let mode = if row.mode.is_empty() {
                "Default"
            } else {
                &row.mode
            };
            found.insert(
                i,
                format!("{count} inputs send to {shown} in the {mode} mode."),
            );
        }
    }
    found
}

/// An input with no action.
fn no_bindings(rows: &[Row]) -> Hits {
    rows.iter()
        .enumerate()
        .filter(|(_, row)| row.action_tag.is_empty())
        .map(|(i, _)| (i, "This input has no actions.".to_owned()))
        .collect()
}

/// A profile's device that isn't in the device list now (a Device Library setup never).
fn not_plugged(rows: &[Row], facts: &dyn Facts) -> Hits {
    let mut known: HashMap<(String, String), bool> = HashMap::new();
    let mut found = Hits::new();
    for (i, row) in rows.iter().enumerate() {
        if row.source == "library" {
            continue;
        }
        let key = (guid_key(&row.device_guid), row.device_name.clone());
        let plugged = *known
            .entry(key)
            .or_insert_with(|| facts.plugged(&row.device_guid, &row.device_name));
        if !plugged {
            found.insert(i, format!("{} isn't plugged in.", row.device_name));
        }
    }
    found
}

/// A program or profile that came in a device file and isn't linked to a file on this PC
/// (01 S208). Said as a line of its own: it is no fault.
fn not_linked(rows: &[Row]) -> Hits {
    let mut found = Hits::new();
    for (i, row) in rows.iter().enumerate() {
        // Said once, where the action is, not again in every mode that inherits it.
        let Some(link) = row
            .unlinked
            .as_ref()
            .filter(|_| row.inherited_from.is_empty())
        else {
            continue;
        };
        let input = row.input_id.parse().map_or_else(
            |_| format!("{} {}", capitalize(&row.input_type), row.input_id),
            |id| input_label(&row.input_type, id),
        );
        let (what, goal) = if link.kind == "profile" {
            ("opens a profile", "a profile")
        } else {
            ("starts a program", "a program")
        };
        found.insert(
            i,
            format!(
                "{input} {what} that came with a device file. It isn't linked to {goal} on this PC, so the {} does nothing.",
                row.input_type
            ),
        );
    }
    found
}

/// What the Why panel shows under a "Not linked" line: the path as it came, and a program's
/// arguments.
pub fn link_detail(link: &Unlinked) -> String {
    let path = crate::file_refs::shown(&link.path);
    if link.arguments.trim().is_empty() {
        path
    } else {
        format!("{path} {}", link.arguments)
    }
}

/// The rules over rows: each row's findings in [`CHECKS`] order; rows with none are
/// left out.
pub fn compute(rows: &[Row], facts: &dyn Facts) -> Vec<RowFindings> {
    let rules: [(&'static str, Hits); 5] = [
        ("notFound", not_found(rows)),
        ("usedTwice", used_twice(rows)),
        ("noBindings", no_bindings(rows)),
        ("notPlugged", not_plugged(rows, facts)),
        ("notLinked", not_linked(rows)),
    ];
    let mut per_row: BTreeMap<usize, Vec<Finding>> = BTreeMap::new();
    for (check, hits) in rules {
        for (i, why) in hits {
            per_row.entry(i).or_default().push(Finding {
                check,
                why,
                fix: fix(check),
            });
        }
    }
    per_row
        .into_iter()
        .map(|(index, findings)| RowFindings {
            index,
            key: row_key(&rows[index]),
            findings,
        })
        .collect()
}

/// The loop check's findings, one per line, in the lines' order (01 S269, S271). They belong to
/// profile lines, not to rows: the owner of the window's results puts each on its binding's row,
/// beside what [`compute`] finds.
pub fn loop_findings(lines: &[loops::LoopLine]) -> Vec<Finding> {
    lines
        .iter()
        .map(|_| Finding {
            check: loops::CHECK,
            why: loops::WHY.to_owned(),
            fix: loops::FIX,
        })
        .collect()
}

/// The box checks' findings, one per line, in the lines' order (16 S5, 04 S46). Like the loop
/// lines they belong to profile lines: the owner of the window's results puts each on its
/// binding's row.
pub fn box_findings(lines: &[boxes::BoxLine]) -> Vec<Finding> {
    lines
        .iter()
        .map(|line| {
            let why = match line.check {
                boxes::UNREADABLE => boxes::UNREADABLE_WHY.to_owned(),
                boxes::MISSING_MODE => boxes::missing_modes_text(&line.missing),
                _ => boxes::NO_MODE_WHY.to_owned(),
            };
            Finding {
                check: line.check,
                why,
                fix: fix(line.check),
            }
        })
        .collect()
}

/// Rows with each check among `rows` (`counts`).
pub fn counts(rows: &[Row], found: &[RowFindings]) -> BTreeMap<&'static str, usize> {
    let mut total: BTreeMap<&'static str, usize> = CHECKS.iter().map(|c| (*c, 0)).collect();
    for entry in found.iter().filter(|f| f.index < rows.len()) {
        for finding in &entry.findings {
            *total.entry(finding.check).or_default() += 1;
        }
    }
    total
}

/// Bindings in the open profile whose output isn't found (`broken_count`, the toolbar's
/// Health number and the control API's `state.health`).
pub fn broken_count(rows: &[Row]) -> usize {
    let open: Vec<Row> = rows
        .iter()
        .filter(|r| r.source == "open")
        .cloned()
        .collect();
    not_found(&open).len()
}

/// The open profile's Health count, from its document: the bindings whose output isn't found,
/// the bindings whose boxes loop without a Wait box (01 S197, S270), and its box lines
/// (`boxes`: a box whose settings can't be read, a Change Mode with no mode, 16 S5, 04 S46),
/// which the caller reads with [`boxes::box_lines_of`] as the toolbar's number and
/// `health.list` do.
pub fn broken_count_of(profile: &Profile, facts: &dyn Facts, boxes: &[boxes::BoxLine]) -> usize {
    broken_count(&rows_of(profile, "open", "", "", facts))
        + loops::loop_lines_of(profile).len()
        + boxes.len()
}

pub mod boxes;
pub mod loops;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod py_text_tests {
    use super::*;

    #[test]
    fn wide_number_is_read_as_python_int() {
        assert_eq!(wide_number("\u{ff17}"), Some(7));
        assert_eq!(wide_number("1_0"), Some(10));
        assert_eq!(
            wide_number("9223372036854775808"),
            Some(9_223_372_036_854_775_808)
        );
    }
}
