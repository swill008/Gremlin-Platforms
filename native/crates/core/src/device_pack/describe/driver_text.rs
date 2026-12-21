// SPDX-License-Identifier: GPL-3.0-only

//! The drivers a pack's actions need and the notes for what is missing.

use super::super::*;

/// The action blocks a file's wires hold.
pub(super) fn action_blocks(wires: &Doc) -> Vec<String> {
    wires
        .get("actions")
        .and_then(Value::as_array)
        .map(|a| a.iter().map(py_str).collect())
        .unwrap_or_default()
}

/// `_needs`: the vJoy devices these actions send to, and whether one sends to Xbox: every
/// action that names a vJoy or a pad counts, not only Map to vJoy (08 S117). `Err`: an action
/// block that is not XML (the window shows an error for it).
pub fn needs(action_xml: &[String]) -> Result<(BTreeSet<i64>, bool), String> {
    let mut vjoys = BTreeSet::new();
    let mut xbox = false;
    for block in action_xml {
        parse_element(block).map_err(|e| {
            crate::device_pack::xml_error::parse_error_text(block).unwrap_or_else(|| e.to_string())
        })?;
        for named in crate::pack_refs::refs_of(block) {
            match named {
                crate::pack_refs::PackRef::Vjoy(n) => {
                    vjoys.insert(n);
                }
                crate::pack_refs::PackRef::Xbox(_) => xbox = true,
                _ => {}
            }
        }
    }
    Ok((vjoys, xbox))
}

/// The file's actions as they will be after the outputs move: each vJoy an action names
/// follows its output, Macro steps and Conditions too (08 S118).
pub(in crate::device_pack) fn moved_actions(actions: &[String], moves: &RefMoves) -> Vec<String> {
    actions
        .iter()
        .map(|block| crate::pack_refs::rewrite(block, moves))
        .collect()
}

/// `driver_notes`: what is missing for these outputs to work: the vJoy driver, a vJoy
/// device it doesn't have, the Xbox driver (ViGEmBus).
pub fn driver_notes(world: &dyn PackWorld, vjoys: &BTreeSet<i64>, xbox: bool) -> Vec<String> {
    let mut notes = Vec::new();
    if !vjoys.is_empty() {
        let (problem, hint) = world.vjoy_driver_problem();
        if !problem.is_empty() {
            notes.push(format!(
                "{problem} Actions that send to vJoy won't work. {hint}"
            ));
        } else {
            let absent: Vec<i64> = vjoys
                .iter()
                .copied()
                .filter(|n| !world.vjoy_exists(*n))
                .collect();
            if !absent.is_empty() {
                let names: Vec<String> = absent.iter().map(|n| format!("vJoy {n}")).collect();
                let verb = if absent.len() == 1 { "isn't" } else { "aren't" };
                notes.push(format!(
                    "{} {verb} set up in the vJoy driver, so actions that send to it won't work. \
                     Add it in Tools › Drivers.",
                    names.join(", ")
                ));
            }
        }
    }
    let (problem, hint) = if xbox {
        world.xbox_driver_problem()
    } else {
        (String::new(), String::new())
    };
    if !problem.is_empty() {
        notes.push(format!(
            "{problem} Actions that send to Xbox won't work. {hint}"
        ));
    }
    notes
}
