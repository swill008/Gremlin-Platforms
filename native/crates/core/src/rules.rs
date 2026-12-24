// SPDX-License-Identifier: GPL-3.0-only

//! Rule checks over the program's state, as test support
//! (ported 2026-12-13, decision D-TEST-RULES-FAIL): report only, with the same codes and
//! texts. A test world runs them when it ends, so a test that left the profile, the module
//! files or the Run damaged fails with the rule's code. Never part of the shipped program:
//! built for tests, or with the `test-rules` feature that only dev-dependencies turn on.
//!
//! - [`profile`] / [`profile_model`]: the profile's inputs, actions, library and modes hold
//!   together (spec 04 S14, S27, S42, S46, S68, S71, S75; 05 library rules).
//! - [`modules`]: the module files read, and each device folder has its own id (03 S1, S6,
//!   S7, S22, S64, S130).
//! - [`after_stop`]: a stopped Run left nothing behind (06 S17-S29).
//!
//! Where the old program's data was an object graph, the Rust model is plain data, so a rule that
//! needs object identity maps to the data form: PROFILE-LIBRARY-ID covers an action stored
//! twice or without an id (in the old program: stored under another id, or another object under that
//! id); PROFILE-NOT-LIBRARY-COPY, PROFILE-ITEM-LIBRARY and PROFILE-MODE-ROOT have no Rust
//! data to go wrong (one library, no hidden root mode) and are not raised. PROFILE-MODE-PARENT
//! is a mode whose parent is no mode of the profile.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

use crate::event::InputType;
use crate::flow::FlowGraph;
use crate::modules::{
    find_device_dir, norm_id, read_folders, read_json_quiet, DeviceContext, DeviceDir,
    OutputModule, ID_FILE, MODULE_FILE, UUID_OSC,
};
use crate::profile_model::ProfileModel;
use crate::profile_xml::{Element, Profile};
use crate::run_scope::RunScope;
use crate::threads;
use crate::usages::actions::{prop, prop_int, prop_type, tag_of};

/// Codes that may be expected (not a broken rule by themselves).
pub const WARNINGS: [&str; 2] = ["PROFILE-UNUSED-ACTION", "PROFILE-MACRO-STEP-UNREADABLE"];

/// The threads (names without the prefix) a Run starts and Stop ends.
pub const RUN_THREADS: [&str; 11] = [
    "user script timers",
    "macro scheduler",
    "macro",
    "mouse controller",
    "OSC listener",
    "audio player",
    "logical device relative axis",
    "vJoy relative axis",
    "double tap",
    "smart toggle",
    "tempo",
];

/// Walks over action children stop here (a broken library must not hang the check).
const LIMIT: usize = 100_000;

/// The code of a problem ("PROFILE-DANGLING: ..." -> "PROFILE-DANGLING").
pub fn code_of(problem: &str) -> &str {
    problem.split(':').next().unwrap_or("").trim()
}

/// True when the problem's code is a warning ([`WARNINGS`]).
pub fn is_warning(problem: &str) -> bool {
    WARNINGS.contains(&code_of(problem))
}

/// The problems that fail a test: all but the warnings.
pub fn damage(problems: &[String]) -> Vec<String> {
    problems
        .iter()
        .filter(|p| !is_warning(p))
        .cloned()
        .collect()
}

/// Fails (panics) with the damage among `problems`, unless the thread already panics (the
/// test's own failure says more). What a test world calls at its end.
#[track_caller]
pub fn fail_on_damage(problems: &[String], when: &str) {
    let found = damage(problems);
    if found.is_empty() || std::thread::panicking() {
        return;
    }
    let text: Vec<String> = found.iter().map(|p| format!("    {p}")).collect();
    panic!(
        "Rule checks (core/src/rules.rs, Python gremlin/validate.py) found damage {when}:\n{}\n\
         (a test that builds it on purpose turns the world's checks off)",
        text.join("\n")
    );
}

/// Whether the Logical Device has an input: (saved uid, saved type, saved number).
pub type LogicalHas<'a> = &'a dyn Fn(Option<&str>, Option<InputType>, Option<i64>) -> bool;

/// Why each step of a macro action can't be read.
pub type MacroProblems<'a> = &'a dyn Fn(&Element) -> Vec<String>;

