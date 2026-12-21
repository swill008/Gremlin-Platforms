// SPDX-License-Identifier: GPL-3.0-only

//! Every use of an input, an output, a mode or an action type in a profile, for Search
//! and the walkers built on it. Data only: one walk over the
//! profile's inputs, bindings and actions, asking each action what it uses
//! (`usages/actions.rs` is each action type's `references()`; a macro and a condition
//! pass on their steps' and conditions'), plus mode inheritance.
//!
//! The old program walked loaded action objects; here the walk reads the profile document
//! ([`profile_xml::Profile`]) and answers what each action would. What the program knows
//! now (devices, vJoy claims, Xbox pads, OSC, files, the Logical Device, key names) is
//! behind [`UsageFacts`] (health's [`Facts`] plus the vJoy module name), supplied by the
//! owner of the live state and faked by the tests.

pub(crate) mod actions;
mod ask_once;
#[cfg(test)]
pub(crate) mod tests;

use std::collections::{HashMap, HashSet};

use crate::event::InputType;
use crate::health::Facts;
use crate::modules::guid_key;
use crate::profile_model::actions::child_ids;
use crate::profile_model::normalize_uuid;
use crate::profile_xml::{Element, Input, Profile};
use crate::pytext::casefold;
use crate::references::{self as refs, IdKey, Reference, Target};

pub use ask_once::AskOnce;

/// Group order of the results (`ROLES`).
pub const ROLES: [&str; 9] = [
    "sends-output",
    "reads-input",
    "checks-output",
    "checks-input",
    "switches-mode",
    "loads-profile",
    "runs-in-mode",
    "inherited",
    "uses-action",
];

/// What the walk asks of the program: everything [`Facts`] has, plus the name of the
/// output module that drives a vJoy (`output.vjoy_module_name`, "" when none).
pub trait UsageFacts: Facts {
    fn vjoy_module_name(&self, _vjoy_id: u32) -> String {
        String::new()
    }

    /// A device's USB vendor and product id while it is plugged in (None: not plugged in or
    /// not known). The Search index keeps them in its rows as neutral facts (15 S24).
    fn device_ids(&self, _guid: &str) -> Option<(u16, u16)> {
        None
    }

    /// Facts made for one build, which [`AskOnce::new`] asks in place of these: a source whose
    /// every answer reads the program afresh (the program's lists its joysticks for each
    /// question) hands back one that reads each list once. None (the default): ask these.
    fn snapshot_for_build(&self) -> Option<Box<dyn UsageFacts + '_>> {
        None
    }
}

/// One use, by the binding it sits in (device, mode, input, binding).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Usage {
    pub device_guid: String,
    pub device_name: String,
    pub mode: String,
    pub input_type: i64,
    pub input_id: IdKey,
    pub input_label: String,
    pub binding_index: usize,
    pub role: &'static str,
    pub text: String,
    /// Action names from the binding's root down to the use.
    pub path: Vec<String>,
    pub not_found: bool,
    /// Why it can't be used (the cant_send text), when the piece said.
    pub why: String,
    /// Tag of the action that declared the use ("" for the binding's own reads-input,
    /// runs-in-mode and inherited).
    pub action_tag: String,
    /// The action's own use, not one of its macro steps or conditions.
    pub own: bool,
    /// User-entered text of the action (`search_texts()`), on its uses-action.
    pub texts: Vec<String>,
    /// The program or profile the action waits to have linked (05 S184), on its uses-action.
    pub unlinked: Option<Unlinked>,
}

/// A Run Command or Load Profile that came in a device file and isn't linked to a file on
/// this PC yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unlinked {
    /// "program" or "profile".
    pub kind: &'static str,
    /// The path as it came, marked.
    pub path: String,
    /// A program's arguments, as they came.
    pub arguments: String,
}

impl Usage {
    /// The use as JSON, field for field (the golden files' form).
    pub fn to_value(&self) -> serde_json::Value {
        serde_json::json!({
            "device_guid": self.device_guid,
            "device_name": self.device_name,
            "mode": self.mode,
            "input_type": self.input_type,
            "input_id": self.input_id.to_value(),
            "input_label": self.input_label,
            "binding_index": self.binding_index,
            "role": self.role,
            "text": self.text,
            "path": self.path,
            "not_found": self.not_found,
            "why": self.why,
            "action_tag": self.action_tag,
            "own": self.own,
            "texts": self.texts,
        })
    }
}

