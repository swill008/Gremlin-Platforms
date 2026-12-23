// SPDX-License-Identifier: GPL-3.0-only

//! The control API's memory and facts calls (13 S131, S132; 01 S214-S217, S224): `perf.memory`,
//! `facts.read`, `facts.keep` and `facts.compare`.
//!
//! `perf.memory` is a read someone asks for, so it works with every Memory part cleared and
//! Tracing off (01 S214): the tracer reads its sources once, now. The window walk and the
//! memory release run on the window thread (one hop each, at most `HOP_LIMIT`); the process
//! numbers and the breakdown are read on the API thread (never the window thread). The answer's
//! shape has one owner, `read_answer`, which Save Diagnostics' Memory section uses too (S224).
//! The facts calls shape the facts owner's (`gremlin_core::facts`) answers.

use std::sync::Arc;
use std::time::Duration;

use gremlin_core::control::{timeout_error, Arg, ArgType, CallError, CallSpec, Code, ControlApi};
use gremlin_core::facts::{self, Facts, FactsError, KEEP_MAX, NAME_MAX, NOW};
use gremlin_core::notices::MainThread;
use gremlin_core::trace::{self, Line, Tracer};
use gremlin_core::trace_memory::{JsonField, MemoryRead};
use gremlin_ui::main_thread_qt::QtMainThread;
use serde_json::{json, Map, Value};

use super::window_calls::hop;

/// The newest MEMORY lines an answer carries.
const LINES_MAX: usize = 50;
/// How long the window thread gets for the walk, and for the release.
const HOP_LIMIT: Duration = Duration::from_secs(2);
/// A window's most common object types (01 S216: ten).
const TOP_TYPES: usize = 10;

/// What the program gives the calls.
pub(crate) struct Parts {
    /// The QML engine's address: the memory release works on it.
    pub qml_engine: usize,
}

type Release = Arc<dyn Fn() -> bool + Send + Sync>;

/// What the calls work through; the tests give fakes.
struct Env {
    tracer: Tracer,
    facts: &'static Facts,
    main: Arc<dyn MainThread>,
    /// The memory release (01 S199) now; window thread only.
    release: Release,
    hop_limit: Duration,
}

/// Registers the memory and facts calls (in the normal program and in test mode).
pub(crate) fn register(api: &ControlApi, parts: Parts) {
    let engine = parts.qml_engine as u64;
    register_with(
        api,
        Env {
            tracer: trace::global().clone(),
            facts: facts::global(),
            main: Arc::new(QtMainThread),
            release: Arc::new(move || gremlin_ui::window_trace_model::release_now(engine)),
            hop_limit: HOP_LIMIT,
        },
    );
}

fn register_with(api: &ControlApi, env: Env) {
    let env = Arc::new(env);
    let add = |name: &str,
               spec: CallSpec,
               run: fn(&Env, &Map<String, Value>) -> Result<Value, CallError>| {
        let env = Arc::clone(&env);
        api.register(name, spec, Arc::new(move |args| run(&env, args)));
    };
    let flag_arg = |help: &str| Arg::new(ArgType::Bool).help(help);
    add(
        "perf.memory",
        CallSpec::new(
            "The program's memory read now {windows?, breakdown?, release?}: private memory, \
             memory in RAM, graphics memory per card, threads, handles, the graphics drivers \
             loaded and processor use since start; the newest MEMORY lines; whether the Memory \
             › Process sampler runs (sampling). Works with every Memory part cleared and \
             tracing off.",
        )
        .reads()
        .arg(
            "windows",
            flag_arg("true: also each open window's lines (graphics device, screen, size, items, types, pictures, Qt graphics figures)."),
        )
        .arg(
            "breakdown",
            flag_arg("true: also memory by kind, the largest loaded files and the heaps (tens of ms)."),
        )
        .arg(
            "release",
            flag_arg("true: first run the memory release, then answer the numbers before and after."),
        ),
        perf_memory,
    );
    add(
        "facts.read",
        CallSpec::new(
            "Named fact sections read now {section?} (memory first); also the section names and \
             the kept sets' names.",
        )
        .reads()
        .arg(
            "section",
            Arg::new(ArgType::Str).help("Only this section, e.g. memory."),
        ),
        facts_read,
    );
    add(
        "facts.keep",
        CallSpec::new(&format!(
            "Keeps every fact section read now under a name {{name}}, in memory only (never \
             saved). At most {KEEP_MAX} sets: a further one drops the oldest, and the answer \
             names it (dropped). A name kept again is replaced."
        ))
        .arg(
            "name",
            Arg::new(ArgType::Str).required().help(&format!(
                "1 to {NAME_MAX} letters, digits, spaces, _, . or -; not '{NOW}'."
            )),
        ),
        facts_keep,
    );
    add(
        "facts.compare",
        CallSpec::new(&format!(
            "The differences between two fact sets {{a, b}}, field by field: each with its path \
             (e.g. memory.private_bytes), both values and, for numbers, the change b - a; and \
             how many fields are the same. '{NOW}' reads the facts now."
        ))
        .reads()
        .arg(
            "a",
            Arg::new(ArgType::Str)
                .required()
                .help(&format!("A kept set's name, or '{NOW}'.")),
        )
        .arg(
            "b",
            Arg::new(ArgType::Str)
                .required()
                .help(&format!("A kept set's name, or '{NOW}'.")),
        ),
        facts_compare,
    );
}

fn flag(args: &Map<String, Value>, key: &str) -> bool {
    args.get(key).and_then(Value::as_bool) == Some(true)
}