/// What the profile rules ask of the rest of the program (the old program read singletons).
#[derive(Default)]
pub struct ProfileEnv<'a> {
    /// Whether the Logical Device has this input: (saved uid, saved type, saved number);
    /// the uid wins when there is one (`resolve_logical_reference`). None: not checked.
    pub logical_has: Option<LogicalHas<'a>>,
    /// Why each step of a macro action can't be read (`MacroData.problems`). None: not
    /// checked.
    pub macro_problems: Option<MacroProblems<'a>>,
}

fn name_of(action: &Element) -> String {
    format!(
        "{} {}",
        action.attribute("type").unwrap_or("action"),
        action.attribute("id").unwrap_or("?")
    )
}

fn label_of(input: &crate::profile_xml::Input) -> String {
    format!(
        "input {} {} {} in mode '{}'",
        input.device_id, input.input_type, input.input_id, input.mode
    )
}

// --- profile ------------------------------------------------------------------

/// Problems in a profile's inputs, library and modes.
///
/// - PROFILE-DANGLING: a start (or a box a start reaches) connects to a box that isn't in the
///   library, or to no id (04 S14, S71).
/// - PROFILE-CHILD-MISSING: a library box with a connection to a box that isn't in the library
///   (04 S26).
/// - PROFILE-LIBRARY-ID: a library action with no id, or two with one id.
/// - PROFILE-MODE-MISSING: an input in a mode the profile doesn't have (04 S46, S48).
/// - PROFILE-MODE-LOOP / -SELF-PARENT / -PARENT / -DUPLICATE / -BLANK: the mode tree has a
///   loop, a mode that is its own parent, a parent that is no mode, two modes of one name,
///   or a blank name (04 S27, S39-S42).
/// - PROFILE-UNUSED-ACTION (warning): a library box no binding start and no box with a `<lane>`
///   leads to ([`FlowGraph::held`]), that `held` doesn't name or lead to (an open settings dialog
///   keeps it).
/// - PROFILE-LOGICAL-MISSING: a used Map to Logical Device or Logical Device condition
///   names an input the Logical Device doesn't have (D-04-LD-FILE decision 4).
/// - PROFILE-MACRO-STEP-UNREADABLE (warning): a used macro holds a step it can't read
///   (05 S117).
pub fn profile(doc: &Profile, held: &HashSet<String>, env: &ProfileEnv<'_>) -> Vec<String> {
    let mut out = Vec::new();
    let names = check_modes(doc, &mut out);
    let used = check_inputs(doc, &names, &mut out);
    check_library(doc, held, &mut out);
    check_logical(doc, &used, env, &mut out);
    check_macros(doc, &used, env, &mut out);
    out
}

/// [`profile`] over an open model: its OSC inputs are checked too
/// (PROFILE-OSC-MISSING: a binding on an OSC input whose id OSC's file doesn't have,
/// D-09-OSC-FILE 2).
pub fn profile_model(model: &ProfileModel, env: &ProfileEnv<'_>) -> Vec<String> {
    let mut out = profile(model.document(), &HashSet::new(), env);
    let mut seen: HashSet<(String, String, String)> = HashSet::new();
    for input in model.inputs() {
        if crate::profile_model::normalize_uuid(&input.device_id) != UUID_OSC {
            continue;
        }
        let key = crate::profile_model::InputKey::of(input);
        if !model.is_osc_missing(&key) || input.bindings.is_empty() {
            continue;
        }
        let uid = input.osc_uid.clone().unwrap_or_default();
        if !seen.insert((
            uid.clone(),
            input.input_type.clone(),
            input.input_id.clone(),
        )) {
            continue;
        }
        out.push(format!(
            "PROFILE-OSC-MISSING: a binding in mode '{}' is on OSC input {} {}{}, which OSC's \
             file doesn't have",
            input.mode,
            input.input_type,
            input.input_id,
            if uid.is_empty() {
                String::new()
            } else {
                format!(" (id {uid})")
            }
        ));
    }
    out
}

