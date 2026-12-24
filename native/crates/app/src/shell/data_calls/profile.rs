// SPDX-License-Identifier: GPL-3.0-only

//! `profile.state`, `profile.get`, `profile.export` and `profile.import`.

use gremlin_core::error::OLD_LAYOUT_SENTENCE;
use gremlin_core::profile_model::InputSnapshot;

use super::*;

// ---- profile ---------------------------------------------------------------------------

/// `profile.state`.
pub(super) fn profile_state(w: &World, _args: &Map<String, Value>) -> Result<Value, CallError> {
    let mut state = with_model(w, |model| {
        let path = model
            .fpath()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let name = model.fpath().and_then(|p| p.file_stem()).map_or_else(
            || "Untitled".to_owned(),
            |s| s.to_string_lossy().into_owned(),
        );
        Ok(json!({
            "path": path,
            "name": name,
            "unsaved": model.has_unsaved_changes(),
            "title_star": model.looks_unsaved(),
            "modes": model.mode_names(),
            "edit_locked": model.edits_locked(),
            "unfinished": model.unfinished_actions().len(),
            "load_warnings": model.load_warnings(),
            // True while a box's settings dialog has edits not applied (13 S68; it was
            // `pane_open`). Read here, inside the lend this call already holds.
            "settings_open": model.settings_have_edits(),
        }))
    })?;
    // The window and the Run are asked with the profile let go.
    let window = window_value(w, "state").unwrap_or(Value::Null);
    let starting = window["starting"].as_bool().unwrap_or(false);
    let run = if starting {
        "starting"
    } else if (w.running)() {
        "running"
    } else {
        "stopped"
    };
    state["run"] = json!(run);
    state["mode"] = json!(shown_mode(w));
    state["run_mode"] = json!((w.run_mode)());
    state["paused"] = window_value(w, "gremlin_paused").unwrap_or(Value::Null);
    for field in ["load_problem", "last_save_problem", "recovery_offer"] {
        state[field] = window.get(field).cloned().unwrap_or(Value::Null);
    }
    Ok(state)
}

/// `profile.get`.
pub(super) fn profile_get(w: &World, args: &Map<String, Value>) -> Result<Value, CallError> {
    let part = text_arg(args, "part").unwrap_or("summary");
    let keep = flag(args, "keep_unfinished");
    // These two are read through their owners, which lend the profile themselves (S68).
    match part {
        "settings" => return parts::settings_now(w),
        "scripts" => return parts::scripts_now(w),
        _ => {}
    }
    with_model(w, |model| {
        if part == "xml" {
            let xml = if keep {
                model.xml_text_keeping_unfinished()
            } else {
                model.xml_text()
            };
            if xml.len() > XML_LIMIT {
                return Err(CallError::new(
                    format!(
                        "The profile's text is {} bytes, too big for one answer; use profile.export.",
                        xml.len()
                    ),
                    Code::TooLarge,
                ));
            }
            return Ok(json!({"bytes": xml.len(), "xml": xml}));
        }
        let devices: Vec<Value> = model
            .document()
            .devices
            .iter()
            .map(|d| {
                let inputs: Vec<&Input> = model
                    .inputs()
                    .filter(|i| i.device_id == d.device_id)
                    .collect();
                json!({
                    "id": d.device_id,
                    "name": d.device_name,
                    "inputs": inputs.len(),
                    "bindings": inputs.iter().map(|i| i.bindings.len()).sum::<usize>(),
                })
            })
            .collect();
        let modes: Vec<Value> = model
            .mode_list()
            .iter()
            .map(|m| json!({"name": m.name, "parent": m.parent}))
            .collect();
        Ok(json!({
            "path": model.fpath().map(|p| p.display().to_string()),
            "devices": devices,
            "modes": modes,
            "actions": model.library().len(),
            "unfinished": model.unfinished_boxes(),
            "load_warnings": model.load_warnings(),
        }))
    })
}

