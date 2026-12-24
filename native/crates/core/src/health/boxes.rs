// SPDX-License-Identifier: GPL-3.0-only

//! Health's box lines (01 S197; 16 S5; 04 S46): a box of a known kind whose settings can't be
//! read (kept as written and not run, 16 S5), and a Change Mode that needs a mode and has none
//! (kept and saved, it does nothing, 04 S46). Each is one line per binding that reaches such a
//! box, on the binding's row, as the loop line is ([`super::loops`]); both count in the
//! toolbar's number. This module is the one owner of both lines' texts.

use std::collections::HashSet;

use crate::action_registry;
use crate::flow::{BoxId, FlowGraph, StartRef};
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

/// One binding that reaches a box a box check flags.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoxLine {
    /// [`UNREADABLE`] or [`NO_MODE`].
    pub check: &'static str,
    pub start: StartRef,
    /// The flagged boxes it reaches, each once, in the order a press first reaches them.
    pub boxes: Vec<BoxId>,
    /// The same boxes by their shown names (`action_registry::shown_name`).
    pub names: Vec<String>,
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
                start: start.clone(),
                boxes,
                names,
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

/// The lines of both box checks: the unreadable boxes' lines (none without `rules`), then the
/// lines of the boxes `no_mode` names (Change Mode's own rule, owned by the actions crate).
pub fn box_lines_of(
    profile: &Profile,
    rules: Option<&ActionRules>,
    no_mode: &dyn Fn(&Element) -> bool,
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