/// A use and what it uses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ref {
    pub target: Target,
    pub usage: Usage,
}

/// What to search for (`Query`). `kind`: "input", "output", "mode", "action" or
/// "profile". `input_type` / `input_id` None: any control of that device or output. OSC:
/// output "osc", `output_key` the target id, `input_id` the address. Mouse: output
/// "mouse", `input_id` "Left", "WheelUp", "Motion"... Profile: `output_key` the file path.
#[derive(Clone, Debug, Default)]
pub struct Query {
    pub kind: String,
    pub device_guid: String,
    pub input_type: Option<InputType>,
    pub input_id: Option<IdKey>,
    /// "vjoy" | "xbox" | "osc" | "mouse"
    pub output: String,
    pub output_id: i64,
    pub output_key: String,
    pub mode: String,
    pub action_tag: String,
}

fn tag_of(action: &Element) -> &str {
    action.attribute("type").unwrap_or("")
}

/// The actions inside an action, in the order the editors list them: the
/// action type's own container order (a Tempo's long actions come before its short ones),
/// not the document's.
pub fn children_of<'a>(profile: &'a Profile, action: &'a Element) -> Vec<&'a Element> {
    let containers: Vec<&Element> = match tag_of(action) {
        "axis-delta" => named_containers(action, &["positive-actions", "negative-actions"]),
        "condition" => named_containers(action, &["true-actions", "false-actions"]),
        "double-tap" => named_containers(action, &["single-actions", "double-actions"]),
        "dual-axis-deadzone" => named_containers(action, &["output1-actions", "output2-actions"]),
        "merge-axis" | "root" | "smart-toggle" => named_containers(action, &["actions"]),
        "split-axis" => named_containers(action, &["lower-actions", "upper-actions"]),
        "tempo" => named_containers(action, &["long-actions", "short-actions"]),
        "chain" => {
            let mut numbered: Vec<(u64, &Element)> = action
                .elements()
                .filter_map(|e| {
                    let (word, number) = e.tag.split_once('-')?;
                    (word == "chain" && number.chars().all(|c| c.is_ascii_digit()))
                        .then(|| number.parse().ok().map(|n| (n, e)))
                        .flatten()
                })
                .collect();
            numbered.sort_by_key(|(n, _)| *n);
            numbered.into_iter().map(|(_, e)| e).collect()
        }
        "hat-buttons" => {
            const COMPASS: [&str; 9] = [
                "North",
                "North-East",
                "East",
                "South-East",
                "South",
                "South-West",
                "West",
                "North-West",
                "Center",
            ];
            let four = ["North", "East", "South", "West", "Center"];
            let wide = prop_count(action) == Some(8);
            let names: Vec<&str> = if wide {
                COMPASS.to_vec()
            } else {
                four.to_vec()
            };
            let mut found: Vec<&Element> = names
                .iter()
                .filter_map(|n| action.elements().find(|e| e.tag == *n))
                .collect();
            // Anything else holding ids follows, in the document's order.
            for e in action.elements() {
                if e.tag != "property"
                    && e.elements().any(|c| c.tag == "action-id")
                    && !names.contains(&e.tag.as_str())
                {
                    found.push(e);
                }
            }
            found
        }
        _ => return unordered_children(profile, action),
    };
    containers
        .into_iter()
        .flat_map(|c| c.elements().filter(|e| e.tag == "action-id"))
        .filter_map(|e| e.text())
        .filter_map(|id| profile.action(id.trim()))
        .collect()
}

fn named_containers<'a>(action: &'a Element, names: &[&str]) -> Vec<&'a Element> {
    names
        .iter()
        .filter_map(|n| action.elements().find(|e| e.tag == *n))
        .collect()
}

fn prop_count(action: &Element) -> Option<i64> {
    actions::prop(action, "button-count")?.trim().parse().ok()
}

/// Every `<action-id>` in the action, in document order (an action type this program
/// has no container order for).
fn unordered_children<'a>(profile: &'a Profile, action: &'a Element) -> Vec<&'a Element> {
    child_ids(action)
        .into_iter()
        .filter_map(|id| profile.action(&id))
        .collect()
}

/// (name, "name: destination") as the Bindings list shows an action.
fn action_text(facts: &dyn UsageFacts, action: &Element) -> (String, String) {
    let (label, dest) = actions::summarize(facts, action);
    let text = if !dest.is_empty() && dest != label {
        format!("{label}: {dest}")
    } else {
        label.clone()
    };
    (label, text)
}