fn check_modes(doc: &Profile, out: &mut Vec<String>) -> HashSet<String> {
    let mut names: HashSet<String> = HashSet::new();
    let mut count: Vec<(&str, usize)> = Vec::new();
    for mode in &doc.modes {
        match count.iter_mut().find(|(n, _)| *n == mode.name) {
            Some(slot) => slot.1 += 1,
            None => count.push((&mode.name, 1)),
        }
        if !mode.name.trim().is_empty() {
            names.insert(mode.name.clone());
        }
    }
    for (name, times) in &count {
        if *times > 1 {
            out.push(format!(
                "PROFILE-MODE-DUPLICATE: {times} modes are named '{name}'"
            ));
        }
    }
    if doc.modes.iter().any(|m| m.name.trim().is_empty()) {
        out.push("PROFILE-MODE-BLANK: a mode has a blank name".to_owned());
    }
    for mode in &doc.modes {
        match mode.parent.as_deref() {
            Some(parent) if parent == mode.name => out.push(format!(
                "PROFILE-MODE-SELF-PARENT: mode '{}' is its own parent",
                mode.name
            )),
            Some(parent) if !doc.modes.iter().any(|m| m.name == parent) => out.push(format!(
                "PROFILE-MODE-PARENT: mode '{}' names parent '{parent}', which is no mode of \
                 the profile",
                mode.name
            )),
            _ => {}
        }
        // Every mode's parents lead to the top.
        let mut current = mode.parent.as_deref();
        let mut hops = 0;
        let mut reaches_top = current.is_none();
        while let Some(parent) = current {
            hops += 1;
            if hops > doc.modes.len() {
                break;
            }
            match doc.modes.iter().find(|m| m.name == parent) {
                Some(next) => {
                    current = next.parent.as_deref();
                    reaches_top = current.is_none();
                }
                None => {
                    // A missing parent is PROFILE-MODE-PARENT's, not a loop.
                    reaches_top = true;
                    break;
                }
            }
        }
        if !reaches_top {
            out.push(format!(
                "PROFILE-MODE-LOOP: the parents of mode '{}' never reach the top",
                mode.name
            ));
        }
    }
    names
}

/// The ids of the boxes a box's connections lead to, in order ("" for a connection to no id).
fn leads_to(action: &Element) -> Vec<String> {
    crate::flow::connections_of(action)
        .into_iter()
        .map(|c| c.to.trim().to_owned())
        .collect()
}

fn check_inputs(
    doc: &Profile,
    modes: &HashSet<String>,
    out: &mut Vec<String>,
) -> HashMap<String, Element> {
    let mut used: HashMap<String, Element> = HashMap::new();
    for input in &doc.inputs {
        let label = label_of(input);
        if !modes.contains(&input.mode) {
            out.push(format!(
                "PROFILE-MODE-MISSING: {label}: the mode doesn't exist"
            ));
        }
        // A start with no connection is a binding with nothing after it: legal (04 S68 only leaves
        // it out of the file), so it is not a problem here.
        let mut pending: Vec<String> = input
            .bindings
            .iter()
            .rev()
            .flat_map(|b| b.connections.iter().rev().map(|c| c.to.trim().to_owned()))
            .collect();
        let mut steps = 0;
        while let Some(id) = pending.pop() {
            steps += 1;
            if steps > LIMIT {
                break;
            }
            if id.is_empty() {
                out.push(format!(
                    "PROFILE-DANGLING: {label} holds an empty child slot"
                ));
                continue;
            }
            if used.contains_key(&id) {
                continue;
            }
            match doc.action(&id) {
                None => {
                    out.push(format!(
                        "PROFILE-DANGLING: {label} uses action {id}, which isn't in the library"
                    ));
                    // Seen once: a dangling id is named once per input path, not per visit.
                    used.insert(id, Element::new("missing"));
                }
                Some(action) => {
                    pending.extend(leads_to(action).into_iter().rev());
                    used.insert(id, action.clone());
                }
            }
        }
    }
    used
}

/// The boxes the file keeps: what the starts and the boxes with a `<lane>` reach (the one "still
/// covered" rule, [`FlowGraph::held`]; 04 S14), and what the boxes `held` (open settings dialogs)
/// reach.
fn kept_boxes(doc: &Profile, held: &HashSet<String>) -> HashSet<String> {
    let graph = FlowGraph::of(doc);
    let dialogs: Vec<&str> = held.iter().map(String::as_str).collect();
    graph
        .held()
        .into_iter()
        .chain(graph.reach(&dialogs))
        .collect()
}

