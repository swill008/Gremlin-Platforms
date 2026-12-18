// SPDX-License-Identifier: GPL-3.0-only

//! Refresh Programs and Ignore this program (Screen Saver Mode 12 S13, S14): Python
//! `gremlin/power_requests.py`.
//!
//! Windows shows which programs ask it to keep the display or the PC awake
//! (`powercfg /requests`) and which are ignored (`powercfg /requestsoverride`) only to
//! administrators, so every call here is ONE elevated `cmd.exe` that runs the powercfg
//! commands into temp files; Gremlin itself never runs elevated. The ignored programs are
//! Windows' own setting.
//!
//! * The parsing, merging, splitting and name checks are plain functions (no Windows).
//! * [`list_requests`] and [`set_ignored`] run the commands through the [`Runner`] seam
//!   (`runner(commands) -> outputs`); tests pass a fake.
//! * [`ElevatedRunner`] is the real one: one `ShellExecuteExW` "runas" `cmd.exe`, waited on
//!   for [`RUN_TIMEOUT_S`]. Unless the real program enabled `gremlin_core::real_mode` (never in
//!   a test or test mode) it refuses with [`RunError::Blocked`] and never creates a process.
//!
//! Python differences: a [`RunError::Blocked`] (Python `RealRunnerBlocked`, a `RuntimeError`
//! that escapes `_run`) comes back as a failed result with its text, and logs an error; the
//! temp folder is made inside the user's temp folder (it inherits that folder's access
//! rights) instead of by `tempfile.mkdtemp`.

use std::collections::{HashMap, HashSet};

use gremlin_core::screen_saver::disabler::ERROR_CANCELLED;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
use windows::Win32::UI::Shell::{
    ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SEE_MASK_NO_CONSOLE, SHELLEXECUTEINFOW,
};

use gremlin_core::library::{os_error_text, OsStyle};

use crate::codepage::decode_oem;

const ERROR_ALREADY_EXISTS: u32 = 183;

pub const RUN_TIMEOUT_S: f64 = 60.0;
/// Characters of each raw output put in the trace.
pub const TRACE_OUTPUT_LIMIT: usize = 4096;

pub const REFUSED_TEXT: &str =
    "Windows didn't get administrator permission. Try again and choose Yes when Windows asks.";
pub const TIMEOUT_TEXT: &str = "Windows didn't answer in time. Try again.";
pub const NOT_CHANGED_TEXT: &str = "Windows didn't change the setting. Try again.";

pub const PROCESS: &str = "PROCESS";
pub const DRIVER: &str = "DRIVER";
pub const SERVICE: &str = "SERVICE";
pub const CALLER_KINDS: [&str; 3] = [PROCESS, DRIVER, SERVICE];

/// powercfg /requests section -> kind shown; the other sections (PERFBOOST,
/// ACTIVELOCKSCREEN) don't keep the display or the PC awake and are skipped.
const KINDS: [(&str, &str); 4] = [
    ("DISPLAY", "Display"),
    ("SYSTEM", "System"),
    ("AWAYMODE", "Awaymode"),
    ("EXECUTION", "Execution"),
];
const ALL_SECTIONS: [&str; 6] = [
    "DISPLAY",
    "SYSTEM",
    "AWAYMODE",
    "EXECUTION",
    "PERFBOOST",
    "ACTIVELOCKSCREEN",
];
const OVERRIDE_TYPES: [&str; 5] = ["DISPLAY", "SYSTEM", "AWAYMODE", "EXECUTION", "PERFBOOST"];
const AWAKE_KINDS: [&str; 3] = ["System", "Awaymode", "Execution"];
const MAX_CALLER_NAME: usize = 260;
const IGNORE_TYPES: &str = "DISPLAY SYSTEM AWAYMODE";
const LIST_REQUESTS: &str = "powercfg /requests";
const LIST_OVERRIDES: &str = "powercfg /requestsoverride";

