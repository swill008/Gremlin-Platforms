// SPDX-License-Identifier: GPL-3.0-only

//! Registers the diagnostics calls with their arguments and help (`register`, and
//! the calls that wait for the main thread).

use super::bundle::support_bundle;
use super::latency::perf_latency;
use super::threads::{ping, threads_list};
use super::trace_controls::{trace_controls, trace_set};
use super::trace_read::{perf_response, trace_read};
use super::updates::updates_status;
use super::whatsnew::{whatsnew_get, whatsnew_list};
use super::{Parts, NOTES_MAX, POINTS, READ_MAX, ROUNDS_MAX};
use gremlin_core::control::{Arg, ArgType, CallError, CallSpec, ControlApi, Handler};
use gremlin_core::trace_response::Part;
use serde_json::{Map, Value};
use std::sync::Arc;

/// Registers the diagnostics calls (called by the shell with the other calls, in the normal
/// program and in test mode).
#[allow(
    clippy::cast_precision_loss,
    reason = "ring and range sizes, small whole numbers"
)]
pub(crate) fn register(api: &Arc<ControlApi>, parts: Parts) {
    let parts = Arc::new(parts);
    let add = |name: &str,
               spec: CallSpec,
               run: fn(&Parts, &Map<String, Value>) -> Result<Value, CallError>| {
        let parts = Arc::clone(&parts);
        let handler: Handler = Arc::new(move |args| run(&parts, args));
        api.register(name, spec, handler);
    };
    let text = |help: &str| Arg::new(ArgType::Str).help(help);
    add(
        "trace.read",
        CallSpec::new(
            "The Trace tab's lines {after?, points?, find?, warnings?, limit?}: each has a \
             running number n; read on with after = the answer's next. Works with tracing off \
             (the ring may still hold lines); the answer says tracing.",
        )
        .reads()
        .arg(
            "after",
            Arg::new(ArgType::Int)
                .help("Only lines numbered after this (the last answer's next).")
                .min(0.0),
        )
        .arg(
            "points",
            Arg::new(ArgType::List).help(&format!("Only these points: {}.", POINTS.join(", "))),
        )
        .arg("find", text("Only lines holding this text (any case)."))
        .arg(
            "warnings",
            Arg::new(ArgType::Bool).help("true: only warning lines."),
        )
        .arg(
            "limit",
            Arg::new(ArgType::Int)
                .help("At most this many lines (default 500).")
                .min(1.0)
                .max(READ_MAX as f64),
        ),
        trace_read,
    );
    add(
        "trace.controls",
        CallSpec::new(
            "What the Trace tab shows {device?}: each connected device with its controls, \
             where each goes, and what is selected; the rows (the Memory and Qt categories rows \
             and their parts, and the API, Redraws, Path, User actions, System, Plugin \
             activity and Files rows among them); the axis rate and keep_on; and the trace file's \
             name and size. Each unplugged device that still has selected controls is listed too \
             (connected false, with last_seen). The size limit is the option logs/trace-max-mb.",
        )
        .main_thread()
        .reads()
        .arg(
            "device",
            text("One device's id (guid); none: every device."),
        ),
        trace_controls,
    );
    add(
        "trace.set",
        CallSpec::new(
            "Changes what is selected on the Trace tab, and its numbers {devices?, controls?, oos?, rows?, \
             axis_rate?, keep_on?}; checked first, then applied; answers like \
             trace.controls. Saved with the settings; no History entry; tracing itself stays \
             with trace.on / trace.off. keep_on changes whether tracing starts with the program. \
             The trace file's size is the option logs/trace-max-mb (option.set).",
        )
        .main_thread()
        .arg(
            "devices",
            Arg::new(ArgType::Object).help("{\"<guid>\": true|false}: every control of a device."),
        )
        .arg(
            "controls",
            Arg::new(ArgType::List).help(
                "[{device, kind: axis|button|hat, id, on}], ids as the Trace tab lists them.",
            ),
        )
        .arg(
            "oos",
            Arg::new(ArgType::Object).help("{\"<guid>\": true|false}: the Out of step check."),
        )
        .arg(
            "rows",
            Arg::new(ArgType::Object)
                .help("{\"window\": true, \"response-times/devices\": false, ...} (trace.status lists the names; the cleared-by-default response-times/device-answers, response-times/lists-cards and response-times/live-log time the window-speed steps, response-times/calls-per-window-open each window open's steps and response-times/startup the program's start (with keep_on), and these two start no freeze detection; memory, memory/process, memory/windows, memory/breakdown and memory/qml-objects are the Memory row, qt-categories, qt-categories/memory and qt-categories/speed the Qt categories row; api, redraws, path, user-actions, system, plugin-activity and files are one row each; all cleared by default)."),
        )
        .arg(
            "axis_rate",
            Arg::new(ArgType::Float).help("Axis lines per second per axis, 0.1 to 50."),
        )
        .arg(
            "keep_on",
            Arg::new(ArgType::Bool).help("Keep tracing on across starts."),
        ),
        trace_set,
    );
    let response_parts: Vec<&str> = Part::ALL.iter().map(|part| part.key()).collect();
    add(
        "perf.response",
        CallSpec::new(&format!(
            "The Response Times lines as data {{after?, limit?}}: how long windows, device maps, \
             profile loads and saves, profile start and device steps took (a step of slow_ms or more \
             is a line), and freezes of the window. Measured only while tracing is on and a \
             response-times part is selected (trace.set rows); the answer says measuring. The \
             parts: {}; calls-per-window-open is each window open's steps, startup the \
             program's start (every step, and the time from the process start to the logs \
             opening), and these two start no freeze detection. For press-to-output delay see \
             perf.latency.",
            response_parts.join(", ")
        ))
        .reads()
        .arg(
            "after",
            Arg::new(ArgType::Int)
                .help("Only lines numbered after this.")
                .min(0.0),
        )
        .arg(
            "limit",
            Arg::new(ArgType::Int)
                .help("At most this many lines (default 500).")
                .min(1.0)
                .max(READ_MAX as f64),
        ),
        perf_response,
    );
    add(
        "threads.list",
        CallSpec::new(
            "The program's threads and timers now: each thread's processor time, each timer's \
             runs and overruns, the input queue's depth and highest depth, the last 20 threads \
             that ended (with reason and time), the input thread's and the window thread's \
             heartbeats (silent_ms) and how many driver events the input queue dropped \
             (dropped_events). Other threads' beats are not kept; thread stacks are \
             program.stacks.",
        )
        .reads(),
        threads_list,
    );
    add(
        "updates.status",
        CallSpec::new(
            "The update state without asking anyone: version, install kind, offline, the \
             Update window's phase, the offered version, what a check found this session. Never \
             checks, downloads or installs.",
        )
        .reads(),
        updates_status,
    );
    add(
        "whatsnew.list",
        CallSpec::new(
            "The release notes versions, newest first {limit?, offset?}: shipped notes files \
             plus newer releases a check found.",
        )
        .reads()
        .arg(
            "limit",
            Arg::new(ArgType::Int)
                .help("At most this many (default 20).")
                .min(1.0)
                .max(NOTES_MAX as f64),
        )
        .arg(
            "offset",
            Arg::new(ArgType::Int).help("Skip this many.").min(0.0),
        ),
        whatsnew_list,
    );
    add(
        "whatsnew.get",
        CallSpec::new("One version's release notes {version, html?}: the Markdown text, or HTML.")
            .reads()
            .arg("version", text("The version, e.g. 2.0.6.").required())
            .arg(
                "html",
                Arg::new(ArgType::Bool).help("true: also the notes as HTML."),
            ),
        whatsnew_get,
    );
    register_waiting(api, &parts);
}