fn check_library(doc: &Profile, held: &HashSet<String>, out: &mut Vec<String>) {
    let mut ids: HashSet<&str> = HashSet::new();
    for action in &doc.library {
        match action.attribute("id").map(str::trim) {
            None | Some("") => out.push(format!(
                "PROFILE-LIBRARY-ID: {} is in the library with no id",
                name_of(action)
            )),
            Some(id) => {
                if !ids.insert(id) {
                    out.push(format!(
                        "PROFILE-LIBRARY-ID: {} is in the library twice under id {id}",
                        name_of(action)
                    ));
                }
            }
        }
    }
    for action in &doc.library {
        for child in leads_to(action) {
            if child.is_empty() || doc.action(&child).is_none() {
                out.push(format!(
                    "PROFILE-CHILD-MISSING: {} holds {}, which isn't in the library",
                    name_of(action),
                    if child.is_empty() {
                        "an empty slot".to_owned()
                    } else {
                        format!("action {child}")
                    }
                ));
            }
        }
    }
    // A box no start and no lane box leads to is lost at the next save (04 S14, S71), the boxes
    // only an unheld box leads to as well.
    let kept = kept_boxes(doc, held);
    for action in &doc.library {
        let id = action.attribute("id").unwrap_or("");
        if !kept.contains(id) {
            out.push(format!(
                "PROFILE-UNUSED-ACTION: {} is in the library but no binding start or box with a \
                 lane leads to it, and no open settings dialog holds it",
                name_of(action)
            ));
        }
    }
}

/// The used actions that exist, in the library's order (so the problems come in one order).
fn used_in_order<'a>(doc: &'a Profile, used: &HashMap<String, Element>) -> Vec<&'a Element> {
    doc.library
        .iter()
        .filter(|a| a.attribute("id").is_some_and(|id| used.contains_key(id)))
        .collect()
}

fn conditions<'a>(element: &'a Element, out: &mut Vec<&'a Element>) {
    for child in element.elements() {
        if child.tag == "condition" {
            out.push(child);
        }
        conditions(child, out);
    }
}

fn check_logical(
    doc: &Profile,
    used: &HashMap<String, Element>,
    env: &ProfileEnv<'_>,
    out: &mut Vec<String>,
) {
    let Some(has) = env.logical_has else {
        return;
    };
    for action in used_in_order(doc, used) {
        let name = name_of(action);
        if tag_of(action) == "map-to-logical-device" {
            let kind = prop_type(action, "logical-input-type");
            let id = prop_int(action, "logical-input-id");
            let uid = prop(action, "logical-input-uid").filter(|u| !u.is_empty());
            if !has(uid.as_deref(), kind, id) {
                out.push(format!(
                    "PROFILE-LOGICAL-MISSING: {name} names Logical Device input {} {}, which \
                     the Logical Device doesn't have",
                    kind.map_or_else(|| "?".to_owned(), |k| k.name().to_owned()),
                    id.map_or_else(|| "?".to_owned(), |i| i.to_string()),
                ));
            }
        }
        let mut found = Vec::new();
        conditions(action, &mut found);
        for node in found {
            if prop(node, "condition-type").as_deref() != Some("logical_device") {
                continue;
            }
            let kind = prop_type(node, "input-type");
            let id = prop_int(node, "input-id");
            let uid = prop(node, "uid").filter(|u| !u.is_empty());
            if !has(uid.as_deref(), kind, id) {
                let shown = kind.map_or_else(|| "?".to_owned(), |k| k.name().to_owned());
                let number = id.map_or_else(|| "?".to_owned(), |i| i.to_string());
                out.push(match uid {
                    Some(uid) => format!(
                        "PROFILE-LOGICAL-MISSING: {name} names Logical Device input {shown} \
                         {number} (id {uid}), which the Logical Device doesn't have"
                    ),
                    None => format!(
                        "PROFILE-LOGICAL-MISSING: {name} names Logical Device input {shown} \
                         {number}, which doesn't exist"
                    ),
                });
            }
        }
    }
}