/// `profile.export` (answer 8a): a copy, the open profile untouched (no new path, still
/// unsaved, no History entry, Search doesn't re-read it).
pub(super) fn profile_export(w: &World, args: &Map<String, Value>) -> Result<Value, CallError> {
    let path = Path::new(text_arg(args, "path").unwrap_or_default());
    if !path.is_absolute() {
        return Err(bad("Give the full path."));
    }
    // S69, Q5: never into the program's own files.
    let target = folded(path);
    if let Some((what, _)) = (w.guarded_folders)()
        .into_iter()
        .find(|(_, dir)| target.starts_with(folded(dir)))
    {
        return Err(CallError::new(
            format!(
                "'{}' is inside {what}; profile.export writes copies elsewhere.",
                path.display()
            ),
            Code::Refused,
        ));
    }
    if path.exists() && !flag(args, "overwrite") {
        return Err(CallError::new(
            format!(
                "The file '{}' is there already; give overwrite: true to replace it.",
                path.display()
            ),
            Code::Refused,
        ));
    }
    let without = flag(args, crate::shell::ctl_calls::WITHOUT_UNFINISHED);
    let confirm = flag(args, crate::shell::ctl_calls::CONFIRM);
    let (text, devices, left_out) = with_model(w, |model| {
        // Writing over the open profile's own file would be a Save without History.
        if model.fpath().is_some_and(|own| folded(own) == target) {
            return Err(CallError::new(
                "That is the open profile's own file; profile.save saves it.",
                Code::Refused,
            ));
        }
        // The copy holds the placeholder too (04 S110): the Save's question, answered by confirm.
        if model.characters_replaced() && !confirm {
            return Err(CallError::new(
                gremlin_core::error::CHARACTERS_REPLACED_SAVE_QUESTION,
                Code::Refused,
            ));
        }
        // The save's rule (13 S20, S69; 04 S11): unfinished boxes would be left out of the copy,
        // so the call is busy, naming them, and writes nothing, unless the caller says so. The
        // open profile keeps them either way.
        let left_out = gremlin_core::profile_model::check_unfinished(
            model.unfinished_boxes(),
            without,
            "The copy wasn't written",
            "",
            "export",
        )
        .map_err(|text| CallError::new(text, Code::Busy))?;
        Ok((model.xml_text(), model.document().devices.len(), left_out))
    })?;
    // As a Save writes it: UTF-8 with a byte order mark.
    let mut bytes = "\u{feff}".as_bytes().to_vec();
    bytes.extend_from_slice(text.as_bytes());
    (w.write_file)(path, &bytes).map_err(|reason| {
        CallError::failed(format!(
            "The copy couldn't be written to '{}': {reason}",
            path.display()
        ))
    })?;
    ::log::info!(target: "system", "API: the open profile was copied to {}", path.display());
    Ok(json!({
        "path": path.display().to_string(),
        "bytes": bytes.len(),
        "devices": devices,
        "left_out": left_out,
    }))
}

/// A path as one spelling: full, backslashes, lower case (Windows paths ignore case).
pub(super) fn folded(path: &Path) -> PathBuf {
    let full = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    PathBuf::from(full.display().to_string().replace('/', "\\").to_lowercase())
}