/// `collect_leaves`: (tag, type label, destination) of the actions that act, walking
/// through the wrappers.
pub(crate) fn collect_leaves(
    facts: &dyn UsageFacts,
    profile: &Profile,
    action: &Element,
    out: &mut Vec<(String, String, String)>,
) {
    let mut leaves = Vec::new();
    leaf_actions(profile, action, &mut leaves);
    out.extend(leaves.into_iter().map(|leaf| {
        let (label, dest) = actions::summarize(facts, leaf);
        (tag_of(leaf).to_owned(), label, dest)
    }));
}

/// The actions [`collect_leaves`] puts in words.
pub(crate) fn leaf_actions<'a>(
    profile: &'a Profile,
    action: &'a Element,
    out: &mut Vec<&'a Element>,
) {
    let tag = tag_of(action);
    if matches!(
        tag,
        "root"
            | "chain"
            | "tempo"
            | "condition"
            | "double-tap"
            | "smart-toggle"
            | "description"
            | "reference"
    ) {
        for kid in children_of(profile, action) {
            leaf_actions(profile, kid, out);
        }
    } else {
        out.push(action);
    }
}

/// The leaves of a binding's root, "; "-joined ("No actions" for none).
fn binding_text(facts: &dyn UsageFacts, profile: &Profile, root: &Element) -> String {
    let mut leaves = Vec::new();
    collect_leaves(facts, profile, root, &mut leaves);
    let parts: Vec<String> = leaves
        .into_iter()
        .filter(|(tag, _, _)| tag != "root")
        .map(|(_, label, dest)| {
            if !dest.is_empty() && dest != label {
                format!("{label}: {dest}")
            } else {
                label
            }
        })
        .collect();
    if parts.is_empty() {
        "No actions".to_owned()
    } else {
        parts.join("; ")
    }
}

/// `walk_actions`: the action and every action inside it, depth first (a parent's
/// children next to it), each once.
pub fn walk_actions<'a>(profile: &'a Profile, root: &'a Element) -> Vec<&'a Element> {
    let mut found = Vec::new();
    walk_from(profile, root, &mut HashSet::new(), &mut |action| {
        found.push(action)
    });
    found
}

fn walk_from<'a>(
    profile: &'a Profile,
    action: &'a Element,
    seen: &mut HashSet<String>,
    visit: &mut dyn FnMut(&'a Element),
) {
    // Each object once: a shared action, a loop.
    if !seen.insert(action.attribute("id").unwrap_or("").to_owned()) {
        return;
    }
    visit(action);
    for child in children_of(profile, action) {
        walk_from(profile, child, seen, visit);
    }
}

/// The walk with the names of the actions above each one.
fn walk_named<'a>(
    facts: &dyn UsageFacts,
    profile: &'a Profile,
    action: &'a Element,
    path: &[String],
    seen: &mut HashSet<String>,
    visit: &mut dyn FnMut(&'a Element, &[String]),
) {
    if !seen.insert(action.attribute("id").unwrap_or("").to_owned()) {
        return;
    }
    visit(action, path);
    let mut here = path.to_vec();
    if tag_of(action) != "root" {
        here.push(action_text(facts, action).0);
    }
    for child in children_of(profile, action) {
        walk_named(facts, profile, child, &here, seen, visit);
    }
}

/// Each mode's child modes, in the profile's order.
fn descendants(profile: &Profile) -> HashMap<&str, Vec<&str>> {
    let mut found: HashMap<&str, Vec<&str>> = HashMap::new();
    for mode in &profile.modes {
        if let Some(parent) = &mode.parent {
            found.entry(parent.as_str()).or_default().push(&mode.name);
        }
    }
    found
}

/// The modes that run this mode's binding of an input: child modes
/// without their own binding for it, and theirs.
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

/// The input's id as the old program held it: a keyboard key is (scan code, extended).
pub fn input_id_of(item: &Input) -> IdKey {
    id_key(&item.input_type, &item.input_id)
}

/// [`input_id_of`] for the type word and the id's text.
pub(crate) fn id_key(input_type: &str, input_id: &str) -> IdKey {
    match (input_type, crate::pyfloat::python_int(input_id)) {
        ("key", Some(id)) => IdKey::Key(id & 0xFF, id >> 8 == 1),
        _ => IdKey::from_text(input_id),
    }
}

