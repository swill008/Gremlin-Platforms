// SPDX-License-Identifier: GPL-3.0-only

//! Save Diagnostics' Running now file (01 S254): each section read now from the owner that
//! already answers it (the engine's input beat, the thread registry, the memory read, Health's
//! findings, the previous run and the crash list, the plugins and the open profile's scripts)
//! and, through [`CallReads`], the owners the control API's call parts use (`state`,
//! `program.stacks`' sample, `hidhide.state`, the facts' `screens` section, `osc.diagnose`),
//! never through `ControlApi::dispatch` (refused while control from other programs is off).
//! Which sections there are, their order and which part a section's details need belong to the
//! zip owner ([`gremlin_os_win::diagnostics::RUNNING_SECTIONS`]). Every read here only reads
//! and may run on any thread (the save collects the zip on a worker): what the window's thread
//! owns (the window's own `state` fields, the screens) is read there through a bounded hop, and
//! HidHide waits for the program's own HidHide check only a moment.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};
use std::time::Duration;

use gremlin_core::facts::Facts;
use gremlin_core::health::Finding;
use gremlin_core::owners::ConfigOwner;
use gremlin_core::script_list::ScriptView;
use gremlin_core::trace::Tracer;
use gremlin_os_win::diagnostics::RunningSection;
use gremlin_ui::main_thread_qt::QtMainThread;
use serde_json::{json, Value};

use crate::shell::{data_calls, device_calls, dump_calls, osc_diag_calls, profile_calls};
use crate::test_mode::Engine;
use crate::tester_wiring::TesterWiring;

/// How many crash-list rows of each kind go in (as `crash.list` gives by default).
const CRASH_ROWS: usize = crate::shell::crash_calls::DEFAULT_LIMIT;

/// How long the window's thread gets to answer the State section's window fields.
const WINDOW_LIMIT: Duration = Duration::from_secs(3);

/// One read over a control API call's owner: the call's answer, or why it couldn't be read.
pub(crate) type CallRead = Arc<dyn Fn() -> Result<Value, String> + Send + Sync>;

/// The open profile's scripts as the Scripts page lists them; none before the list is made.
pub(crate) type ScriptsRead = Arc<dyn Fn() -> Option<Vec<ScriptView>> + Send + Sync>;

/// The reads of the sections whose owners sit behind the control API's call parts.
pub(crate) struct CallReads {
    /// The `state` call's answer: the engine's part and the window's own fields.
    pub state: CallRead,
    /// `program.stacks`' sample (without opening the symbol files).
    pub stacks: CallRead,
    /// `hidhide.state` (without the HID device list).
    pub hidhide: CallRead,
    /// The facts `screens` section, without the window titles (as the start environment).
    pub screens: CallRead,
    /// `osc.diagnose` (without the test send).
    pub osc: CallRead,
    pub scripts: ScriptsRead,
}

impl CallReads {
    /// The program's reads; `engine` is the program's (the state and HidHide's call parts need
    /// it), `config` the settings owner HidHide's saved setup is read from, `hidhide` the
    /// program's HidHide driver and watch (none: HidHide isn't read).
    pub(crate) fn program(
        engine: Weak<Engine>,
        config: Arc<dyn ConfigOwner>,
        test_mode: bool,
        hidhide: Option<TesterWiring>,
    ) -> Self {
        let closing = || "The program is closing.".to_owned();
        let for_state = engine.clone();
        Self {
            state: Arc::new(move || {
                let engine = for_state.upgrade().ok_or_else(closing)?;
                Ok(profile_calls::state_now(
                    engine,
                    profile_calls::program_window(),
                    &QtMainThread,
                    WINDOW_LIMIT,
                ))
            }),
            stacks: Arc::new(|| Ok(dump_calls::sample_now(&dump_calls::WindowsSource))),
            hidhide: Arc::new(move || {
                let engine = engine.upgrade().ok_or_else(closing)?;
                let wiring = hidhide
                    .as_ref()
                    .ok_or_else(|| "HidHide isn't set up yet.".to_owned())?;
                device_calls::hidhide_now(
                    engine,
                    Arc::clone(&config),
                    test_mode,
                    Arc::clone(&wiring.driver),
                    &wiring.watch,
                )
            }),
            screens: Arc::new(|| screens_read(gremlin_core::facts::global())),
            osc: Arc::new(|| {
                osc_diag_calls::answer_now()
                    .ok_or_else(|| "The OSC check isn't set up yet.".to_owned())
            }),
            scripts: Arc::new(|| {
                data_calls::program_scripts().map(|list| {
                    (0..list.script_count())
                        .filter_map(|row| list.script(row))
                        .collect()
                })
            }),
        }
    }
}

/// The facts `screens` section as the Running now file reads it: why not, when its reader
/// failed (its hop to the window's thread timed out) or nobody registered it yet.
fn screens_read(facts: &Facts) -> Result<Value, String> {
    let screens = crate::env_wiring::screens_now(facts);
    if screens.is_null() {
        return Err("The screens aren't read yet.".to_owned());
    }
    match screens.get("error").and_then(Value::as_str) {
        Some(why) => Err(why.to_owned()),
        None => Ok(screens),
    }
}

