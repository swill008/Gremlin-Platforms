// SPDX-License-Identifier: GPL-3.0-only

//! gremlin-ctl: argument parsing, calls and printing. Each command makes one call
//! (claude/plans/control-api-contract.md). Readable text by default, --json
//! for scripts. Exit codes (S11): 0 done, 1 the call failed (also when the
//! program stopped answering during it), 2 the command was typed wrong (usage
//! text on stderr), 3 protocol version mismatch, 4 the program isn't running
//! or control from other programs is off.
//!
//! The parser is argparse's behaviour for this one command line, by hand: no
//! parser dependency, and the same words in the errors.

use std::io::Write;
use std::path::{Component, Path, PathBuf};

use serde_json::{Map, Value};

use crate::client::{self, Client, ClientError, DEFAULT_CALL_TIMEOUT_S};
use crate::format::{json_pretty, py_repr, result_text};
use crate::help::{SUB_HELP, TOP_HELP};

pub const EXIT_OK: i32 = 0;
pub const EXIT_CALL_ERROR: i32 = 1;
pub const EXIT_USAGE: i32 = 2;
pub const EXIT_VERSION: i32 = 3;
pub const EXIT_NOT_RUNNING: i32 = 4;

pub const LOG_LINES_MAX: i64 = 2000;

/// (command, its one-line help), the order of `gremlin-ctl help`.
pub const COMMANDS: [(&str, &str); 22] = [
    (
        "state",
        "shows the program version, profile, mode, tracing, Health and Screen Saver Mode",
    ),
    ("devices", "lists your devices, plugged in or not"),
    ("run", "starts or stops the profile"),
    ("profile", "loads or saves the profile"),
    ("commands", "lists the menu command ids and names"),
    ("run-command", "runs a menu command by its id"),
    ("actions", "lists the actions of a window"),
    ("action", "runs one action of a window, with no click"),
    ("option", "reads or changes an Options setting"),
    ("options", "lists the Options settings"),
    ("trace", "turns tracing on or off, or shows it"),
    ("log", "shows the last lines of the system or trace log"),
    ("windows", "lists the program's windows"),
    (
        "window",
        "opens, closes, reads or screenshots a window, or acts in it",
    ),
    (
        "program",
        "quits or restarts the program; shows its version or paths",
    ),
    ("plugins", "lists the plugins"),
    (
        "wait",
        "waits until the program is idle or something is true",
    ),
    (
        "batch",
        "runs a list of calls from a JSON file as one batch",
    ),
    (
        "support",
        "saves the Save Diagnostics zip for a support request",
    ),
    ("ping", "tells a busy program from a dead one"),
    ("call", "makes any call by name, with args as a JSON object"),
    (
        "help",
        "shows this help, which lists the commands and what they do",
    ),
];

const TOP_USAGE: &str = "usage: gremlin-ctl [-h] [--json] [--timeout TIMEOUT] COMMAND ...\n";

/// Positional arguments of each command: (name, choices, required, many).
type Pos = (&'static str, &'static [&'static str], bool, bool);

fn positionals(command: &str) -> &'static [Pos] {
    match command {
        "run" => &[("action", &["start", "stop"], true, false)],
        "profile" => &[
            ("action", &["load", "save", "export"], true, false),
            ("file", &[], false, false),
        ],
        "run-command" => &[("id", &[], true, false)],
        "actions" => &[("window", &[], true, false), ("page", &[], false, false)],
        "action" => &[
            ("window", &[], true, false),
            ("id", &[], true, false),
            ("args", &[], false, false),
        ],
        "option" => &[
            ("action", &["get", "set"], true, false),
            ("key", &[], true, false),
            ("value", &[], false, false),
        ],
        "options" => &[("action", &["list"], false, false)],
        "trace" => &[
            ("action", &["on", "off", "status", "read"], true, false),
            ("category", &[], false, false),
        ],
        "log" => &[("which", &["system", "trace"], false, false)],
        "window" => &[
            (
                "action",
                &[
                    "open",
                    "close",
                    "read",
                    "screenshot",
                    "press",
                    "type",
                    "key",
                    "click",
                    "drag",
                    "resize",
                    "set",
                ],
                true,
                false,
            ),
            ("target", &[], true, false),
            ("rest", &[], false, true),
        ],
        "program" => &[
            (
                "action",
                &["exit", "restart", "version", "paths"],
                true,
                false,
            ),
            ("how", &["save", "discard"], false, false),
        ],
        "plugins" => &[("action", &["list"], true, false)],
        "wait" => &[
            ("action", &["until", "idle"], true, false),
            ("rest", &[], false, true),
        ],
        "batch" => &[("file", &[], true, false)],
        "support" => &[
            ("action", &["bundle"], true, false),
            ("name", &[], false, false),
        ],
        "ping" => &[("seconds", &[], false, false)],
        "help" => &[
            ("action", &["get", "search"], false, false),
            ("rest", &[], false, true),
        ],
        "call" => &[("name", &[], true, false), ("args", &[], false, false)],
        _ => &[],
    }
}

/// The parsed command line.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Args {
    pub json: bool,
    pub timeout: f64,
    /// None: no command typed (the help is shown).
    pub command: Option<String>,
    /// The command's positionals, in order (`rest` flattened at the end).
    pub values: Vec<String>,
    pub lines: i64,
    /// `action ... --confirm`: answers a destructive action's question Yes; `profile save|export
    /// --confirm`: writes although the file had replaced characters (04 S110).
    pub confirm: bool,
    /// `profile save|export` and `program exit|restart save` with `--without-unfinished`: the
    /// write leaves the unfinished boxes out instead of being refused (13 S20, S61, S69).
    pub without_unfinished: bool,
}

