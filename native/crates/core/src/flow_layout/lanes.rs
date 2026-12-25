// SPDX-License-Identifier: GPL-3.0-only

//! Which lanes a view draws and which bindings live in each (16 S63, S69, S121), and the
//! bindings a lane runs from its parent modes (16 S73, S74).

use std::collections::{HashMap, HashSet};

use super::{LayoutInput, Shown};
use crate::flow::StartRef;
use crate::profile_model::normalize_uuid;
use crate::profile_xml::Mode;

/// One lane a view draws.
pub(super) struct ShownLane {
    pub(super) mode: String,
    /// The shown bindings that live in the mode, grouped by device (16 S99; the central gates
    /// contract 2.2): the devices in the order of their first binding in the profile, each
    /// device's bindings in the profile's order.
    pub(super) starts: Vec<StartRef>,
    /// The parents' bindings the mode runs (16 S73), in the profile's order.
    pub(super) inherited: Vec<StartRef>,
}

/// The lanes `input.shown` draws, in Manage Modes' order (16 S69). The views of everything and
/// of one control draw every mode (16 S63); a row's hover picture draws only its binding's
/// lane (16 S121). A mode a shown binding lives in that the mode list doesn't name gets a lane
/// after the listed ones, as does, in the view of everything, the `<lane mode>` of a lane box
/// (a box with a `<lane>`, reached by a connection or not). Each lane's bindings are grouped by
/// device, the devices in the order of their first binding in the profile (lead's call L1), so
/// a gate drawn once for a device's paths holds them together; a lane whose bindings already
/// come device by device keeps the profile's order.
pub(super) fn shown_lanes(input: &LayoutInput) -> Vec<ShownLane> {
    let mut first_of: HashMap<String, usize> = HashMap::new();
    for (index, start) in input.graph.starts().iter().enumerate() {
        first_of
            .entry(normalize_uuid(&start.device))
            .or_insert(index);
    }
    let mut starts: Vec<StartRef> = input
        .graph
        .starts()
        .iter()
        .filter(|start| shows(&input.shown, start))
        .cloned()
        .collect();
    starts.sort_by_key(|start| first_of.get(&normalize_uuid(&start.device)).copied());
    let mut modes: Vec<String> = Vec::new();
    let hover = matches!(input.shown, Shown::Binding { .. });
    if !hover {
        for mode in input.modes {
            add_mode(&mut modes, &mode.name);
        }
    }
    for start in &starts {
        add_mode(&mut modes, &start.mode);
    }
    if input.shown == Shown::Everything {
        for id in input.graph.boxes() {
            if let Some(lane) = input.lanes.get(id) {
                add_mode(&mut modes, &lane.mode);
            }
        }
    }
    modes
        .into_iter()
        .map(|mode| ShownLane {
            starts: starts
                .iter()
                .filter(|start| start.mode == mode)
                .cloned()
                .collect(),
            inherited: if hover {
                Vec::new()
            } else {
                inherited(input, &mode)
            },
            mode,
        })
        .collect()
}

/// True when the view draws this binding.
pub(super) fn shows(shown: &Shown, start: &StartRef) -> bool {
    match shown {
        Shown::Everything => true,
        Shown::Control { device, control } => {
            start.device == *device && (control.is_empty() || control_text(start) == *control)
        }
        Shown::Binding { start: id } => start.start == *id,
    }
}

/// A start's control as the `BindingId` writes it: "button 3", "axis 1", "key 285".
pub(super) fn control_text(start: &StartRef) -> String {
    control_text_of(&start.input_type, &start.input_id)
}

/// A control as the `BindingId` writes it, from its type and number as the file spells them.
pub(super) fn control_text_of(input_type: &str, input_id: &str) -> String {
    format!("{} {}", input_type.trim(), input_id.trim())
}

fn add_mode(modes: &mut Vec<String>, mode: &str) {
    if !mode.is_empty() && !modes.iter().any(|known| known == mode) {
        modes.push(mode.to_owned());
    }
}

/// The shown bindings of `mode`'s parents that run in it (16 S73): for each control the mode
/// has no binding of its own for, the bindings of the nearest parent that has some.
fn inherited(input: &LayoutInput, mode: &str) -> Vec<StartRef> {
    let all = input.graph.starts();
    let controls_of = |of: &str| -> HashSet<(String, String)> {
        all.iter()
            .filter(|start| start.mode == of)
            .map(|start| (start.device.clone(), control_text(start)))
            .collect()
    };
    let mut covered = controls_of(mode);
    let mut found = Vec::new();
    for parent in ancestors(input.modes, mode) {
        for start in all
            .iter()
            .filter(|start| start.mode == parent && shows(&input.shown, start))
        {
            if !covered.contains(&(start.device.clone(), control_text(start))) {
                found.push(start.clone());
            }
        }
        covered.extend(controls_of(parent.as_str()));
    }
    found
}

/// The modes `mode` inherits from, nearest first; a loop of parents ends where it comes round.
fn ancestors<'a>(modes: &'a [Mode], mode: &'a str) -> Vec<String> {
    let mut seen: HashSet<&str> = HashSet::from([mode]);
    let mut found = Vec::new();
    let mut at = mode;
    while let Some(parent) = modes
        .iter()
        .find(|known| known.name == at)
        .and_then(|known| known.parent.as_deref())
    {
        if !seen.insert(parent) {
            break;
        }
        found.push(parent.to_owned());
        at = parent;
    }
    found
}
