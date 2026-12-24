// SPDX-License-Identifier: GPL-3.0-only

//! `PackImport`: its limits, device lookups and the Logical Device / OSC checks before the plan.

use crate::file_refs::Places;
use crate::library_copy::MissingLogical;
use crate::modules::is_output_name;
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
        super::plan_lines::missing_logical(self.world, action_xml)
    }

    /// Whether the Logical Device input a reference names is here: by its uid, else by its
    /// kind and number (none: the action names no input, nothing is missing).
    fn logical_is_here(&self, uid: &str, kind: &str, number: i64) -> bool {
        super::plan_lines::logical_is_here(self.world, uid, kind, number)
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
        super::plan_lines::missing_osc(self.world, inputs, action_xml, pack_rows)
    }

    /// The Send OSC targets the actions name that aren't here (08 S120): the ones to add, the
    /// ones here under another id (the same name), and the names the file can't bring.
    pub(super) fn plan_osc_targets(&self, plan: &mut Plan, pack_targets: Option<&Value>) {
        super::plan_lines::plan_osc_targets(
            self.world,
            &plan.actions,
            pack_targets,
            &mut plan.osc_target_moves,
            &mut plan.osc_targets,
            &mut plan.lost_osc_targets,
        );
    }

    /// The other devices the file's actions use (08 S117), by name, or by id when this PC
    /// doesn't know them. The device the import goes onto is not another one.
    pub(super) fn other_device_names(&self, plan: &Plan, target_guid: &str) -> Vec<String> {
        super::plan_lines::other_device_names(self.store, &plan.other_devices, target_guid)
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
pub(super) fn logical_kind(kind: &str) -> Option<InputType> {
    InputType::from_name(kind).ok().filter(|t| {
        matches!(
            t,
            InputType::JoystickAxis | InputType::JoystickButton | InputType::JoystickHat
        )
    })
}
