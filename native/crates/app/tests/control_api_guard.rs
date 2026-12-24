// SPDX-License-Identifier: GPL-3.0-only

//! Control API guard (control API batch 1, 13 S10/S26): every call the program registers is
//! named on the spec page (`claude/program-map/13-control-api.md`) and, unless it is a `test.*`
//! call, has a tool in the MCP server (`tools/gremlin_mcp/server.py`). It reads the sources
//! only: no Qt, no program start. A new call added without its spec line or its MCP tool fails
//! here, not in a later audit.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// Calls that are registered but have no MCP tool, each with its reason. Keep it short: a call
/// goes here only when the user agreed the MCP server leaves it out. Empty since the Future rows
/// (`qt.log` got its tool in `more_tools.py`).
const NO_MCP_TOOL: &[(&str, &str)] = &[];

/// The calls control API batch 1 adds (CONTRACT-1.md), by owner. `test.*` ones need no MCP tool.
const BATCH_1_CALLS: &[&str] = &[
    // C1
    "program.exit",
    "program.restart",
    "program.version",
    "program.paths",
    "events.tail",
    "wait.until",
    "wait.idle",
    "api.batch",
    "log.mark",
    "log.since",
    // C2 (test mode)
    "test.clock.set",
    "test.snapshot",
    "test.restore",
    // C3
    "plugins.list",
    "plugins.enable",
    "plugins.disable",
    "plugins.call",
    "plugins.notices",
    "plugins.dismiss",
    "plugins.snapshots",
    "plugins.events",
    // C4
    "profile.state",
    "profile.get",
    "profile.export",
    "profile.import",
    "undo",
    "redo",
    "undo.list",
    "bindings.list",
    "bindings.get",
    "bindings.add",
    "bindings.set",
    "bindings.remove",
    "bindings.move",
    // 13 S187, S188 (BINDING-FLOW stage 1)
    "bindings.connect",
    "bindings.disconnect",
    "actions.types",
    "modes.list",
    // C5
    "health.list",
    "history.list",
    "history.restore",
    "search.query",
    "library.list",
    "library.get",
    "library.apply",
    "modules.get",
    "settings.get",
    "settings.flush",
    "drivers.status",
    "osc.send",
    "osc.recent",
    // C6
    "vjoy.read",
    "inputs.read",
    "outputs.recent",
    "outputs.held",
    "outputs.release_all",
    "input.simulate",
    "run.pause",
    "run.resume",
    // C7
    "window.popups",
    "menu.read",
    "window.errors",
    "window.wait",
    "window.find",
    "window.scroll",
    "window.close_all",
];

/// The calls control API batch 2 adds (CONTRACT-2.md), by owner. None is a `test.*` call: even
/// `ssm.test` (registered in test mode only) has an MCP tool, as `osc.send` does.
const BATCH_2_CALLS: &[&str] = &[
    // D1
    "trace.read",
    "trace.set",
    "trace.controls",
    "perf.response",
    "perf.latency",
    "threads.list",
    "program.ping",
    "support.bundle",
    "updates.status",
    "whatsnew.list",
    "whatsnew.get",
    // D2
    "options.changed",
    "help.get",
    "help.search",
    // D3
    "claims.list",
    "module.set",
    "calibration.get",
    "calibration.set",
    "calibration.save",
    "hidhide.state",
    "devices.info",
    "devices.rescan",
    "ssm.status",
    "ssm.test",
    // D4
    "device.export",
    "device.import",
    "library.save",
    "library.copy",
    "library.swap",
    // D5
    "profile.settings",
    "scripts.list",
    "scripts.set",
    "modes.add",
    "modes.rename",
    "modes.remove",
    // D6
    "logical.read",
    "xbox.pads",
    "xbox.read",
];

fn is_name_char(c: char) -> bool {
    c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '.'
}