/// What a command line parsed to.
enum Parsed {
    Run(Args),
    /// -h / --help: the text for stdout.
    Help(&'static str),
}

/// A mistyped command line: the usage text of the parser that refused it.
struct ArgumentError {
    usage: String,
    message: String,
}

fn usage_of(help: &str) -> String {
    let end = help.find("\n\n").map_or(help.len(), |i| i + 1);
    help[..end].to_string()
}

fn sub_help(command: &str) -> &'static str {
    SUB_HELP
        .iter()
        .find(|(n, _)| *n == command)
        .map_or(TOP_HELP, |(_, h)| h)
}

fn arg_error(usage: &str, message: impl Into<String>) -> ArgumentError {
    ArgumentError {
        usage: usage.to_string(),
        message: message.into(),
    }
}

fn is_negative_number(text: &str) -> bool {
    let Some(rest) = text.strip_prefix('-') else {
        return false;
    };
    let (int, frac) = rest
        .split_once('.')
        .map_or((rest, None), |(a, b)| (a, Some(b)));
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    match frac {
        None => digits(int),
        Some(f) => (int.is_empty() || digits(int)) && digits(f),
    }
}

/// A word that argparse would take as an option string.
fn looks_like_option(word: &str) -> bool {
    word.len() > 1 && word.starts_with('-') && !is_negative_number(word) && !word.contains(' ')
}

/// The long option `word` names (`--tim` is `--timeout` when unique), with
/// an attached `=value`.
fn match_long<'a>(
    word: &'a str,
    longs: &[&'static str],
) -> Option<(&'static str, Option<&'a str>)> {
    let (name, value) = match word.split_once('=') {
        Some((n, v)) => (n, Some(v)),
        None => (word, None),
    };
    if !name.starts_with("--") {
        return None;
    }
    if let Some(exact) = longs.iter().find(|l| **l == name) {
        return Some((exact, value));
    }
    let hits: Vec<&&str> = longs.iter().filter(|l| l.starts_with(name)).collect();
    if let [one] = hits.as_slice() {
        return Some((one, value));
    }
    None
}

fn positive_float(text: &str) -> Result<f64, String> {
    let value: f64 = text
        .trim()
        .parse()
        .map_err(|_| format!("not a number: {}", py_repr(text)))?;
    if value > 0.0 {
        Ok(value)
    } else {
        Err(format!("must be more than 0: {}", py_repr(text)))
    }
}

fn log_lines(text: &str) -> Result<i64, String> {
    let t = text.trim();
    let digits = t.strip_prefix(['+', '-']).unwrap_or(t);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!("not a whole number: {}", py_repr(text)));
    }
    match t.parse::<i64>() {
        Ok(v) if (1..=LOG_LINES_MAX).contains(&v) => Ok(v),
        _ => Err(format!("must be 1-{LOG_LINES_MAX}: {}", py_repr(text))),
    }
}

