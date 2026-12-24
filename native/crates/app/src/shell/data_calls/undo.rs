// SPDX-License-Identifier: GPL-3.0-only

//! `undo`, `redo` and `undo.list`: playback of the API journal, Manage Modes and the Library.

use super::*;

// ---- Undo ------------------------------------------------------------------------------

pub(super) fn undo(w: &World, args: &Map<String, Value>) -> Result<Value, CallError> {
    replay(w, args, true)
}

pub(super) fn redo(w: &World, args: &Map<String, Value>) -> Result<Value, CallError> {
    replay(w, args, false)
}

/// `undo` / `redo` with a scope (answer 7a). A bare call is the API's own changes: it never
/// reaches a window's Undo the user is looking at. The API's and Manage Modes' steps wait,
/// `not_ready`, while the profile runs or a settings dialog has edits not applied (13 S58 (4)).
pub(super) fn replay(w: &World, args: &Map<String, Value>, back: bool) -> Result<Value, CallError> {
    let word = if back { "Undid" } else { "Redid" };
    let refused = |text: String| {
        let code = if text == RUNNING || text == NO_PROFILE || text == PANE_OPEN {
            Code::NotReady
        } else {
            Code::Refused
        };
        CallError::new(text, code)
    };
    match text_arg(args, "scope").unwrap_or("api") {
        "modes" => {
            // Manage Modes' Undo changes the profile too: not under a dialog's edits (S58 (4)).
            with_model(w, |m| edit_check(m))?;
            let label = (w.modes_replay)(back).map_err(refused)?;
            Ok(json!({"ok": true, "scope": "modes", "text": format!("{word}: {label}")}))
        }
        "library" => {
            if !back {
                return Err(CallError::new(
                    "The Device Library's Redo is in its window only.",
                    Code::Refused,
                ));
            }
            let library =
                (w.library)().ok_or_else(|| not_ready("The Device Library isn't available."))?;
            let (title, _) = (library.texts)();
            if title.is_empty() {
                return Err(refused(
                    "The Device Library has nothing to undo.".to_owned(),
                ));
            }
            (library.undo)().map_err(refused)?;
            Ok(
                json!({"ok": true, "scope": "library", "text": format!("{word}: {}", title.trim_start_matches("Undo "))}),
            )
        }
        "plugin" => {
            if !back {
                return Err(CallError::new(
                    "A plugin's changes have Undo only, no Redo.",
                    Code::Refused,
                ));
            }
            let plugin = text_arg(args, "plugin")
                .filter(|p| !p.is_empty())
                .ok_or_else(|| bad("Name the plugin: plugin: <id>."))?;
            let answer = (w.plugin_undo)(plugin)
                .ok_or_else(|| not_ready("The plugins aren't available."))?;
            let text = answer["text"].as_str().unwrap_or_default().to_owned();
            if answer["ok"].as_bool() != Some(true) {
                return Err(refused(text));
            }
            Ok(json!({"ok": true, "scope": "plugin", "text": text}))
        }
        "pack" => {
            if !back {
                return Err(CallError::new(
                    "A device import has Undo only, no Redo.",
                    Code::Refused,
                ));
            }
            let undone = (w.pack_undo)((w.running)(), flag(args, "force"))?;
            // Restore Import changed bindings and modes the API's steps hold: they all go,
            // as after the import itself.
            w.journal.forget_all();
            Ok(undone)
        }
        "search" => Err(CallError::new(
            "Search's Undo belongs to its window.",
            Code::Refused,
        )),
        _ => {
            follow_profile(w);
            let text = if back {
                w.journal.undo(w.open.as_ref())
            } else {
                w.journal.redo(w.open.as_ref())
            }
            .map_err(refused)?;
            ::log::info!(target: "system", "API: {word}: {text}");
            let (unticked, ticked) = follow_ticks(w);
            let (undo, redo) = w.journal.texts();
            Ok(json!({
                "ok": true,
                "scope": "api",
                "text": format!("{word}: {text}"),
                "remaining_undo": undo.len(),
                "remaining_redo": redo.len(),
                "cleared": unticked,
                "selected": ticked,
            }))
        }
    }
}

/// After the API's Undo or Redo (Q10): an output the API selected is cleared when no binding
/// of the open profile maps to it any more, and selected again when one does (a Redo). The
/// outputs (un)selected, as "vJoy 1 Button 5". The module files are written with the profile
/// let go.
pub(super) fn follow_ticks(w: &World) -> (Vec<String>, Vec<String>) {
    let mut current = None;
    w.open.with(&mut |model| current = model.map(|m| m.id()));
    let ticks: Vec<ApiTick> = {
        let mut held = lock(&w.api_ticks);
        held.retain(|t| Some(t.profile) == current);
        held.clone()
    };
    if ticks.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let used: Vec<bool> = with_model(w, |model| {
        Ok(ticks
            .iter()
            .map(|t| maps_to(model, t.vjoy, t.kind, t.id))
            .collect())
    })
    .unwrap_or_default();
    let (mut unticked, mut ticked) = (Vec::new(), Vec::new());
    for (t, used) in ticks.iter().zip(used) {
        let name = format!("vJoy {} {} {}", t.vjoy, output_word(t.kind), t.id);
        match (used, w.claims.claimed(t.vjoy, t.kind, t.id)) {
            (false, Some(true)) => {
                if (w.unclaim)(t.vjoy, t.kind, t.id) {
                    unticked.push(name);
                } else {
                    ::log::warn!(target: "system", "API: {name} could not be cleared in its output module");
                }
            }
            (true, Some(false)) => {
                if w.claims.claim(t.vjoy, t.kind, t.id) {
                    ticked.push(name);
                } else {
                    ::log::warn!(target: "system", "API: {name} could not be selected in its output module");
                }
            }
            _ => {}
        }
    }
    (unticked, ticked)
}

/// A binding of the profile maps to this vJoy output.
pub(super) fn maps_to(model: &ProfileModel, vjoy: u32, kind: Kind, id: u32) -> bool {
    model.library().iter().any(|action| {
        vjoy_output_of(action) == Some((vjoy, kind, id))
            && action
                .attribute("id")
                .is_some_and(|a| !model.users_of(a).is_empty())
    })
}

/// `undo.list`.
pub(super) fn undo_list(w: &World, _args: &Map<String, Value>) -> Result<Value, CallError> {
    follow_profile(w);
    let (undo, redo) = w.journal.texts();
    let modes = with_model(w, |m| {
        Ok(json!({
            "undo": m.mode_undo_label(),
            "redo": m.mode_redo_label(),
        }))
    })
    .unwrap_or(Value::Null);
    let library = (w.library)().map_or(Value::Null, |l| {
        let (undo, redo) = (l.texts)();
        json!({"undo": undo, "redo": redo})
    });
    Ok(json!({
        "api": {"undo": undo, "redo": redo},
        "modes": modes,
        "library": library,
        "pack": crate::shell::pack_calls::undo_state(),
    }))
}