type Bound<'a> = HashMap<(i64, IdKey), HashSet<&'a str>>;

fn bound_of<'a>(items: impl Iterator<Item = &'a Input>) -> Bound<'a> {
    let mut bound: Bound = HashMap::new();
    for item in items.filter(|i| !i.bindings.is_empty()) {
        if let Ok(input_type) = InputType::from_name(&item.input_type) {
            bound
                .entry((refs::type_number(input_type), input_id_of(item)))
                .or_default()
                .insert(&item.mode);
        }
    }
    bound
}

/// `iter_usages`: every use in the profile, one walk.
pub fn iter_usages(profile: &Profile, facts: &dyn UsageFacts) -> Vec<Ref> {
    let facts = &AskOnce::new(facts);
    let children = descendants(profile);
    let mut names: HashMap<String, String> = HashMap::new();
    // The inputs are a dict by device: devices in the order they first appear.
    let mut order: Vec<&str> = Vec::new();
    for item in &profile.inputs {
        if !order.contains(&item.device_id.as_str()) {
            order.push(&item.device_id);
        }
    }
    let mut found = Vec::new();
    for device in order {
        let items: Vec<&Input> = profile
            .inputs
            .iter()
            .filter(|i| i.device_id == device)
            .collect();
        let bound = bound_of(items.iter().copied());
        for item in items {
            item_usages_in(
                profile, facts, item, &mut names, &children, &bound, &mut found,
            );
        }
    }
    found
}

/// `item_usages`: the uses of one input's bindings, with the modes that inherit them
/// too.
pub fn item_usages(profile: &Profile, facts: &dyn UsageFacts, item: &Input) -> Vec<Ref> {
    if item.bindings.is_empty() {
        return Vec::new();
    }
    let children = descendants(profile);
    let bound = bound_of(
        profile
            .inputs
            .iter()
            .filter(|i| i.device_id == item.device_id),
    );
    let mut found = Vec::new();
    item_usages_in(
        profile,
        facts,
        item,
        &mut HashMap::new(),
        &children,
        &bound,
        &mut found,
    );
    found
}

/// `item_usages(None, item)`: the uses of one input's bindings alone, no mode inherits them
/// (the profile only supplies the library the bindings' actions are read from).
pub fn item_usages_alone(profile: &Profile, facts: &dyn UsageFacts, item: &Input) -> Vec<Ref> {
    if item.bindings.is_empty() {
        return Vec::new();
    }
    let mut found = Vec::new();
    item_usages_in(
        profile,
        facts,
        item,
        &mut HashMap::new(),
        &HashMap::new(),
        &HashMap::new(),
        &mut found,
    );
    found
}

/// `item_usages_alone` for several inputs of one build: one answer-once snapshot of the
/// program's facts and one device-names map serve every item, so a question (a vJoy's claim,
/// a device's name) is asked of the program once for the whole batch, not once per input.
/// The answers are the same as asking per input, in the order of `items`. The snapshot is
/// thrown away when the call returns, so the next build asks afresh.
pub fn item_usages_for(
    profile: &Profile,
    facts: &dyn UsageFacts,
    items: &[&Input],
) -> Vec<Vec<Ref>> {
    let facts = &AskOnce::new(facts);
    let mut names: HashMap<String, String> = HashMap::new();
    let no_children = HashMap::new();
    let no_bound = HashMap::new();
    items
        .iter()
        .map(|item| {
            let mut found = Vec::new();
            if !item.bindings.is_empty() {
                item_usages_in(
                    profile,
                    facts,
                    item,
                    &mut names,
                    &no_children,
                    &no_bound,
                    &mut found,
                );
            }
            found
        })
        .collect()
}