/// Parses the words (already with --json first).
fn parse(words: &[String]) -> Result<Parsed, ArgumentError> {
    let mut args = Args {
        timeout: DEFAULT_CALL_TIMEOUT_S,
        lines: 50,
        ..Args::default()
    };
    let mut extras: Vec<String> = Vec::new();
    let top_longs = ["--help", "--json", "--timeout"];
    let mut i = 0;
    while i < words.len() {
        let word = words[i].as_str();
        if word == "--" {
            i += 1;
            break;
        }
        if !looks_like_option(word) {
            break;
        }
        if word == "-h" {
            return Ok(Parsed::Help(TOP_HELP));
        }
        match match_long(word, &top_longs) {
            Some(("--help", None)) => return Ok(Parsed::Help(TOP_HELP)),
            Some(("--json", None)) => args.json = true,
            Some(("--timeout", attached)) => {
                let value = match attached {
                    Some(v) => v.to_string(),
                    None => match words.get(i + 1) {
                        Some(next) if !looks_like_option(next) && next != "--" => {
                            i += 1;
                            next.clone()
                        }
                        _ => {
                            return Err(arg_error(
                                TOP_USAGE,
                                "argument --timeout: expected one argument",
                            ));
                        }
                    },
                };
                args.timeout = positive_float(&value)
                    .map_err(|m| arg_error(TOP_USAGE, format!("argument --timeout: {m}")))?;
            }
            Some((name, Some(_))) if name != "--timeout" => {
                return Err(arg_error(
                    TOP_USAGE,
                    format!(
                        "argument {name}: ignored explicit argument {}",
                        py_repr(word.split_once('=').map_or("", |(_, v)| v))
                    ),
                ));
            }
            _ => extras.push(word.to_string()),
        }
        i += 1;
    }
    let mut rest = &words[i.min(words.len())..];
    if let Some((first, tail)) = rest.split_first() {
        let known: Vec<&str> = COMMANDS.iter().map(|(n, _)| *n).collect();
        if !known.contains(&first.as_str()) {
            let choices: Vec<String> = known.iter().map(|n| format!("'{n}'")).collect();
            return Err(arg_error(
                TOP_USAGE,
                format!(
                    "argument COMMAND: invalid choice: {} (choose from {})",
                    py_repr(first),
                    choices.join(", ")
                ),
            ));
        }
        args.command = Some(first.clone());
        rest = tail;
    }
    if let Some(command) = args.command.clone() {
        if let Some(help) = parse_sub(&command, rest, &mut args, &mut extras)? {
            return Ok(Parsed::Help(help));
        }
    }
    if !extras.is_empty() {
        return Err(arg_error(
            TOP_USAGE,
            format!("unrecognized arguments: {}", extras.join(" ")),
        ));
    }
    Ok(Parsed::Run(args))
}

/// The command's own words. `Some(help)` for -h.
fn parse_sub(
    command: &str,
    words: &[String],
    args: &mut Args,
    extras: &mut Vec<String>,
) -> Result<Option<&'static str>, ArgumentError> {
    let help = sub_help(command);
    let usage = usage_of(help);
    let spec = positionals(command);
    let sub_longs: &[&'static str] = if command == "log" {
        &["--help", "--lines"]
    } else if command == "action" {
        &["--help", "--confirm"]
    } else if command == "profile" {
        &["--help", "--without-unfinished", "--confirm"]
    } else if command == "program" {
        &["--help", "--without-unfinished"]
    } else {
        &["--help"]
    };
    let mut given: Vec<String> = Vec::new();
    let mut only_positional = false;
    let mut i = 0;
    while i < words.len() {
        let word = words[i].as_str();
        i += 1;
        if !only_positional && word == "--" {
            only_positional = true;
            continue;
        }
        if !only_positional && looks_like_option(word) {
            if word == "-h" {
                return Ok(Some(help));
            }
            let lines_option = command == "log" && word.starts_with("-n");
            if lines_option && !word.starts_with("--") {
                let value = if word.len() > 2 {
                    word[2..].to_string()
                } else {
                    match words.get(i) {
                        Some(next) if !looks_like_option(next) && next != "--" => {
                            i += 1;
                            next.clone()
                        }
                        _ => {
                            return Err(arg_error(
                                &usage,
                                "argument -n/--lines: expected one argument",
                            ));
                        }
                    }
                };
                args.lines = log_lines(&value)
                    .map_err(|m| arg_error(&usage, format!("argument -n/--lines: {m}")))?;
                continue;
            }
            match match_long(word, sub_longs) {
                Some(("--help", None)) => return Ok(Some(help)),
                Some(("--confirm", None)) => args.confirm = true,
                Some(("--without-unfinished", None)) => args.without_unfinished = true,
                Some(("--lines", attached)) => {
                    let value = match attached {
                        Some(v) => v.to_string(),
                        None => match words.get(i) {
                            Some(next) if !looks_like_option(next) && next != "--" => {
                                i += 1;
                                next.clone()
                            }
                            _ => {
                                return Err(arg_error(
                                    &usage,
                                    "argument -n/--lines: expected one argument",
                                ));
                            }
                        },
                    };
                    args.lines = log_lines(&value)
                        .map_err(|m| arg_error(&usage, format!("argument -n/--lines: {m}")))?;
                }
                _ => extras.push(word.to_string()),
            }
            continue;
        }
        // A positional: filled in order; the ones left over are extras.
        let slot = if given.len() < spec.len() {
            Some(spec[given.len()])
        } else {
            spec.last().copied().filter(|p| p.3)
        };
        match slot {
            Some((name, choices, _, _)) => {
                if !choices.is_empty() && !choices.contains(&word) {
                    let list: Vec<String> = choices.iter().map(|c| format!("'{c}'")).collect();
                    return Err(arg_error(
                        &usage,
                        format!(
                            "argument {name}: invalid choice: {} (choose from {})",
                            py_repr(word),
                            list.join(", ")
                        ),
                    ));
                }
                given.push(word.to_string());
            }
            None => extras.push(word.to_string()),
        }
    }
    let missing: Vec<&str> = spec
        .iter()
        .enumerate()
        .filter(|(n, p)| p.2 && *n >= given.len())
        .map(|(_, p)| p.0)
        .collect();
    if !missing.is_empty() {
        return Err(arg_error(
            &usage,
            format!(
                "the following arguments are required: {}",
                missing.join(", ")
            ),
        ));
    }
    args.values = given;
    Ok(None)
}

