// SPDX-License-Identifier: GPL-3.0-only

//! `support.bundle`: one zip of Save Diagnostics into `<data folder>/diagnostics`.

use super::{bad, flag, not_ready, Parts};
use gremlin_core::control::{CallError, Code, ControlApi, Handler};
use gremlin_core::sync::lock;
use gremlin_ui::diagnostics_window::{BundleSaved, DiagnosticsBackend, Plan};
use serde_json::{json, Map, Value};
use std::path::Path;
use std::sync::{Arc, Mutex, Weak};

/// A file name for the zip: only a name (no folder), ending `.zip`, no control characters or
/// characters Windows refuses, no name Windows keeps for a device (`CON.zip`, `nul.zip`), no
/// stem ending in a dot or space (Windows drops them, so the file would not get this name).
fn zip_name(name: &str) -> Result<(), CallError> {
    let stem = name
        .get(..name.len().saturating_sub(".zip".len()))
        .unwrap_or_default();
    let plain = !name.is_empty()
        && !name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
        && !name.chars().any(char::is_control)
        && !stem.is_empty()
        && !stem.ends_with(['.', ' '])
        && !gremlin_core::stores::is_reserved_file_name(name)
        && name != "."
        && name != "..";
    if !plain || !name.to_lowercase().ends_with(".zip") {
        return Err(bad(
            "name is a file name ending .zip, without a folder, control characters, a trailing \
             dot or space, or a name Windows keeps (CON, NUL, COM1 ...); the zip goes into the \
             data folder's diagnostics folder.",
        ));
    }
    Ok(())
}

/// Makes the file `dest` as a new, empty file so the name is ours: `create_new` refuses a file
/// that appeared since the check (nothing is ever written over).
pub(super) fn reserve_new(dest: &Path) -> Result<(), CallError> {
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(dest)
    {
        Ok(_) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Err(CallError::new(
            format!(
                "{} already exists; support.bundle never writes over a file (give another name).",
                dest.display()
            ),
            Code::Refused,
        )),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            log::info!(target: "system", "Save Diagnostics couldn't make {}: {e}", dest.display());
            // The file is new, so what is missing is its folder.
            let folder = dest
                .parent()
                .and_then(Path::file_name)
                .map_or_else(|| "the folder".into(), |n| n.to_string_lossy().into_owned());
            Err(CallError::failed(format!(
                "Could not make the file: the folder isn't there ({folder})."
            )))
        }
        Err(e) => {
            log::info!(target: "system", "Save Diagnostics couldn't make {}: {e}", dest.display());
            Err(CallError::failed(
                gremlin_core::os_errors::plain_file_problem("Could not make the file", &e, dest),
            ))
        }
    }
}

/// What `support.bundle` says is replaced (01 S238: the computer name too).
const SCRUBBED: &str = "The Windows user name and the computer name are replaced by <user name> and <computer name>, and the user's folder, the data folder and the Device Library folder by <user folder>, <data folder> and <Device Library folder>; nothing else is removed.";

