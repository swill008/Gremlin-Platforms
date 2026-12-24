// SPDX-License-Identifier: GPL-3.0-only

//! `PackImport`: its limits, device lookups and the Logical Device / OSC checks before the plan.

use crate::event::InputType;
use crate::file_refs::Places;
use crate::library_copy::MissingLogical;
use crate::modules::is_output_name;
use crate::pack_refs::refs_of;
use crate::pack_refs::PackRef;
use crate::profile_model::actions::et_tostring;
use crate::profile_model::Controls;
use crate::profile_xml::parse_element;
use serde_json::Value;
use std::path::Path;

use super::*;

impl<'a> PackImport<'a> {
    /// What the target stick has: the live list while it is plugged in (unchanged), else the
    /// owner's whole stored list (D-OFFLINE-EDIT, 10 S22, 08 S117).
    pub(crate) fn target_limits(&self, guid: &str) -> Option<Controls> {
        device_limits(&self.store.live_devices(), guid)
            .or_else(|| self.store.unplugged_limits(guid))
    }

    pub fn new(store: &'a dyn PackStore, world: &'a dyn PackWorld) -> PackImport<'a> {
        PackImport {
            store,
            world,
            places: Places::default(),
        }
    }

    /// What the vJoy with this number has here (None: it isn't here).
    pub(super) fn vjoy_limits(&self, number: i64) -> Option<Controls> {
        if number == 0 {
            return None;
        }
        let live = self.store.live_devices();
        let vjoy = live.iter().find(|d| d.is_virtual && d.vjoy_id == number)?;
        device_limits(&live, &vjoy.guid)
    }

    pub(super) fn load(&self, pack: &str) -> Result<Loaded, String> {
        let bytes = std::fs::read(pack).map_err(|e| read_failure(&e, pack))?;
        read_zip(&bytes)
    }

    pub(super) fn direction_for(&self, name: &str) -> &'static str {
        self.direction_of(name, "")
    }

    /// `store.direction_for(name, guid)`: "dest" for an output device (or a file marked
    /// dest), else "source".
    pub fn direction_of(&self, name: &str, guid: &str) -> &'static str {
        if is_output_name(name) {
            return "dest";
        }
        let path = self.store.module_file(name, guid);
        let doc = std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| crate::pyjson::parse(&t).ok())
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default();
        if doc
            .get("direction")
            .map(py_str)
            .unwrap_or_default()
            .trim()
            .to_lowercase()
            == "dest"
        {
            "dest"
        } else {
            "source"
        }
    }

    pub(super) fn read_doc(&self, path: &Path) -> Option<Doc> {
        if !path.is_file() {
            return None;
        }
        let text = std::fs::read_to_string(path).ok()?;
        match crate::pyjson::parse(&text).ok()? {
            Value::Object(map) if !map.is_empty() => Some(map),
            _ => None,
        }
    }

    pub(super) fn guid_by_name(&self, name: &str, guid: &str) -> String {
        if !guid.is_empty() {
            return guid.to_owned();
        }
        self.store
            .match_known_device(name, "")
            .map(|m| m.guid)
            .unwrap_or_default()
    }

    /// The Logical Device inputs the actions name that aren't here, each once. One named
    /// without a number (an axis of a Merge Axis, by its permanent id) gets a free number.
    pub(super) fn missing_logical(&self, action_xml: &[String]) -> Vec<MissingLogical> {
        let here = |kind: &str, number: i64| {
            InputType::from_name(kind).is_ok_and(|t| self.world.logical_exists(t, number))
        };
        let mut missing: Vec<MissingLogical> = Vec::new();
        for found in action_xml.iter().flat_map(|block| refs_of(block)) {
            let PackRef::Logical { uid, kind, number } = found else {
                continue;
            };
            // A kind the Logical Device has no controls of is named by [`Self::unknown_logical`]
            // (C4), not made.
            if self.logical_is_here(&uid, &kind, number) || logical_kind(&kind).is_none() {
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

    /// Whether the Logical Device input a reference names is here: by its uid, else by its
    /// kind and number (none: the action names no input, nothing is missing).
    fn logical_is_here(&self, uid: &str, kind: &str, number: i64) -> bool {
        if !uid.is_empty() {
            return self.world.logical_by_uid(uid);
        }
        number == 0
            || InputType::from_name(kind).is_ok_and(|t| self.world.logical_exists(t, number))
    }

    /// C4 (Q3c): the Logical Device inputs the actions name by a kind that isn't one, or by a
    /// real kind the Logical Device has no controls of ("key", "mouse", "virtual-button"), and
    /// that aren't here by their uid; each once, as the report names them ("Knob 7"). They can't
    /// be made, so the actions do nothing; the rest of the import goes on. A reference with no
    /// kind at all is [`Self::untyped_logical`]'s.
    pub(super) fn unknown_logical(&self, action_xml: &[String]) -> Vec<String> {
        let mut named: Vec<String> = Vec::new();
        for found in action_xml.iter().flat_map(|block| refs_of(block)) {
            let PackRef::Logical { uid, kind, number } = found else {
                continue;
            };
            if kind.is_empty()
                || logical_kind(&kind).is_some()
                || self.logical_is_here(&uid, &kind, number)
            {
                continue;
            }
            let shown = match number {
                0 => format!("{} {uid}", capitalize(&kind)),
                number => format!("{} {number}", capitalize(&kind)),
            };
            if !named.contains(&shown) {
                named.push(shown);
            }
        }
        named
    }

    /// rv4-N6 (the lead's call): the Logical Device inputs the actions name with no type at all,
    /// that aren't here by their uid; each once: "Input 7" by its number, else "Input <uid>",
    /// else (no number and no uid) "an unnamed input". They can't be made, so the actions do
    /// nothing; the rest of the import goes on.
    pub(super) fn untyped_logical(&self, action_xml: &[String]) -> Vec<String> {
        let mut named: Vec<String> = Vec::new();
        for found in action_xml.iter().flat_map(|block| refs_of(block)) {
            let PackRef::Logical { uid, kind, number } = found else {
                continue;
            };
            if !kind.is_empty() || (!uid.is_empty() && self.world.logical_by_uid(&uid)) {
                continue;
            }
            let shown = match (number, uid.is_empty()) {
                (0, true) => "an unnamed input".to_owned(),
                (0, false) => format!("Input {uid}"),
                (number, _) => format!("Input {number}"),
            };
            if !named.contains(&shown) {
                named.push(shown);
            }
        }
        named
    }

    /// The OSC rows the input blocks are on or the actions name that OSC's
    /// file lacks.
    pub(super) fn missing_osc(
        &self,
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
            let (ident, _) = self.world.osc_resolve(by_uid, input_type, number);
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

    /// The Send OSC targets the actions name that aren't here (08 S120): the ones to add, the
    /// ones here under another id (the same name), and the names the file can't bring.
    pub(super) fn plan_osc_targets(&self, plan: &mut Plan, pack_targets: Option<&Value>) {
        let wanted: Vec<(String, String)> = plan
            .actions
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
        let here = self.world.osc_targets();
        for (id, stored_name) in wanted {
            if here.iter().any(|t| text(t, "id") == id)
                || plan.osc_target_moves.contains_key(&id)
                || plan.osc_targets.iter().any(|t| text(t, "id") == id)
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
                plan.osc_target_moves.insert(id, text(same, "id"));
            } else if let Some(row) = row {
                plan.osc_targets.push(row.clone());
            } else {
                let shown = if name.is_empty() { id } else { name };
                if !plan.lost_osc_targets.contains(&shown) {
                    plan.lost_osc_targets.push(shown);
                }
            }
        }
    }

    /// The other devices the file's actions use (08 S117), by name, or by id when this PC
    /// doesn't know them. The device the import goes onto is not another one.
    pub(super) fn other_device_names(&self, plan: &Plan, target_guid: &str) -> Vec<String> {
        let target = parse_guid(target_guid).unwrap_or_default();
        plan.other_devices
            .iter()
            .filter(|id| **id != target)
            .map(|id| {
                self.store
                    .match_known_device("", id)
                    .map(|known| known.name)
                    .filter(|name| !name.trim().is_empty())
                    .unwrap_or_else(|| id.clone())
            })
            .collect()
    }

    /// OSC input blocks on their inputs' current type and number
    /// (by permanent id); ones OSC's file doesn't have are left out (named).
    pub(super) fn resolve_osc_inputs(&self, inputs: &[String]) -> (Vec<String>, Vec<String>) {
        let mut out = Vec::new();
        let mut left = Vec::new();
        for block in inputs {
            let Ok(mut node) = parse_element(block) else {
                out.push(block.clone());
                continue;
            };
            if !is_osc_block(&node) {
                out.push(block.clone());
                continue;
            }
            let uid = osc_uid_of_block(&node);
            let Some((kind, number)) = input_ref(&node) else {
                out.push(block.clone());
                continue;
            };
            let number_i = i64::try_from(number).unwrap_or(i64::MAX);
            let (ident, found) = self.world.osc_resolve(uid.as_deref(), kind, number_i);
            match (ident, found) {
                (Some((ident_type, ident_id)), Some(found)) => {
                    set_osc_ref(&mut node, &ident_type, ident_id, &found);
                    out.push(et_tostring(&node));
                }
                _ => {
                    let word = capitalize(&find_text(&node, "input-type").unwrap_or_default());
                    left.push(format!("{word} {number}"));
                }
            }
        }
        (out, left)
    }
}

/// The kind of a Logical Device control a reference names: an axis, a button or a hat, the
/// only kinds the Logical Device has (`LogicalRows::create`); None for any other.
fn logical_kind(kind: &str) -> Option<InputType> {
    InputType::from_name(kind).ok().filter(|t| {
        matches!(
            t,
            InputType::JoystickAxis | InputType::JoystickButton | InputType::JoystickHat
        )
    })
}