// Requests -------------------------------------------------------------------

/// (call name, args), built from the parsed command line.
pub type Request = (String, Map<String, Value>);

/// A mistake found after parsing (missing or bad argument).
struct UsageError(String);

/// Option set values: JSON when it reads as JSON (true, 5, 0.5, [..]),
/// otherwise the text as it is.
fn parse_value(text: &str) -> Value {
    gremlin_core::pyjson::parse(text).unwrap_or_else(|_| Value::String(text.to_string()))
}

/// `_where`: an item's name, or a point "X,Y" as [x, y] (`int` or `float` of each:
/// a part with a dot is a float).
fn where_value(text: &str) -> Value {
    let parts: Vec<&str> = text.split(',').collect();
    if let [a, b] = parts.as_slice() {
        let num = |s: &str| -> Option<Value> {
            if s.contains('.') {
                gremlin_core::pyfloat::python_float(s).map(Value::from)
            } else {
                gremlin_core::pyfloat::python_int(s).map(Value::from)
            }
        };
        if let (Some(x), Some(y)) = (num(a), num(b)) {
            return Value::Array(vec![x, y]);
        }
    }
    Value::String(text.to_string())
}

/// The seconds a wait may take: 0.1 to 30, as the program's `timeout_s` allows.
fn wait_seconds(text: &str) -> Result<Value, UsageError> {
    match gremlin_core::pyfloat::python_float(text) {
        Some(s) if (0.1..=30.0).contains(&s) => Ok(Value::from(s)),
        _ => Err(UsageError(format!(
            "SECONDS must be a number from 0.1 to 30: {}",
            py_repr(text)
        ))),
    }
}

/// The seconds `ping` waits for each thread: 0.1 to 10, as the program's `timeout_s` allows.
fn ping_seconds(text: &str) -> Result<Value, UsageError> {
    match gremlin_core::pyfloat::python_float(text) {
        Some(s) if (0.1..=10.0).contains(&s) => Ok(Value::from(s)),
        _ => Err(UsageError(format!(
            "SECONDS must be a number from 0.1 to 10: {}",
            py_repr(text)
        ))),
    }
}

/// `batch FILE`: the file's calls as `api.batch` takes them (13 S66, S83). The file holds a JSON
/// list of `{"call": name, "args": {...}}`, or an object `{"calls": [...], "stop_on_error": bool}`.
fn batch_request(path: &str) -> Result<Request, UsageError> {
    let raw = std::fs::read(path)
        .map_err(|e| UsageError(format!("can't read {}: {e}", py_repr(path))))?;
    let raw = String::from_utf8(raw)
        .map_err(|_| UsageError(format!("{} is not UTF-8 text", py_repr(path))))?;
    let raw = raw.strip_prefix('\u{feff}').unwrap_or(&raw);
    let doc = gremlin_core::pyjson::parse(raw)
        .map_err(|e| UsageError(format!("{} is not JSON: {e}", py_repr(path))))?;
    let shape = "the batch file is a list of {\"call\": name, \"args\": {...}}, \
                 or {\"calls\": [...], \"stop_on_error\": true}";
    let mut call_args = Map::new();
    match doc {
        Value::Array(calls) => {
            call_args.insert("calls".into(), Value::Array(calls));
        }
        Value::Object(mut map) => {
            let Some(calls @ Value::Array(_)) = map.remove("calls") else {
                return Err(UsageError(shape.into()));
            };
            call_args.insert("calls".into(), calls);
            if let Some(stop) = map.remove("stop_on_error") {
                call_args.insert("stop_on_error".into(), stop);
            }
            if !map.is_empty() {
                return Err(UsageError(shape.into()));
            }
        }
        _ => return Err(UsageError(shape.into())),
    }
    Ok(("api.batch".into(), call_args))
}

