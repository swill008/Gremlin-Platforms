// SPDX-License-Identifier: GPL-3.0-only

//! Health's box lines (01 S197; 16 S5; 04 S46): a box of a known kind whose settings can't be
//! read (kept as written and not run, 16 S5), and a Change Mode that needs a mode and has none
//! (kept and saved, it does nothing, 04 S46). Each is one line per binding that reaches such a
//! box, on the binding's row, as the loop line is ([`super::loops`]); both count in the
//! toolbar's number, and a Change Mode that names a mode the profile doesn't have (04 S46).
//! This module is the one owner of all three lines' texts, the missing-mode sentence included
//! (the Change Mode's own warning in its settings reads it from here).

use std::collections::{HashMap, HashSet};

use crate::action_registry;
use crate::flow::{BoxId, FlowGraph, InEnd, OutEnd, StartRef};
use crate::keys::Key;
use crate::profile_model::{ActionRules, ProfileModel, WriteCtx, WriteEnv};
use crate::profile_xml::{Element, Profile};

/// The unreadable box check's key in [`super::CHECKS`].
pub const UNREADABLE: &str = "unreadableBox";
/// Its label.
pub const UNREADABLE_LABEL: &str = "Box settings can't be read";
/// Why (the row's reason, the Why panel, and the box's mark in the Binding Flow Editor).
pub const UNREADABLE_WHY: &str =
    "This box's settings can't be read, so the profile doesn't run it.";
/// What can be done.
pub const UNREADABLE_FIX: &str = "Open the box's settings and set them again, or remove the box.";

/// The Change Mode with no mode check's key in [`super::CHECKS`].
pub const NO_MODE: &str = "noModeChosen";
/// Its label (a placeholder: the lead's decisions list).
pub const NO_MODE_LABEL: &str = "Change Mode with no mode";
/// Why: Change Mode's own warning, the same words in its settings dialog (04 S46).
pub const NO_MODE_WHY: &str = "You haven't chosen a mode yet, so this action does nothing.";
/// What can be done (a placeholder: the lead's decisions list).
pub const NO_MODE_FIX: &str = "Open the box's settings and choose a mode, or remove the box.";

/// The Change Mode that names a mode the profile doesn't have: its check's key in
/// [`super::CHECKS`].
pub const MISSING_MODE: &str = "modeNotInProfile";
/// Its label.
pub const MISSING_MODE_LABEL: &str = "Change Mode names a mode the profile doesn't have";
/// What can be done (the sentence's second half is the box warning's, see [`missing_modes_text`]).
pub const MISSING_MODE_FIX: &str =
    "Make the mode in Manage Modes, or open the box's settings and pick another mode.";

/// The unfinished and loose parts check's key in [`super::CHECKS`] (to-dos 271, 272; L7 a: "the
/// Health list names them"): a binding that reaches an unfinished box (its first problem, the
/// one its red mark shows) or a box a loose leader is attached to.
pub const UNFINISHED: &str = "unfinishedParts";
/// Its label.
pub const UNFINISHED_LABEL: &str = "Unfinished and loose parts";
/// What can be done.
pub const UNFINISHED_FIX: &str = "Open it in the Binding Flow Editor";

/// "a, b and c".
fn and_list(parts: &[String]) -> String {
    match parts.split_last() {
        None => String::new(),
        Some((only, [])) => only.clone(),
        Some((last, first)) => format!("{} and {last}", first.join(", ")),
    }
}

/// What a Change Mode that names modes the profile doesn't have says (04 S46), in its box
/// mark, its settings dialog and Health: one mode reads "Mode 'A' isn't in this profile. Make it
/// in Manage Modes or pick another mode.", two or more "Modes 'A' and 'B' aren't in this
/// profile. Make them in Manage Modes or pick another mode." Empty for none.
pub fn missing_modes_text(missing: &[String]) -> String {
    if missing.is_empty() {
        return String::new();
    }
    let quoted: Vec<String> = missing.iter().map(|m| format!("'{m}'")).collect();
    let (subject, verb, object) = if quoted.len() == 1 {
        ("Mode", "isn't", "it")
    } else {
        ("Modes", "aren't", "them")
    };
    format!(
        "{subject} {} {verb} in this profile. Make {object} in Manage Modes or pick another mode.",
        and_list(&quoted)
    )
}