/// What the Running now file reads beside the engine and the logs folder.
pub(crate) struct RunningNow {
    /// `<data folder>/diagnostics` (`crash.list`'s folder, [`super::diagnostics_dir`]).
    pub diagnostics: PathBuf,
    pub reads: CallReads,
}

impl RunningNow {
    /// The sections this program reads now; `engine` is `None` once the program is closing.
    pub(crate) fn sections(&self, engine: Option<&Engine>, logs: &Path) -> Vec<RunningSection> {
        let mut out = Vec::new();
        if let Some(engine) = engine {
            out.push(state(&self.reads.state));
            out.push(threads(engine));
        }
        out.push(stacks(&self.reads.stacks));
        out.push(memory(gremlin_core::trace::global()));
        out.push(health());
        out.push(last_run(logs, &self.diagnostics));
        out.push(hidhide(&self.reads.hidhide));
        out.push(screens(&self.reads.screens));
        out.push(plugins(&self.reads.scripts));
        out.push(osc(&self.reads.osc));
        out
    }
}

fn pretty(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_default()
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

fn count(value: &Value) -> usize {
    value.as_array().map_or(0, Vec::len)
}

fn on_off(value: &Value) -> &'static str {
    match value.as_bool() {
        Some(true) => "on",
        Some(false) => "off",
        None => "unknown",
    }
}

/// A section from a call read: the answer in full, `short` (counts only) made from it.
fn from_call(
    id: &'static str,
    read: &CallRead,
    short: impl Fn(&Value) -> String,
) -> RunningSection {
    match read() {
        Ok(answer) => RunningSection {
            id,
            full: Ok(pretty(&answer)),
            short: short(&answer),
        },
        Err(why) => RunningSection {
            id,
            full: Err(why),
            short: String::new(),
        },
    }
}

/// The `state` call's answer (the version, profile, Run, mode, tracing, Health count, the
/// window's own fields and how the previous run ended). The open profile's name and path are
/// profile details (01 S254), so the short text says only that a profile is open (the window
/// always holds one, a new one has no path yet) and whether it is running.
fn state(read: &CallRead) -> RunningSection {
    from_call("state", read, |answer| {
        let run = match answer["run"].as_str() {
            Some("running") => "it is running",
            Some("starting") => "it is starting",
            Some("stopped") => "it isn't running",
            _ => "whether it is running isn't known",
        };
        format!("A profile is open; {run}.")
    })
}

/// The program's threads and timers (the thread registry) and the input thread's beat and
/// queue (the engine).
fn threads(engine: &Engine) -> RunningSection {
    let registry = gremlin_core::threads::global();
    let list = registry.list();
    let timers = registry.timers();
    let beat = engine.input_heartbeat();
    let (depth, highest) = engine.input_queue();
    let answer = json!({
        "threads": list.iter().map(|t| json!({
            "name": t.name,
            "kind": if t.timer { "timer" } else { "thread" },
            "os_id": t.os_id,
        })).collect::<Vec<_>>(),
        "timers": timers.iter().map(|t| json!({
            "name": t.name, "runs": t.runs, "overruns": t.overruns,
        })).collect::<Vec<_>>(),
        "input": {
            "running": beat.is_running(),
            "silent_ms": u64::try_from(beat.silent_for().as_millis()).unwrap_or(u64::MAX),
            "dropped_events": engine.dropped_events(),
        },
        "input_queue": {"depth": depth, "highest": highest},
    });
    RunningSection {
        id: "threads",
        full: Ok(pretty(&answer)),
        short: format!(
            "{}, {}, input queue {depth}",
            plural(list.len(), "thread", "threads"),
            plural(timers.len(), "timer", "timers")
        ),
    }
}

/// `program.stacks`' sample of every thread.
fn stacks(read: &CallRead) -> RunningSection {
    from_call("stacks", read, |answer| {
        format!(
            "{}, {} waiting",
            plural(
                count(&answer["threads"]),
                "thread sampled",
                "threads sampled"
            ),
            count(&answer["wait_chain"])
        )
    })
}

/// `tracer`'s `perf.memory` read (the same lines state.txt ends with), one line each.
fn memory(tracer: &Tracer) -> RunningSection {
    let lines = crate::shell::memory_calls::diagnostics_lines(tracer);
    let mut full = String::new();
    for line in &lines {
        full.push_str(line);
        full.push('\n');
    }
    RunningSection {
        id: "memory",
        full: Ok(full),
        short: plural(lines.len(), "line", "lines"),
    }
}

/// The open profile's Health findings (`health.list`'s owner); profile details (01 S236).
fn health() -> RunningSection {
    let found = crate::main_health::program_health()
        .ok_or_else(|| "Health isn't installed yet.".to_owned())
        .and_then(|health| health.open_findings())
        .map(|rows| {
            rows.into_iter()
                .map(|(row, findings)| {
                    let binding = format!(
                        "{} / {} / {} ({})",
                        row.device_name, row.mode, row.input_label, row.action_name
                    );
                    (binding, findings)
                })
                .collect()
        });
    health_section(found)
}