/// `wait until|idle ...`: the call and its arguments (13 S61).
fn wait_request(words: &[String]) -> Result<Request, UsageError> {
    let action = words.first().map_or("", String::as_str);
    let rest = &words[words.len().min(1)..];
    let text = |s: &str| Value::String(s.to_string());
    let mut call_args = Map::new();
    if action == "idle" {
        match rest {
            [] => {}
            [secs] => {
                call_args.insert("timeout_s".into(), wait_seconds(secs)?);
            }
            _ => return Err(UsageError("wait idle takes 0-1 argument(s)".into())),
        }
        return Ok(("wait.idle".into(), call_args));
    }
    let what = rest.first().map_or("", String::as_str);
    let more = &rest[rest.len().min(1)..];
    // `wait.until` polls a read call; the word `state` polls the read call `state`.
    if what != "state" {
        return Err(UsageError("wait until takes state".into()));
    }
    let shape = "state FIELD VALUE [SECONDS]";
    if more.len() < 2 || more.len() > 3 {
        return Err(UsageError(format!("wait until takes: {shape}")));
    }
    call_args.insert("what".into(), text(what));
    call_args.insert("field".into(), text(&more[0]));
    call_args.insert("equals".into(), parse_value(&more[1]));
    if let Some(secs) = more.get(2) {
        call_args.insert("timeout_s".into(), wait_seconds(secs)?);
    }
    Ok(("wait.until".into(), call_args))
}

/// `_whole`: a whole number or the usage error naming `what`.
fn whole(text: &str, what: &str) -> Result<i64, UsageError> {
    gremlin_core::pyfloat::python_int(text)
        .ok_or_else(|| UsageError(format!("{what} must be a whole number: {}", py_repr(text))))
}

/// Absolute and normalised, symlinks
/// resolved when the path exists.
fn resolve(path: &str) -> String {
    if let Ok(real) = std::fs::canonicalize(path) {
        let text = real.to_string_lossy().into_owned();
        if let Some(unc) = text.strip_prefix(r"\\?\UNC\") {
            return format!(r"\\{unc}");
        }
        return text
            .strip_prefix(r"\\?\")
            .map_or(text.clone(), str::to_string);
    }
    let base: PathBuf = if Path::new(path).is_absolute() {
        PathBuf::new()
    } else {
        std::env::current_dir().unwrap_or_default()
    };
    let mut out = base;
    for part in Path::new(path).components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out.to_string_lossy().into_owned()
}

fn obj(pairs: &[(&str, Value)]) -> Map<String, Value> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_string(), v.clone()))
        .collect()
}

