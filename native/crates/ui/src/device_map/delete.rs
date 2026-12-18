// SPDX-License-Identifier: GPL-3.0-only

//! Delete File and Delete Device (`gremlin/ui/hardware_profile.py`: `_autosave`,
//! `_open_profile_paths`, `delete_module_file`, `delete_preview`, `delete_device`): the order of
//! the steps and the texts. What the program owns (the Device Library's autosave, the module
//! store's delete, the open profile) is reached through [`DeleteEnv`].

use std::path::{Path, PathBuf};

use gremlin_core::modules::is_output_name;
use gremlin_core::pyjson::{dumps, Style};
use serde_json::{json, Value};

/// `_STOP_FIRST`.
pub const STOP_FIRST: &str =
    "Stop the profile to delete this device. You can't delete a device while the profile is running.";

/// What the program owns.
pub trait DeleteEnv {
    /// `store.module_file(name, guid)`.
    fn module_file(&self, name: &str, guid: &str) -> PathBuf;
    /// `library.autosave(name, guid, trigger, reason, profiles)`: the result dict; Err is the
    /// exception's text (`str(exc) or type(exc).__name__`).
    fn autosave(
        &self,
        name: &str,
        guid: &str,
        trigger: &str,
        reason: &str,
        profiles: &[PathBuf],
    ) -> Result<Value, String>;
    /// `activity_log.trace(action, window, function, target, result)`.
    fn trace(&self, action: &str, who: &str, function: &str, target: &str, result: &str);
    /// Runs `body` as ONE Device Library change: when it answers an error, the Library (its
    /// list and files, older autosaves too) is put back as it was and keeps no History line
    /// (a failed Delete File leaves no autosave, 03 S63).
    fn in_one_library_change(&self, body: &mut dyn FnMut() -> String) -> String;
    /// `store.delete(name, guid, pictures=, who=)`: the error text, "" when it went.
    fn store_delete(&self, name: &str, guid: &str, pictures: bool, who: &str) -> String;
    /// `run_scope.running() or shared_state.runtime_active()`.
    fn profile_running(&self) -> bool;
    /// `hardware.plugged_in(guid, name)`.
    fn plugged_in(&self, name: &str, guid: &str) -> bool;
    /// The open profile: None when none is open, else its file (None: never saved).
    fn open_profile(&self) -> Option<Option<PathBuf>>;
    /// `_drop_profile_wires(name, guid)`.
    fn drop_profile_wires(&self, name: &str, guid: &str);
    /// `profile is None or not profile.has_unsaved_changes()`.
    fn profile_saved(&self) -> bool;
    /// The device's name by the one naming rule (02 S151): the user's name when it has one,
    /// else the module/driver name `raw`. What the dialog, the notice and History say.
    fn shown_name(&self, guid: &str, raw: &str) -> String;
}

