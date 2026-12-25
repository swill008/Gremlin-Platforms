// SPDX-License-Identifier: GPL-3.0-only

//! `PackImport::merge_module`: the module file after the selected pieces replace what is here.

use crate::modules::is_output_name;
use crate::modules::Curve;
use crate::profile_model::Controls;
use crate::references::axis_name_in;
use serde_json::Value;
use std::collections::BTreeSet;
use std::collections::HashSet;

use super::*;

impl<'a> PackImport<'a> {
    pub(super) fn is_kind(&self, guid: &str, kind: &str) -> bool {
        !guid.is_empty() && self.store.device_kind(guid, "") == kind
    }

    /// The module file after the selected pieces replace what is here
    /// (checked controls are added, 08 Q3). `limits`: the controls the device has (None:
    /// not known); others are left out.
    #[allow(clippy::too_many_arguments)]
    pub fn merge_module(
        &self,
        existing: Option<&Doc>,
        incoming: &Doc,
        chosen: &HashSet<String>,
        prefix: &str,
        name: &str,
        guid: &str,
        limits: Option<&Controls>,
    ) -> Result<(Doc, Vec<String>), String> {
        let pack = dict_of(incoming.get("pack"));
        let exported = first_text(&[pack.get("exportedName")]);
        let exported = if exported.is_empty() {
            name.to_owned()
        } else {
            exported
        };
        let direction = doc_direction(incoming, &exported);
        let mut base = match existing {
            Some(doc) => doc.clone(),
            None => skeleton(name, direction, guid),
        };
        base.insert("kind".into(), "control.hardware".into());
        base.insert("device".into(), name.into());
        base.insert(
            "direction".into(),
            if direction == "dest" {
                "dest"
            } else {
                "source"
            }
            .into(),
        );
        if !guid.is_empty() && !is_output_name(name) {
            base.insert("boundName".into(), name.into());
            base.insert("boundGuidLocal".into(), guid.into());
        }
        let has = |piece: &str| chosen.contains(&format!("{prefix}{piece}"));
        let mut notes: Vec<String> = Vec::new();
        // `_claim(base)` is the file's own dict, or a new one when the file has none (OSC's and
        // the Logical Device's files never hold one). Unlike the old program, a new one is
        // written when the import brings a checked control or a name (C1: never a silent loss).
        let attached = base.get("claim").is_some_and(Value::is_object);
        let mut claim = dict_of(base.get("claim"));
        for key in ["buttons", "axes", "hats", "keys"] {
            claim
                .entry(key.to_owned())
                .or_insert_with(|| Value::Array(Vec::new()));
        }
        claim
            .entry("friendly".to_owned())
            .or_insert_with(|| Value::Object(Doc::new()));
        let (mut buttons, mut axes, mut hats) = {
            let probe = {
                let mut d = Doc::new();
                d.insert("claim".into(), Value::Object(claim.clone()));
                d
            };
            checked_ids(&probe)
        };
        let (mut in_buttons, mut in_axes, mut in_hats) = checked_ids(incoming);
        if let (Some(limits), true) = (limits, has("checks")) {
            let allowed = |kind: &str, own: &BTreeSet<i64>| -> HashSet<i64> {
                match limits.get(kind) {
                    Some(set) => set.clone(),
                    None => own.iter().copied().collect(),
                }
            };
            let (hb, ha, hh) = (
                allowed("button", &in_buttons),
                allowed("axis", &in_axes),
                allowed("hat", &in_hats),
            );
            let mut left_out: Vec<String> = Vec::new();
            left_out.extend(
                in_buttons
                    .iter()
                    .filter(|n| !hb.contains(n))
                    .map(|n| format!("Button {n}")),
            );
            left_out.extend(
                in_axes
                    .iter()
                    .filter(|n| !ha.contains(n))
                    .map(|n| axis_name_in(incoming, *n)),
            );
            left_out.extend(
                in_hats
                    .iter()
                    .filter(|n| !hh.contains(n))
                    .map(|n| format!("Hat {n}")),
            );
            in_buttons.retain(|n| hb.contains(n));
            in_axes.retain(|n| ha.contains(n));
            in_hats.retain(|n| hh.contains(n));
            if !left_out.is_empty() {
                notes.push(format!(
                    "Left out controls that {name} doesn't have: {}.",
                    left_out.join(", ")
                ));
            }
        }
        if has("checks") {
            buttons.extend(in_buttons);
            axes.extend(in_axes);
            hats.extend(in_hats);
            // Keys are added to the ones here, in the order they have been saved in; a
            // Keyboard file saved with none selected keeps that.
            let (mut keys, mut chosen_keys) = checked_keys(&{
                let mut d = Doc::new();
                d.insert("claim".into(), Value::Object(claim.clone()));
                d
            });
            let (in_keys, in_chosen) = checked_keys(incoming);
            for key in in_keys {
                if !keys.contains(&key) {
                    keys.push(key);
                }
            }
            chosen_keys = chosen_keys || in_chosen;
            claim.insert(
                "keys".into(),
                Value::Array(keys.into_iter().map(Value::from).collect()),
            );
            if chosen_keys {
                claim.insert("keysChosen".into(), true.into());
            }
        }
        claim.insert("buttons".into(), ids_value(&buttons));
        claim.insert("axes".into(), ids_value(&axes));
        claim.insert("hats".into(), ids_value(&hats));
        let incoming_names = dict_of(dict_of(incoming.get("claim")).get("friendly"));
        notes.extend(old_button_names_line(&incoming_names));
        if has("names") {
            let mut written = 0;
            let mut skipped = 0;
            let friendly = claim
                .entry("friendly".to_owned())
                .or_insert_with(|| Value::Object(Doc::new()));
            if !friendly.is_object() {
                *friendly = Value::Object(Doc::new());
            }
            let friendly = friendly.as_object_mut().unwrap_or_else(|| unreachable!());
            for (kind, allowed) in [("button", &buttons), ("axis", &axes), ("hat", &hats)] {
                for (key, label) in &incoming_names {
                    let Some(rest) = key.strip_prefix(&format!("{kind}:")) else {
                        continue;
                    };
                    let Some(number) = py_int(&Value::String(rest.to_owned())) else {
                        continue;
                    };
                    if !allowed.contains(&number) {
                        skipped += 1;
                        continue;
                    }
                    friendly.insert(format!("{kind}:{number}"), label.clone());
                    written += 1;
                }
            }
            if self.is_kind(guid, "osc") {
                for (key, label) in &incoming_names {
                    if key.starts_with(OSC_NAME) {
                        friendly.insert(key.clone(), label.clone());
                        written += 1;
                    }
                }
            }
            for (key, label) in &incoming_names {
                if key.starts_with(KEY_NAME) {
                    friendly.insert(key.clone(), label.clone());
                    written += 1;
                }
            }
            if skipped > 0 {
                notes.push("Names for controls you didn't select were left out.".into());
            }
            if written == 0 && skipped > 0 {
                notes.push(
                    "No names were imported, because none of their controls were selected.".into(),
                );
            }
        }
        if has("calibration") {
            if let Some(incoming_cal) = incoming.get("calibration").and_then(Value::as_object) {
                let mut stored = dict_of(base.get("calibration"));
                let mut unusable: Vec<String> = Vec::new();
                let mut not_checked: Vec<String> = Vec::new();
                for (key, value) in incoming_cal {
                    let Some(number) = py_int(&Value::String(key.clone())) else {
                        continue;
                    };
                    if !axes.contains(&number) {
                        not_checked.push(axis_name_in(incoming, number));
                        continue;
                    }
                    if Curve::from_value(value).is_none() {
                        unusable.push(axis_name_in(incoming, number));
                        continue;
                    }
                    stored.insert(number.to_string(), value.clone());
                }
                if !not_checked.is_empty() {
                    notes.push(format!(
                        "Calibration for axes you didn't select was left out: {}.",
                        not_checked.join(", ")
                    ));
                }
                if !unusable.is_empty() {
                    notes.push(format!(
                        "Calibration that can't be used was left out: {}.",
                        unusable.join(", ")
                    ));
                }
                base.insert("calibration".into(), Value::Object(stored));
            }
        }
        if has("view") {
            if let Some(view) = incoming.get("view").filter(|v| v.is_object()) {
                base.insert("view".into(), view.clone());
                let mut missing: BTreeSet<i64> = BTreeSet::new();
                for key in ["padAX", "padAY", "padBX", "padBY"] {
                    let Some(number) = view.get(key).and_then(py_int) else {
                        continue;
                    };
                    if number != 0 && !axes.contains(&number) {
                        missing.insert(number);
                    }
                }
                if let Some(meters) = view
                    .get("meters")
                    .filter(|v| truthy(v))
                    .and_then(Value::as_array)
                {
                    for item in meters {
                        let Some(number) = py_int(item) else { continue };
                        if number != 0 && !axes.contains(&number) {
                            missing.insert(number);
                        }
                    }
                }
                if !missing.is_empty() {
                    let noun = if missing.len() == 1 {
                        "that axis"
                    } else {
                        "those axes"
                    };
                    notes.push(format!(
                        "The Output View Appearance uses {}, but you didn't select {noun}.",
                        missing
                            .into_iter()
                            .map(|n| axis_name_in(incoming, n))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ));
                }
            }
        }
        if has("groups") {
            if let Some(layout) = incoming.get(LAYOUT_KEY).filter(|v| v.is_object()) {
                base.insert(LAYOUT_KEY.into(), normalize_layout(layout));
            }
        }
        let in_image = device_image_ref(incoming);
        if has("image") && !in_image.is_empty() {
            base.insert(DEVICE_IMAGE_KEY.into(), in_image.into());
        }
        let every: Vec<Value> = base
            .get("nodes")
            .and_then(Value::as_array)
            .map(|n| n.iter().filter(|v| v.is_object()).cloned().collect())
            .unwrap_or_default();
        let (base_bg, mut nodes): (Vec<Value>, Vec<Value>) =
            every.into_iter().partition(is_background);
        let copied: Vec<Value> = incoming
            .get("nodes")
            .and_then(Value::as_array)
            .map(|n| n.iter().filter(|v| v.is_object()).cloned().collect())
            .unwrap_or_default();
        let (mut in_bg, mut incoming_nodes): (Vec<Value>, Vec<Value>) =
            copied.into_iter().partition(is_background);
        if has("layout") {
            let (mut missing_picture, mut refused_name) = (false, false);
            for node in incoming_nodes.iter_mut().chain(in_bg.iter_mut()) {
                if !is_picture(node) {
                    continue;
                }
                let src = node.get("src").map(py_str).unwrap_or_default();
                let arc = path_name(&src);
                if !arc.is_empty() && !chosen.contains(&format!("pic:{arc}")) {
                    // A name the reader refuses was never offered: nothing could be selected.
                    if picture_name_refused(&src) {
                        refused_name = true;
                    } else {
                        missing_picture = true;
                    }
                    if let Some(map) = node.as_object_mut() {
                        map.shift_remove("src");
                        map.shift_remove("srcUrl");
                        map.shift_remove("lookUrl");
                    }
                }
            }
            if missing_picture {
                notes.push(
                    "The map uses an image you didn't select, so the image was left out.".into(),
                );
            }
            if refused_name {
                notes.push(
                    "The map uses an image whose name in the file can't be used, so the image was \
                     left out."
                        .into(),
                );
            }
            let mut covered: BTreeSet<(String, i64)> = BTreeSet::new();
            let mut incoming_ids: Vec<Value> = Vec::new();
            for node in &incoming_nodes {
                covered.extend(node_controls(node));
                if let Some(id) = node.get("id").filter(|v| truthy(v)) {
                    incoming_ids.push(id.clone());
                }
            }
            let mut consumed = false;
            let mut merged_nodes: Vec<Value> = Vec::new();
            for node in nodes {
                let same_id = node.get("id").is_some_and(|id| incoming_ids.contains(id));
                let overlaps = node_controls(&node).intersection(&covered).next().is_some();
                if same_id || overlaps {
                    if !consumed {
                        merged_nodes.extend(incoming_nodes.iter().cloned());
                        consumed = true;
                    }
                    continue;
                }
                merged_nodes.push(node);
            }
            if !consumed {
                merged_nodes.extend(incoming_nodes.iter().cloned());
            }
            nodes = merged_nodes;
        }
        let mut all: Vec<Value> = if has("layout") && !in_bg.is_empty() {
            in_bg
        } else {
            base_bg
        };
        all.extend(nodes);
        let mut nodes = all;
        if has("names") && has("layout") {
            copy_names_onto_nodes(&mut nodes, &dict_of(claim.get("friendly")))?;
        }
        base.insert("nodes".into(), Value::Array(nodes));
        let in_ui = dict_of(incoming.get("ui"));
        for (row, keys) in [("mapview", &MAP_VIEW_KEYS[..]), ("print", &PRINT_KEYS[..])] {
            if !has(row) || !keys.iter().any(|k| in_ui.contains_key(*k)) {
                continue;
            }
            let mut ui = dict_of(base.get("ui"));
            for key in keys {
                match in_ui.get(*key) {
                    Some(v) => {
                        ui.insert((*key).to_owned(), v.clone());
                    }
                    None => {
                        ui.shift_remove(*key);
                    }
                }
            }
            base.insert("ui".into(), Value::Object(ui));
        }
        if has("logical") && self.is_kind(guid, "logical_device") {
            if let Some(layout) = incoming.get(LOGICAL_KEY).filter(|v| v.is_object()) {
                base.insert(LOGICAL_KEY.into(), layout.clone());
            }
        }
        if has("osc") && self.is_kind(guid, "osc") {
            for key in OSC_KEYS {
                if let Some(v) = incoming.get(key) {
                    base.insert(key.into(), v.clone());
                }
            }
        }
        if attached || holds_any(&claim) {
            base.insert("claim".into(), Value::Object(claim));
        }
        base.shift_remove("pack");
        Ok((base, notes))
    }
}