fn check_macros(
    doc: &Profile,
    used: &HashMap<String, Element>,
    env: &ProfileEnv<'_>,
    out: &mut Vec<String>,
) {
    let Some(problems) = env.macro_problems else {
        return;
    };
    for action in used_in_order(doc, used) {
        if tag_of(action) != "macro" {
            continue;
        }
        for problem in problems(action) {
            out.push(format!(
                "PROFILE-MACRO-STEP-UNREADABLE: {}: {problem}",
                name_of(action)
            ));
        }
    }
}

// --- module files -------------------------------------------------------------

/// Problems with the device folders and their module files in `base` (the modules folder).
///
/// - MODULES-DAMAGED: a module file that can't be read (bad JSON, not an object); it blocks
///   its device (03 S22, S64).
/// - MODULES-SHARED-FILE: two connected devices (`devices`: name and GUID) use one folder
///   (03 S1, S6, S7: each twin and each vJoy has its own).
/// - MODULES-DUPLICATE-ID: two device folders hold one id (copied by hand, 03 S130).
/// - MODULES-NO-ID: a device folder with a module file but no device.json id (03 S130).
pub fn modules(base: &Path, devices: &[(String, String)], ctx: &DeviceContext) -> Vec<String> {
    let mut out = Vec::new();
    let folders = read_folders(base);
    let mut ids: Vec<(String, Vec<String>)> = Vec::new();
    for folder in &folders {
        let path = folder.path.join(MODULE_FILE);
        if !path.is_file() {
            continue;
        }
        let readable = fs::read_to_string(&path)
            .ok()
            .and_then(|text| crate::pyjson::parse(text.trim_start_matches('\u{feff}')).ok())
            .is_some_and(|doc| doc.is_object());
        if !readable {
            out.push(format!(
                "MODULES-DAMAGED: {}/{MODULE_FILE} can't be read",
                folder.name
            ));
        }
        let held = read_json_quiet(&folder.path.join(ID_FILE));
        let key = held
            .get("id")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .trim()
            .to_owned();
        if key.is_empty() {
            out.push(format!(
                "MODULES-NO-ID: {} has no device.json id",
                folder.name
            ));
            continue;
        }
        let key = norm_id(&key);
        match ids.iter_mut().find(|(k, _)| *k == key) {
            Some(slot) => slot.1.push(folder.name.clone()),
            None => ids.push((key, vec![folder.name.clone()])),
        }
    }
    ids.sort();
    for (key, mut names) in ids {
        if names.len() > 1 {
            names.sort();
            out.push(format!(
                "MODULES-DUPLICATE-ID: {} hold one id ({key})",
                names.join(", ")
            ));
        }
    }
    let mut users: Vec<(String, Vec<String>)> = Vec::new();
    for (name, guid) in devices {
        let DeviceDir::Existing(folder) = find_device_dir(&folders, ctx, name, guid) else {
            continue;
        };
        if !folder.path.join(MODULE_FILE).is_file() {
            continue;
        }
        let who = format!("{name} ({guid})");
        match users.iter_mut().find(|(f, _)| *f == folder.name) {
            Some(slot) => slot.1.push(who),
            None => users.push((folder.name.clone(), vec![who])),
        }
    }
    users.sort();
    for (folder, names) in users {
        if names.len() > 1 {
            out.push(format!(
                "MODULES-SHARED-FILE: {folder} is used by {}",
                names.join(", ")
            ));
        }
    }
    out
}

// --- after Stop ---------------------------------------------------------------

/// What a stopped Run is asked about. Each field is what the world's engine reports; an
/// absent part holds nothing.
#[derive(Default)]
pub struct Stopped<'a> {
    pub scope: Option<&'a RunScope>,
    pub output: Option<&'a OutputModule>,
    /// Keys still held (the Outputs' held list).
    pub held_keys: Vec<String>,
    /// Mouse buttons still held.
    pub held_buttons: Vec<String>,
    /// Temporary modes still on the mode stack.
    pub temporary_modes: Vec<String>,
    /// The runtime still counts as running.
    pub active: bool,
    /// A macro still plays (process-wide in Rust: only a world that runs alone feeds it).
    pub macro_running: bool,
    /// The names of the threads running ([`Stopped::threads_of`]; empty: not checked).
    pub threads: Vec<String>,
}