/// The row a box line sits on: its binding's, or for parts no binding reaches (an
/// [`UNFINISHED`] line only, L25 a) its mode's, named "in <mode>" in the Health window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LineAt {
    Binding(StartRef),
    Mode(String),
}

/// One binding that reaches a box a box check flags, or one mode's parts no binding reaches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoxLine {
    /// [`UNREADABLE`], [`NO_MODE`], [`MISSING_MODE`] or [`UNFINISHED`].
    pub check: &'static str,
    pub at: LineAt,
    /// The flagged boxes it reaches, each once, in the order a press first reaches them.
    pub boxes: Vec<BoxId>,
    /// The same boxes by their shown names (`action_registry::shown_name`).
    pub names: Vec<String>,
    /// For [`MISSING_MODE`]: the modes the flagged boxes name that the profile hasn't, each
    /// once, in the order the boxes are reached. Empty for the other checks.
    pub missing: Vec<String>,
    /// For [`UNFINISHED`]: one sentence per unfinished box and loose leader on the binding's
    /// row ("Unfinished box: Map to vJoy - …", "Loose leader from Tempo: …"). Empty for the
    /// other checks.
    pub words: Vec<String>,
}

impl BoxLine {
    /// The binding whose row the line sits on; None for a mode's row.
    pub fn start(&self) -> Option<&StartRef> {
        match &self.at {
            LineAt::Binding(start) => Some(start),
            LineAt::Mode(_) => None,
        }
    }

    /// The mode whose "in <mode>" row the line sits on; None for a binding's row.
    pub fn mode(&self) -> Option<&str> {
        match &self.at {
            LineAt::Mode(mode) => Some(mode),
            LineAt::Binding(_) => None,
        }
    }
}

/// Every binding that reaches one of `flagged`, one line each, in the graph's start order. A
/// flagged box no binding reaches has no binding to name and is not listed.
pub fn box_lines(graph: &FlowGraph, check: &'static str, flagged: &HashSet<BoxId>) -> Vec<BoxLine> {
    if flagged.is_empty() {
        return Vec::new();
    }
    graph
        .starts()
        .iter()
        .filter_map(|start| {
            let boxes: Vec<BoxId> = graph
                .reach(&[start.start.as_str()])
                .into_iter()
                .filter(|id| flagged.contains(id))
                .collect();
            let names = boxes
                .iter()
                .map(|id| action_registry::shown_name(graph.kind(id).unwrap_or("")))
                .collect();
            (!boxes.is_empty()).then(|| BoxLine {
                check,
                at: LineAt::Binding(start.clone()),
                boxes,
                names,
                missing: Vec::new(),
                words: Vec::new(),
            })
        })
        .collect()
}

/// The boxes of a known kind whose settings can't be read: the write hook a save of the wires
/// asks can't load them ([`ActionRules::settings_unreadable`], read with [`SettingsEnv`]). An
/// unfinished box (its rule finds an error) is not one of them.
pub fn unreadable_boxes(profile: &Profile, rules: &ActionRules) -> HashSet<BoxId> {
    let ctx = WriteCtx { env: &SettingsEnv };
    profile
        .library
        .iter()
        .filter(|a| rules.settings_unreadable(a, &ctx))
        .filter_map(|a| a.attribute("id").map(str::to_owned))
        .collect()
}

/// The lines of the Change Mode boxes that name modes the profile doesn't have. `named` reads the
/// modes a box's settings name (Change Mode's own rule, owned by the actions crate).
fn missing_mode_lines(
    profile: &Profile,
    graph: &FlowGraph,
    named: &dyn Fn(&Element) -> Vec<String>,
) -> Vec<BoxLine> {
    let missing_of: HashMap<BoxId, Vec<String>> = profile
        .library
        .iter()
        .filter_map(|a| {
            let missing: Vec<String> = named(a)
                .into_iter()
                .filter(|m| !profile.modes.iter().any(|known| &known.name == m))
                .collect();
            let id = a.attribute("id")?;
            (!missing.is_empty()).then(|| (id.to_owned(), missing))
        })
        .collect();
    let flagged: HashSet<BoxId> = missing_of.keys().cloned().collect();
    let mut lines = box_lines(graph, MISSING_MODE, &flagged);
    for line in &mut lines {
        for id in &line.boxes {
            for mode in &missing_of[id] {
                if !line.missing.contains(mode) {
                    line.missing.push(mode.clone());
                }
            }
        }
    }
    lines
}