fn build_request(args: &Args) -> Result<Request, UsageError> {
    let command = args.command.as_deref().unwrap_or("");
    let v = &args.values;
    let get = |n: usize| v.get(n).map(String::as_str);
    let text = |s: &str| Value::String(s.to_string());
    Ok(match command {
        "state" => ("state".into(), Map::new()),
        "devices" => ("devices".into(), Map::new()),
        "run" => (format!("run.{}", get(0).unwrap_or("")), Map::new()),
        "profile" => {
            let action = get(0).unwrap_or("");
            if args.without_unfinished && action == "load" {
                return Err(UsageError(
                    "--without-unfinished goes with profile save or export".into(),
                ));
            }
            let mut call_args = Map::new();
            if args.without_unfinished {
                call_args.insert("without_unfinished".into(), Value::Bool(true));
            }
            if args.confirm {
                if action == "load" {
                    return Err(UsageError(
                        "--confirm goes with profile save or export".into(),
                    ));
                }
                call_args.insert("confirm".into(), Value::Bool(true));
            }
            if action == "save" {
                ("profile.save".into(), call_args)
            } else {
                let Some(file) = get(1).filter(|f| !f.is_empty()) else {
                    return Err(UsageError(format!("profile {action} needs a file")));
                };
                call_args.insert("path".into(), Value::String(resolve(file)));
                (format!("profile.{action}"), call_args)
            }
        }
        "commands" => ("commands".into(), Map::new()),
        "run-command" => (
            "command.run".into(),
            obj(&[("id", text(get(0).unwrap_or("")))]),
        ),
        "option" => {
            let key = text(get(1).unwrap_or(""));
            if get(0) == Some("get") {
                ("option.get".into(), obj(&[("key", key)]))
            } else {
                let Some(value) = get(2) else {
                    return Err(UsageError("option set needs a value".into()));
                };
                (
                    "option.set".into(),
                    obj(&[("key", key), ("value", parse_value(value))]),
                )
            }
        }
        "options" => ("options.list".into(), Map::new()),
        "trace" => {
            let action = get(0).unwrap_or("");
            let category = get(1).filter(|c| !c.is_empty());
            if action == "status" {
                if category.is_some() {
                    return Err(UsageError("trace status takes no category".into()));
                }
                ("trace.status".into(), Map::new())
            } else if action == "read" {
                // The slot after `read` is the line number to read after (S86).
                let mut call_args = Map::new();
                if let Some(after) = category {
                    let after = whole(after, "LINE")?;
                    if after < 0 {
                        return Err(UsageError("LINE must be 0 or more".into()));
                    }
                    call_args.insert("after".into(), Value::from(after));
                }
                ("trace.read".into(), call_args)
            } else {
                let args = category.map_or_else(Map::new, |c| obj(&[("category", text(c))]));
                (format!("trace.{action}"), args)
            }
        }
        "log" => (
            "log".into(),
            obj(&[
                ("which", text(get(0).unwrap_or("system"))),
                ("lines", Value::from(args.lines)),
            ]),
        ),
        "actions" => {
            // `actions WINDOW [PAGE]`: the window's action list (13 S118, S128).
            let mut call_args = obj(&[("window", text(get(0).unwrap_or("")))]);
            if let Some(page) = get(1) {
                call_args.insert("page".into(), text(page));
            }
            ("action.list".into(), call_args)
        }
        "action" => {
            // `action WINDOW ID [JSON] [--confirm]`: runs one action (13 S118, S128).
            let mut call_args = obj(&[
                ("window", text(get(0).unwrap_or(""))),
                ("action", text(get(1).unwrap_or(""))),
            ]);
            if let Some(raw) = get(2).filter(|a| !a.is_empty()) {
                let shape = "action args must be a JSON object, e.g. {\"row\": 2}";
                match gremlin_core::pyjson::parse(raw) {
                    Ok(Value::Object(map)) => {
                        call_args.insert("args".into(), Value::Object(map));
                    }
                    _ => return Err(UsageError(shape.into())),
                }
            }
            if args.confirm {
                call_args.insert("confirm".into(), Value::Bool(true));
            }
            ("action.run".into(), call_args)
        }
        "windows" => ("window.list".into(), Map::new()),
        "window" => {
            let action = get(0).unwrap_or("");
            let target = get(1).unwrap_or("");
            let rest = &v[v.len().min(2)..];
            // Each action's words after the window: (fewest, most) (13 S10, S39-S44).
            let (low, high) = match action {
                "screenshot" | "press" => (1, 1),
                "type" | "drag" | "resize" | "set" => (2, 2),
                "read" => (0, 1),
                "key" => (1, 2),
                "click" => (1, 3),
                _ => (0, 0),
            };
            if rest.len() < low || rest.len() > high {
                let counts = if low == high {
                    format!("{}", low + 1)
                } else {
                    format!("{}-{}", low + 1, high + 1)
                };
                return Err(UsageError(format!(
                    "window {action} takes {counts} argument(s)"
                )));
            }
            if action == "open" {
                return Ok(("window.open".into(), obj(&[("id", text(target))])));
            }
            let mut call_args = obj(&[("window", text(target))]);
            let mut put = |k: &str, value: Value| {
                call_args.insert(k.into(), value);
            };
            match action {
                "screenshot" => put("path", Value::String(resolve(&rest[0]))),
                "press" => put("button", text(&rest[0])),
                "type" => {
                    put("field", text(&rest[0]));
                    put("text", text(&rest[1]));
                }
                "read" if !rest.is_empty() => {
                    if rest[0] != "details" {
                        return Err(UsageError("window read takes only the word details".into()));
                    }
                    put("details", Value::Bool(true));
                }
                "key" => {
                    put("keys", text(&rest[0]));
                    if let Some(item) = rest.get(1) {
                        put("item", text(item));
                    }
                }
                "click" => {
                    put("at", where_value(&rest[0]));
                    if let Some(button) = rest.get(1) {
                        put("button", text(button));
                    }
                    if let Some(count) = rest.get(2) {
                        put("count", Value::from(whole(count, "COUNT")?));
                    }
                }
                "drag" => {
                    put("from", where_value(&rest[0]));
                    put("to", where_value(&rest[1]));
                }
                "resize" => {
                    put("width", Value::from(whole(&rest[0], "WIDTH")?));
                    put("height", Value::from(whole(&rest[1], "HEIGHT")?));
                }
                "set" => {
                    put("item", text(&rest[0]));
                    put("value", parse_value(&rest[1]));
                }
                _ => {}
            }
            (format!("window.{action}"), call_args)
        }
        "program" => {
            let action = get(0).unwrap_or("");
            let mut call_args = Map::new();
            if args.without_unfinished
                && !(matches!(action, "exit" | "restart") && get(1) == Some("save"))
            {
                return Err(UsageError(
                    "--without-unfinished goes with program exit save or program restart save"
                        .into(),
                ));
            }
            if args.without_unfinished {
                call_args.insert("without_unfinished".into(), Value::Bool(true));
            }
            match (action, get(1)) {
                ("exit" | "restart", Some(how)) => {
                    call_args.insert(how.into(), Value::Bool(true));
                }
                (_, None) => {}
                (_, Some(_)) => {
                    return Err(UsageError(format!(
                        "program {action} takes no save or discard"
                    )));
                }
            }
            (format!("program.{action}"), call_args)
        }
        "plugins" => (format!("plugins.{}", get(0).unwrap_or("")), Map::new()),
        "batch" => batch_request(get(0).unwrap_or(""))?,
        "support" => {
            // `support bundle [NAME]`: the Save Diagnostics zip (S92).
            let call_args = get(1)
                .filter(|n| !n.is_empty())
                .map_or_else(Map::new, |n| obj(&[("name", text(n))]));
            ("support.bundle".into(), call_args)
        }
        "ping" => {
            let mut call_args = Map::new();
            if let Some(secs) = get(0) {
                call_args.insert("timeout_s".into(), ping_seconds(secs)?);
            }
            ("program.ping".into(), call_args)
        }
        "help" => {
            // `help get TOPIC` and `help search WORDS` ask the program's Help book (S95).
            let rest = &v[v.len().min(1)..];
            if rest.is_empty() {
                return Err(UsageError(format!(
                    "help {} needs {}",
                    get(0).unwrap_or(""),
                    if get(0) == Some("get") {
                        "a topic"
                    } else {
                        "words to find"
                    }
                )));
            }
            if get(0) == Some("get") {
                ("help.get".into(), obj(&[("topic", text(&rest.join(" ")))]))
            } else {
                (
                    "help.search".into(),
                    obj(&[("text", text(&rest.join(" ")))]),
                )
            }
        }
        "wait" => wait_request(v)?,
        "call" => {
            let name = get(0).unwrap_or("").to_string();
            let Some(raw) = get(1).filter(|a| !a.is_empty()) else {
                return Ok((name, Map::new()));
            };
            if let Some(e) = gremlin_core::pyjson::json_error_text(raw) {
                return Err(UsageError(format!("call args must be a JSON object: {e}")));
            }
            match gremlin_core::pyjson::parse(raw) {
                Err(e) => {
                    return Err(UsageError(format!("call args must be a JSON object: {e}")));
                }
                Ok(Value::Object(map)) => (name, map),
                Ok(_) => {
                    return Err(UsageError(
                        "call args must be a JSON object, e.g. {\"lines\": 5}".into(),
                    ));
                }
            }
        }
        _ => (String::new(), Map::new()),
    })
}