pub(super) fn support_bundle(
    p: &Parts,
    api: &Weak<ControlApi>,
    args: &Map<String, Value>,
) -> Result<Value, CallError> {
    let api = api.upgrade().ok_or_else(|| not_ready("The control API"))?;
    let backend = (p.bundle)().ok_or_else(|| not_ready("Save Diagnostics"))?;
    let include_profile = flag(args, "include_profile");
    if include_profile && !flag(args, "confirm") {
        return Err(CallError::new(
            "The zip would hold the open profile (as it is now, unsaved changes included), \
             which is your work and often shared in a bug report. Call again with confirm: true, \
             or leave include_profile out.",
            Code::Refused,
        ));
    }
    let folder = crate::diag_source::diagnostics_dir(&p.data_dir);
    if p.test_mode && !folder.starts_with(&p.home) {
        return Err(CallError::new(
            "In test mode the zip is written only below the test home.",
            Code::Refused,
        ));
    }
    let name = match args.get("name").and_then(Value::as_str) {
        Some(name) => {
            zip_name(name)?;
            name.to_owned()
        }
        None => Path::new(&backend.default_file())
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|n| !n.is_empty())
            .unwrap_or("diagnostics.zip")
            .to_owned(),
    };
    let dest = folder.join(&name);
    if dest.exists() {
        return Err(CallError::new(
            format!(
                "{} already exists; support.bundle never writes over a file (give another name).",
                dest.display()
            ),
            Code::Refused,
        ));
    }
    let plan = collect(&api, &backend, include_profile)?;
    let profile_included = plan_has_profile(&plan);
    let shown = dest.display().to_string();
    // The folder is made only now that there is something to put in it.
    std::fs::create_dir_all(&folder).map_err(|e| {
        log::info!(target: "system", "Save Diagnostics couldn't make {}: {e}", folder.display());
        CallError::failed(gremlin_core::os_errors::plain_file_problem(
            "Could not make the folder",
            &e,
            &folder,
        ))
    })?;
    reserve_new(&dest)?;
    // The zip's texts are read once, checked and written as checked (01 S240): the counts and the
    // file list below are of what the zip holds, not of an earlier read.
    let saved = backend.save_bundle(plan, &shown);
    if !matches!(saved, Some(BundleSaved { ok: true, .. })) {
        // Nothing was written: the empty file this call made goes again.
        let _ = std::fs::remove_file(&dest);
    }
    match saved {
        Some(BundleSaved {
            ok: true,
            message: text,
            files,
            privacy,
        }) => Ok(json!({
            "path": shown,
            "bytes": std::fs::metadata(&dest).map_or(0, |m| m.len()),
            "files": files,
            "profile_included": profile_included,
            "profile": if profile_included { json!("open, with unsaved changes") } else { Value::Null },
            "scrubbed": SCRUBBED,
            "privacy": privacy,
            "text": text,
        })),
        Some(BundleSaved { message, .. }) => Err(CallError::failed(message)),
        None => Err(CallError::failed(backend.failure_text(&shown))),
    }
}

/// What the zip holds: only the window's thread's part is taken on that thread (the window
/// state, no file read), then the backend gathers the plan here, after the hop: the module files,
/// History, the device exports, the doctor checks (two make and delete a probe file) and Running
/// now (a stack sample of every thread, HidHide, OSC) all do file I/O or wait, and the window's
/// thread is never held by them (01 S254, 01 S212).
fn collect(
    api: &ControlApi,
    backend: &Arc<dyn DiagnosticsBackend>,
    include_profile: bool,
) -> Result<Plan, CallError> {
    let slot: Arc<Mutex<Option<Plan>>> = Arc::new(Mutex::new(None));
    let hop: Handler = {
        let (slot, backend) = (Arc::clone(&slot), Arc::clone(backend));
        Arc::new(move |_| match backend.collect(include_profile) {
            Some(order) => {
                *lock(&slot) = Some(order);
                Ok(Value::Null)
            }
            None => Err(CallError::failed(
                "Diagnostics: collecting the facts failed.",
            )),
        })
    };
    let left = api.time_left(gremlin_core::control::DEFAULT_TIMEOUT);
    api.on_main("support.bundle", hop, Map::new(), left)?;
    let order = lock(&slot)
        .take()
        .ok_or_else(|| CallError::failed("Diagnostics: nothing was collected."))?;
    backend
        .gather_bundle(order)
        .ok_or_else(|| CallError::failed("Diagnostics: collecting the facts failed."))
}

fn plan_has_profile(plan: &Plan) -> bool {
    plan.downcast_ref::<gremlin_os_win::diagnostics::Plan>()
        .is_some_and(|zip| zip.profile_text.is_some())
}

#[cfg(test)]
mod tests;