/// The part of a profile the uses of some inputs are read from: the inputs `keep` accepts,
/// the library's actions their bindings reach (in the library's order) and the device list,
/// which is all `item_usages_for` and `item_usages_alone` read of a profile. Cheaper to copy
/// out from under the profile's lock than the whole document; the rows over it are the rows
/// over the whole profile (it holds no other modes, settings or scripts, which they don't read).
pub fn slice_for_uses(profile: &Profile, keep: &dyn Fn(&Input) -> bool) -> Profile {
    let inputs: Vec<Input> = profile
        .inputs
        .iter()
        .filter(|i| keep(i))
        .cloned()
        .collect();
    let mut reached: HashSet<&str> = HashSet::new();
    for binding in inputs.iter().flat_map(|i| &i.bindings) {
        let Some(root) = profile.action(&binding.root_action) else {
            continue;
        };
        for action in walk_actions(profile, root) {
            if let Some(id) = action.attribute("id") {
                reached.insert(id);
            }
        }
    }
    Profile {
        version: profile.version,
        inputs,
        library: profile
            .library
            .iter()
            .filter(|a| a.attribute("id").is_some_and(|id| reached.contains(id)))
            .cloned()
            .collect(),
        devices: profile.devices.clone(),
        ..Profile::default()
    }
}

fn item_usages_in(
    profile: &Profile,
    facts: &dyn UsageFacts,
    item: &Input,
    names: &mut HashMap<String, String>,
    children: &HashMap<&str, Vec<&str>>,
    bound: &Bound,
    out: &mut Vec<Ref>,
) {
    // Not read or created yet: it binds nothing.
    let Ok(input_type) = InputType::from_name(&item.input_type) else {
        return;
    };
    let guid_text = normalize_uuid(&item.device_id);
    let device_name = names
        .entry(guid_text.clone())
        .or_insert_with(|| refs::device_name(facts, &item.device_id, Some(profile)))
        .clone();
    let number = refs::type_number(input_type);
    let input_id = input_id_of(item);
    let label = refs::input_label(facts, input_type, &input_id);
    let own_target = refs::input_ref(&item.device_id, input_type, input_id.clone());
    let usage = |index: usize,
                 role: &'static str,
                 text: String,
                 path: Vec<String>,
                 gone: bool,
                 why: String,
                 tag: &str,
                 own: bool|
     -> Usage {
        Usage {
            device_guid: guid_text.clone(),
            device_name: device_name.clone(),
            mode: item.mode.clone(),
            input_type: number,
            input_id: input_id.clone(),
            input_label: label.clone(),
            binding_index: index,
            role,
            text,
            path,
            not_found: gone,
            why,
            action_tag: tag.to_owned(),
            own,
            texts: Vec::new(),
            unlinked: None,
        }
    };
    let own_modes = bound
        .get(&(number, input_id.clone()))
        .cloned()
        .unwrap_or_default();
    let inheriting = inheriting(&item.mode, children, &own_modes);
    // Each action once per input, as two bindings may share one.
    let mut seen: HashSet<String> = HashSet::new();
    for (index, binding) in item.bindings.iter().enumerate() {
        let Some(root) = profile.action(&binding.root_action) else {
            continue;
        };
        let mut found: Vec<Ref> = Vec::new();
        walk_named(facts, profile, root, &[], &mut seen, &mut |action, path| {
            let tag = tag_of(action);
            let (name, text) = action_text(facts, action);
            let mut here = path.to_vec();
            here.push(name);
            for reference in declared(facts, action, Some(profile)) {
                let mut where_ = here.clone();
                where_.extend(reference.where_.iter().cloned());
                let gone = reference.missing();
                let own = reference.where_.is_empty();
                let use_ = usage(
                    index,
                    reference.role,
                    reference.text.clone(),
                    where_,
                    gone,
                    reference.why.clone(),
                    tag,
                    own,
                );
                found.push(Ref {
                    target: reference.target,
                    usage: use_,
                });
            }
            if tag != "root" {
                let mut use_ = usage(
                    index,
                    "uses-action",
                    text,
                    here,
                    false,
                    String::new(),
                    tag,
                    true,
                );
                use_.texts = actions::search_texts(action);
                use_.unlinked = actions::unlinked(action);
                found.push(Ref {
                    target: refs::action(tag),
                    usage: use_,
                });
            }
        });
        let broken = found.iter().any(|r| r.usage.not_found);
        let summary = binding_text(facts, profile, root);
        out.extend(found);
        out.push(Ref {
            target: own_target.clone(),
            usage: usage(
                index,
                "reads-input",
                summary.clone(),
                Vec::new(),
                broken,
                String::new(),
                "",
                true,
            ),
        });
        out.push(Ref {
            target: refs::mode(&item.mode),
            usage: usage(
                index,
                "runs-in-mode",
                summary.clone(),
                Vec::new(),
                broken,
                String::new(),
                "",
                true,
            ),
        });
        for child in &inheriting {
            let text = format!("Inherited from {}: {summary}", item.mode);
            out.push(Ref {
                target: refs::mode(child),
                usage: usage(
                    index,
                    "inherited",
                    text,
                    vec![(*child).to_owned()],
                    broken,
                    String::new(),
                    "",
                    true,
                ),
            });
        }
    }
}

