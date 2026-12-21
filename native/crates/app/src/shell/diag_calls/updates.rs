// SPDX-License-Identifier: GPL-3.0-only

//! `updates.status`: reads the update state; never checks, downloads or installs.

use super::{not_ready, Parts};
use gremlin_core::control::CallError;
use gremlin_core::updater::LATEST_RELEASE_URL;
use gremlin_ui::whats_new;
use serde_json::{json, Map, Value};

pub(super) fn updates_status(p: &Parts, _args: &Map<String, Value>) -> Result<Value, CallError> {
    let facts = p
        .updates
        .facts()
        .ok_or_else(|| not_ready("The update state"))?;
    let window = facts.window.unwrap_or_default();
    let phase = if window.phase.is_empty() {
        "idle".to_owned()
    } else {
        window.phase.clone()
    };
    let newer = whats_new::version_key(&window.latest_version)
        .zip(whats_new::version_key(&facts.version))
        .is_some_and(|(latest, running)| latest > running);
    let (pending_version, pending_setup) = facts.pending;
    let custom_feed = !facts.feed.is_empty() && facts.feed != LATEST_RELEASE_URL;
    Ok(json!({
        "version": facts.version,
        "install_kind": facts.install_kind,
        "offline": facts.offline,
        "check_on_start": facts.check_on_start,
        "skipped_version": facts.skipped_version,
        "last_run_version": facts.last_run_version,
        "phase": phase,
        "latest_version": window.latest_version,
        "newer": newer,
        "can_install": window.can_install,
        "download": {
            "received": window.received,
            "total": if window.total > 0 { json!(window.total) } else { Value::Null },
        },
        "pending": if pending_version.is_empty() {
            Value::Null
        } else {
            json!({"version": pending_version, "setup": pending_setup})
        },
        "failed": if window.failed_version.is_empty() {
            Value::Null
        } else {
            json!({"version": window.failed_version})
        },
        "error": window.error,
        "found": facts.found.iter().map(|(version, date)| json!({
            "version": version, "date": date.clone().unwrap_or_default(),
        })).collect::<Vec<_>>(),
        "feed": if custom_feed { "custom" } else { "default" },
        "updates_dir": facts.updates_dir,
        "not_provided": ["updates.check", "updates.download", "updates.install"],
    }))
}
