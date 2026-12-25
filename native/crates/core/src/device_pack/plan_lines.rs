// SPDX-License-Identifier: GPL-3.0-only

//! The line builders the plan before an import and the plan before inserting a flow share
//! (08 S64, S149; contract D, D-Q1 a): the Logical Device inputs and the OSC inputs the actions
//! name that aren't here, the Send OSC targets to add or to move, and the other devices by name.
//! Free functions over the two ports, so [`PackImport`]'s methods and a flow's plan read the
//! same answers.

use crate::event::InputType;
use crate::library_copy::MissingLogical;
use crate::pack_refs::refs_of;
use crate::pack_refs::PackRef;
use crate::profile_xml::parse_element;
use serde_json::Value;
use std::collections::BTreeMap;

use super::*;

/// Whether the Logical Device input a reference names is here: by its uid, else by its
/// kind and number (none: the action names no input, nothing is missing).
pub(crate) fn logical_is_here(world: &dyn PackWorld, uid: &str, kind: &str, number: i64) -> bool {
    if !uid.is_empty() {
        return world.logical_by_uid(uid);
    }
    number == 0 || InputType::from_name(kind).is_ok_and(|t| world.logical_exists(t, number))
}

/// The Logical Device inputs the actions name that aren't here, each once. One named
/// without a number (an axis of a Merge Axis, by its permanent id) gets a free number.
pub(crate) fn missing_logical(world: &dyn PackWorld, action_xml: &[String]) -> Vec<MissingLogical> {
    let here = |kind: &str, number: i64| {
        InputType::from_name(kind).is_ok_and(|t| world.logical_exists(t, number))
    };
    let mut missing: Vec<MissingLogical> = Vec::new();
    for found in action_xml.iter().flat_map(|block| refs_of(block)) {
        let PackRef::Logical { uid, kind, number } = found else {
            continue;
        };
        // A kind the Logical Device has no controls of is named by `unknown_logical` (C4), not made.
        if logical_is_here(world, &uid, &kind, number)
            || super::lookups::logical_kind(&kind).is_none()
        {
            continue;
        }
        let same = missing.iter().position(|(k, n, u)| {
            (!uid.is_empty() && *u == uid)
                || (*k == kind && *n == number && (uid.is_empty() || u.is_empty()))
        });
        match same {
            Some(at) => {
                if missing[at].1 == 0 {
                    missing[at].1 = number;
                }
                if missing[at].2.is_empty() {
                    missing[at].2 = uid;
                }
            }
            None => missing.push((kind, number, uid)),
        }
    }
    for at in 0..missing.len() {
        if missing[at].1 == 0 {
            let kind = missing[at].0.clone();
            let taken = |n: i64| missing.iter().any(|(k, m, _)| *k == kind && *m == n);
            let free = (1..=999_i64).find(|n| !taken(*n) && !here(&kind, *n));
            missing[at].1 = free.unwrap_or(1);
        }
    }
    missing
}

/// The OSC rows the input blocks are on or the actions name that OSC's
/// file lacks.
pub(crate) fn missing_osc(
    world: &dyn PackWorld,
    inputs: &[String],
    action_xml: &[String],
    pack_rows: Option<&Value>,
) -> Vec<Doc> {
    let mut wanted: Vec<(String, String, i64)> = Vec::new();
    for block in inputs {
        let Ok(node) = parse_element(block) else {
            continue;
        };
        if !is_osc_block(&node) {
            continue;
        }
        let Some((_, number)) = input_ref(&node) else {
            continue;
        };
        wanted.push((
            osc_uid_of_block(&node).unwrap_or_default(),
            find_text(&node, "input-type").unwrap_or_default(),
            i64::try_from(number).unwrap_or(i64::MAX),
        ));
    }
    for found in action_xml.iter().flat_map(|block| refs_of(block)) {
        if let PackRef::Osc { uid, kind, number } = found {
            if !uid.is_empty() || number != 0 {
                wanted.push((uid, kind, number));
            }
        }
    }
    let rows: Vec<&Doc> = pack_rows
        .and_then(Value::as_array)
        .map(|rows| rows.iter().filter_map(Value::as_object).collect())
        .unwrap_or_default();
    let mut missing: Vec<Doc> = Vec::new();
    for (uid, kind, number) in wanted {
        let Ok(input_type) = InputType::from_name(&kind) else {
            continue;
        };
        let by_uid = (!uid.is_empty()).then_some(uid.as_str());
        let (ident, _) = world.osc_resolve(by_uid, input_type, number);
        if ident.is_some() {
            continue;
        }
        let is_it = |row: &Doc| {
            let held = row.get("uid").map(py_str);
            by_uid.is_some() && held.as_deref() == by_uid
        };
        let row = match rows.iter().rev().copied().find(|row| is_it(row)) {
            Some(row) => row.clone(),
            None => {
                let mut row = Doc::new();
                row.insert("uid".into(), by_uid.map_or(Value::Null, Value::from));
                row.insert("type".into(), kind.into());
                row.insert("id".into(), number.into());
                row.insert("label".into(), "".into());
                row
            }
        };
        if !missing.iter().any(|held| *held == row || is_it(held)) {
            missing.push(row);
        }
    }
    missing
}