/// The Health section from the findings of each binding (named "device / mode / input
/// (action)"), or why they weren't read: the count, then one line per binding with each
/// finding's check and why.
fn health_section(found: Result<Vec<(String, Vec<Finding>)>, String>) -> RunningSection {
    let (full, count) = match found {
        Ok(rows) => {
            let mut text = format!("{}\n", plural(rows.len(), "binding", "bindings"));
            for (binding, findings) in &rows {
                let checks: Vec<String> = findings
                    .iter()
                    .map(|f| format!("{}: {}", f.check, f.why))
                    .collect();
                text.push_str(&format!("{binding}: {}\n", checks.join("; ")));
            }
            (Ok(text), rows.len())
        }
        Err(why) => (Err(why), 0),
    };
    RunningSection {
        id: "health",
        full,
        short: plural(count, "binding with findings", "bindings with findings"),
    }
}

/// How the previous run ended and the crash list (`crash.list`'s owner).
fn last_run(logs: &Path, diagnostics: &Path) -> RunningSection {
    let crashes = crate::shell::crash_calls::answer(logs, diagnostics, CRASH_ROWS);
    let short = format!(
        "{} crash dumps, {} panics",
        count(&crashes["dumps"]),
        count(&crashes["panics"])
    );
    let answer = json!({
        "previous_exit": crate::previous_run::state_json(),
        "crashes": crashes,
    });
    RunningSection {
        id: "last-run",
        full: Ok(pretty(&answer)),
        short,
    }
}

/// `hidhide.state`: the programs and hidden devices are settings details (01 S236), so the
/// short text counts them.
fn hidhide(read: &CallRead) -> RunningSection {
    from_call("hidhide", read, |answer| {
        let installed = match answer["installed"].as_bool() {
            Some(true) => "installed",
            Some(false) => "not installed",
            None => "not known whether installed",
        };
        format!(
            "{installed}, cloak {}, {}, {}",
            on_off(&answer["cloak"]["driver"]),
            plural(count(&answer["programs"]["driver"]), "program", "programs"),
            plural(
                count(&answer["hidden"]["driver"]),
                "hidden device",
                "hidden devices"
            )
        )
    })
}

/// The screens as the facts `screens` section reads them.
fn screens(read: &CallRead) -> RunningSection {
    from_call("screens", read, |answer| {
        plural(count(&answer["screens"]), "screen", "screens")
    })
}

/// One script's line: its name, its file and how its start went.
fn script_line(view: &ScriptView) -> String {
    let state = if view.starting {
        "starting".to_owned()
    } else if view.load_error.is_empty() {
        "loaded".to_owned()
    } else {
        format!("didn't load: {}", view.load_error)
    };
    format!("{} ({}): {state}", view.name, view.path)
}

/// The plugins and their state (`plugins.list`'s owner, the Plugins window's port) and the
/// open profile's scripts (the Scripts page's list, as `scripts.list` and the doctor read it).
fn plugins(scripts: &ScriptsRead) -> RunningSection {
    let mut text = String::from("Plugins:\n");
    let mut short = Vec::new();
    match gremlin_ui::plugins_port::port() {
        Some(port) => {
            let rows = port.rows();
            for row in &rows {
                text.push_str(&format!("  {} {}: {}", row.name, row.version, row.state));
                if !row.note.is_empty() {
                    text.push_str(&format!(" ({})", row.note));
                }
                text.push('\n');
            }
            let on = rows.iter().filter(|r| r.state == "on").count();
            short.push(format!(
                "{}, {on} on",
                plural(rows.len(), "plugin", "plugins")
            ));
        }
        None => {
            text.push_str("  Not available yet.\n");
            short.push("plugins not available yet".to_owned());
        }
    }
    text.push_str("Scripts:\n");
    match scripts() {
        Some(list) => {
            for view in &list {
                text.push_str(&format!("  {}\n", script_line(view)));
            }
            let failed = list
                .iter()
                .filter(|v| !v.starting && !v.load_error.is_empty())
                .count();
            short.push(format!(
                "{}, {failed} didn't load",
                plural(list.len(), "script", "scripts")
            ));
        }
        None => {
            text.push_str("  Not available yet.\n");
            short.push("scripts not available yet".to_owned());
        }
    }
    RunningSection {
        id: "plugins",
        full: Ok(text),
        short: short.join("; "),
    }
}

/// `osc.diagnose`: the addresses and senders are network details (01 S236), so the short text
/// counts them.
fn osc(read: &CallRead) -> RunningSection {
    from_call("osc", read, |answer| {
        format!(
            "OSC {}, {}listening, {}, {}",
            on_off(&answer["on"]),
            if answer["listening"].as_bool() == Some(true) {
                ""
            } else {
                "not "
            },
            plural(
                count(&answer["senders_seen"]),
                "sender seen",
                "senders seen"
            ),
            plural(
                count(&answer["send_targets"]),
                "send target",
                "send targets"
            )
        )
    })
}

#[cfg(test)]
mod tests;