/// Whether a map picture's `src` names a file under `pictures/` by a name the pack reader
/// refuses (a trailing space or dot, a folder, `\`, `:`, a name Windows keeps for a device;
/// [`crate::stores::pack_safe_member`]): such a picture is never offered, so the report gives
/// that reason, not "you didn't select" (the lead, Q3b's misleading reason).
fn picture_name_refused(src: &str) -> bool {
    src.starts_with("pictures/") && crate::stores::pack_safe_member(src).is_empty()
}

/// The report's line for names under the old `btn:N` keys (only hand-made files have them; the
/// program writes `button:N`), which the import doesn't read (the lead's words): "2 buttons named
/// in an older way weren't brought in." / "1 button named in an older way wasn't brought in."
/// None when the file has none.
fn old_button_names_line(names: &Doc) -> Option<String> {
    let count = names
        .iter()
        .filter(|(key, label)| {
            key.strip_prefix("btn:")
                .is_some_and(|n| py_int(&Value::String(n.to_owned())).is_some())
                && truthy(label)
                && !py_str(label).trim().is_empty()
        })
        .count();
    match count {
        0 => None,
        1 => Some("1 button named in an older way wasn't brought in.".to_owned()),
        n => Some(format!(
            "{n} buttons named in an older way weren't brought in."
        )),
    }
}

/// Whether a claim holds a checked control, a chosen key or a name.
fn holds_any(claim: &Doc) -> bool {
    claim.values().any(|value| match value {
        Value::Array(items) => !items.is_empty(),
        Value::Object(map) => !map.is_empty(),
        Value::Bool(set) => *set,
        _ => false,
    })
}
