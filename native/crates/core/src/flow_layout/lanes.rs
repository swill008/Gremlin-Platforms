// SPDX-License-Identifier: GPL-3.0-only

//! Which modes a view walks and which bindings live in each (16 S63, S69, S121), and the
//! bindings a mode runs from its parent modes (16 S73, S74).

use std::collections::{HashMap, HashSet};

use super::{LayoutInput, Picked, Shown};
use crate::flow::StartRef;
use crate::profile_model::normalize_uuid;
use crate::profile_xml::Mode;

/// One mode a view walks.
pub(super) struct ShownMode {
    pub(super) mode: String,
    /// The shown bindings that live in the mode, grouped by device (16 S99; the central gates
    /// contract 2.2): the devices in the order of their first binding in the profile, each
    /// device's bindings in the profile's order.
    pub(super) starts: Vec<StartRef>,
    /// The parents' bindings the mode runs (16 S73), in the profile's order.
    pub(super) inherited: Vec<StartRef>,
}

/// The modes `input.shown` walks, in Manage Modes' order (16 S69): every mode, in every view
/// (each view is the view of everything with the rest left out, `keep_shown`), but the Overview
/// with parts unchecked ([`Shown::Picked`]) walks the view of everything's modes less the unchecked
/// ones. A mode a shown binding lives in that the mode list doesn't name comes after the listed
/// ones, as does, in the view of everything and the Overview, the `<lane mode>` of a lane box (a
/// box with a `<lane>`, reached by a connection or not). Each mode's bindings are grouped by device, the devices in the order of
/// their first binding in the profile (lead's call L1), so a gate drawn once for a device's
/// paths holds them together; a mode whose bindings already come device by device keeps the
/// profile's order.
pub(super) fn shown_modes(input: &LayoutInput) -> Vec<ShownMode> {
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
    for mode in input.modes {
        add_mode(&mut modes, &mode.name);
    }
    let overview = matches!(input.shown, Shown::Everything | Shown::Picked(_));
    // The Overview's modes are the view of everything's: a mode whose bindings are all unchecked
    // is still walked (its unbound items may be shown).
    let moded: &[StartRef] = if overview {
        input.graph.starts()
    } else {
        &starts
    };
    for start in moded {
        add_mode(&mut modes, &start.mode);
    }
    if overview {
        for id in input.graph.boxes() {
            if let Some(lane) = input.lanes.get(id) {
                add_mode(&mut modes, &lane.mode);
            }
        }
    }
    modes.retain(|mode| !hides_mode(&input.shown, mode));
    modes
        .into_iter()
        .map(|mode| ShownMode {
            starts: starts
                .iter()
                .filter(|start| start.mode == mode)
                .cloned()
                .collect(),
            inherited: inherited(input, &mode),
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
        Shown::Picked(picked) => {
            picked_shows(picked, &start.device, &control_text(start), &start.mode)
        }
    }
}

/// True when the Overview with parts unchecked draws this control's items in `mode` (the View
/// pass, 2026-12-25): its device, the control and the mode are all checked. Devices are compared
/// with `normalize_uuid`; `control` is as the `BindingId` writes it.
pub(super) fn picked_shows(picked: &Picked, device: &str, control: &str, mode: &str) -> bool {
    let device = normalize_uuid(device);
    !picked
        .devices
        .iter()
        .any(|hidden| normalize_uuid(hidden) == device)
        && !picked
            .controls
            .iter()
            .any(|(of, hidden)| hidden == control && normalize_uuid(of) == device)
        && !picked.modes.iter().any(|hidden| hidden == mode)
}

/// True when the view leaves `mode` out whole: an unchecked mode of the Overview.
pub(super) fn hides_mode(shown: &Shown, mode: &str) -> bool {
    matches!(shown, Shown::Picked(picked) if picked.modes.iter().any(|hidden| hidden == mode))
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