/// The source without its `//` comment lines.
fn code_of(text: &str) -> String {
    text.lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Call names registered in one source: `.register("name", <spec>` and `add("name", <spec>`
/// (the registration helpers of the shell files; `reg(` is the data and device files' local helper). The name must be followed by a comma and a
/// non-string, so `config.register("section", "group", ...)` is not taken for a call.
fn registered_in(source: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    if !source.contains("ControlApi") {
        return found;
    }
    let code = code_of(source);
    for opener in [".register(", "add(", "reg("] {
        let mut from = 0;
        while let Some(at) = code[from..].find(opener) {
            let start = from + at;
            from = start + opener.len();
            // The facts registry's `global().register("screens", ..)` is not a call.
            if opener == ".register(" && code[..start].ends_with("global()") {
                continue;
            }
            if opener != ".register(" {
                let before = code[..start].chars().next_back();
                if before.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.') {
                    continue;
                }
            }
            let rest = code[from..].trim_start();
            let Some(rest) = rest.strip_prefix('"') else {
                continue;
            };
            let Some(end) = rest.find('"') else { continue };
            let name = &rest[..end];
            let after = rest[end + 1..].trim_start();
            let Some(after) = after.strip_prefix(',') else {
                continue;
            };
            let valid = !name.is_empty()
                && name.starts_with(|c: char| c.is_ascii_lowercase())
                && name.chars().all(is_name_char);
            if valid && !after.trim_start().starts_with('"') {
                found.insert(name.to_string());
            }
        }
    }
    found
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        // Test modules register throwaway calls of their own; they are not the program's.
        if stem == "tests" || stem.ends_with("_tests") {
            continue;
        }
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Every call the program registers.
fn registered_calls() -> BTreeSet<String> {
    let mut files = Vec::new();
    rust_files(&repo().join("native/crates/app/src"), &mut files);
    let mut all = BTreeSet::new();
    for file in files {
        let text = fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        all.extend(registered_in(&text));
    }
    all
}

/// Whether `name` stands in `page` as a whole call name (not the start of `log.mark` for `log`,
/// not the middle of `window.read`).
fn named_in(page: &str, name: &str) -> bool {
    let mut from = 0;
    while let Some(at) = page[from..].find(name) {
        let start = from + at;
        let end = start + name.len();
        from = end;
        let before = page[..start].chars().next_back();
        let after = page[end..].chars().next();
        let before_ok = !before.is_some_and(|c| is_name_char(c) || c == '-');
        let tail = page[end..].chars().take(2).collect::<Vec<_>>();
        let after_ok = match after {
            Some(c) if c.is_ascii_alphanumeric() || c == '_' || c == '-' => false,
            Some('.') => !tail.get(1).is_some_and(|c| c.is_ascii_lowercase()),
            _ => true,
        };
        if before_ok && after_ok {
            return true;
        }
    }
    false
}

/// The call names the MCP server makes (`_call("name"` and `_call_raw("name"`).
fn mcp_calls(server: &str) -> BTreeSet<String> {
    let code = code_of(server);
    let mut found = BTreeSet::new();
    for opener in ["_call(", "_call_raw("] {
        let mut from = 0;
        while let Some(at) = code[from..].find(opener) {
            from += at + opener.len();
            let rest = code[from..].trim_start();
            if let Some(rest) = rest.strip_prefix('"') {
                if let Some(end) = rest.find('"') {
                    found.insert(rest[..end].to_string());
                }
            }
        }
    }
    found
}

fn page() -> String {
    let path = repo().join("claude/program-map/13-control-api.md");
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The MCP server's tool lines: `server.py`, the subject files that hold its tools (split by
/// subject, job 65), `more_tools.py` (the Future rows' tools) and `bindings_tools.py` (the
/// binding connection tools), which `server.py` imports.
fn server() -> String {
    [
        "server.py",
        "window_tools.py",
        "run_trace_tools.py",
        "profile_tools.py",
        "device_tools.py",
        "library_tools.py",
        "io_tools.py",
        "plugin_tools.py",
        "program_tools.py",
        "diag_tools.py",
        "more_tools.py",
        "bindings_tools.py",
    ]
    .iter()
    .map(|name| {
        let path = repo().join("tools/gremlin_mcp").join(name);
        fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    })
    .collect::<Vec<_>>()
    .join("\n")
}

/// The scanner must see the calls that exist today; if it found nothing it would pass every
/// guard below for the wrong reason. Fails if a registration style changes unnoticed.
#[test]
fn the_scanner_sees_the_registered_calls() {
    let calls = registered_calls();
    for known in [
        "state",
        "run.start",
        "profile.load",
        "window.list",
        "option.set",
        "test.reset",
        "test.send_input",
    ] {
        assert!(calls.contains(known), "{known} not found among {calls:?}");
    }
    assert!(
        !calls.contains("action"),
        "a config register() was taken for a call"
    );
}

#[test]
fn the_scanner_reads_both_registration_styles() {
    let source = r#"
        use gremlin_core::control::ControlApi;
        api.register(
            "a.one",
            CallSpec::new("x"),
            handler,
        );
        add("b.two", main_spec("y"), |p, _| f(p));
        // add("c.commented", spec, h)
        config.register("action", "macro", "delay", Kind::Float);
        let padd = 3; xadd("d.glued", spec, h);
    "#;
    let found = registered_in(source);
    let want: BTreeSet<String> = ["a.one", "b.two"]
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    assert_eq!(found, want);
    assert!(registered_in("api.register(\"e.no_api\", spec, h);").is_empty());
}

#[test]
fn the_name_check_wants_the_whole_call_name() {
    assert!(named_in("the call `log` reads", "log"));
    assert!(named_in("`log`.", "log"));
    assert!(!named_in("only `log.mark` here", "log"));
    assert!(!named_in("window.read", "read"));
    assert!(named_in("run.start, run.stop", "run.stop"));
    assert!(!named_in("run.stopped", "run.stop"));
    assert!(named_in("see state. Then", "state"));
}

/// Every registered call is on page 13. Fails on a call added without a spec line.
#[test]
fn every_registered_call_is_on_the_spec_page() {
    let page = page();
    let missing: Vec<String> = registered_calls()
        .into_iter()
        .filter(|c| !named_in(&page, c))
        .collect();
    assert!(
        missing.is_empty(),
        "calls registered by the program but not named on claude/program-map/13-control-api.md: {missing:?}"
    );
}

/// Every registered call but `test.*` has an MCP tool (13 S10: one tool per call; `help` and
/// `call` are command-line only and are not registered calls of this kind).
#[test]
fn every_registered_call_has_an_mcp_tool_except_test_calls() {
    let tools = mcp_calls(&server());
    let missing: Vec<String> = registered_calls()
        .into_iter()
        .filter(|c| !c.starts_with("test."))
        .filter(|c| !NO_MCP_TOOL.iter().any(|(n, _)| *n == c.as_str()))
        .filter(|c| !tools.contains(c))
        .collect();
    assert!(
        missing.is_empty(),
        "calls registered by the program with no tool in tools/gremlin_mcp/server.py: {missing:?}"
    );
}

/// The exemption list does not carry calls that no longer exist or that got a tool.
#[test]
fn the_mcp_exemptions_are_real() {
    let calls = registered_calls();
    let tools = mcp_calls(&server());
    for (name, _) in NO_MCP_TOOL {
        assert!(calls.contains(*name), "{name} is not registered any more");
        assert!(
            !tools.contains(*name),
            "{name} has a tool now; drop it from the list"
        );
    }
}

/// Every tool names a call the program registers (a typo or a renamed call would otherwise
/// answer `unknown_call` only when someone uses it).
#[test]
fn every_mcp_tool_calls_a_registered_call() {
    let calls = registered_calls();
    let unknown: Vec<String> = mcp_calls(&server())
        .into_iter()
        .filter(|t| !calls.contains(t))
        .collect();
    assert!(
        unknown.is_empty(),
        "MCP tools for calls the program does not register: {unknown:?}"
    );
}

/// Fails on the code before batch 1 (none of these calls exist there): the whole batch is
/// registered, on the page and in the MCP server.
#[test]
fn the_batch_1_calls_are_registered_documented_and_in_the_mcp_server() {
    let calls = registered_calls();
    let page = page();
    let tools = mcp_calls(&server());
    let not_registered: Vec<&&str> = BATCH_1_CALLS
        .iter()
        .filter(|c| !calls.contains(**c))
        .collect();
    let not_on_page: Vec<&&str> = BATCH_1_CALLS
        .iter()
        .filter(|c| !named_in(&page, c))
        .collect();
    let no_tool: Vec<&&str> = BATCH_1_CALLS
        .iter()
        .filter(|c| !c.starts_with("test.") && !tools.contains(**c))
        .collect();
    assert!(
        not_registered.is_empty(),
        "not registered: {not_registered:?}"
    );
    assert!(not_on_page.is_empty(), "not on page 13: {not_on_page:?}");
    assert!(no_tool.is_empty(), "no MCP tool: {no_tool:?}");
}

/// Fails on the code before batch 2 (none of these calls exist there): the whole batch is
/// registered, on the page and in the MCP server.
#[test]
fn the_batch_2_calls_are_registered_documented_and_in_the_mcp_server() {
    let calls = registered_calls();
    let page = page();
    let tools = mcp_calls(&server());
    let not_registered: Vec<&&str> = BATCH_2_CALLS
        .iter()
        .filter(|c| !calls.contains(**c))
        .collect();
    let not_on_page: Vec<&&str> = BATCH_2_CALLS
        .iter()
        .filter(|c| !named_in(&page, c))
        .collect();
    let no_tool: Vec<&&str> = BATCH_2_CALLS
        .iter()
        .filter(|c| !tools.contains(**c))
        .collect();
    assert!(
        not_registered.is_empty(),
        "not registered: {not_registered:?}"
    );
    assert!(not_on_page.is_empty(), "not on page 13: {not_on_page:?}");
    assert!(no_tool.is_empty(), "no MCP tool: {no_tool:?}");
}

/// The non-test calls the Future rows add (FT-CONTRACT section 5); each has a tool in
/// `more_tools.py`. Fails on the code before them (no such tool there).
const FUTURE_CALLS: &[&str] = &[
    "doctor.run",
    "crash.list",
    "devices.history",
    "env.changes",
    "env.events",
    "window.move",
    "window.state",
    "screens.list",
    "tray.set",
    "tray.state",
    "perf.cpu",
    "perf.frames",
    "binding.explain",
    "session.record",
    "session.replay",
    "bindings.stats",
    "profile.diff",
    "history.diff",
    "osc.diagnose",
    "program.stacks",
    "program.dump",
    "qt.log",
];

#[test]
fn the_future_calls_have_mcp_tools() {
    let tools = mcp_calls(&server());
    let no_tool: Vec<&&str> = FUTURE_CALLS
        .iter()
        .filter(|c| !tools.contains(**c))
        .collect();
    assert!(no_tool.is_empty(), "no MCP tool: {no_tool:?}");
}

/// The registration of `call` in `code`: from its opener to the next registration opener.
fn registration_of(code: &str, call: &str) -> Option<String> {
    let quoted = format!("\"{call}\"");
    let mut from = 0;
    while let Some(at) = code[from..].find(&quoted) {
        let name_at = from + at;
        from = name_at + quoted.len();
        let before = code[..name_at].trim_end();
        let opened = [".register(", "add(", "reg("]
            .iter()
            .any(|o| before.ends_with(o));
        let after = code[from..].trim_start();
        if !opened || !after.starts_with(',') || after[1..].trim_start().starts_with('"') {
            continue;
        }
        let rest = &code[from..];
        let end = [".register(", "add(", "reg("]
            .iter()
            .filter_map(|o| rest.find(o))
            .min()
            .unwrap_or(rest.len());
        return Some(rest[..end].to_string());
    }
    None
}

/// 13 S138 (FT-APIROW gap 5): every entry on `control_safe`'s safe list names a registered
/// call and an argument that call takes, so a renamed call or argument leaves no stale entry
/// that would write a value the new name never meant. An argument counts as taken when its
/// name is quoted in the call's registration or, for one a shared helper adds
/// (`save_args`), anywhere in that file; `wait` only through `.wait_flag(`.
#[test]
fn every_safe_list_entry_names_a_registered_call_and_an_argument_it_takes() {
    let mut files = Vec::new();
    rust_files(&repo().join("native/crates/app/src"), &mut files);
    let codes: Vec<String> = files
        .iter()
        .filter_map(|f| fs::read_to_string(f).ok())
        .filter(|t| t.contains("ControlApi"))
        .map(|t| code_of(&t))
        .collect();
    assert!(!codes.is_empty(), "no source with registrations was read");
    let registered = registered_calls();
    let mut bad = Vec::new();
    for (call, args) in gremlin_core::control_safe::SAFE {
        if !registered.contains(*call) {
            bad.push(format!("{call}: not a registered call"));
            continue;
        }
        let found = codes
            .iter()
            .find_map(|c| registration_of(c, call).map(|r| (c, r)));
        let Some((code, registration)) = found else {
            bad.push(format!("{call}: registration not found"));
            continue;
        };
        for arg in *args {
            let quoted = format!("\"{arg}\"");
            let taken = if *arg == "wait" {
                registration.contains(".wait_flag(")
            } else {
                registration.contains(&quoted) || code.contains(&quoted)
            };
            if !taken {
                bad.push(format!("{call}: no argument {arg}"));
            }
        }
    }
    assert!(bad.is_empty(), "stale safe-list entries: {bad:#?}");
}
