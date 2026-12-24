// SPDX-License-Identifier: GPL-3.0-only

//! `binding.explain` (13 S147): whether an input would run each binding now and what stops
//! the others, without running anything; the same reason record as the Trace tab's Path row
//! (06 S196): the boxes, with the connections each came in on and took, and where a press stops. This file declares the call and checks its arguments; the record comes from the
//! Run's wiring on the input thread ([`Explain`], the engine's).

use std::sync::Arc;

use gremlin_core::control::{Arg, ArgType, CallError, CallSpec, ControlApi};
use gremlin_core::wiring::PathRecord;
use serde_json::{Map, Value};

/// The Run's answer for (device, control, value): its record, `not_ready` with no Run, or
/// `not_found` for a device or control the running profile does not have.
pub(crate) type Explain =
    Arc<dyn Fn(&str, &str, Option<f64>) -> Result<PathRecord, CallError> + Send + Sync>;

/// Registers `binding.explain` over the Run's `explain`.
pub(crate) fn register(api: &ControlApi, explain: Explain) {
    api.register(
        "binding.explain",
        CallSpec::new(
            "Whether an input would run each of its bindings now, and why not (another mode, a \
             false condition, paused, out of range): each box that would run, with the \
             connection it came in on and the connections it would take (\"Condition → true\"), \
             where the press would stop and why, and the outputs. Runs nothing. Needs the \
             profile to be running.",
        )
        .reads()
        .arg(
            "device",
            Arg::new(ArgType::Str)
                .required()
                .help("The device's id or the profile's name for it."),
        )
        .arg(
            "control",
            Arg::new(ArgType::Str)
                .required()
                .help("The control: \"button 3\", \"axis 2\", \"hat 1\" or \"key 30\"."),
        )
        .arg(
            "value",
            Arg::new(ArgType::Float).help(
                "The value to ask about: an axis -1 to 1, a button 1 or 0, a hat in degrees \
                 (north 0, centre -1). Default: pressed, centred, north.",
            ),
        ),
        Arc::new(move |args: &Map<String, Value>| answer(&explain, args)),
    );
}

fn answer(explain: &Explain, args: &Map<String, Value>) -> Result<Value, CallError> {
    let text = |name: &str| args.get(name).and_then(Value::as_str).unwrap_or_default();
    let record = explain(
        text("device"),
        text("control"),
        args.get("value").and_then(Value::as_f64),
    )?;
    serde_json::to_value(&record).map_err(|e| CallError::failed(e.to_string()))
}

#[cfg(test)]
mod tests;