/// The calls that wait (`program.ping`, `perf.latency`, `support.bundle`): they take the API
/// for their hop to the main thread.
#[allow(
    clippy::cast_precision_loss,
    reason = "round counts, small whole numbers"
)]
fn register_waiting(api: &Arc<ControlApi>, parts: &Arc<Parts>) {
    use gremlin_core::control::LONG_TIMEOUT;
    let weak = Arc::downgrade(api);
    {
        let (parts, weak) = (Arc::clone(parts), weak.clone());
        api.register(
            "program.ping",
            CallSpec::new(
                "Tells a busy program from a dead API {timeout_s?}: the main thread and the \
                 input thread each answer a no-op (ms) or are reported not answered after the \
                 limit; the window thread's beat; recent stall lines. Never fails for a frozen \
                 program.",
            )
            .waits()
            .reads()
            .arg(
                "timeout_s",
                Arg::new(ArgType::Float)
                    .help("How long to wait for both threads together (default 2).")
                    .min(0.1)
                    .max(10.0),
            ),
            Arc::new(move |args| ping(&parts, &weak, args)),
        );
    }
    {
        let (parts, weak) = (Arc::clone(parts), weak.clone());
        api.register(
            "perf.latency",
            CallSpec::new(
                "Only while a profile runs: the delay from a made-up button press (the \
                 input.simulate path) to the first new entry in the outputs ring {device, id, \
                 count?, confirm?}: min, median, max in ms. It presses and releases the button \
                 count times, so the bindings' real outputs happen: outside test mode it needs \
                 confirm: true. Measures this program only (no device, no Windows driver time).",
            )
            .timeout(LONG_TIMEOUT)
            .arg(
                "device",
                Arg::new(ArgType::Str)
                    .required()
                    .help("The device's id or shown name."),
            )
            .arg(
                "id",
                Arg::new(ArgType::Int)
                    .required()
                    .help("The button's number.")
                    .min(1.0)
                    .max(255.0),
            )
            .arg(
                "count",
                Arg::new(ArgType::Int)
                    .help("Rounds (default 5).")
                    .min(1.0)
                    .max(ROUNDS_MAX as f64),
            )
            .arg("confirm", Arg::new(ArgType::Bool).help("true to go ahead.")),
            Arc::new(move |args| perf_latency(&parts, &weak, args)),
        );
    }
    {
        let parts = Arc::clone(parts);
        api.register(
            "support.bundle",
            CallSpec::new(
                "Saves the Save Diagnostics zip {name?, include_profile?, confirm?} into the \
                 program's data folder, diagnostics subfolder, never over an existing file. No \
                 profile unless include_profile with confirm: true (it is the open profile as \
                 it is now, unsaved changes included). The Windows user name and the computer \
                 name are replaced by <user name> and <computer name>, and the user's folder, the \
                 data folder and the Device Library folder by <user folder>, <data folder> and \
                 <Device Library folder>; nothing else is removed (settings and logs may hold \
                 file names). The answer gives the privacy check's counts per kind, with file and \
                 line, never the matched text. privacy is null when the check could not run.",
            )
            .waits()
            .timeout(LONG_TIMEOUT)
            .arg(
                "name",
                Arg::new(ArgType::Str)
                    .help("The file name, ending .zip (default: the Save Diagnostics name)."),
            )
            .arg(
                "include_profile",
                Arg::new(ArgType::Bool).help("true: the open profile goes in the zip."),
            )
            .arg(
                "confirm",
                Arg::new(ArgType::Bool).help("true to put the profile in."),
            ),
            Arc::new(move |args| support_bundle(&parts, &weak, args)),
        );
    }
}