/// `profile.import` (answer 8a, S69): another profile's bindings added to the open one, as
/// one API Undo step. The file is read by the one decoder (04, new encoding statement) and its
/// load warnings are in the answer. An input with bindings in both is left out (merge) or replaced
/// (replace_inputs); a mode or a device the open profile lacks is left out, never made. Each
/// one left out says why.
pub(super) fn profile_import(w: &World, args: &Map<String, Value>) -> Result<Value, CallError> {
    let path = Path::new(text_arg(args, "path").unwrap_or_default());
    if !path.is_absolute() {
        return Err(bad("Give the full path."));
    }
    if !path.is_file() {
        return Err(not_found(format!("No profile file '{}'.", path.display())));
    }
    let replace = text_arg(args, "mode") == Some("replace_inputs");
    let raw = std::fs::read(path).map_err(|e| {
        CallError::failed(format!(
            "The profile '{}' couldn't be read: {e}.",
            path.display()
        ))
    })?;
    // The one decoder (04, new encoding statement; answer 13 a): a declared encoding honoured,
    // any other refused by name, bad bytes replaced and said in `load_warnings`.
    let decoded = gremlin_core::file_text::decode(&raw).map_err(|refused| {
        CallError::failed(format!(
            "The profile '{}' couldn't be read: {refused}",
            path.display()
        ))
    })?;
    let text = decoded.text.as_ref();
    // A file in the old layout never opens the update window through the API: `failed` with the
    // sentence alone (13 S185, 16 S305).
    if gremlin_core::converter::is_old_layout_profile(text) {
        return Err(CallError::failed(OLD_LAYOUT_SENTENCE));
    }
    let mut other = ProfileModel::load(text, Some(path.to_path_buf()), &(w.load_context)())
        .map_err(|e| {
            CallError::failed(format!(
                "The profile '{}' couldn't be read: {e}",
                path.display()
            ))
        })?;
    if decoded.replaced {
        other.note_characters_replaced();
    }
    let load_warnings = other.load_warnings().to_vec();
    // (key, the input and its actions, the device's name in the file)
    let incoming: Vec<(InputKey, InputSnapshot, String)> = other
        .inputs()
        .filter(|i| !i.bindings.is_empty())
        .filter_map(|i| {
            let key = InputKey::of(i);
            let snap = other.input_snapshot(&key)?;
            let name = device_name(&other, &key.device_id);
            Some((key, snap, name))
        })
        .collect();
    follow_profile(w);
    let file = path.display().to_string();
    let (answer, step) = with_model(w, |model| {
        let mut left_out = Vec::new();
        let mut replaced = 0;
        let mut take: Vec<&(InputKey, InputSnapshot, String)> = Vec::new();
        for item in &incoming {
            let (key, _, name) = item;
            let why = if !model.mode_exists(&key.mode) {
                Some(format!("The mode '{}' isn't in the profile.", key.mode))
            } else if !has_device(model, &key.device_id) {
                let shown = if name.is_empty() {
                    &key.device_id
                } else {
                    name
                };
                Some(format!("The device '{shown}' isn't in the profile."))
            } else if model.input(key).is_some_and(|i| !i.bindings.is_empty()) {
                if replace {
                    replaced += 1;
                    None
                } else {
                    Some(
                        "It has bindings in the open profile too; mode: replace_inputs replaces them."
                            .to_owned(),
                    )
                }
            } else {
                None
            };
            match why {
                Some(why) => left_out.push(json!({
                    "input": key.descriptor(),
                    "device": key.device_id,
                    "mode": key.mode,
                    "why": why,
                })),
                None => take.push(item),
            }
        }
        let keys: Vec<InputKey> = take.iter().map(|t| t.0.clone()).collect();
        edit_check(model)?;
        let text = format!("Import the bindings of {file}");
        let ((), step) = recorded(model, text, |model| {
            let library_before: std::collections::HashSet<String> = model
                .library()
                .iter()
                .filter_map(|a| a.attribute("id").map(str::to_owned))
                .collect();
            // One add per device with all its controls and the union of their boxes, so a box two
            // controls share stays ONE box reached by both (16 S97); one control at a time made a
            // copy for each.
            for batch in per_device(&take) {
                // The device's name is filled in at the next Save (as for any new input), so
                // Undo puts the profile back exactly.
                let done = (|| {
                    for key in &batch.keys {
                        if model.input(key).is_some() {
                            model.put_input(key, None, false)?;
                        }
                    }
                    // Their places are the file's profile's world points: the incoming items of
                    // each mode move as one block onto the first free row of its band here (16 S97).
                    let (inputs, actions) =
                        model.place_arrivals(&batch.inputs, &batch.actions, &mut [])?;
                    model.add_inputs(
                        &batch.device,
                        &inputs,
                        &actions,
                        &std::collections::HashSet::new(),
                    )
                })();
                if let Err(e) = done {
                    // The boxes the failed import added go too; a failure of that is logged,
                    // never raised over the first one. `recorded` puts the rest back.
                    let added: Vec<String> = model
                        .library()
                        .iter()
                        .filter_map(|a| a.attribute("id"))
                        .filter(|id| !library_before.contains(*id))
                        .map(str::to_owned)
                        .collect();
                    let refs: Vec<&str> = added.iter().map(String::as_str).collect();
                    if let Err(refused) = model.delete_boxes(&refs, &[]) {
                        ::log::warn!(target: "system", "profile.import: the boxes it added stayed: {refused}");
                    }
                    return Err(CallError::failed(format!(
                        "The bindings of '{file}' couldn't be added: {e}"
                    )));
                }
            }
            Ok(())
        })?;
        let added = keys.len() - replaced;
        let undo = !keys.is_empty();
        Ok((
            json!({
                "added": added,
                "replaced": replaced,
                "left_out": left_out,
                "undo": undo,
                // What the read of the file says (the replaced-characters sentence among them).
                "load_warnings": load_warnings,
            }),
            undo.then_some(step),
        ))
    })?;
    if let Some(step) = step {
        finish_step(w, step);
    }
    Ok(answer)
}

/// What one `add_inputs` takes for a device: its controls, their inputs as XML and the union of
/// their boxes (a box two controls share once).
pub(super) struct DeviceBatch {
    pub(super) device: String,
    pub(super) keys: Vec<InputKey>,
    pub(super) inputs: Vec<String>,
    pub(super) actions: Vec<String>,
}

/// The controls to import grouped by device, in the order they came: one batch each, so the boxes
/// two controls of a device share stay shared (16 S97).
pub(super) fn per_device(take: &[&(InputKey, InputSnapshot, String)]) -> Vec<DeviceBatch> {
    let mut out: Vec<DeviceBatch> = Vec::new();
    for (key, snap, _) in take.iter().copied() {
        let same = |b: &DeviceBatch| b.device.eq_ignore_ascii_case(&key.device_id);
        if !out.iter().any(same) {
            out.push(DeviceBatch {
                device: key.device_id.clone(),
                keys: Vec::new(),
                inputs: Vec::new(),
                actions: Vec::new(),
            });
        }
        let Some(batch) = out.iter_mut().find(|b| same(b)) else {
            continue;
        };
        batch.keys.push(key.clone());
        batch.inputs.push(snap.input.clone());
        for action in &snap.actions {
            if !batch.actions.contains(action) {
                batch.actions.push(action.clone());
            }
        }
    }
    out
}

/// The open profile has the device: inputs of it, or its name in the device list.
pub(super) fn has_device(model: &ProfileModel, device: &str) -> bool {
    model
        .device_order()
        .iter()
        .any(|d| d.eq_ignore_ascii_case(device))
        || model
            .document()
            .devices
            .iter()
            .any(|d| d.device_id.eq_ignore_ascii_case(device))
}
