// SPDX-License-Identifier: GPL-3.0-only

//! `modes.list` and `modes.switch`.

use super::*;

// ---- modes -------------------------------------------------------------------------------

/// `modes.list`.
pub(super) fn modes_list(w: &World, _args: &Map<String, Value>) -> Result<Value, CallError> {
    let (modes, first, startup, undo, redo) = with_model(w, |m| {
        let modes: Vec<Value> = m
            .mode_list()
            .iter()
            .map(|mode| {
                json!({
                    "name": mode.name,
                    "parent": mode.parent,
                    "bindings": m.bindings_in_mode(&mode.name),
                })
            })
            .collect();
        Ok((
            modes,
            m.first_mode(),
            m.settings().startup_mode.clone(),
            m.mode_undo_label().map(str::to_owned),
            m.mode_redo_label().map(str::to_owned),
        ))
    })?;
    Ok(json!({
        "modes": modes,
        "current": shown_mode(w).unwrap_or(first),
        "run_mode": (w.run_mode)(),
        "startup": startup,
        "undo": undo,
        "redo": redo,
    }))
}

/// `modes.switch`: the toolbar's pick (`Backend.selectMode`), allowed while running (04 S49).
/// `selectMode` ignores a name the profile lacks, so the name is checked here.
pub(super) fn modes_switch(w: &World, args: &Map<String, Value>) -> Result<Value, CallError> {
    let mode = text_arg(args, "mode").unwrap_or_default().to_owned();
    let names = with_model(w, |m| Ok(m.mode_names()))?;
    if !names.contains(&mode) {
        return Err(not_found(format!(
            "The profile has no mode '{mode}'; it has: {}.",
            names.join(", ")
        )));
    }
    let window = w
        .window
        .as_ref()
        .ok_or_else(|| not_ready("The main window isn't there."))?;
    window.call("select_mode", &json!([mode]))?;
    let now = shown_mode(w).unwrap_or_default();
    if now != mode {
        return Err(CallError::failed(format!(
            "The mode stayed '{now}'; '{mode}' wasn't taken."
        )));
    }
    ::log::info!(target: "system", "API: mode '{mode}' shown");
    Ok(json!({
        "mode": now,
        "run": if (w.running)() { "running" } else { "stopped" },
    }))
}