fn text<'a>(args: &'a Map<String, Value>, key: &str) -> &'a str {
    args.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// One MEMORY line as `HH:MM:SS.mmm  control  MEMORY  detail`.
fn line_text(line: &Line) -> String {
    format!(
        "{}  {}  {}  {}",
        line.stamp, line.control, line.point, line.detail
    )
}

/// The read every memory answer starts from (`perf.memory` without its options, Save
/// Diagnostics' Memory section): tracing, sampling, the selected parts, the Process numbers, the
/// processor percent and the newest MEMORY lines.
pub(crate) fn read_answer(tracer: &Tracer, read: &MemoryRead) -> Value {
    let ticked: Vec<&str> = tracer
        .memory_ticked()
        .into_iter()
        .map(|part| part.key())
        .collect();
    let lines: Vec<String> = tracer
        .memory_lines(LINES_MAX)
        .iter()
        .map(line_text)
        .collect();
    json!({
        "tracing": tracer.enabled(),
        "sampling": tracer.memory_sampling(),
        "selected": ticked,
        "process": read.process.to_json(),
        "processor_percent": read.processor_percent,
        "lines": lines,
    })
}

/// Save Diagnostics' Memory section (01 S224): the same read as `perf.memory` without windows
/// or breakdown, taken now, as text lines for state.txt.
pub(crate) fn diagnostics_lines(tracer: &Tracer) -> Vec<String> {
    let answer = read_answer(tracer, &tracer.memory_read(false));
    let body = serde_json::to_string_pretty(&answer)
        .unwrap_or_else(|e| format!("The memory read couldn't be written: {e}"));
    std::iter::once("Memory (read when the zip was saved, as perf.memory answers it):".to_owned())
        .chain(body.lines().map(str::to_owned))
        .collect()
}

fn perf_memory(env: &Env, args: &Map<String, Value>) -> Result<Value, CallError> {
    let release = if flag(args, "release") {
        let before = env.tracer.memory_read(false).process.to_json();
        let run = Arc::clone(&env.release);
        let released = hop(env.main.as_ref(), env.hop_limit, move || run()).map_err(|started| {
            timeout_error("perf.memory's memory release", env.hop_limit, started)
        })?;
        Some((before, released))
    } else {
        None
    };
    let windows = if flag(args, "windows") {
        let tracer = env.tracer.clone();
        // The walk and Qt's graphics figures (S231) are read together on the window thread.
        let walked = hop(env.main.as_ref(), env.hop_limit, move || {
            tracer.memory_windows(TOP_TYPES).map(|read| {
                let graphics = tracer.memory_graphics(&read.windows);
                (read, graphics)
            })
        })
        .map_err(|started| timeout_error("perf.memory's window walk", env.hop_limit, started))?;
        Some(walked)
    } else {
        None
    };
    let read = env.tracer.memory_read(flag(args, "breakdown"));
    // While Memory › Breakdown is selected the breakdown is also written as MEMORY lines (S217),
    // before the answer takes the newest lines.
    if let Some(Ok(breakdown)) = &read.breakdown {
        env.tracer.memory_breakdown_lines(breakdown);
    }
    let mut answer = read_answer(&env.tracer, &read);
    if let Some((before, released)) = release {
        // The read made after the release is the answer's own.
        let after = answer["process"].clone();
        answer["release"] = json!({ "before": before, "after": after, "released": released });
    }
    if let Some(breakdown) = &read.breakdown {
        answer["breakdown"] = breakdown.to_json();
    }
    match windows {
        Some(Ok((walked, graphics))) => {
            let mut list = walked.windows.to_json();
            // Each window also answers its graphics figures (S231) where the program has them.
            if let (Some(graphics), Some(items)) = (graphics, list.as_array_mut()) {
                for (item, figures) in items.iter_mut().zip(graphics) {
                    item["graphics"] = figures.to_json();
                }
            }
            answer["windows"] = list;
            answer["windows_took_ms"] = json!(walked.took_ms);
        }
        Some(Err(why)) => answer["windows"] = json!({ "error": why }),
        None => {}
    }
    Ok(answer)
}

fn facts_error(error: FactsError) -> CallError {
    let code = match error {
        FactsError::NotFound(_) => Code::NotFound,
        FactsError::BadName(_) => Code::BadArgs,
    };
    CallError::new(error.to_string(), code)
}

fn facts_read(env: &Env, args: &Map<String, Value>) -> Result<Value, CallError> {
    let section = args.get("section").and_then(Value::as_str);
    let sections = env.facts.read(section).map_err(facts_error)?;
    Ok(json!({
        "sections": sections,
        "names": env.facts.names(),
        "kept": env.facts.kept_names(),
    }))
}

fn facts_keep(env: &Env, args: &Map<String, Value>) -> Result<Value, CallError> {
    let kept = env.facts.keep(text(args, "name")).map_err(facts_error)?;
    let mut answer = json!({ "kept": kept.name, "sections": kept.sections });
    if let Some(oldest) = kept.dropped {
        answer["dropped"] = json!(oldest);
    }
    Ok(answer)
}

fn facts_compare(env: &Env, args: &Map<String, Value>) -> Result<Value, CallError> {
    let (a, b) = (text(args, "a"), text(args, "b"));
    let compared = env.facts.compare(a, b).map_err(facts_error)?;
    let differences: Vec<Value> = compared
        .differences
        .into_iter()
        .map(|d| {
            let mut row = json!({ "path": d.path, "a": d.a, "b": d.b });
            if let Some(change) = d.change {
                row["change"] = change;
            }
            row
        })
        .collect();
    Ok(json!({ "a": a, "b": b, "differences": differences, "same": compared.same }))
}

#[cfg(test)]
mod tests;