/// What one action declares it uses (`action.references()`), the text of each as the
/// action gave it ("" for the action's own Bindings text, see [`declared`]).
/// No holding profile: a device is named as the open profile stores it.
pub fn references_of(facts: &dyn Facts, action: &Element) -> Vec<Reference> {
    actions::references(facts, action, None)
}

/// What one action declares it uses, an empty text filled with the
/// action's Bindings text. `held`: the profile holding the action (see [`references_of`]).
pub fn declared(
    facts: &dyn UsageFacts,
    action: &Element,
    held: Option<&Profile>,
) -> Vec<Reference> {
    let mut text: Option<String> = None;
    actions::references(facts, action, held)
        .into_iter()
        .map(|mut reference| {
            if reference.text.is_empty() {
                let filled = text.get_or_insert_with(|| action_text(facts, action).1);
                reference.text = filled.clone();
            }
            reference
        })
        .collect()
}

/// Whether a usage target is what the query asks for.
fn matches(query: &Query, target: &Target) -> bool {
    match query.kind.as_str() {
        "mode" => return matches!(target, Target::Mode(name) if *name == query.mode),
        "action" => return matches!(target, Target::Action(tag) if *tag == query.action_tag),
        "profile" => {
            return matches!(target, Target::Profile(key) if *key == refs::path_key(&query.output_key))
        }
        "input" => {
            let Target::Input(guid, input_type, id) = target else {
                return false;
            };
            if *guid != guid_key(&query.device_guid) {
                return false;
            }
            return control_matches(query, *input_type, id);
        }
        "output" => {}
        _ => return false,
    }
    match query.output.as_str() {
        "osc" => {
            let Target::OscOut(id, address) = target else {
                return false;
            };
            *id == query.output_key
                && query
                    .input_id
                    .as_ref()
                    .is_none_or(|wanted| *address == wanted.to_string())
        }
        "mouse" => {
            let Target::Mouse(control) = target else {
                return false;
            };
            query.input_id.as_ref().is_none_or(|wanted| {
                // `refs.mouse(query.input_id)[1]`: the member's name.
                matches!(refs::mouse(&wanted.to_string()), Target::Mouse(name) if name == *control)
            })
        }
        "xbox" => {
            let Target::Xbox(pad, control) = target else {
                return false;
            };
            *pad == query.output_id
                && query
                    .input_id
                    .as_ref()
                    .is_none_or(|wanted| *control == wanted.to_string())
        }
        "vjoy" => {
            let Target::Vjoy(device, input_type, control) = target else {
                return false;
            };
            if *device != query.output_id {
                return false;
            }
            control_matches(query, *input_type, &IdKey::Num(*control))
        }
        _ => false,
    }
}

/// The input type and control tests the input and vJoy queries end with.
fn control_matches(query: &Query, input_type: i64, id: &IdKey) -> bool {
    if let Some(wanted) = query.input_type {
        if input_type != refs::type_number(wanted) {
            return false;
        }
    }
    query.input_id.as_ref().is_none_or(|wanted| wanted == id)
}

/// A use's place in the results: group, device, mode, input type, id, binding, path.
type OrderKey = (
    usize,
    String,
    String,
    i64,
    (u8, i128, i128, String),
    usize,
    Vec<String>,
);

/// The sort key of a usage: role, device name, mode, input, binding, path.
fn order(usage: &Usage) -> OrderKey {
    (
        ROLES
            .iter()
            .position(|r| *r == usage.role)
            .unwrap_or(ROLES.len()),
        casefold(&usage.device_name),
        casefold(&usage.mode),
        usage.input_type,
        usage.input_id.order(),
        usage.binding_index,
        usage.path.clone(),
    )
}

/// `find`: the uses matching the query, by group, then device, then mode.
pub fn find(profile: &Profile, facts: &dyn UsageFacts, query: &Query) -> Vec<Usage> {
    let mut found: Vec<Usage> = iter_usages(profile, facts)
        .into_iter()
        .filter(|r| matches(query, &r.target))
        .map(|r| r.usage)
        .collect();
    found.sort_by_key(order);
    found
}