/// The Send OSC targets the actions name that aren't here (08 S120): the ones to add
/// (`adds`), the ones here under another id, the same name (`moves`: the file's id, the id
/// here), and the names the file can't bring (`lost`). What the three hold already counts.
pub(crate) fn plan_osc_targets(
    world: &dyn PackWorld,
    actions: &[String],
    pack_targets: Option<&Value>,
    moves: &mut BTreeMap<String, String>,
    adds: &mut Vec<Doc>,
    lost: &mut Vec<String>,
) {
    let wanted: Vec<(String, String)> = actions
        .iter()
        .flat_map(|block| refs_of(block))
        .filter_map(|found| match found {
            PackRef::OscTarget { id, name } => Some((id, name)),
            _ => None,
        })
        .collect();
    if wanted.is_empty() {
        return;
    }
    let text = |row: &Doc, key: &str| row.get(key).map(py_str).unwrap_or_default();
    let plain = |name: &str| crate::pytext::casefold(&collapse(name));
    let here = world.osc_targets();
    for (id, stored_name) in wanted {
        if here.iter().any(|t| text(t, "id") == id)
            || moves.contains_key(&id)
            || adds.iter().any(|t| text(t, "id") == id)
        {
            continue;
        }
        let row = pack_targets
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_object)
            .find(|t| text(t, "id") == id);
        let name = first_text(&[
            row.and_then(|r| r.get("name")),
            Some(&Value::from(stored_name)),
        ]);
        let same = here
            .iter()
            .find(|t| !plain(&name).is_empty() && plain(&text(t, "name")) == plain(&name));
        if let Some(same) = same {
            moves.insert(id, text(same, "id"));
        } else if let Some(row) = row {
            adds.push(row.clone());
        } else {
            let shown = if name.is_empty() { id } else { name };
            if !lost.contains(&shown) {
                lost.push(shown);
            }
        }
    }
}

/// The other devices the actions use (08 S117), by name, or by id when this PC
/// doesn't know them. The device the import goes onto is not another one.
pub(crate) fn other_device_names(
    store: &dyn PackStore,
    other_devices: &[String],
    target_guid: &str,
) -> Vec<String> {
    let target = parse_guid(target_guid).unwrap_or_default();
    other_devices
        .iter()
        .filter(|id| **id != target)
        .map(|id| {
            store
                .match_known_device("", id)
                .map(|known| known.name)
                .filter(|name| !name.trim().is_empty())
                .unwrap_or_else(|| id.clone())
        })
        .collect()
}

// ---- what the plan before inserting a flow reads too (16 S194-S197, 08 S149) ---------------

/// An input a link is used at, for [`Facts::link`] (the control a flow is inserted onto).
pub(crate) use super::facts::Place as LinkPlace;

/// The sound an action names is on this PC (the import's own rule, `sound_file_here`).
pub(crate) fn sound_here(store: &dyn PackStore, world: &dyn PackWorld, path: &str) -> bool {
    PackImport::new(store, world)
        .sound_file_here(path)
        .is_some()
}

/// What the vJoy with this number has here (None: it isn't here), as the import reads it.
pub(crate) fn vjoy_controls(
    store: &dyn PackStore,
    world: &dyn PackWorld,
    number: i64,
) -> Option<crate::profile_model::Controls> {
    PackImport::new(store, world).vjoy_limits(number)
}

/// A row's text as the import reads it (`first_text`): "" when it has none.
pub(crate) fn row_text(row: &Doc, key: &str) -> String {
    first_text(&[row.get(key)])
}

/// "Button", "Axis": a kind word as the import's lines start it.
pub(crate) fn kind_word(kind: &str) -> String {
    capitalize(kind)
}
