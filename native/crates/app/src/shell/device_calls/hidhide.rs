// SPDX-License-Identifier: GPL-3.0-only

//! The `hidhide.state` call and the Running now read (Save Diagnostics, 01 S254): what HidHide
//! holds now and what the settings owner saved for it. Split out of `device_calls.rs` for the
//! file size limit; a pure move.

use std::sync::Arc;
use std::time::Duration;

use gremlin_core::control::{CallError, Code};
use gremlin_core::owners::ConfigOwner;
use gremlin_drivers::hidhide::{HidHide, ERROR_ACCESS_DENIED, ERROR_FILE_NOT_FOUND};
use gremlin_drivers::hidhide_watch::HidHideWatch;
use serde_json::{json, Map, Value};

use super::Parts;
use crate::test_mode::Engine;

/// What the calls read from the program. A part that is `None` answers `not_ready` (or, for the
/// HidHide driver, the program's own driver once the program has built it).
/// Runs a read inside the program's own HidHide lock (M14); false when the lock wasn't free in
/// time (the call answers `busy`).
pub(crate) type HidHideExclusive = Arc<dyn Fn(&mut dyn FnMut()) -> bool + Send + Sync>;

/// How long `hidhide.state` waits for the program's own HidHide check to finish.
pub(super) const HIDHIDE_WAIT: Duration = Duration::from_secs(2);
/// How long Save Diagnostics' Running now waits for it (01 S254): a moment, so a check that
/// holds the driver never holds the save.
const RUNNING_NOW_WAIT: Duration = Duration::from_millis(250);
/// The Running now file's HidHide section while the program's own HidHide check holds the
/// driver.
pub(crate) const RUNNING_NOW_BUSY: &str = "HidHide was busy, so it wasn't read.";

/// The HidHide watch's check lock as a read's lock, waiting at most `wait` for a check.
pub(super) fn watch_lock(watch: HidHideWatch, wait: Duration) -> HidHideExclusive {
    Arc::new(move |read: &mut dyn FnMut()| watch.while_idle(wait, read).is_some())
}
// --- hidhide.state --------------------------------------------------------------------------------

/// A saved HidHide setting as the program reads it: its text, "" when it has none. A setting
/// the settings owner can't read is "" too, and why is added to `errors` (`settings_error`).
fn saved_text(config: &dyn ConfigOwner, name: &str, errors: &mut Vec<String>) -> String {
    if !config.exists("display", "hidhide", name) {
        return String::new();
    }
    match config.value("display", "hidhide", name) {
        Ok(gremlin_core::config::Value::Text(t) | gremlin_core::config::Value::Path(t)) => {
            t.trim().to_owned()
        }
        Ok(gremlin_core::config::Value::Int(i)) if i != 0 => i.to_string(),
        Ok(gremlin_core::config::Value::Bool(true)) => "True".to_owned(),
        Ok(_) => String::new(),
        Err(error) => {
            errors.push(format!("{name}: {error}"));
            String::new()
        }
    }
}

/// A saved list setting (a JSON list in text); text that isn't a list is added to `errors`.
fn saved_list(text: &str, name: &str, errors: &mut Vec<String>) -> Option<Vec<Value>> {
    if text.is_empty() {
        return None;
    }
    match serde_json::from_str::<Value>(text) {
        Ok(Value::Array(items)) => Some(items),
        _ => {
            errors.push(format!("{name}: the saved text isn't a list."));
            None
        }
    }
}

/// `hidhide.state` as the call answers it without `devices`, over `driver` (the program's own)
/// inside `watch`'s check lock and the saved setup in `config` (Save Diagnostics' Running now,
/// 01 S254). Any thread: it waits for a check of the watch only [`RUNNING_NOW_WAIT`], then
/// gives [`RUNNING_NOW_BUSY`] (the call itself waits 2 s).
pub(crate) fn hidhide_now(
    engine: Arc<Engine>,
    config: Arc<dyn ConfigOwner>,
    test_mode: bool,
    driver: Arc<dyn HidHide>,
    watch: &HidHideWatch,
) -> Result<Value, String> {
    let mut parts = Parts::program(engine, None, None, config, test_mode);
    parts.hidhide = Some(driver);
    parts.hidhide_lock = Some(watch_lock(watch.clone(), RUNNING_NOW_WAIT));
    hidhide_state(&parts, &Map::new()).map_err(|error| match error.code {
        Code::Busy => RUNNING_NOW_BUSY.to_owned(),
        _ => error.text,
    })
}

