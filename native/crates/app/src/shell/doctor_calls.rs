// SPDX-License-Identifier: GPL-3.0-only

//! `doctor.run {area?}` (13 S139): the doctor's list (01 S236), every line in full.
//!
//! The checks are the ones the program's parts registered at start
//! (`gremlin_core::doctor`); the call only runs them. It never runs on the main thread, so
//! a check that reads files or the process list does not hold the windows up.

use std::sync::Arc;

use gremlin_core::control::{Arg, ArgType, CallError, CallSpec, Code, ControlApi, LONG_TIMEOUT};
use gremlin_core::doctor::{Doctor, Scope};
use serde_json::{Map, Value};

/// Registers `doctor.run` over `doctor` (the program's: `gremlin_core::doctor::global()`).
pub(crate) fn register(api: &ControlApi, doctor: &'static Doctor) {
    api.register(
        "doctor.run",
        CallSpec::new(
            "The doctor's list (01 S236) {area?}: each registered read-only check with its \
             result (ok, warning or problem), detail, fix and where it was read, and the \
             counts of each result.",
        )
        .reads()
        .timeout(LONG_TIMEOUT)
        .arg(
            "area",
            Arg::new(ArgType::Str)
                .help("Only this area's checks (folders, logs, ...); unknown: not_found."),
        ),
        Arc::new(move |args: &Map<String, Value>| run(doctor, args)),
    );
}

/// `doctor.run`'s answer: `{checks: [...], counts: {ok, warning, problem}}`.
pub(crate) fn run(doctor: &Doctor, args: &Map<String, Value>) -> Result<Value, CallError> {
    let area = args.get("area").and_then(Value::as_str).map(str::trim);
    if let Some(area) = area {
        let areas = doctor.areas();
        if !areas.iter().any(|a| *a == area) {
            return Err(CallError::new(
                format!(
                    "There is no doctor area {area:?}; the areas are: {}.",
                    areas.join(", ")
                ),
                Code::NotFound,
            ));
        }
    }
    let report = doctor.run(area, &Scope::FULL);
    serde_json::to_value(&report).map_err(|e| CallError::failed(e.to_string()))
}

#[cfg(test)]
mod tests;