// Entry ----------------------------------------------------------------------

/// --json may follow the command too (`gremlin-ctl state --json`): moved to
/// the front. Words after a lone "--" are kept as they are.
pub fn json_first(argv: &[String]) -> Vec<String> {
    let end = argv.iter().position(|w| w == "--").unwrap_or(argv.len());
    let flags = argv[..end].iter().filter(|w| *w == "--json").cloned();
    let rest = argv[..end].iter().filter(|w| *w != "--json").cloned();
    flags
        .chain(rest)
        .chain(argv[end..].iter().cloned())
        .collect()
}

/// Ends main() with an exit code, a readable line for stderr and the error
/// code for --json.
struct Fail {
    exit_code: i32,
    text: String,
    code: String,
    usage: String,
    /// --json gives the error's own text (the readable line may add the call).
    error: String,
}

impl Fail {
    fn new(exit_code: i32, text: &str, code: &str) -> Self {
        Self {
            exit_code,
            text: text.into(),
            code: code.into(),
            usage: String::new(),
            error: text.into(),
        }
    }
}

/// The readable error line: the call's name in front unless the text
/// already starts with it.
fn call_line(call: &str, text: &str) -> String {
    if text.starts_with(call) {
        text.to_string()
    } else {
        format!("{call}: {text}")
    }
}

/// A flat object of strings and ints
/// as JSON (`", "` and `": "` separators, non-ASCII kept).
fn error_json(fail: &Fail) -> String {
    let s = |t: &str| {
        let mut out = String::new();
        gremlin_core::pyjson::write_string_utf8(t, &mut out);
        out
    };
    format!(
        "{{\"ok\": false, \"code\": {}, \"error\": {}, \"exit\": {}}}",
        s(&fail.code),
        s(&fail.error),
        fail.exit_code
    )
}

/// Opens the connection for a command (tests pass their own).
pub type Opener<'a> = &'a dyn Fn() -> Result<Client, ClientError>;

/// The program's own opener: the default endpoint, 5 s, ended at once when `interrupted` turns
/// true.
pub fn default_opener(interrupted: fn() -> bool) -> Result<Client, ClientError> {
    client::connect_interruptible(client::CONNECT_TIMEOUT_S, None, interrupted)
}

/// Runs one command; the exit code (0-4 only, S11).
pub fn main_with(
    argv: &[String],
    out: &mut dyn Write,
    err: &mut dyn Write,
    open_client: Opener<'_>,
) -> i32 {
    main_with_interrupt(argv, out, err, open_client, never)
}

