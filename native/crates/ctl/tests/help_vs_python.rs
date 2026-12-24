// SPDX-License-Identifier: GPL-3.0-only

//! Help text and usage errors against what the old CLI printed
//! (captured at 80 columns into tests/fixtures/help_*.txt; the error texts
//! below were captured from the same old program CLI).

#![allow(clippy::unwrap_used, reason = "test code")]

use gremlin_ctl::cli::{main_with, EXIT_OK, EXIT_USAGE};
use gremlin_ctl::client::{Client, ClientError};

fn never() -> Result<Client, ClientError> {
    Err(ClientError::Off("never opened".into()))
}

fn run(args: &[&str]) -> (i32, String, String) {
    let argv: Vec<String> = args.iter().map(|s| (*s).to_string()).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = main_with(&argv, &mut out, &mut err, &never);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

fn fixture(name: &str) -> String {
    let path = format!(
        "{}/tests/fixtures/help_{name}.txt",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(path).unwrap().replace("\r\n", "\n")
}

#[test]
fn every_command_help_matches_python() {
    for name in [
        "state",
        "devices",
        "run",
        "profile",
        "commands",
        "run-command",
        "actions",
        "action",
        "option",
        "options",
        "trace",
        "log",
        "windows",
        "window",
        "program",
        "plugins",
        "wait",
        "batch",
        "support",
        "ping",
        "call",
        "help",
    ] {
        for flag in ["--help", "-h"] {
            let (code, out, err) = run(&[name, flag]);
            assert_eq!((code, err.as_str()), (EXIT_OK, ""), "{name} {flag}");
            assert_eq!(out, fixture(name), "{name} {flag}");
        }
    }
}

#[test]
fn top_help_matches_python() {
    let want = fixture("top");
    for args in [
        &[][..],
        &["--help"],
        &["-h"],
        &["help"],
        &["--json"],
        &["--timeout", "3"],
    ] {
        let (code, out, _) = run(args);
        assert_eq!(code, EXIT_OK, "{args:?}");
        assert_eq!(out, want, "{args:?}");
    }
}

#[test]
fn help_json_lists_the_commands() {
    let (code, out, _) = run(&["help", "--json"]);
    assert_eq!(code, EXIT_OK);
    assert!(out.starts_with("[\n  {\n    \"command\": \"state\",\n    \"help\": \"shows the program version, profile, mode, tracing, Health and Screen Saver Mode\"\n  },\n  {\n    \"command\": \"devices\","));
    assert_eq!(out.matches("\"command\"").count(), 22);
}

const TOP_USAGE: &str = "usage: gremlin-ctl [-h] [--json] [--timeout TIMEOUT] COMMAND ...\n";
const WINDOW_USAGE: &str = "usage: gremlin-ctl window [-h]
                          {open,close,read,screenshot,press,type,key,click,drag,resize,set}
                          target [rest ...]
";

fn wrong(args: &[&str], usage: &str, message: &str) {
    let (code, out, err) = run(args);
    assert_eq!(code, EXIT_USAGE, "{args:?}");
    assert_eq!(out, "", "{args:?}");
    assert_eq!(
        err,
        format!("{usage}gremlin-ctl: error: {message}\n"),
        "{args:?}"
    );
}

#[test]
fn usage_errors_match_python() {
    let choices = "'state', 'devices', 'run', 'profile', 'commands', 'run-command', 'actions', 'action', 'option', 'options', 'trace', 'log', 'windows', 'window', 'program', 'plugins', 'wait', 'batch', 'support', 'ping', 'call', 'help'";
    wrong(
        &["bogus"],
        TOP_USAGE,
        &format!("argument COMMAND: invalid choice: 'bogus' (choose from {choices})"),
    );
    wrong(
        &["run"],
        "usage: gremlin-ctl run [-h] {start,stop}\n",
        "the following arguments are required: action",
    );
    wrong(
        &["run", "foo"],
        "usage: gremlin-ctl run [-h] {start,stop}\n",
        "argument action: invalid choice: 'foo' (choose from 'start', 'stop')",
    );
    wrong(
        &["log", "-n", "0"],
        "usage: gremlin-ctl log [-h] [-n LINES] [{system,trace}]\n",
        "argument -n/--lines: must be 1-2000: '0'",
    );
    wrong(
        &["log", "-n", "x"],
        "usage: gremlin-ctl log [-h] [-n LINES] [{system,trace}]\n",
        "argument -n/--lines: not a whole number: 'x'",
    );
    wrong(
        &["--timeout", "0", "state"],
        TOP_USAGE,
        "argument --timeout: must be more than 0: '0'",
    );
    wrong(
        &["window"],
        WINDOW_USAGE,
        "the following arguments are required: action, target",
    );
    wrong(
        &["window", "open"],
        WINDOW_USAGE,
        "the following arguments are required: target",
    );
    wrong(
        &["window", "type", "a"],
        WINDOW_USAGE,
        "window type takes 3 argument(s)",
    );
    // The window tools (13 S39-S44), captured from the old program.
    wrong(
        &["window", "key", "W"],
        WINDOW_USAGE,
        "window key takes 2-3 argument(s)",
    );
    wrong(
        &["window", "click", "W", "a", "b", "c", "d"],
        WINDOW_USAGE,
        "window click takes 2-4 argument(s)",
    );
    wrong(
        &["window", "resize", "W", "x", "5"],
        WINDOW_USAGE,
        "WIDTH must be a whole number: 'x'",
    );
    wrong(
        &["window", "read", "W", "more"],
        WINDOW_USAGE,
        "window read takes only the word details",
    );
    wrong(
        &["window", "bogus", "W"],
        WINDOW_USAGE,
        "argument action: invalid choice: 'bogus' (choose from 'open', 'close', 'read', 'screenshot', 'press', 'type', 'key', 'click', 'drag', 'resize', 'set')",
    );
    wrong(
        &["option", "set", "a/b/c"],
        "usage: gremlin-ctl option [-h] {get,set} key [value]\n",
        "option set needs a value",
    );
    wrong(
        &["profile", "load"],
        "usage: gremlin-ctl profile [-h] [--without-unfinished] [--confirm]\n                           {load,save,export} [file]\n",
        "profile load needs a file",
    );
    wrong(
        &["call", "x", "[1]"],
        "usage: gremlin-ctl call [-h] name [args]\n",
        "call args must be a JSON object, e.g. {\"lines\": 5}",
    );
    wrong(
        &["trace", "status", "foo"],
        "usage: gremlin-ctl trace [-h] {on,off,status,read} [category]\n",
        "trace status takes no category",
    );
    wrong(
        &["state", "extra"],
        TOP_USAGE,
        "unrecognized arguments: extra",
    );
    wrong(
        &["--timeout"],
        TOP_USAGE,
        "argument --timeout: expected one argument",
    );
    wrong(&["-n"], TOP_USAGE, "unrecognized arguments: -n");
    wrong(
        &["run", "start", "stop"],
        TOP_USAGE,
        "unrecognized arguments: stop",
    );
    wrong(
        &["log", "trace", "-n5", "state"],
        TOP_USAGE,
        "unrecognized arguments: state",
    );
}

#[test]
fn json_mode_writes_the_error_as_json_too() {
    let (code, out, err) = run(&["--json", "bogus"]);
    assert_eq!(code, EXIT_USAGE);
    assert!(err.starts_with(TOP_USAGE));
    assert_eq!(
        out,
        "{\"ok\": false, \"code\": \"bad_args\", \"error\": \"argument COMMAND: invalid choice: 'bogus' (choose from 'state', 'devices', 'run', 'profile', 'commands', 'run-command', 'actions', 'action', 'option', 'options', 'trace', 'log', 'windows', 'window', 'program', 'plugins', 'wait', 'batch', 'support', 'ping', 'call', 'help')\", \"exit\": 2}\n"
    );
    // --json after the command counts as well.
    let (code, out, _) = run(&["run", "foo", "--json"]);
    assert_eq!(code, EXIT_USAGE);
    assert!(out.starts_with("{\"ok\": false, \"code\": \"bad_args\""));
}

/// The batch 1 words (control API batch 1): their usage errors. There is no old-program twin, so
/// these texts are the ones the parser prints for the new fixtures.
#[test]
fn the_new_words_refuse_a_mistyped_line() {
    let program = "usage: gremlin-ctl program [-h] [--without-unfinished]\n                           {exit,restart,version,paths} [{save,discard}]\n";
    wrong(
        &["program"],
        program,
        "the following arguments are required: action",
    );
    wrong(
        &["program", "quit"],
        program,
        "argument action: invalid choice: 'quit' (choose from 'exit', 'restart', 'version', 'paths')",
    );
    wrong(
        &["program", "exit", "now"],
        program,
        "argument how: invalid choice: 'now' (choose from 'save', 'discard')",
    );
    wrong(
        &["program", "version", "save"],
        program,
        "program version takes no save or discard",
    );
    wrong(
        &["plugins"],
        "usage: gremlin-ctl plugins [-h] {list}\n",
        "the following arguments are required: action",
    );
    let wait = "usage: gremlin-ctl wait [-h] {until,idle} [rest ...]\n";
    wrong(
        &["wait"],
        wait,
        "the following arguments are required: action",
    );
    wrong(&["wait", "until"], wait, "wait until takes state");
    wrong(
        &["wait", "until", "state", "run"],
        wait,
        "wait until takes: state FIELD VALUE [SECONDS]",
    );
    wrong(
        &["wait", "until", "window", "Health", "gone"],
        wait,
        "wait until takes state",
    );
    wrong(
        &["wait", "idle", "x"],
        wait,
        "SECONDS must be a number from 0.1 to 30: 'x'",
    );
    wrong(
        &["wait", "idle", "31"],
        wait,
        "SECONDS must be a number from 0.1 to 30: '31'",
    );
    wrong(
        &["wait", "idle", "1", "2"],
        wait,
        "wait idle takes 0-1 argument(s)",
    );
}