pub(super) fn hidhide_state(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    let driver = p.hidhide()?;
    // One open for all four settings (the driver allows one opener at a time), taken while the
    // program's own HidHide check is not using the driver.
    let mut read = None;
    let mut look = || read = Some((driver.read_state(), driver.last_open_error()));
    let ran = match p.hidhide_lock() {
        Some(exclusive) => exclusive(&mut look),
        None => {
            look();
            true
        }
    };
    let Some((state, open_error)) = read.filter(|_| ran) else {
        return Err(CallError::new(
            "The program's own HidHide check is using the driver. Try again in a moment.",
            Code::Busy,
        ));
    };
    let in_use = state.is_none() && open_error == ERROR_ACCESS_DENIED;
    let installed = if state.is_some() || in_use {
        json!(true)
    } else if open_error == ERROR_FILE_NOT_FOUND {
        json!(false)
    } else {
        Value::Null
    };
    let config: &dyn ConfigOwner = &*p.config;
    let mut errors: Vec<String> = Vec::new();
    let saved_cloak = match saved_text(config, "cloak", &mut errors)
        .to_lowercase()
        .as_str()
    {
        "on" => json!(true),
        "off" => json!(false),
        _ => Value::Null,
    };
    let saved_mode = match saved_text(config, "list-mode", &mut errors)
        .to_lowercase()
        .as_str()
    {
        "block" => json!("block"),
        "allow" => json!("allow"),
        _ => Value::Null,
    };
    let hidden_text = saved_text(config, "hidden-devices", &mut errors);
    let saved_hidden =
        saved_list(&hidden_text, "hidden-devices", &mut errors).map_or(Value::Null, |items| {
            json!(items
                .iter()
                .filter_map(|i| i.as_str().map(str::to_owned))
                .filter(|t| !t.trim().is_empty())
                .collect::<Vec<String>>())
        });
    let games_text = saved_text(config, "games", &mut errors);
    let saved_programs: Vec<Value> = saved_list(&games_text, "games", &mut errors)
        .unwrap_or_default()
        .iter()
        .map(|row| {
            json!({
                "name": row.get("name").and_then(Value::as_str).unwrap_or_default(),
                "path": row.get("path").and_then(Value::as_str).unwrap_or_else(|| row.as_str().unwrap_or_default()),
            })
        })
        .collect();
    let managed = saved_text(config, "managed", &mut errors).to_lowercase() == "yes";
    let start = config.exists("global", "general", "hidhide-on-start")
        && matches!(
            config.value("global", "general", "hidhide-on-start"),
            Ok(gremlin_core::config::Value::Bool(true))
        );
    let read = |f: &dyn Fn(&gremlin_drivers::hidhide::HidHideState) -> Option<Value>| {
        state.as_ref().and_then(f).unwrap_or(Value::Null)
    };
    let mut reply = json!({
        "installed": installed,
        "in_use": in_use,
        "version": driver.driver_version(),
        "cloak": {"driver": read(&|s| s.cloak.map(|c| json!(c))), "saved": saved_cloak},
        "mode": {
            "driver": read(&|s| s.inverse.map(|i| json!(if i { "block" } else { "allow" }))),
            "saved": saved_mode,
        },
        "controls_hidhide": managed,
        "start_automatically": start,
        "programs": {
            "driver": read(&|s| s.apps.as_ref().map(|a| json!(a))),
            "saved": saved_programs,
        },
        "hidden": {
            "driver": read(&|s| s.devices.as_ref().map(|d| json!(d))),
            "saved": saved_hidden,
        },
        "last_error": driver.last_error(),
        "settings_error": if errors.is_empty() { Value::Null } else { json!(errors.join("; ")) },
        "test_mode_fake": p.test_mode,
    });
    if args.get("devices").and_then(Value::as_bool) == Some(true) {
        let hidden: Vec<String> = state
            .as_ref()
            .and_then(|s| s.devices.clone())
            .unwrap_or_default()
            .iter()
            .map(|d| d.to_uppercase())
            .collect();
        let rows: Vec<Value> = driver
            .list_hid_devices(false)
            .into_iter()
            .map(|d| {
                let is_hidden = d
                    .instance_ids
                    .iter()
                    .chain(std::iter::once(&d.instance_id))
                    .any(|id| hidden.contains(&id.to_uppercase()));
                json!({"name": d.name, "instance_id": d.instance_id, "hidden": is_hidden})
            })
            .collect();
        reply["hid_devices"] = json!(rows);
    }
    Ok(reply)
}