fn never() -> bool {
    false
}

/// `main_with`, ending with "Stopped. The call may have run." (exit 1) when
/// `interrupted` turns true while connecting or waiting for the answer.
pub fn main_with_interrupt(
    argv: &[String],
    out: &mut dyn Write,
    err: &mut dyn Write,
    open_client: Opener<'_>,
    interrupted: fn() -> bool,
) -> i32 {
    let words = json_first(argv);
    let as_json = words.first().is_some_and(|w| w == "--json");
    match run(&words, out, open_client, interrupted) {
        Ok(code) => code,
        Err(fail) => {
            let typed_wrong = fail.exit_code == EXIT_USAGE;
            let prefix = if typed_wrong {
                "gremlin-ctl: error: "
            } else {
                "gremlin-ctl: "
            };
            let _ = err.write_all(fail.usage.as_bytes());
            let _ = writeln!(err, "{prefix}{}", fail.text);
            if as_json {
                let _ = writeln!(out, "{}", error_json(&fail));
            }
            fail.exit_code
        }
    }
}

fn run(
    words: &[String],
    stdout: &mut dyn Write,
    open_client: Opener<'_>,
    interrupted: fn() -> bool,
) -> Result<i32, Fail> {
    let args = match parse(words) {
        Ok(Parsed::Run(args)) => args,
        Ok(Parsed::Help(text)) => {
            let _ = stdout.write_all(text.as_bytes());
            return Ok(EXIT_OK);
        }
        Err(e) => {
            return Err(Fail {
                usage: e.usage,
                ..Fail::new(EXIT_USAGE, &e.message, "bad_args")
            });
        }
    };
    let Some(command) = args.command.as_deref() else {
        let _ = stdout.write_all(TOP_HELP.as_bytes());
        return Ok(EXIT_OK);
    };
    if command == "help" && args.values.is_empty() {
        if args.json {
            let list: Vec<Value> = COMMANDS
                .iter()
                .map(|(c, h)| {
                    Value::Object(obj(&[("command", (*c).into()), ("help", (*h).into())]))
                })
                .collect();
            let _ = writeln!(stdout, "{}", json_pretty(&Value::Array(list)));
        } else {
            let _ = stdout.write_all(TOP_HELP.as_bytes());
        }
        return Ok(EXIT_OK);
    }
    let (call, call_args) = build_request(&args).map_err(|UsageError(text)| Fail {
        usage: usage_of(sub_help(command)),
        ..Fail::new(EXIT_USAGE, &text, "bad_args")
    })?;
    let result = open_client().and_then(|mut conn| {
        conn.call_timeout_s = args.timeout;
        conn.interrupted = Some(interrupted);
        conn.call(&call, call_args)
    });
    // An interrupt covers connecting too.
    let result = match result {
        Err(_) if interrupted() => Err(ClientError::Interrupted),
        other => other,
    };
    let result = match result {
        Ok(v) => v,
        Err(ClientError::Interrupted) => {
            return Err(Fail::new(
                EXIT_CALL_ERROR,
                client::INTERRUPTED_TEXT,
                "stopped_answering",
            ));
        }
        Err(e @ ClientError::VersionMismatch(_)) => {
            return Err(Fail::new(EXIT_VERSION, e.text(), e.code()));
        }
        Err(e @ (ClientError::NotRunning(_) | ClientError::Off(_))) => {
            return Err(Fail::new(EXIT_NOT_RUNNING, e.text(), e.code()));
        }
        Err(e) => {
            return Err(Fail {
                error: e.text().to_string(),
                ..Fail::new(EXIT_CALL_ERROR, &call_line(&call, e.text()), e.code())
            });
        }
    };
    if args.json {
        let _ = writeln!(stdout, "{}", json_pretty(&result));
    } else {
        let _ = stdout.write_all(result_text(&call, &result).as_bytes());
    }
    // A batch with a failed call is shown whole, then ends with exit 1 (S11).
    if call == "api.batch" && result.get("failed_at").is_some_and(|f| !f.is_null()) {
        return Ok(EXIT_CALL_ERROR);
    }
    Ok(EXIT_OK)
}

#[cfg(test)]
mod json_reader_tests {
    use super::*;

    #[test]
    fn set_values_read_like_json_loads() {
        // NaN and a big int read as numbers, so they are not the text itself.
        assert_ne!(parse_value("NaN"), Value::String("NaN".into()));
        assert_ne!(
            parse_value("123456789012345678901234567890"),
            Value::String("123456789012345678901234567890".into())
        );
        assert_ne!(parse_value(r#""\ud800""#), Value::Null);
        assert_eq!(parse_value("hello"), Value::String("hello".into()));
        assert_eq!(parse_value("true"), Value::Bool(true));
    }
}