impl Stopped<'_> {
    /// The global thread list's names (a process-wide list: parallel tests start each
    /// other's threads, so only a serial run asks for it).
    pub fn threads_of() -> Vec<String> {
        threads::running()
    }
}

/// Problems a stopped Run left behind (06 S17-S29).
///
/// - RUN-HELD-KEYS / RUN-HELD-BUTTONS: keys or mouse buttons still held (S21, S22, S31).
/// - RUN-PENDING-PULSES: pulse releases still waiting (S24).
/// - RUN-TIMERS-LEFT: a timer a Run started can still fire (S30).
/// - RUN-OPEN: the Run scope still counts a Run as on.
/// - RUN-MODE-TEMPORARY: a temporary mode outlived the Run (Q3, R3).
/// - RUN-ACTIVE: the runtime still counts as running (S1, S4).
/// - RUN-MACRO-RUNNING: a macro still plays (S20).
/// - RUN-VJOY-HELD / RUN-XBOX-PLUGGED: a vJoy device is still held, an Xbox pad still
///   plugged in (S17, S29).
/// - RUN-THREADS-LEFT: a thread a Run starts is still running (S25, S27).
pub fn after_stop(state: &Stopped<'_>) -> Vec<String> {
    let mut out = Vec::new();
    let mut pulses = 0;
    if let Some(scope) = state.scope {
        if scope.running() {
            out.push("RUN-OPEN: a Run is still on or its Stop is not done".to_owned());
        }
        let pending = scope.rules_pending();
        pulses += pending.iter().filter(|(_, fire)| *fire).count();
        let mut others: Vec<&str> = pending
            .iter()
            .filter(|(_, fire)| !*fire)
            .map(|(name, _)| name.as_str())
            .collect();
        others.sort_unstable();
        others.dedup();
        if !others.is_empty() {
            out.push(format!(
                "RUN-TIMERS-LEFT: can still fire: {}",
                others.join(", ")
            ));
        }
    }
    if state.macro_running {
        out.push("RUN-MACRO-RUNNING: the macro manager still runs".to_owned());
    }
    if !state.held_keys.is_empty() {
        out.push(format!(
            "RUN-HELD-KEYS: {} key(s) still held: {:?}",
            state.held_keys.len(),
            state.held_keys
        ));
    }
    if !state.held_buttons.is_empty() {
        out.push(format!(
            "RUN-HELD-BUTTONS: mouse button(s) still held: {:?}",
            state.held_buttons
        ));
    }
    if pulses > 0 {
        out.push(format!(
            "RUN-PENDING-PULSES: {pulses} pulse release(s) still waiting"
        ));
    }
    if !state.temporary_modes.is_empty() {
        out.push(format!(
            "RUN-MODE-TEMPORARY: temporary mode(s) still on: {:?}",
            state.temporary_modes
        ));
    }
    if state.active {
        out.push("RUN-ACTIVE: the runtime still counts as running".to_owned());
    }
    if let Some(output) = state.output {
        let held: Vec<String> = output
            .held_vjoy_ids()
            .iter()
            .map(ToString::to_string)
            .collect();
        if !held.is_empty() {
            out.push(format!(
                "RUN-VJOY-HELD: vJoy device(s) {} still held",
                held.join(", ")
            ));
        }
        let pads: Vec<String> = output
            .plugged_xbox_pads()
            .iter()
            .map(ToString::to_string)
            .collect();
        if !pads.is_empty() {
            out.push(format!(
                "RUN-XBOX-PLUGGED: Xbox pad(s) {} still plugged in",
                pads.join(", ")
            ));
        }
    }
    let left: Vec<&str> = state
        .threads
        .iter()
        .filter(|name| {
            name.strip_prefix(threads::PREFIX)
                .is_some_and(|short| RUN_THREADS.contains(&short))
        })
        .map(String::as_str)
        .collect();
    if !left.is_empty() {
        out.push(format!(
            "RUN-THREADS-LEFT: still running: {}",
            left.join(", ")
        ));
    }
    out
}

#[cfg(test)]
mod tests;
