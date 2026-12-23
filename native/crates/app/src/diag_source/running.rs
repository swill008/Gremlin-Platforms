// SPDX-License-Identifier: GPL-3.0-only

//! Save Diagnostics' Running now file (01 S254): each section read now from the owner that
//! already answers it (the engine's state and input beat, the thread registry, the memory read,
//! Health's findings, the previous run and the crash list, the plugins). Which sections there
//! are, their order and which part a section's details need belong to the zip owner
//! ([`gremlin_os_win::diagnostics::RUNNING_SECTIONS`]). The sections not read here (the thread
//! stacks, HidHide, the screens, the OSC check: their owners sit behind the control API's call
//! parts) are left out, and the file says "Not read." for each. Every read here only reads and
//! takes no window, so it runs on any thread.

use std::path::Path;

use gremlin_os_win::diagnostics::RunningSection;
use serde_json::{json, Value};

use crate::test_mode::Engine;

/// How many crash-list rows of each kind go in (as `crash.list` gives by default).
const CRASH_ROWS: usize = crate::shell::crash_calls::DEFAULT_LIMIT;

fn pretty(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_default()
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// The sections this program reads now; `engine` is `None` once the program is closing.
pub(super) fn sections(
    engine: Option<&Engine>,
    logs: &Path,
    diagnostics: &Path,
) -> Vec<RunningSection> {
    let mut out = Vec::new();
    if let Some(engine) = engine {
        out.push(state(engine));
        out.push(threads(engine));
    }
    out.push(memory());
    out.push(health());
    out.push(last_run(logs, diagnostics));
    out.push(plugins());
    out
}

/// The `state` call's engine part (the version, profile, Run, mode, tracing, Health count) and
/// how the previous run ended; the window's own facts (read on its thread) are not here.
fn state(engine: &Engine) -> RunningSection {
    let mut state = engine.state();
    if let Some(map) = state.as_object_mut() {
        map.insert("previous_exit".into(), crate::previous_run::state_json());
    }
    let run = state["run"].as_str().unwrap_or_default().to_owned();
    RunningSection {
        id: "state",
        full: Ok(pretty(&state)),
        short: format!("Run: {run}"),
    }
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

/// The `perf.memory` read (the same lines state.txt ends with).
fn memory() -> RunningSection {
    let lines = crate::shell::memory_calls::diagnostics_lines(gremlin_core::trace::global());
    RunningSection {
        id: "memory",
        full: Ok(lines.concat()),
        short: plural(lines.len(), "line", "lines"),
    }
}

/// The open profile's Health findings (`health.list`'s owner).
fn health() -> RunningSection {
    let found = crate::main_health::program_health()
        .ok_or_else(|| "Health isn't installed yet.".to_owned())
        .and_then(|health| health.open_findings());
    let (full, count) = match found {
        Ok(rows) => {
            let mut text = format!("{}\n", plural(rows.len(), "binding", "bindings"));
            for (row, findings) in &rows {
                let checks: Vec<String> = findings
                    .iter()
                    .map(|f| format!("{}: {}", f.check, f.why))
                    .collect();
                text.push_str(&format!(
                    "{} / {} / {} ({}): {}\n",
                    row.device_name,
                    row.mode,
                    row.input_label,
                    row.action_name,
                    checks.join("; ")
                ));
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
    let count = |key: &str| crashes[key].as_array().map_or(0, Vec::len);
    let answer = json!({
        "previous_exit": crate::previous_run::state_json(),
        "crashes": crashes,
    });
    RunningSection {
        id: "last-run",
        full: Ok(pretty(&answer)),
        short: format!("{} crash dumps, {} panics", count("dumps"), count("panics")),
    }
}

/// The plugins and their state (`plugins.list`'s owner, the Plugins window's port).
fn plugins() -> RunningSection {
    let Some(port) = gremlin_ui::plugins_port::port() else {
        return RunningSection {
            id: "plugins",
            full: Err("The plugins are not available yet.".to_owned()),
            short: String::new(),
        };
    };
    let rows = port.rows();
    let mut text = String::new();
    for row in &rows {
        text.push_str(&format!("{} {}: {}", row.name, row.version, row.state));
        if !row.note.is_empty() {
            text.push_str(&format!(" ({})", row.note));
        }
        text.push('\n');
    }
    let on = rows.iter().filter(|r| r.state == "on").count();
    RunningSection {
        id: "plugins",
        full: Ok(text),
        short: format!("{}, {on} on", plural(rows.len(), "plugin", "plugins")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gremlin_os_win::diagnostics::RUNNING_SECTIONS;

    /// 01 S254: every section read here is one of the zip owner's, each once, with its short
    /// text; the ones whose owner isn't reachable here are left for the file's "Not read.".
    /// Fails on the old code: the program gave no Running now sections (`running_now` was the
    /// trait's empty default).
    #[test]
    fn the_diag_running_now_sections_are_the_zip_owners_and_each_comes_once() {
        let dir = std::env::temp_dir().join(format!("diag_running_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let got = sections(None, &dir, &dir);
        let ids: Vec<&str> = got.iter().map(|s| s.id).collect();
        assert_eq!(ids, ["memory", "health", "last-run", "plugins"]);
        for id in &ids {
            assert!(
                RUNNING_SECTIONS.iter().any(|(known, _, _)| known == id),
                "{id}"
            );
        }
        let last = got.iter().find(|s| s.id == "last-run").expect("last run");
        assert!(last
            .full
            .as_ref()
            .is_ok_and(|t| t.contains("previous_exit")));
        assert!(last.short.contains("crash dumps"), "{}", last.short);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
