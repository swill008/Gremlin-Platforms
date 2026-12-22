// SPDX-License-Identifier: GPL-3.0-only

//! The control API's `perf.frames` (13 S146): the Redraws row's counts (01 S226) and whether
//! they are being made (`measuring`). The counts' owner is `gremlin_core::trace_frames`; this
//! file only shapes the call. Unticked it answers `measuring: false` and no windows.

use std::sync::Arc;

use gremlin_core::control::{Arg, ArgType, CallError, CallSpec, ControlApi};
use gremlin_core::trace_frames::{self, Frames};
use serde_json::{Map, Value};

/// Registers `perf.frames` (in the normal program and in test mode).
pub(crate) fn register(api: &ControlApi) {
    register_with(api, trace_frames::global().clone());
}

fn register_with(api: &ControlApi, frames: Frames) {
    api.register(
        "perf.frames",
        CallSpec::new(
            "The Trace tab's Redraws counts {window?, after?}: per window, the frames drawn, the \
             longest frame and the pages built and torn down since the row went on, and each \
             finished second it drew in (numbered; next is the newest number). measuring is \
             false, with no windows, while the Redraws row is off (Tracing off or the row \
             unticked).",
        )
        .reads()
        .arg(
            "window",
            Arg::new(ArgType::Str)
                .help("Only this window, by its name (any case), e.g. Main window."),
        )
        .arg(
            "after",
            Arg::new(ArgType::Int)
                .help("Only the seconds numbered after this (the last answer's next).")
                .min(0.0),
        ),
        Arc::new(move |args| perf_frames(&frames, args)),
    );
}

fn perf_frames(frames: &Frames, args: &Map<String, Value>) -> Result<Value, CallError> {
    let window = args.get("window").and_then(Value::as_str);
    let after = args.get("after").and_then(Value::as_u64);
    serde_json::to_value(frames.counts(window, after))
        .map_err(|error| CallError::failed(format!("perf.frames: {error}")))
}

#[cfg(test)]
mod tests;