fn squeeze(text: &str) -> String {
    text.split(gremlin_core::pytext::is_space)
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn text_of(v: &Value) -> String {
    gremlin_core::py_repr::value_str(v)
}

/// `_open_profile_paths`: the open profile for an autosave's bindings: its file, or an empty
/// path (the Library's mark for the open profile) when it has never been saved; none when no
/// profile is open.
pub fn open_profile_paths(env: &dyn DeleteEnv) -> Vec<PathBuf> {
    match env.open_profile() {
        None => Vec::new(),
        Some(Some(p)) if !p.as_os_str().is_empty() => vec![p],
        Some(_) => vec![PathBuf::new()],
    }
}

/// `_autosave`: keeps an autosave in the Device Library; why it could not be kept, or "".
pub fn autosave(
    env: &dyn DeleteEnv,
    name: &str,
    guid: &str,
    trigger: &str,
    reason: &str,
    profiles: &[PathBuf],
) -> String {
    let result = match env.autosave(name, guid, trigger, reason, profiles) {
        Ok(v) => v,
        Err(text) => json!({"ok": false, "error": text}),
    };
    kept_note(&result, name, &mut |target, outcome| {
        env.trace("SAVE", "Device Library", trigger, target, outcome);
    })
}

/// The end of `_autosave`: what the autosave's answer says. `trace(target, result)` writes the
/// activity line (`SAVE`, `Device Library`, the trigger, which the caller knows). Why it could not be kept, or "".
pub fn kept_note(result: &Value, name: &str, trace: &mut dyn FnMut(&str, &str)) -> String {
    let ok = result
        .get("ok")
        .is_some_and(|v| super::pynum::truthy(Some(v)));
    if result.is_object() && ok {
        // The packs written, with their full paths.
        let written = result
            .get("paths")
            .and_then(Value::as_array)
            .map(|a| a.iter().map(text_of).collect::<Vec<_>>().join("; "))
            .unwrap_or_default();
        let written = if written.is_empty() {
            name.to_owned()
        } else {
            written
        };
        trace(&written, "ok");
        return String::new();
    }
    trace(name, "error");
    let mut error = match result.get("error") {
        Some(v) if result.is_object() => text_of(v),
        _ => String::new(),
    };
    if !error.starts_with("The autosave couldn't be kept") {
        if error.is_empty() {
            error = "it couldn't be written or read back.".to_owned();
        }
        error = format!("The autosave couldn't be kept: {error}");
    }
    error
}

/// `delete_module_file`: Delete File: keeps a "module file deleted" autosave first; nothing is
/// deleted when it can't be kept, and a failed delete leaves the Library as it was. The pictures
/// stay. The error text, "" when it went.
pub fn delete_module_file(env: &dyn DeleteEnv, device_name: &str, guid: &str) -> String {
    let name = squeeze(device_name);
    let path = env.module_file(&name, guid);
    // One Library change: when the delete fails, the autosave taken for it is taken back and
    // the Library's History keeps no line for either.
    env.in_one_library_change(&mut || {
        if path.is_file() {
            let failed = autosave(
                env,
                &name,
                guid,
                "module_file",
                "Autosave: module file deleted",
                &[],
            );
            if !failed.is_empty() {
                return format!("The module file wasn't deleted. {failed}");
            }
        }
        env.store_delete(&name, guid, false, "Configure Module")
    })
}

fn dumps_default(v: &Value) -> String {
    dumps(v, &Style::DEFAULT)
}

/// `delete_preview`: what Delete Device will do, as JSON text.
pub fn delete_preview(env: &dyn DeleteEnv, device_name: &str, guid: &str) -> String {
    let name = squeeze(device_name);
    let path = env.module_file(&name, guid);
    let running = env.profile_running();
    dumps_default(&json!({
        "name": env.shown_name(guid, &name),
        "running": running,
        "runningText": if running { STOP_FIRST } else { "" },
        "canPack": path.is_file(),
        "listed": env.plugged_in(&name, guid),
        "keepModule": is_output_name(&name),
    }))
}

/// `delete_device`: a "stick deleted" autosave first, then the device's wires (in memory) and
/// its whole folder; an output module's folder stays. Refused while running. JSON text.
pub fn delete_device(env: &dyn DeleteEnv, device_name: &str, guid: &str) -> String {
    let name = squeeze(device_name);
    if name.is_empty() {
        return dumps_default(&json!({"ok": false, "error": "Choose a device."}));
    }
    if env.profile_running() {
        return dumps_default(&json!({"ok": false, "error": STOP_FIRST}));
    }
    // Asked first: the user's name may leave with the device.
    let shown = env.shown_name(guid, &name);
    let failed = autosave(
        env,
        &name,
        guid,
        "deleted",
        "Autosave: stick deleted",
        &open_profile_paths(env),
    );
    if !failed.is_empty() {
        return dumps_default(
            &json!({"ok": false, "error": format!("The device wasn't deleted. {failed}")}),
        );
    }
    env.drop_profile_wires(&name, guid);
    let own_path: &Path = &env.module_file(&name, guid);
    let protected = is_output_name(&name);
    let mut file_error = String::new();
    if !protected {
        file_error = env.store_delete(&name, guid, true, "Delete Device");
    }
    let own_left = own_path.is_file();
    let saved = env.profile_saved();
    if !file_error.is_empty() && own_left {
        return dumps_default(&json!({
            "ok": false,
            "error": format!("The device's actions were removed, but the module file couldn't be deleted. {file_error}"),
            "autosaved": true,
        }));
    }
    let listed = env.plugged_in(&name, guid);
    dumps_default(&json!({
        "ok": true,
        "name": shown,
        "autosaved": true,
        "keptFile": protected && own_left,
        "keepModule": protected,
        "stub": listed && !own_left,
        "listed": listed,
        "profileSaved": saved,
    }))
}

#[cfg(test)]
mod tests;
