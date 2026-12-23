// SPDX-License-Identifier: GPL-3.0-only

//! `support.bundle`: one zip of Save Diagnostics into `<data folder>/diagnostics`.

use super::{bad, flag, not_ready, Parts};
use gremlin_core::control::{CallError, Code, ControlApi, Handler};
use gremlin_core::sync::lock;
use gremlin_os_win::diagnostics::DiagSource;
use gremlin_ui::diagnostics_window::{DiagnosticsBackend, Plan};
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
    let source = crate::diag_source::program_source();
    let plan = collect(
        &api,
        &backend,
        include_profile,
        source.map(|s| s as &dyn DiagSource),
    )?;
    let files = zip_files(&plan);
    let privacy = privacy_of(&plan);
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
    let saved = backend.save(plan, &shown);
    if !matches!(saved, Some((true, _))) {
        // Nothing was written: the empty file this call made goes again.
        let _ = std::fs::remove_file(&dest);
    }
    match saved {
        Some((true, text)) => Ok(json!({
            "path": shown,
            "bytes": std::fs::metadata(&dest).map_or(0, |m| m.len()),
            "files": files,
            "profile_included": profile_included,
            "profile": if profile_included { json!("open, with unsaved changes") } else { Value::Null },
            "scrubbed": SCRUBBED,
            "privacy": privacy,
            "text": text,
        })),
        Some((false, text)) => Err(CallError::failed(text)),
        None => Err(CallError::failed(backend.failure_text(&shown))),
    }
}

/// What the zip holds: the plan is collected on the window's thread (the open profile and the
/// window state), then Running now is read into it here, after the hop, because its reads can
/// wait (a stack sample of every thread, HidHide, OSC) and the window's thread is never held by
/// them (01 S254). `running` is the program's facts; none leaves Running now out.
fn collect(
    api: &ControlApi,
    backend: &Arc<dyn DiagnosticsBackend>,
    include_profile: bool,
    running: Option<&dyn DiagSource>,
) -> Result<Plan, CallError> {
    let slot: Arc<Mutex<Option<Plan>>> = Arc::new(Mutex::new(None));
    let hop: Handler = {
        let (slot, backend) = (Arc::clone(&slot), Arc::clone(backend));
        Arc::new(move |_| match backend.collect(include_profile) {
            Some(plan) => {
                *lock(&slot) = Some(plan);
                Ok(Value::Null)
            }
            None => Err(CallError::failed(
                "Diagnostics: collecting the facts failed.",
            )),
        })
    };
    let left = api.time_left(gremlin_core::control::DEFAULT_TIMEOUT);
    api.on_main("support.bundle", hop, Map::new(), left)?;
    let mut plan = lock(&slot)
        .take()
        .ok_or_else(|| CallError::failed("Diagnostics: nothing was collected."))?;
    if let (Some(zip), Some(source)) = (
        plan.downcast_mut::<gremlin_os_win::diagnostics::Plan>(),
        running,
    ) {
        zip.read_running_now(source);
    }
    Ok(plan)
}

/// The entry names of the zip a plan makes, text and binary (the .gmap exports and window
/// pictures); empty for a plan this program did not make.
pub(super) fn zip_files(plan: &Plan) -> Vec<String> {
    let Some(zip) = plan.downcast_ref::<gremlin_os_win::diagnostics::Plan>() else {
        return Vec::new();
    };
    let mut names: Vec<String> =
        gremlin_os_win::diagnostics::entries(zip, gremlin_os_win::diagnostics::MAX_LOG_BYTES)
            .map(|entries| entries.into_iter().map(|(name, _)| name).collect())
            .unwrap_or_default();
    names.extend(
        gremlin_os_win::diagnostics::binary_entries(zip)
            .into_iter()
            .map(|(name, _)| name),
    );
    names
}

/// The privacy check's answer for the zip a plan makes (01 S240, setting 34 a): the count of
/// each kind and the places (file and line), never the matched text. All counts are 0 for a
/// plan this program did not make.
pub(super) fn privacy_of(plan: &Plan) -> Value {
    use gremlin_os_win::privacy_check;
    let Some(zip) = plan.downcast_ref::<gremlin_os_win::diagnostics::Plan>() else {
        return privacy_check::check(&[], &[], &[], &[]).to_json();
    };
    let entries =
        gremlin_os_win::diagnostics::entries(zip, gremlin_os_win::diagnostics::MAX_LOG_BYTES)
            .unwrap_or_default();
    privacy_check::check(
        &entries,
        &zip.names,
        &zip.computer,
        &privacy_check::allowed_folders(),
    )
    .to_json()
}

fn plan_has_profile(plan: &Plan) -> bool {
    plan.downcast_ref::<gremlin_os_win::diagnostics::Plan>()
        .is_some_and(|zip| zip.profile_text.is_some())
}

#[cfg(test)]
mod tests;