/// A Screen Saver Mode trace line (Python `trace.screen_saver`); the program passes the
/// tracer's, tests a collector.
pub type TraceFn<'a> = &'a dyn Fn(&str);

/// Why a run failed (Python `Refused`, `TimeoutError`, `OSError` / `ValueError`, and
/// `RealRunnerBlocked`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunError {
    /// The administrator rights prompt was refused.
    Refused,
    Timeout,
    /// The text goes in "Windows couldn't run powercfg (...)".
    Os(String),
    /// The real runner was called from a test.
    Blocked(String),
}

/// What a runner gives back: each command's output, plus the elevated `cmd.exe`'s line
/// and exit code for the trace.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outputs {
    pub texts: Vec<String>,
    pub line: String,
    pub exit_code: Option<i64>,
}

impl Outputs {
    /// Outputs with no line and no exit code (what a plain fake gives).
    pub fn plain(texts: Vec<String>) -> Self {
        Self {
            texts,
            line: String::new(),
            exit_code: None,
        }
    }
}

/// The elevation seam: runs the commands, gives each one's output.
pub trait Runner {
    fn run(&self, commands: &[String]) -> Result<Outputs, RunError>;
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProgramRequest {
    pub name: String,
    pub path: String,
    pub kinds: Vec<String>,
    pub ignored: bool,
    /// Who asks: PROCESS, DRIVER or SERVICE.
    pub kind: String,
    /// Windows' line under the request, e.g. "Electron".
    pub detail: String,
    /// Display plus System, Awaymode or Execution: also keeps the PC awake.
    pub also_awake: bool,
    /// The ignored caller's override types, e.g. ["DISPLAY", "SYSTEM"].
    pub override_types: Vec<String>,
}

impl ProgramRequest {
    pub fn new(name: &str, path: &str, kind: &str) -> Self {
        Self {
            name: name.to_owned(),
            path: path.to_owned(),
            kind: kind.to_owned(),
            ..Self::default()
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RequestsResult {
    pub ok: bool,
    pub error: String,
    pub programs: Vec<ProgramRequest>,
}

/// {(kind, lower-case name): override types} (Python `parse_override_types`).
pub type OverrideTypes = HashMap<(String, String), Vec<String>>;

// Python text rules -----------------------------------------------------------

/// Python `str.isspace` for one character: Unicode White_Space plus U+001C..U+001F.
fn py_space(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

pub(crate) fn py_strip(text: &str) -> &str {
    text.trim_matches(py_space)
}

/// Python `str.splitlines()`: splits at \n, \r, \r\n, \v, \f, \x1c-\x1e, \x85, U+2028
/// and U+2029; no empty last line after a final break.
fn py_splitlines(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        let breaks = matches!(
            c,
            '\n' | '\r'
                | '\u{b}'
                | '\u{c}'
                | '\u{1c}'
                | '\u{1d}'
                | '\u{1e}'
                | '\u{85}'
                | '\u{2028}'
                | '\u{2029}'
        );
        if !breaks {
            continue;
        }
        lines.push(&text[start..i]);
        let mut end = i + c.len_utf8();
        if c == '\r' && matches!(chars.peek(), Some((_, '\n'))) {
            chars.next();
            end += 1;
        }
        start = end;
    }
    if start < text.len() {
        lines.push(&text[start..]);
    }
    lines
}

/// `ntpath.basename` (Python 3.13: `splitroot`, then the part after the last separator).
fn nt_basename(path: &str) -> String {
    let chars: Vec<char> = path.chars().collect();
    let sep = |c: char| c == '\\' || c == '/';
    let find_sep = |from: usize| (from..chars.len()).find(|&i| sep(chars[i]));
    let tail_start = if chars.first().is_some_and(|c| sep(*c)) {
        if chars.get(1).is_some_and(|c| sep(*c)) {
            let prefix: String = chars.iter().take(8).collect::<String>().to_uppercase();
            let start = if prefix.replace('/', "\\") == "\\\\?\\UNC\\" {
                8
            } else {
                2
            };
            match find_sep(start).and_then(|i| find_sep(i + 1)) {
                Some(i2) => i2 + 1,
                None => chars.len(),
            }
        } else {
            1
        }
    } else if chars.get(1) == Some(&':') {
        if chars.get(2).is_some_and(|c| sep(*c)) {
            3
        } else {
            2
        }
    } else {
        0
    };
    let tail = &chars[tail_start.min(chars.len())..];
    let cut = tail.iter().rposition(|c| sep(*c)).map_or(0, |i| i + 1);
    tail[cut..].iter().collect()
}

// Tracing and failures ----------------------------------------------------------

fn trimmed(text: &str) -> String {
    let count = text.chars().count();
    if count <= TRACE_OUTPUT_LIMIT {
        return text.to_owned();
    }
    let head: String = text.chars().take(TRACE_OUTPUT_LIMIT).collect();
    format!(
        "{head}\n... ({} more characters)",
        count - TRACE_OUTPUT_LIMIT
    )
}

fn row_text(row: &ProgramRequest) -> String {
    let kinds = if row.kinds.is_empty() {
        "not asking".to_owned()
    } else {
        row.kinds.join(", ")
    };
    let mut text = format!("[{}] {}: {kinds}", row.kind, row.name);
    if row.ignored {
        text.push_str(", ignored");
    }
    if !row.detail.is_empty() {
        text.push_str(&format!(" (\"{}\")", row.detail));
    }
    text
}

fn refuse(what: &str, error: &str, trace: TraceFn) -> (bool, String) {
    trace(&format!("{what}: refused, {error}"));
    log::warn!(target: "system", "Screen Saver Mode: {what}: {error}");
    (false, error.to_owned())
}

fn failed(what: &str, state: &str, error: &str, trace: TraceFn) -> String {
    trace(&format!("{what}: {state}, {error}"));
    log::warn!(target: "system", "Screen Saver Mode: {what}: {error}");
    error.to_owned()
}

/// One elevated run, traced; Ok(outputs) or Err(error text).
fn run(
    what: &str,
    commands: &[String],
    runner: &dyn Runner,
    trace: TraceFn,
) -> Result<Vec<String>, String> {
    for command in commands {
        trace(&format!("{what}: command: {command}"));
    }
    let outputs = match runner.run(commands) {
        Ok(outputs) => outputs,
        Err(RunError::Refused) => return Err(failed(what, "refused", REFUSED_TEXT, trace)),
        Err(RunError::Timeout) => return Err(failed(what, "timeout", TIMEOUT_TEXT, trace)),
        Err(RunError::Os(error)) => {
            return Err(failed(
                what,
                "error",
                &format!("Windows couldn't run powercfg ({error})."),
                trace,
            ))
        }
        Err(RunError::Blocked(text)) => {
            log::error!(target: "system", "Screen Saver Mode: {what}: {text}");
            return Err(failed(what, "error", &text, trace));
        }
    };
    if !outputs.line.is_empty() {
        trace(&format!("{what}: cmd.exe {}", outputs.line));
    }
    let code = outputs
        .exit_code
        .map_or_else(|| "unknown".to_owned(), |c| c.to_string());
    trace(&format!("{what}: exit code {code}"));
    if let Some(exit) = outputs.exit_code {
        if exit != 0 {
            log::warn!(target: "system", "Screen Saver Mode: {what}: cmd.exe exit code {exit}");
        }
    }
    for (command, text) in commands.iter().zip(&outputs.texts) {
        trace(&format!("{what}: output of {command}:\n{}", trimmed(text)));
    }
    Ok(outputs.texts)
}

// The two calls -----------------------------------------------------------------

/// The programs, drivers and services asking Windows to keep the display or PC awake,
/// plus the ignored ones (listed even when not asking now).
pub fn list_requests(runner: &dyn Runner, trace: TraceFn) -> RequestsResult {
    let commands = [LIST_REQUESTS.to_owned(), LIST_OVERRIDES.to_owned()];
    let outputs = match run("Refresh Programs", &commands, runner, trace) {
        Ok(outputs) => outputs,
        Err(error) => {
            return RequestsResult {
                ok: false,
                error,
                programs: Vec::new(),
            }
        }
    };
    let empty = String::new();
    let requests_text = outputs.first().unwrap_or(&empty);
    let overrides_text = outputs.get(1).unwrap_or(&empty);
    let programs = merge(
        parse_requests(requests_text),
        &parse_overrides(overrides_text),
        Some(&parse_override_types(overrides_text)),
    );
    trace(&format!("Refresh Programs: {} rows", programs.len()));
    for row in &programs {
        trace(&format!("  {}", row_text(row)));
    }
    RequestsResult {
        ok: true,
        error: String::new(),
        programs,
    }
}

/// (Programs rows, System rows): callers asking Display go in Programs; callers asking
/// System, Awaymode or Execution without Display go in System; ignored callers not asking
/// now go by their override types (DISPLAY -> Programs, else System). Anything else is
/// left out. Each list has the not-ignored first, then by name.
pub fn split(
    programs: &[ProgramRequest],
    trace: TraceFn,
) -> (Vec<ProgramRequest>, Vec<ProgramRequest>) {
    let mut display: Vec<ProgramRequest> = Vec::new();
    let mut system: Vec<ProgramRequest> = Vec::new();
    for row in programs {
        let has = |k: &str| row.kinds.iter().any(|x| x == k);
        if has("Display") {
            display.push(row.clone());
        } else if AWAKE_KINDS.iter().any(|k| has(k)) {
            system.push(row.clone());
        } else if row.ignored && row.kinds.is_empty() {
            if row.override_types.iter().any(|t| t == "DISPLAY") {
                display.push(row.clone());
            } else {
                system.push(row.clone());
            }
        }
    }
    let order = |row: &ProgramRequest| (row.ignored, row.name.to_lowercase(), row.kind.clone());
    display.sort_by_key(order);
    system.sort_by_key(order);
    let left_out = programs.len() - display.len() - system.len();
    trace(&format!(
        "Split: {} Programs rows, {} System rows, {left_out} left out",
        display.len(),
        system.len()
    ));
    (display, system)
}

/// Adds (ignored) or removes Windows' override for the caller's display and PC requests.
/// (ok, error text).
pub fn set_ignored(
    name: &str,
    ignored: bool,
    kind: &str,
    runner: &dyn Runner,
    trace: TraceFn,
) -> (bool, String) {
    let what = format!(
        "Ignore {kind} \"{name}\" {}",
        if ignored { "on" } else { "off" }
    );
    if !CALLER_KINDS.contains(&kind) {
        return refuse(
            &what,
            &format!("\"{kind}\" is not a kind Windows can ignore."),
            trace,
        );
    }
    if kind == PROCESS && !valid_name(name) {
        return refuse(
            &what,
            &format!("\"{name}\" is not a program file name."),
            trace,
        );
    }
    if kind != PROCESS && !valid_caller_name(name) {
        return refuse(
            &what,
            &format!("\"{name}\" is not a name Windows can ignore."),
            trace,
        );
    }
    let mut command = format!("powercfg /requestsoverride {kind} \"{name}\"");
    if ignored {
        command.push(' ');
        command.push_str(IGNORE_TYPES);
    }
    let commands = [command, LIST_OVERRIDES.to_owned()];
    let outputs = match run(&what, &commands, runner, trace) {
        Ok(outputs) => outputs,
        Err(error) => return (false, error),
    };
    let overrides_text = outputs.get(1).map_or("", String::as_str);
    let now: HashSet<(String, String)> = parse_overrides(overrides_text)
        .into_iter()
        .map(|(k, n)| (k, n.to_lowercase()))
        .collect();
    let now_ignored = now.contains(&(kind.to_owned(), name.to_lowercase()));
    if now_ignored != ignored {
        let state = if ignored { "lacks" } else { "still has" };
        trace(&format!("{what}: check failed, Windows' list {state} it"));
        log::warn!(target: "system", "Screen Saver Mode: {what}: {NOT_CHANGED_TEXT}");
        return (false, NOT_CHANGED_TEXT.to_owned());
    }
    trace(&format!("{what}: check ok"));
    (true, String::new())
}

/// A bare program file name (no folder, quotes or command characters): letters, digits,
/// space and `_ . - + # @ $ ~ , ' [ ] { }`, ending in `.exe` (any case), at most 255
/// characters, nothing to strip.
pub fn valid_name(name: &str) -> bool {
    let length = name.chars().count();
    if length == 0 || length > 255 || name != py_strip(name) {
        return false;
    }
    let chars: Vec<char> = name.chars().collect();
    if chars.len() < 5 {
        return false;
    }
    let (body, ext) = chars.split_at(chars.len() - 4);
    let ext: String = ext.iter().collect();
    ext.eq_ignore_ascii_case(".exe") && body.iter().all(|&c| name_char(c))
}

/// One character of the regex class `[A-Za-z0-9 _.\-+#@$~,'\[\]{}]` under Python's
/// IGNORECASE (which also lets U+0130, U+0131, U+017F and U+212A stand for `i`, `s`, `k`).
fn name_char(c: char) -> bool {
    c.is_ascii_alphanumeric()
        || " _.-+#@$~,'[]{}".contains(c)
        || matches!(c, '\u{130}' | '\u{131}' | '\u{17f}' | '\u{212a}')
}

/// A driver or service name as /requests shows it: may hold spaces, brackets, backslashes
/// and &, which are safe inside the double quotes; no quote, line break or other control
/// character, and no % (cmd.exe would expand it).
pub fn valid_caller_name(name: &str) -> bool {
    let length = name.chars().count();
    length > 0
        && length <= MAX_CALLER_NAME
        && name == py_strip(name)
        && !name.contains('"')
        && !name.contains('%')
        && !name.chars().any(|c| (c as u32) < 0x20 || c as u32 == 0x7F)
}

// Parsing -------------------------------------------------------------------------

/// `[PROCESS|DRIVER|SERVICE]` + white space + the rest (Python `_ENTRY`); (tag, rest).
fn entry_of(line: &str) -> Option<(&'static str, &str)> {
    let inside = line.strip_prefix('[')?;
    for tag in CALLER_KINDS {
        let Some(after) = inside.strip_prefix(tag).and_then(|r| r.strip_prefix(']')) else {
            continue;
        };
        let rest = after.trim_start_matches(py_space);
        if rest.len() == after.len() || rest.is_empty() {
            return None;
        }
        return Some((tag, rest));
    }
    None
}

/// `powercfg /requests` output -> one entry per caller (kind and name), with each kind of
/// request it makes and Windows' line under it.
pub fn parse_requests(text: &str) -> Vec<ProgramRequest> {
    let mut programs: Vec<ProgramRequest> = Vec::new();
    let mut index: HashMap<(String, String), usize> = HashMap::new();
    let mut section = String::new();
    let mut current: Option<usize> = None;
    for raw in py_splitlines(text) {
        let line = py_strip(raw);
        if line.is_empty() {
            current = None;
            continue;
        }
        if let Some(head) = line.strip_suffix(':') {
            let upper = head.to_uppercase();
            if ALL_SECTIONS.contains(&upper.as_str()) {
                section = upper;
                current = None;
                continue;
            }
        }
        let Some((tag, rest)) = entry_of(line) else {
            if let Some(i) = current {
                if line != "None." {
                    let entry = &mut programs[i];
                    if entry.detail.is_empty() {
                        entry.detail = line.to_owned();
                    } else if !entry.detail.split("; ").any(|d| d == line) {
                        entry.detail.push_str("; ");
                        entry.detail.push_str(line);
                    }
                }
            }
            continue;
        };
        current = None;
        let Some((_, kind)) = KINDS.iter().find(|(s, _)| *s == section) else {
            continue;
        };
        let rest = py_strip(rest);
        let (name, path) = if tag == PROCESS {
            (nt_basename(rest), rest.to_owned())
        } else {
            (rest.to_owned(), String::new())
        };
        let key = (tag.to_owned(), name.to_lowercase());
        let i = *index.entry(key).or_insert_with(|| {
            programs.push(ProgramRequest::new(&name, &path, tag));
            programs.len() - 1
        });
        if !programs[i].kinds.iter().any(|k| k == kind) {
            programs[i].kinds.push((*kind).to_owned());
        }
        current = Some(i);
    }
    for row in &mut programs {
        row.also_awake = also_awake(&row.kinds);
    }
    programs
}

fn also_awake(kinds: &[String]) -> bool {
    kinds.iter().any(|k| k == "Display") && kinds.iter().any(|k| AWAKE_KINDS.contains(&k.as_str()))
}

/// `powercfg /requestsoverride` output -> (kind, name) per ignored caller; the types are
/// the trailing upper-case words.
pub fn parse_overrides(text: &str) -> Vec<(String, String)> {
    parse_override_lines(text)
        .into_iter()
        .map(|(kind, name, _)| (kind, name))
        .collect()
}

/// `powercfg /requestsoverride` output -> {(kind, lower-case name): override types} per
/// ignored caller, e.g. ["DISPLAY", "SYSTEM"].
pub fn parse_override_types(text: &str) -> OverrideTypes {
    parse_override_lines(text)
        .into_iter()
        .map(|(kind, name, types)| ((kind, name.to_lowercase()), types))
        .collect()
}

fn parse_override_lines(text: &str) -> Vec<(String, String, Vec<String>)> {
    let mut found = Vec::new();
    let mut seen: HashSet<(String, String)> = HashSet::new();
    let mut section = String::new();
    for raw in py_splitlines(text) {
        let line = py_strip(raw);
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            let inner = if line.len() >= 2 {
                &line[1..line.len() - 1]
            } else {
                ""
            };
            let upper = inner.to_uppercase();
            if CALLER_KINDS.contains(&upper.as_str()) {
                section = upper;
                continue;
            }
        }
        if !CALLER_KINDS.contains(&section.as_str()) {
            continue;
        }
        let mut words: Vec<&str> = line.split(py_space).filter(|w| !w.is_empty()).collect();
        let mut types: Vec<String> = Vec::new();
        while let Some(last) = words.last() {
            if !OVERRIDE_TYPES.contains(last) {
                break;
            }
            types.insert(0, (*last).to_owned());
            words.pop();
        }
        let joined = words.join(" ");
        let name = joined.trim_matches('"').to_owned();
        if !name.is_empty() && seen.insert((section.clone(), name.to_lowercase())) {
            found.push((section.clone(), name, types));
        }
    }
    found
}

/// Marks ignored callers (matched by kind and name), with their override types from
/// `types` ([`parse_override_types`]), and adds the ignored ones not asking now.
pub fn merge(
    programs: Vec<ProgramRequest>,
    ignored: &[(String, String)],
    types: Option<&OverrideTypes>,
) -> Vec<ProgramRequest> {
    let mut out = programs;
    let mut by_key: HashMap<(String, String), usize> = HashMap::new();
    for (i, p) in out.iter().enumerate() {
        by_key.insert((p.kind.clone(), p.name.to_lowercase()), i);
    }
    for (kind, name) in ignored {
        let key = (kind.clone(), name.to_lowercase());
        let override_types = types.and_then(|t| t.get(&key)).cloned().unwrap_or_default();
        if let Some(&i) = by_key.get(&key) {
            out[i].ignored = true;
            out[i].override_types = override_types;
        } else {
            let mut row = ProgramRequest::new(name, "", kind);
            row.ignored = true;
            row.override_types = override_types;
            out.push(row);
        }
    }
    for row in &mut out {
        row.also_awake = also_awake(&row.kinds);
    }
    out
}

// The elevated run ----------------------------------------------------------------

/// True unless the real program enabled real mode, and under any test: no process, no
/// elevation, no device is touched.
fn under_test() -> bool {
    cfg!(test) || gremlin_core::real_mode::refused()
}

/// cmd.exe parameters running each command into its output file.
pub fn command_line(commands: &[String], outputs: &[String]) -> String {
    let parts: Vec<String> = commands
        .iter()
        .zip(outputs)
        .map(|(c, o)| format!("{c} >> \"{o}\" 2>&1"))
        .collect();
    format!("/d /c \"{}\"", parts.join(" & "))
}

/// The real runner: ONE elevated, hidden `cmd.exe` per call.
#[derive(Clone, Copy, Debug, Default)]
pub struct ElevatedRunner;

impl Runner for ElevatedRunner {
    fn run(&self, commands: &[String]) -> Result<Outputs, RunError> {
        if under_test() {
            return Err(RunError::Blocked(
                "power_requests real runner called from a test".to_owned(),
            ));
        }
        real_run(commands)
    }
}

/// Python reads the files as text: `\r\n` and `\r` become `\n`.
fn universal_newlines(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// The folder's DACL, as Python 3.13's `tempfile.mkdtemp` makes it on Windows
/// (`os.mkdir(path, 0o700)`, CVE-2024-4030): protected (no inherited entries), full access
/// for SYSTEM, Administrators and OWNER RIGHTS only, inherited by what is made inside. The
/// elevated `cmd.exe` is an Administrator, so it can write its output files there; no other
/// user can read them.
pub const WORK_FOLDER_SDDL: &str = "D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;FA;;;OW)";

/// `tempfile.mkdtemp(prefix="gremlin_power_")`: a new folder in the temp folder, named with
/// eight random characters from `a-z0-9_`, made with [`WORK_FOLDER_SDDL`]; an existing name
/// is tried again (up to 10000 times, as Python does).
pub(crate) fn make_work_folder() -> Result<std::path::PathBuf, RunError> {
    const ALPHABET: &[u8; 37] = b"abcdefghijklmnopqrstuvwxyz0123456789_";
    let os = |e: String| RunError::Os(e);
    for _ in 0..10000 {
        let mut name = String::from("gremlin_power_");
        while name.len() < "gremlin_power_".len() + 8 {
            let mut byte = [0u8; 1];
            getrandom::fill(&mut byte).map_err(|e| os(e.to_string()))?;
            // 222 = 6 * 37: no modulo bias.
            if byte[0] < 222 {
                name.push(char::from(ALPHABET[usize::from(byte[0]) % 37]));
            }
        }
        let folder = std::env::temp_dir().join(name);
        match crate::pipe::create_private_dir(&folder, WORK_FOLDER_SDDL) {
            Ok(()) => return Ok(folder),
            // ERROR_ALREADY_EXISTS (183): the name is taken, try another.
            Err(e) if e.winerror == ERROR_ALREADY_EXISTS => {}
            Err(e) => return Err(mkdir_error(e.winerror, &folder.display().to_string(), &e)),
        }
    }
    Err(RunError::Os(
        "[Errno 17] No usable temporary directory name found".to_owned(),
    ))
}

/// Python's `str(OSError)` for the `os.mkdir` of `mkdtemp` (`[WinError 5] Access is denied:
/// 'path'`); a failure with no Windows code keeps its own text.
fn mkdir_error(code: u32, path: &str, e: &gremlin_core::wire::PipeError) -> RunError {
    if code == 0 {
        return RunError::Os(e.message.clone());
    }
    let io = std::io::Error::from_raw_os_error(i32::try_from(code).unwrap_or(0));
    RunError::Os(os_error_text(&io, path, OsStyle::WinError))
}

fn real_run(commands: &[String]) -> Result<Outputs, RunError> {
    let folder = make_work_folder()?;
    let result = run_in_folder(&folder, commands);
    let _ = std::fs::remove_dir_all(&folder);
    result
}

fn run_in_folder(folder: &std::path::Path, commands: &[String]) -> Result<Outputs, RunError> {
    let folder_text = folder.display().to_string();
    let outputs: Vec<String> = (0..commands.len())
        .map(|i| format!("{folder_text}\\out{i}.txt"))
        .collect();
    make_empty_files(&outputs)?;
    let line = command_line(commands, &outputs);
    let exit_code = elevated_cmd(&line, &folder_text)?;
    let texts = read_outputs(&outputs)?;
    Ok(Outputs {
        texts,
        line,
        exit_code,
    })
}

/// Python's `str(OSError)` for an `open()` that failed (`[Errno 2] No such file or
/// directory: 'path'`).
fn open_error(e: &std::io::Error, path: &str) -> RunError {
    RunError::Os(os_error_text(e, path, OsStyle::Errno))
}

/// A file the elevated cmd made would be Administrators' and unreadable here, so make them
/// now and let cmd append (Python `open(path, "w", encoding="mbcs").close()`).
fn make_empty_files(paths: &[String]) -> Result<(), RunError> {
    for path in paths {
        std::fs::File::create(path).map_err(|e| open_error(&e, path))?;
    }
    Ok(())
}

/// Each output file as text: the OEM code page, with Python's universal newlines.
fn read_outputs(paths: &[String]) -> Result<Vec<String>, RunError> {
    let mut texts = Vec::new();
    for path in paths {
        let bytes = std::fs::read(path).map_err(|e| open_error(&e, path))?;
        texts.push(universal_newlines(&decode_oem(&bytes)));
    }
    Ok(texts)
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// One elevated, hidden `cmd.exe`; waits (bounded) for it to end and gives its exit code
/// (None when Windows doesn't say).
fn elevated_cmd(parameters: &str, folder: &str) -> Result<Option<i64>, RunError> {
    if under_test() {
        return Err(RunError::Blocked(
            "power_requests elevated run called from a test".to_owned(),
        ));
    }
    let verb = wide("runas");
    let file = wide("cmd.exe");
    let params = wide(parameters);
    let dir = wide(folder);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NO_CONSOLE,
        lpVerb: PCWSTR(verb.as_ptr()),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(params.as_ptr()),
        lpDirectory: PCWSTR(dir.as_ptr()),
        nShow: 0, // SW_HIDE
        ..Default::default()
    };
    // SAFETY: `info` is a valid SHELLEXECUTEINFOW whose strings outlive the call.
    if let Err(e) = unsafe { ShellExecuteExW(&mut info) } {
        let h = e.code().0 as u32;
        let code = if h & 0xFFFF_0000 == 0x8007_0000 {
            h & 0xFFFF
        } else {
            h
        };
        if code == ERROR_CANCELLED {
            return Err(RunError::Refused);
        }
        return Err(RunError::Os(format!(
            "[Errno {code}] ShellExecuteExW failed"
        )));
    }
    let process: HANDLE = info.hProcess;
    if process.0.is_null() {
        return Ok(None);
    }
    let answer = wait_and_exit_code(process);
    // SAFETY: the handle came from ShellExecuteExW and is closed once.
    let _ = unsafe { CloseHandle(process) };
    answer
}

fn wait_and_exit_code(process: HANDLE) -> Result<Option<i64>, RunError> {
    // SAFETY: waits on the live process handle, bounded by the timeout.
    let waited = unsafe { WaitForSingleObject(process, (RUN_TIMEOUT_S * 1000.0) as u32) };
    if waited != WAIT_OBJECT_0 {
        return Err(RunError::Timeout);
    }
    let mut code = 0u32;
    // SAFETY: `code` outlives the call; the process has ended.
    match unsafe { GetExitCodeProcess(process, &mut code) } {
        Ok(()) => Ok(Some(i64::from(code))),
        Err(_) => Ok(None),
    }
}

#[cfg(test)]
mod tests;