/// The lines of the three box checks: the unreadable boxes' lines (none without `rules`), then
/// the lines of the boxes `no_mode` names, then those of the boxes whose `missing_modes` names a
/// mode the profile hasn't (both Change Mode's own rules, owned by the actions crate).
pub fn box_lines_of(
    profile: &Profile,
    rules: Option<&ActionRules>,
    no_mode: &dyn Fn(&Element) -> bool,
    missing_modes: &dyn Fn(&Element) -> Vec<String>,
) -> Vec<BoxLine> {
    let graph = FlowGraph::of(profile);
    let unreadable = rules
        .map(|r| unreadable_boxes(profile, r))
        .unwrap_or_default();
    let mut lines = box_lines(&graph, UNREADABLE, &unreadable);
    let empty: HashSet<BoxId> = profile
        .library
        .iter()
        .filter(|a| no_mode(a))
        .filter_map(|a| a.attribute("id").map(str::to_owned))
        .collect();
    lines.extend(box_lines(&graph, NO_MODE, &empty));
    lines.extend(missing_mode_lines(profile, &graph, missing_modes));
    lines.extend(unfinished_lines(profile, &graph, rules));
    lines
}

/// The [`UNFINISHED`] lines (L7 a): each binding that reaches an unfinished box (none without
/// `rules`) or whose start or reached boxes a loose leader is attached to, one line, the
/// unfinished boxes first in the order a press reaches them, then the loose leaders in the
/// profile's order; then the parts no binding reaches, one line per mode ([`unreached_lines`]).
fn unfinished_lines(
    profile: &Profile,
    graph: &FlowGraph,
    rules: Option<&ActionRules>,
) -> Vec<BoxLine> {
    let any_cut = graph
        .starts()
        .iter()
        .any(|s| graph.gate_cut(&s.start).is_some());
    if profile.leaders.is_empty() && rules.is_none() && !any_cut {
        return Vec::new();
    }
    let first_problem = |id: &str| {
        let rules = rules?;
        let action = profile.action(id)?;
        let first = rules.errors(action).into_iter().next()?;
        let name = crate::profile_model::box_name_or(action, |kind| {
            rules
                .name_of(kind)
                .map_or_else(|| kind.to_owned(), str::to_owned)
        });
        Some((name, first))
    };
    let mut lines: Vec<BoxLine> = graph
        .starts()
        .iter()
        .filter_map(|start| {
            let reached = graph.reach(&[start.start.as_str()]);
            let mut boxes = Vec::new();
            let mut names = Vec::new();
            let mut words = Vec::new();
            // A cut path says so first (44 a); its leader into the gate carries nothing.
            if let Some(line) = crate::doctor_profile::cut_gate_line(graph, start) {
                words.push(line);
                names.push(format!("gate leader of {}", start.start));
            }
            for id in &reached {
                if let Some((name, first)) = first_problem(id) {
                    words.push(format!("Unfinished box: {name} - {first}"));
                    names.push(name);
                    boxes.push(id.clone());
                }
            }
            let carries = |id: &str| id == start.start || reached.iter().any(|r| r == id);
            for leader in &profile.leaders {
                let at = match (&leader.out, &leader.into) {
                    (OutEnd::Point { from, .. }, _) => Some(from.as_str()),
                    (_, InEnd::Box(to)) => Some(to.as_str()),
                    _ => None,
                };
                if at.is_some_and(carries) {
                    words.push(crate::doctor_profile::loose_leader_line(
                        profile, graph, leader,
                    ));
                    names.push(format!("loose leader {}", leader.id));
                }
            }
            (!words.is_empty()).then(|| BoxLine {
                check: UNFINISHED,
                at: LineAt::Binding(start.clone()),
                boxes,
                names,
                missing: Vec::new(),
                words,
            })
        })
        .collect();
    lines.extend(unreached_lines(profile, graph, &first_problem));
    lines
}

/// The [`UNFINISHED`] lines of the parts no binding reaches (to-do 272 L25 a, the user:
/// "approved"): an unfinished box no start reaches and a loose leader on nothing a start carries,
/// one line per mode for its "in <mode>" row, the modes in the profile's order, the boxes in the
/// graph's order, then the leaders in the profile's. A box is in its lane's mode; a leader in the
/// mode of the box it is on; one with both ends free (or on a box with no lane) in the profile's
/// first mode, the one the map lists first.
fn unreached_lines(
    profile: &Profile,
    graph: &FlowGraph,
    first_problem: &dyn Fn(&str) -> Option<(String, String)>,
) -> Vec<BoxLine> {
    let starts: HashSet<&str> = graph.starts().iter().map(|s| s.start.as_str()).collect();
    let reached: HashSet<BoxId> = graph
        .starts()
        .iter()
        .flat_map(|s| graph.reach(&[s.start.as_str()]))
        .collect();
    let first_mode = profile
        .modes
        .first()
        .map(|m| m.name.clone())
        .unwrap_or_default();
    let mode_of = |id: &str| {
        graph
            .lane(id)
            .map_or_else(|| first_mode.clone(), |l| l.mode.clone())
    };
    let mut lines: Vec<BoxLine> = Vec::new();
    let mut add = |mode: String, word: String, name: String, id: Option<&BoxId>| {
        let at = match lines.iter().position(|l| l.mode() == Some(mode.as_str())) {
            Some(at) => at,
            None => {
                lines.push(BoxLine {
                    check: UNFINISHED,
                    at: LineAt::Mode(mode),
                    boxes: Vec::new(),
                    names: Vec::new(),
                    missing: Vec::new(),
                    words: Vec::new(),
                });
                lines.len() - 1
            }
        };
        let line = &mut lines[at];
        line.words.push(word);
        line.names.push(name);
        line.boxes.extend(id.cloned());
    };
    for id in graph.boxes().iter().filter(|id| !reached.contains(*id)) {
        if let Some((name, first)) = first_problem(id) {
            add(
                mode_of(id),
                format!("Unfinished box: {name} - {first}"),
                name,
                Some(id),
            );
        }
    }
    for leader in &profile.leaders {
        let on = match (&leader.out, &leader.into) {
            (OutEnd::Point { from, .. }, _) => Some(from.as_str()),
            (_, InEnd::Box(to)) => Some(to.as_str()),
            _ => None,
        };
        if on.is_some_and(|id| starts.contains(id) || reached.contains(id)) {
            continue;
        }
        add(
            on.map_or_else(|| first_mode.clone(), &mode_of),
            crate::doctor_profile::loose_leader_line(profile, graph, leader),
            format!("loose leader {}", leader.id),
            None,
        );
    }
    let order = |line: &BoxLine| {
        profile
            .modes
            .iter()
            .position(|m| Some(m.name.as_str()) == line.mode())
            .unwrap_or(usize::MAX)
    };
    lines.sort_by_key(order);
    lines
}

/// The [`WriteEnv`] Health and the Binding Flow Editor read a box's settings with: every key a
/// Condition or a Macro names is taken as there, and the Logical Device and OSC look-ups fall back
/// to the saved values. So a box is "can't be read" for what its file holds (a property missing
/// or bad), never for this PC's keyboard layout.
pub struct SettingsEnv;

impl WriteEnv for SettingsEnv {
    fn key_from_code(&self, scan_code: u32, is_extended: bool) -> Option<Key> {
        Some(Key::new("", scan_code, is_extended, 0))
    }
    fn key_from_name(&self, name: &str) -> Option<Key> {
        Some(Key::new(name, 0, false, 0))
    }
}

/// [`unreadable_boxes`] read with [`SettingsEnv`]: is this box one whose settings can't be read?
pub fn is_unreadable(model: &ProfileModel, action: &Element) -> bool {
    model
        .rules()
        .is_some_and(|rules| rules.settings_unreadable(action, &WriteCtx { env: &SettingsEnv }))
}

#[cfg(test)]
mod tests;
