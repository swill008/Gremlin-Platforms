// SPDX-License-Identifier: GPL-3.0-only

//! WIN-GUARD: the window audit as a permanent guard (plan step
//! `claude/plans/rust-port-full-audit.md` step 1; the hand run and its findings are
//! `claude/audits/2026-12-13-window-audit.md`).
//!
//! The test starts the built program (`gremlin_app.exe`) in test mode, off-screen, over a
//! temporary `USERPROFILE`, and drives it with the control client of `gremlin_ctl` (a library
//! call, the same code `gremlin-ctl` runs). It asks the program for its menu commands
//! (`commands`, never a hard-coded list), opens every window they reach, reads each visible
//! window with `details`, closes what it opened and, last, ends the program with `file.exit`.
//!
//! It FAILS on:
//! * a new line of Qt's messages (the `qt.log` call, 13 S54; `logs/qt.log` after the program has
//!   ended) that is a QML or Qt problem (a binding loop, "is not a type",
//!   "unavailable", ReferenceError, TypeError, "Cannot assign", a file not found, any line that
//!   names a `.qml` file, a "warning" or "error");
//! * a window or item whose x, y, width or height is not a finite number (a NaN comes through
//!   the control API as null), is negative, or is zero-sized while it shows text (text and
//!   button rows);
//! * an editor side panel marked open that is drawn narrower than its width (the `open` and
//!   `panelWidth` fields of the window read, 13 S52);
//! * a menu command the program lists that this test does not know (add it to `NOT_RUN` or
//!   `PAGE_COMMANDS`, with a reason), a window command that opens no window, a window that
//!   will not close, a missing qt.log capture marker, a program that does not exit.
//!
//! It SKIPS (prints `SKIPPED: <why>` and passes; set `GREMLIN_WINDOW_AUDIT_REQUIRE=1` and a
//! skip fails instead, which is how the batch build runs it) when there is no built program,
//! no off-screen Qt platform plugin, no `qml/Main.qml`, another copy of the program is open, or
//! the program has no windows (a build without the `qt` feature).
//!
//! Run it (a program built with `--features qt` must exist; the test never builds one):
//! `cargo test -p gremlin_app --features qt --test window_audit`. Settings, all optional:
//! * `GREMLIN_WINDOW_AUDIT_EXE`: the program; else the newest `gremlin_app.exe` in
//!   `CARGO_TARGET_DIR` or `native/target` (release and debug);
//! * `GREMLIN_RESOURCE_DIR`: the folder with `qml/Main.qml` (default: the repository);
//! * `QT_PLUGIN_PATH`: where `platforms/qoffscreen.dll` is (the deployed folder does not ship
//!   it: the audit found the program hangs without it); else the program's folder (and its
//!   `plugins` and `qt/plugins`, where `tools/package_native.py` puts it), else
//!   `C:/Qt/6.11.2/msvc2022_64/plugins`;
//! * `GREMLIN_WINDOW_AUDIT_OUT`: a folder that gets `qt.log`, the program's output and every
//!   window read as JSON (the batch build's evidence).
//!
//! The run is bounded: the program is started within `START_LIMIT_S`, every call has
//! `CALL_TIMEOUT_S`, the whole run `RUN_LIMIT_S`; the child is killed on any exit of this test
//! (a panic too) and it also ends itself (`GREMLIN_TEST_HANG_LIMIT`). The platform is
//! confirmed off-screen through the program (`test.clipboard` refuses on any other) before the
//! first window action.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stderr,
    reason = "test code; the report goes to the test's error output"
)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_ctl::client::{self, Client, ClientError};
use serde_json::{json, Map, Value};

const START_LIMIT_S: u64 = 60;
const WINDOWS_LIMIT_S: u64 = 40;
const RUN_LIMIT_S: u64 = 170;
const CALL_TIMEOUT_S: f64 = 20.0;
const EXIT_LIMIT_S: u64 = 15;
const TICK: Duration = Duration::from_millis(100);
const PAGE_SETTLE: Duration = Duration::from_millis(300);
const WINDOW_SETTLE: Duration = Duration::from_millis(250);
const WINDOW_WAIT: Duration = Duration::from_secs(3);
const CLOSE_WAIT: Duration = Duration::from_secs(2);
/// What the program prints when it won't start beside another copy.
const ANOTHER_COPY: &str = "Another Gremlin-Platforms window is already running";
/// The line each start writes through Qt's message path (`shell/qt_log.rs` MARKER).
const QT_MARKER: &str = "qt.log: capturing Qt messages";
const QT_FULL: &str = "[qt.log is full for this session]";
const REQUIRE_ENV: &str = "GREMLIN_WINDOW_AUDIT_REQUIRE";

// ---- What the guard does not run, and why ----------------------------------------------------

/// Menu commands this test does not run (`commands` lists them; each needs a reason).
const NOT_RUN: &[(&str, &str)] = &[
    (
        "file.new",
        "starts a new profile and may ask a question about the open one",
    ),
    (
        "file.load",
        "a native file picker, which the control API cannot see",
    ),
    (
        "file.save",
        "a profile with no file opens a native Save As picker",
    ),
    ("file.saveAs", "a native file picker"),
    ("file.programFolder", "opens Explorer"),
    ("file.dataFolder", "opens Explorer"),
    ("file.exit", "ends the program; the test sends it last"),
    (
        "help.updates",
        "the update check is off in test mode (it would ask the network)",
    ),
    ("help.diagnostics", "a native save picker"),
    (
        "tools.inputTester",
        "starts the separate Input Tester program, which is not a window of this one",
    ),
    (
        "tools.options.startupMacros",
        "opens the Options window on one page; tools.options opens the window",
    ),
    (
        "tools.options.vjoy",
        "opens the Options window on one page; tools.options opens the window",
    ),
    (
        "tools.options.scripts",
        "opens the Options window on one page; tools.options opens the window",
    ),
];

/// Menu commands that change the main window's page (or switch something) and open no window of
/// their own: run, and the main window is read after each.
const PAGE_COMMANDS: &[&str] = &[
    "view.home",
    "view.deviceBindings",
    "view.layout.single",
    "view.layout.side",
    "view.layout.stacked",
    "view.xboxOutput",
    "tools.logical",
    "tools.oscMonitor",
    "debug.tracing",
    "debug.saveWindowState",
];

/// Window commands that open nothing when the program has no card to open it for. Not a
/// finding: the guard runs them, expects no window and notes it if one appears.
/// `tools.configureOutput`: the code's behaviour (`qml/Main.qml` `openConfigureModule(direction,
/// card)`, called by `qml/main_commands.js`, returns when a kind is asked and there is no card
/// of it): 03 S38a, "If no output device has been set up yet, Tools > Configure Output does
/// nothing" (D-AUDIT-Q17-23).
const OPENS_NOTHING: &[&str] = &["tools.configureOutput"];

/// The Command Palette's menu command. The palette is a popup of the main window (it is in
/// `window.list` as a popup, S53), not a window: the guard opens it, sees the popup, and closes it
/// the way a user does. Its search box has the focus but opts out of the leave-the-box Esc, so
/// one Esc closes the palette (01 S134, D-END-Q-2-0-0 2a; S68). Finding K4: with the old two-Esc
/// behaviour a hand run pressed one Esc, then Enter, and read that as "cannot be closed".
const PALETTE: &str = "view.palette";

// ---- Reading qt.log and window reads (pure, with their own tests below) ----------------------

/// Words that make a qt.log line a problem. A line that names a `.qml` file is one too.
const PROBLEM_WORDS: &[&str] = &[
    "binding loop",
    "is not a type",
    "unavailable",
    "referenceerror",
    "typeerror",
    "cannot assign",
    "cannot read",
    "unable to assign",
    "not found",
    "failed to",
    "could not",
    "error",
    "warning",
];

fn is_problem_line(line: &str) -> bool {
    if line.contains(QT_MARKER) {
        return false;
    }
    if line.contains(QT_FULL) {
        return true;
    }
    let low = line.to_lowercase();
    low.contains(".qml") || PROBLEM_WORDS.iter().any(|w| low.contains(w))
}

fn num(v: &Value) -> Option<f64> {
    v.as_f64().filter(|f| f.is_finite())
}

fn row_label(row: &Value) -> String {
    let field = |k: &str| row.get(k).and_then(Value::as_str).unwrap_or("");
    format!(
        "{} '{}' ('{}')",
        field("kind"),
        field("name"),
        field("text")
    )
}

/// What is wrong in one `window.read` answer with `details` (spec 13 S42, S52). Rows the answer
/// marks `visible: false` or `opacity: 0` are not checked (the program lists shown rows only,
/// so this is a guard for a program that lists the others).
fn check_window_read(read: &Value) -> Vec<String> {
    let mut out = Vec::new();
    let geometry = &read["geometry"];
    match (num(&geometry["width"]), num(&geometry["height"])) {
        (Some(w), Some(h)) if w > 0.0 && h > 0.0 => {}
        _ => out.push(format!(
            "the window's size is not a positive number: {geometry}"
        )),
    }
    let Some(items) = read["items"].as_array() else {
        out.push("the read has no items list".to_owned());
        return out;
    };
    for row in items {
        let hidden = row.get("visible").and_then(Value::as_bool) == Some(false)
            || row.get("opacity").and_then(Value::as_f64) == Some(0.0);
        if hidden {
            continue;
        }
        let label = row_label(row);
        let (x, y, w, h) = (
            num(&row["x"]),
            num(&row["y"]),
            num(&row["width"]),
            num(&row["height"]),
        );
        let (Some(_), Some(_), Some(width), Some(height)) = (x, y, w, h) else {
            out.push(format!(
                "{label}: x, y, width or height is not a finite number (x {}, y {}, width {}, \
                 height {})",
                row["x"], row["y"], row["width"], row["height"]
            ));
            continue;
        };
        if width < 0.0 || height < 0.0 {
            out.push(format!("{label}: negative size {width} x {height}"));
        }
        let kind = row["kind"].as_str().unwrap_or("");
        let shows_text = !row["text"].as_str().unwrap_or("").trim().is_empty();
        if matches!(kind, "text" | "button") && shows_text && (width == 0.0 || height == 0.0) {
            out.push(format!("{label}: shows text at size {width} x {height}"));
        }
        // An editor side panel marked open drawn narrower than its width (07 S128-S131).
        if row.get("open").and_then(Value::as_bool) == Some(true) {
            if let Some(panel) = num(&row["panelWidth"]) {
                if width + 1.0 < panel {
                    out.push(format!(
                        "{label}: marked open, drawn {width} wide, its width is {panel}"
                    ));
                }
            }
        }
    }
    out
}

/// TEMP (TMP-997): removed at to-do 216 landing. Rows of `window.read` that a user operates but
/// that name no action yet (to-do 216): `(window title, kind, objectName, how many)`. The
/// widened check (text boxes are `field` rows now, not only buttons and checks) passes while a
/// window has no more such rows than listed here (an unnamed row is `""`; a spin box's text is
/// its value, so rows are counted by name, never by text); one more fails, so a NEW gap is
/// caught, and each closed gap lets its count drop (a count above the rows found is printed as
/// "can be lowered").
const ACTION_GAPS: &[(&str, &str, &str, usize)] = &[
    ("Auto Mapping Tool", "field", "", 1),
    ("Calibration", "field", "", 21),
    ("Drivers", "field", "", 3),
    ("Export / Import Device", "field", "", 1),
    ("History", "field", "", 1),
    ("Input Module Setup", "field", "", 24),
    ("Manage Modes", "field", "", 1),
    ("Options", "field", "", 3),
    ("Untitled", "field", "", 4),
];

/// TEMP (TMP-997): removed at to-do 216 landing. Field names a window may still repeat:
/// `(window title, objectName, how many rows)`.
const DUP_NAMES: &[(&str, &str, usize)] = &[("Untitled", "searchField", 2)];

fn allowed_dup_names(window: &str, name: &str) -> usize {
    DUP_NAMES
        .iter()
        .find(|g| g.0 == window && g.1 == name)
        .map_or(1, |g| g.2)
}

/// How many rows of this window, kind and objectName `ACTION_GAPS` allows.
fn allowed_gaps(window: &str, kind: &str, name: &str) -> usize {
    ACTION_GAPS
        .iter()
        .find(|g| g.0 == window && g.1 == kind && g.2 == name)
        .map_or(0, |g| g.3)
}

/// The kinds of `window.read` row that a user operates: buttons, checks and (to-do 216) fields.
/// A combo box, a tab-less list row (a mouse area with no objectName), a `?` mark and a stock
/// dialog button are not rows of their own in `window.read`; the source guard
/// (`action_guard.rs`, `every_operable_control_kind_has_an_action_or_a_reason`) covers them.
fn operable(kind: Option<&str>) -> bool {
    matches!(kind, Some("button" | "check" | "field"))
}

/// The live half of the action guard (13 S127): what is wrong between one `window.read` answer
/// (with details) and the same window's `action.list` answer, for the window titled `window`. A
/// row of kind button, check or field must give an `action` that is in the list, or `exempt:
/// true` (its `noAction`), or be on the `ACTION_GAPS` list; the listed ids are unique. Hidden
/// rows are not checked (as in `check_window_read`).
fn check_action_rows(read: &Value, list: &Value, window: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut ids: Vec<&str> = Vec::new();
    for a in list["actions"].as_array().map_or(&[][..], Vec::as_slice) {
        let id = a["id"].as_str().unwrap_or("");
        if id.is_empty() {
            out.push(format!("action.list gives an action with no id: {a}"));
        } else if ids.contains(&id) {
            out.push(format!("action.list gives the id '{id}' twice"));
        } else {
            ids.push(id);
        }
    }
    let mut gaps: std::collections::BTreeMap<(String, String), Vec<String>> = Default::default();
    let mut item_names: Vec<String> = Vec::new();
    let mut field_names: std::collections::BTreeMap<String, usize> = Default::default();
    let rows = read["items"].as_array().map_or(&[][..], Vec::as_slice);
    for row in rows {
        let hidden = row.get("visible").and_then(Value::as_bool) == Some(false)
            || row.get("opacity").and_then(Value::as_f64) == Some(0.0);
        if hidden {
            continue;
        }
        // A named drop-down, number box or slider is an `item` row with a `value` (an unnamed
        // one is no row; the source guard finds that): its name counts for uniqueness too.
        if row["kind"].as_str() == Some("choice") {
            let name = row["name"].as_str().unwrap_or("");
            if name.is_empty() {
                gaps.entry(("choice".to_owned(), String::new()))
                    .or_default()
                    .push(row_label(row));
            } else {
                *field_names.entry(name.to_owned()).or_default() += 1;
            }
            continue;
        }
        if row["kind"].as_str() == Some("item") && row.get("value").is_some() {
            // a named spin box also has a field row of the same name: not a second box
            let name = row["name"].as_str().unwrap_or("");
            if !name.is_empty() {
                item_names.push(name.to_owned());
            }
            continue;
        }
        if !operable(row["kind"].as_str()) {
            continue;
        }
        let action = row["action"].as_str().unwrap_or("");
        let exempt = row.get("exempt").and_then(Value::as_bool) == Some(true);
        // A value box is covered by its name (13 S129); two in one window may not share it.
        if row["kind"].as_str() == Some("field") {
            let name = row["name"].as_str().unwrap_or("");
            if !name.is_empty() {
                *field_names.entry(name.to_owned()).or_default() += 1;
                if !action.is_empty() && !ids.contains(&action) {
                    out.push(format!(
                        "{}: its action '{action}' is not in the window's action.list",
                        row_label(row)
                    ));
                }
                continue;
            }
        }
        if !action.is_empty() {
            if !ids.contains(&action) {
                out.push(format!(
                    "{}: its action '{action}' is not in the window's action.list",
                    row_label(row)
                ));
            }
        } else if !exempt {
            let kind = row["kind"].as_str().unwrap_or("").to_owned();
            let name = row["name"].as_str().unwrap_or("").to_owned();
            gaps.entry((kind, name)).or_default().push(row_label(row));
        }
    }
    for name in item_names.iter() {
        if !field_names.contains_key(name) {
            *field_names.entry(name.clone()).or_default() += 1;
        }
    }
    for (name, n) in field_names {
        let allowed = allowed_dup_names(window, &name);
        if n > 1 && n > allowed {
            out.push(format!(
                "{n} field rows in '{window}' are named '{name}': a value box's objectName must be \
                 unique in its window (13 S129) [dup: (\"{window}\", \"{name}\", {n})]"
            ));
        }
    }
    for ((kind, name), labels) in gaps {
        let allowed = allowed_gaps(window, &kind, &name);
        if labels.len() > allowed {
            out.push(format!(
                "{} {kind} row(s) named '{name}' have no `action` and are not `exempt` (set \
                 actionId, or noAction with a reason); {allowed} allowed by ACTION_GAPS \
                 [gap: (\"{window}\", \"{kind}\", \"{name}\", {})]: {}",
                labels.len(),
                labels.len(),
                labels.join("; ")
            ));
        } else if labels.len() < allowed {
            eprintln!(
                "ACTION_GAPS can be lowered: ({window}, {kind}, {name}) allows {allowed}, {} found",
                labels.len()
            );
        }
    }
    out
}

// ---- The program under test -----------------------------------------------------------------

fn require() -> bool {
    std::env::var_os(REQUIRE_ENV).is_some_and(|v| !v.is_empty() && v != "0")
}

/// Why this run cannot happen here; a skip, or a failure when `GREMLIN_WINDOW_AUDIT_REQUIRE`.
struct Skip(String);

fn repo_root() -> PathBuf {
    // native/crates/app -> the repository.
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(3)
        .expect("the manifest folder is inside the repository")
        .to_path_buf()
}

fn find_exe() -> Result<PathBuf, Skip> {
    if let Some(over) = std::env::var_os("GREMLIN_WINDOW_AUDIT_EXE").filter(|v| !v.is_empty()) {
        let exe = PathBuf::from(over);
        return if exe.is_file() {
            Ok(exe)
        } else {
            Err(Skip(format!(
                "GREMLIN_WINDOW_AUDIT_EXE {} is not a file",
                exe.display()
            )))
        };
    }
    let mut folders = Vec::new();
    if let Some(t) = std::env::var_os("CARGO_TARGET_DIR").filter(|v| !v.is_empty()) {
        folders.push(PathBuf::from(t));
    }
    folders.push(repo_root().join("native").join("target"));
    let mut found: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
    for folder in &folders {
        for profile in ["release", "debug"] {
            let exe = folder.join(profile).join("gremlin_app.exe");
            if let Ok(modified) = fs::metadata(&exe).and_then(|m| m.modified()) {
                found.push((modified, exe));
            }
        }
    }
    found.sort();
    found.pop().map(|(_, exe)| exe).ok_or_else(|| {
        Skip(
            "no built gremlin_app.exe (CARGO_TARGET_DIR or native/target; build it with \
              --features qt, or set GREMLIN_WINDOW_AUDIT_EXE)"
                .to_owned(),
        )
    })
}

/// The Qt plugin folder that has the off-screen platform: the audit found the deployed folder
/// ships only qwindows.dll, and a start without qoffscreen.dll hangs with no window.
fn find_plugins(exe: &Path) -> Result<PathBuf, Skip> {
    let has = |p: &Path| p.join("platforms").join("qoffscreen.dll").is_file();
    let mut options: Vec<PathBuf> = Vec::new();
    if let Some(paths) = std::env::var_os("QT_PLUGIN_PATH") {
        options.extend(std::env::split_paths(&paths));
    }
    if let Some(folder) = exe.parent() {
        options.push(folder.to_path_buf());
        options.push(folder.join("plugins"));
        // The packaged layout (`qt.conf`: Plugins = qt/plugins; `tools/package_native.py`
        // copies qoffscreen.dll there).
        options.push(folder.join("qt").join("plugins"));
    }
    options.push(PathBuf::from("C:/Qt/6.11.2/msvc2022_64/plugins"));
    options
        .into_iter()
        .find(|p| has(p))
        .ok_or_else(|| Skip("platforms/qoffscreen.dll not found (set QT_PLUGIN_PATH)".to_owned()))
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().flatten() {
        let target = to.join(entry.file_name());
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            copy_tree(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// The child, its temporary user folder and its output file. Dropping it kills the child and
/// removes the folder, so no exit of the test (a panic too) leaves a program behind.
struct Guard {
    child: Child,
    home: PathBuf,
    output: PathBuf,
}

impl Guard {
    fn output(&self, chars: usize) -> String {
        let text = fs::read(&self.output)
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .unwrap_or_default();
        let skip = text.chars().count().saturating_sub(chars);
        text.chars().skip(skip).collect()
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        if std::thread::panicking() {
            eprintln!(
                "--- the program's output (last 3000 characters) ---\n{}",
                self.output(3000)
            );
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.home);
    }
}

struct Audit {
    guard: Guard,
    client: Client,
    clock: SystemClock,
    begun: Duration,
    /// Windows shown at the start (the main window).
    base: Vec<String>,
    problems: Vec<String>,
    notes: Vec<String>,
    /// The lines of Qt's messages looked at so far (the `qt.log` call's marker).
    qt_marker: u64,
    marker_seen: bool,
    reads: usize,
    out_dir: Option<PathBuf>,
}

fn args(v: &Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}

fn file_safe(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}

impl Audit {
    fn elapsed(&self) -> Duration {
        self.clock.monotonic().saturating_sub(self.begun)
    }

    fn pause(&self, d: Duration) {
        self.clock.sleep(d);
    }

    fn problem(&mut self, ctx: &str, text: String) {
        self.problems.push(format!("[{ctx}] {text}"));
    }

    /// One control call, within the run's time limit.
    fn call(&mut self, name: &str, a: &Value) -> Result<Value, ClientError> {
        assert!(
            self.elapsed() < Duration::from_secs(RUN_LIMIT_S),
            "the window audit ran past its {RUN_LIMIT_S} s limit (a call to '{name}' was next); \
             problems so far:\n{}",
            self.problems.join("\n")
        );
        self.client.call(name, args(a))
    }

    fn windows(&mut self) -> Vec<(String, bool)> {
        match self.call("window.list", &json!({})) {
            Ok(Value::Array(rows)) => rows
                .iter()
                .filter(|r| r["popup"].as_bool() != Some(true))
                .map(|r| {
                    (
                        r["title"].as_str().unwrap_or("").to_owned(),
                        r["visible"].as_bool().unwrap_or(false),
                    )
                })
                .collect(),
            Ok(other) => panic!("window.list answered {other}"),
            Err(e) => panic!("window.list failed: {} ({})", e.text(), e.code()),
        }
    }

    /// The popups open now (13 S53): their names, from `window.list`.
    fn popups(&mut self) -> Vec<String> {
        match self.call("window.list", &json!({})) {
            Ok(Value::Array(rows)) => rows
                .iter()
                .filter(|r| r["popup"].as_bool() == Some(true))
                .map(|r| {
                    format!(
                        "{} (in {})",
                        r["title"].as_str().unwrap_or(""),
                        r["window"].as_str().unwrap_or("")
                    )
                })
                .collect(),
            Ok(other) => panic!("window.list answered {other}"),
            Err(e) => panic!("window.list failed: {} ({})", e.text(), e.code()),
        }
    }

    fn visible(&mut self) -> Vec<String> {
        self.windows()
            .into_iter()
            .filter(|(_, v)| *v)
            .map(|(t, _)| t)
            .collect()
    }

    fn save(&self, name: &str, bytes: &[u8]) {
        if let Some(dir) = &self.out_dir {
            let _ = fs::write(dir.join(name), bytes);
        }
    }

    /// Reads one visible window with details and checks it.
    fn read_window(&mut self, ctx: &str, title: &str) {
        let answer = self.call("window.read", &json!({"window": title, "details": true}));
        match answer {
            Ok(read) => {
                self.reads += 1;
                let name = format!(
                    "read_{:03}_{}_{}.json",
                    self.reads,
                    file_safe(ctx),
                    file_safe(title)
                );
                self.save(&name, read.to_string().as_bytes());
                for text in check_window_read(&read) {
                    self.problem(ctx, format!("window '{title}': {text}"));
                }
                match self.call("action.list", &json!({"window": title})) {
                    Ok(list) => {
                        for text in check_action_rows(&read, &list, title) {
                            self.problem(ctx, format!("window '{title}': {text}"));
                        }
                    }
                    Err(e) => self.problem(
                        ctx,
                        format!(
                            "window '{title}': action.list failed: {} ({})",
                            e.text(),
                            e.code()
                        ),
                    ),
                }
            }
            Err(e) => self.problem(
                ctx,
                format!(
                    "window '{title}' is listed visible but its read failed: {} ({})",
                    e.text(),
                    e.code()
                ),
            ),
        }
    }

    fn close_window(&mut self, ctx: &str, title: &str) {
        if let Err(e) = self.call("window.close", &json!({"window": title})) {
            self.problem(
                ctx,
                format!(
                    "window '{title}' would not close: {} ({})",
                    e.text(),
                    e.code()
                ),
            );
            return;
        }
        let mut waited = Duration::ZERO;
        while waited < CLOSE_WAIT {
            if !self.visible().iter().any(|t| t == title) {
                return;
            }
            self.pause(TICK);
            waited += TICK;
        }
        self.problem(
            ctx,
            format!("window '{title}' is still shown {CLOSE_WAIT:?} after window.close"),
        );
    }

    /// New lines of Qt's messages since the last look (the `qt.log` call, 13 S54), sorted into
    /// problems and notes.
    fn scan_qt_log(&mut self, ctx: &str) {
        let answer = self.call("qt.log", &json!({"after": self.qt_marker}));
        match answer {
            Ok(read) => {
                let lines: Vec<String> = read["lines"]
                    .as_array()
                    .map(|rows| {
                        rows.iter()
                            .filter_map(|l| l.as_str().map(str::to_owned))
                            .collect()
                    })
                    .unwrap_or_default();
                self.qt_marker = read["next"].as_u64().unwrap_or(self.qt_marker);
                self.take_qt_lines(ctx, &lines);
            }
            Err(e) => self.problem(
                ctx,
                format!("the qt.log call failed: {} ({})", e.text(), e.code()),
            ),
        }
    }

    /// The program has ended: the lines of the file the calls did not show (the file has the
    /// same lines, in the same order).
    fn scan_qt_file(&mut self, ctx: &str) {
        let path = self
            .guard
            .home
            .join("Gremlin Platforms")
            .join("logs")
            .join("qt.log");
        let Ok(bytes) = fs::read(&path) else { return };
        let text = String::from_utf8_lossy(&bytes).into_owned();
        let skip = usize::try_from(self.qt_marker).unwrap_or(usize::MAX);
        let lines: Vec<String> = text.lines().skip(skip).map(str::to_owned).collect();
        self.qt_marker += lines.len() as u64;
        self.take_qt_lines(ctx, &lines);
    }

    fn take_qt_lines(&mut self, ctx: &str, lines: &[String]) {
        for line in lines.iter().map(|l| l.trim()).filter(|l| !l.is_empty()) {
            if line.contains(QT_MARKER) {
                self.marker_seen = true;
            }
            if !is_problem_line(line) {
                self.notes.push(format!("qt.log [{ctx}]: {line}"));
            } else {
                self.problem(ctx, format!("qt.log: {line}"));
            }
        }
    }

    /// Runs one menu command, reads what is shown, closes what it opened.
    fn run_command(&mut self, id: &str, opens_window: bool, opens_nothing: bool) {
        let before = self.visible();
        let call = if opens_window {
            "window.open"
        } else {
            "command.run"
        };
        if let Err(e) = self.call(call, &json!({"id": id})) {
            self.problem(id, format!("{call} failed: {} ({})", e.text(), e.code()));
            self.scan_qt_log(id);
            return;
        }
        let wait = if opens_window {
            WINDOW_WAIT
        } else {
            PAGE_SETTLE
        };
        let mut waited = Duration::ZERO;
        let mut after = before.clone();
        while waited < wait {
            self.pause(TICK);
            waited += TICK;
            after = self.visible();
            if opens_window && after.iter().any(|t| !before.contains(t)) {
                self.pause(WINDOW_SETTLE);
                after = self.visible();
                break;
            }
        }
        let new: Vec<String> = after
            .iter()
            .filter(|t| !before.contains(t))
            .cloned()
            .collect();
        if opens_window && new.is_empty() && !opens_nothing {
            self.problem(
                id,
                "window.open answered but no new window is shown".to_owned(),
            );
        }
        if opens_window && !new.is_empty() && opens_nothing {
            self.notes.push(format!(
                "{id}: is expected to open nothing but opens {new:?}; check OPENS_NOTHING"
            ));
        }
        for title in &after {
            self.read_window(id, title);
        }
        let to_close: Vec<String> = new
            .iter()
            .filter(|t| !self.base.contains(t))
            .cloned()
            .collect();
        for title in &to_close {
            self.close_window(id, title);
        }
        let left = self.popups();
        if !left.is_empty() {
            self.notes
                .push(format!("{id}: popups still open: {left:?}"));
        }
        self.scan_qt_log(id);
    }

    /// Opens the Command Palette, reads the main window with it open, and closes it with one
    /// Esc (01 S134: the palette opts out of the leave-the-box Esc). A palette that does not open or
    /// does not close is a problem.
    fn palette(&mut self) {
        let before = self.popups();
        if let Err(e) = self.call("command.run", &json!({"id": PALETTE})) {
            self.problem(
                PALETTE,
                format!("command.run failed: {} ({})", e.text(), e.code()),
            );
            self.scan_qt_log(PALETTE);
            return;
        }
        self.pause(PAGE_SETTLE);
        if self.popups().len() <= before.len() {
            self.problem(PALETTE, "the Command Palette did not open".to_owned());
        }
        for title in self.base.clone() {
            self.read_window(PALETTE, &title);
        }
        let main = self.base.first().cloned().unwrap_or_default();
        let esc = json!({"window": main, "keys": "Escape"});
        if let Err(e) = self.call("window.key", &esc) {
            self.problem(
                PALETTE,
                format!("window.key Escape failed: {} ({})", e.text(), e.code()),
            );
        }
        self.pause(PAGE_SETTLE);
        let left = self.popups();
        if left.len() > before.len() {
            self.problem(
                PALETTE,
                format!("the Command Palette is still open after one Esc: {left:?}"),
            );
        }
        self.scan_qt_log(PALETTE);
    }
}

fn spawn(exe: &Path, plugins: &Path) -> Result<Guard, Skip> {
    let root = std::env::var_os("GREMLIN_RESOURCE_DIR")
        .filter(|v| !v.is_empty())
        .map_or_else(repo_root, PathBuf::from);
    if !root.join("qml").join("Main.qml").is_file() {
        return Err(Skip(format!(
            "{} has no qml/Main.qml (GREMLIN_RESOURCE_DIR)",
            root.display()
        )));
    }
    let stamp = SystemClock
        .now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let home = std::env::temp_dir().join(format!(
        "gremlin-window-audit-{}-{stamp}",
        std::process::id()
    ));
    fs::create_dir_all(home.join("Gremlin Platforms")).unwrap();
    // The Device Library's module files for the Test Stick and vJoy 1, as the behaviour tests seed.
    let seed = repo_root().join("test").join("behaviour").join("user");
    if seed.is_dir() {
        copy_tree(&seed, &home);
    }
    let output = home.join("program-output.txt");
    let log = fs::File::create(&output).unwrap();
    let log_err = log.try_clone().unwrap();
    let fonts =
        Path::new(&std::env::var("WINDIR").unwrap_or_else(|_| "C:/Windows".into())).join("Fonts");
    let qt_root = plugins.parent().map(Path::to_path_buf);
    let mut path = std::env::var_os("PATH").unwrap_or_default();
    if let Some(bin) = qt_root
        .as_ref()
        .map(|r| r.join("bin"))
        .filter(|b| b.is_dir())
    {
        let mut parts = vec![bin];
        parts.extend(std::env::split_paths(&path));
        path = std::env::join_paths(parts).unwrap();
    }
    let mut command = Command::new(exe);
    command
        .arg("--test-api")
        .current_dir(&root)
        .env("PATH", path)
        .env("USERPROFILE", &home)
        .env("QT_QPA_PLATFORM", "offscreen")
        .env("QT_QPA_FONTDIR", fonts)
        .env("QT_PLUGIN_PATH", plugins)
        .env("GREMLIN_RESOURCE_DIR", &root)
        .env("GREMLIN_TEST_API", "1")
        .env("GREMLIN_OFFLINE", "1")
        .env("HTTPS_PROXY", "http://127.0.0.1:9")
        .env("GREMLIN_TEST_HANG_LIMIT", (RUN_LIMIT_S * 2).to_string())
        .env_remove(client::ENDPOINT_ENV)
        .stdin(Stdio::null())
        .stdout(log)
        .stderr(log_err);
    if let Some(qml) = qt_root.map(|r| r.join("qml")).filter(|q| q.is_dir()) {
        if std::env::var_os("QML2_IMPORT_PATH").is_none() {
            command.env("QML2_IMPORT_PATH", qml);
        }
    }
    let child = command
        .spawn()
        .map_err(|e| Skip(format!("{} would not start: {e}", exe.display())))?;
    Ok(Guard {
        child,
        home,
        output,
    })
}

/// Waits for the control pipe; a skip when another copy is open.
fn connect(guard: &mut Guard, clock: &SystemClock) -> Result<Client, Skip> {
    let endpoint = guard
        .home
        .join("Gremlin Platforms")
        .join("api")
        .join("endpoint.json");
    let begun = clock.monotonic();
    loop {
        if let Ok(Some(status)) = guard.child.try_wait() {
            let out = guard.output(6000);
            if out.contains(ANOTHER_COPY) {
                return Err(Skip(
                    "another copy of the program is open on this PC".to_owned(),
                ));
            }
            panic!("the program ended at start ({status}):\n{out}");
        }
        if clock.monotonic().saturating_sub(begun) > Duration::from_secs(START_LIMIT_S) {
            panic!(
                "the program's control API did not answer within {START_LIMIT_S} s:\n{}",
                guard.output(6000)
            );
        }
        if endpoint.is_file() {
            if let Ok(mut c) = client::connect(5.0, Some(&endpoint)) {
                c.call_timeout_s = CALL_TIMEOUT_S;
                return Ok(c);
            }
        }
        clock.sleep(Duration::from_millis(250));
    }
}

fn start() -> Result<Audit, Skip> {
    let exe = find_exe()?;
    let plugins = find_plugins(&exe)?;
    let clock = SystemClock;
    let begun = clock.monotonic();
    let mut guard = spawn(&exe, &plugins)?;
    let client = connect(&mut guard, &clock)?;
    let out_dir = std::env::var_os("GREMLIN_WINDOW_AUDIT_OUT")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);
    if let Some(dir) = &out_dir {
        fs::create_dir_all(dir).unwrap();
    }
    let mut audit = Audit {
        guard,
        client,
        clock,
        begun,
        base: Vec::new(),
        problems: Vec::new(),
        notes: Vec::new(),
        qt_marker: 0,
        marker_seen: false,
        reads: 0,
        out_dir,
    };
    // The program has windows and menu commands only when it was built with the Qt side.
    let mut waited = Duration::ZERO;
    loop {
        let shown = audit.visible();
        let ready = !shown.is_empty()
            && audit
                .call("commands", &json!({}))
                .is_ok_and(|v| v.as_array().is_some_and(|a| !a.is_empty()));
        if ready {
            audit.base = shown;
            return Ok(audit);
        }
        if waited >= Duration::from_secs(WINDOWS_LIMIT_S) {
            return Err(Skip(format!(
                "the program shows no window or lists no menu commands after {WINDOWS_LIMIT_S} s \
                 (built without the qt feature?). Its output:\n{}",
                audit.guard.output(1500)
            )));
        }
        audit.pause(Duration::from_millis(250));
        waited += Duration::from_millis(250);
    }
}

#[test]
fn every_window_the_menu_reaches_opens_and_reads_clean() {
    let mut a = match start() {
        Ok(a) => a,
        Err(Skip(why)) => {
            assert!(
                !require(),
                "{REQUIRE_ENV} is set but the window audit cannot run: {why}"
            );
            eprintln!("SKIPPED: the window audit cannot run here: {why}");
            return;
        }
    };

    // The platform is off-screen before any window action: test.clipboard refuses on any other.
    if let Err(e) = a.call("test.clipboard", &json!({})) {
        panic!(
            "the program did not confirm the off-screen platform (test.clipboard: {} ({})); \
             no window is touched",
            e.text(),
            e.code()
        );
    }

    let rows = a.call("commands", &json!({})).expect("commands");
    let commands: Vec<(String, bool)> = rows
        .as_array()
        .expect("commands is a list")
        .iter()
        .map(|r| {
            (
                r["id"].as_str().unwrap_or("").to_owned(),
                r["window"].as_bool().unwrap_or(false),
            )
        })
        .collect();
    assert!(
        commands.len() > 20,
        "the program lists only {} menu commands",
        commands.len()
    );
    a.notes
        .push(format!("{} menu commands listed", commands.len()));

    a.scan_qt_log("start-up");
    // Every window shown at the start reads clean too.
    for title in a.base.clone() {
        a.read_window("start-up", &title);
    }

    for (id, window) in &commands {
        if let Some(why) = NOT_RUN
            .iter()
            .find(|entry| entry.0 == id.as_str())
            .map(|entry| entry.1)
        {
            a.notes.push(format!("not run: {id}: {why}"));
        } else if id == PALETTE {
            a.palette();
        } else if *window {
            a.run_command(id, true, OPENS_NOTHING.contains(&id.as_str()));
        } else if PAGE_COMMANDS.contains(&id.as_str()) {
            a.run_command(id, false, false);
        } else {
            a.problem(
                id,
                "a menu command this test does not know: add it to NOT_RUN or PAGE_COMMANDS with \
                 a reason"
                    .to_owned(),
            );
        }
    }
    // End the program the way a user does, then read the rest of qt.log.
    let _ = a.call("command.run", &json!({"id": "file.exit"}));
    let mut waited = Duration::ZERO;
    let mut exited = false;
    while waited < Duration::from_secs(EXIT_LIMIT_S) {
        if matches!(a.guard.child.try_wait(), Ok(Some(_))) {
            exited = true;
            break;
        }
        a.pause(TICK);
        waited += TICK;
    }
    if !exited {
        a.problem(
            "file.exit",
            format!("the program did not exit within {EXIT_LIMIT_S} s"),
        );
        let _ = a.guard.child.kill();
        let _ = a.guard.child.wait();
    }
    a.scan_qt_file("end");
    if !a.marker_seen {
        a.problem(
            "end",
            format!("qt.log has no '{QT_MARKER}' line: the capture is broken"),
        );
    }
    let qt_log = a
        .guard
        .home
        .join("Gremlin Platforms")
        .join("logs")
        .join("qt.log");
    if let Ok(bytes) = fs::read(&qt_log) {
        a.save("qt.log", &bytes);
    }
    a.save("program-output.txt", a.guard.output(200_000).as_bytes());

    eprintln!("window audit: {} window reads, {:?}", a.reads, a.elapsed());
    for note in &a.notes {
        eprintln!("note: {note}");
    }
    assert!(
        a.problems.is_empty(),
        "the window audit found {} problem(s):\n{}\n(program output tail:\n{})",
        a.problems.len(),
        a.problems.join("\n"),
        a.guard.output(2000)
    );
}

/// F-SHAPE (behaviour walk C, FAIL 1 of page 07): in the Device Mapping Editor, after File >
/// Edit Mapping on the Test Stick, opening Insert > Shape (or Line) froze the program: the
/// greyed-row watcher (`dmeCmdWhy`, 07 S121) was made inside the submenu's list, the Menu took
/// it as a row, and a row filling the list it is laid out in kept the list's layout from
/// settling (one thread at 100%, every control call timed out). Each submenu is opened and the
/// window read with details; a frozen program fails the read within `CALL_TIMEOUT_S` (the
/// child is killed when the test ends), and the watcher must not be laid out as a menu row.
#[test]
fn the_editor_insert_submenus_open_and_the_program_keeps_answering() {
    const EDITOR: &str = "Device Mapping Editor";
    let mut a = match start() {
        Ok(a) => a,
        Err(Skip(why)) => {
            assert!(
                !require(),
                "{REQUIRE_ENV} is set but the Insert menu check cannot run: {why}"
            );
            eprintln!("SKIPPED: the Insert menu check cannot run here: {why}");
            return;
        }
    };
    if let Err(e) = a.call("test.clipboard", &json!({})) {
        panic!(
            "the program did not confirm the off-screen platform (test.clipboard: {} ({})); \
             no window is touched",
            e.text(),
            e.code()
        );
    }
    a.call("window.open", &json!({"id": "tools.deviceMappingEditor"}))
        .unwrap_or_else(|e| panic!("window.open failed: {} ({})", e.text(), e.code()));
    let mut waited = Duration::ZERO;
    while !a.visible().iter().any(|t| t.starts_with(EDITOR)) {
        assert!(waited < WINDOW_WAIT, "the {EDITOR} did not open");
        a.pause(TICK);
        waited += TICK;
    }
    let press = |a: &mut Audit, button: &str| {
        if let Err(e) = a.call("window.press", &json!({"window": EDITOR, "button": button})) {
            panic!(
                "pressing '{button}' failed: {} ({}); program output:\n{}",
                e.text(),
                e.code(),
                a.guard.output(2000)
            );
        }
        a.pause(PAGE_SETTLE);
    };
    for step in ["File", "Device", "Test Stick", "File", "Edit Mapping"] {
        press(&mut a, step);
    }
    for sub in ["Shape", "Line"] {
        press(&mut a, "Insert");
        press(&mut a, sub);
        // Twice: the freeze began at the first layout after the submenu showed.
        for _ in 0..2 {
            let read = a
                .call("window.read", &json!({"window": EDITOR, "details": true}))
                .unwrap_or_else(|e| {
                    panic!(
                        "after Insert > {sub} the program stopped answering: window.read {} ({})",
                        e.text(),
                        e.code()
                    )
                });
            let rows = read["items"].as_array().cloned().unwrap_or_default();
            let watchers: Vec<&Value> = rows.iter().filter(|r| r["name"] == "dmeCmdWhy").collect();
            assert!(
                watchers.len() >= 2,
                "Insert and its {sub} submenu should each show a greyed-row watcher: {watchers:?}"
            );
            // A watcher laid out as a row is a row high or squashed to nothing; it covers its
            // menu's rows instead (more than one row high).
            for w in &watchers {
                let h = num(&w["height"]).unwrap_or(0.0);
                assert!(
                    h > 30.0,
                    "a greyed-row watcher is laid out as a menu row (height {h}): {w}"
                );
            }
            for text in check_window_read(&read) {
                a.problem(sub, text);
            }
            a.pause(PAGE_SETTLE);
        }
        let _ = a.call("window.key", &json!({"window": EDITOR, "keys": "Escape"}));
        let _ = a.call("window.key", &json!({"window": EDITOR, "keys": "Escape"}));
        a.pause(PAGE_SETTLE);
    }
    let _ = a.call("command.run", &json!({"id": "file.exit"}));
    assert!(
        a.problems.is_empty(),
        "the Insert menu check found {} problem(s):\n{}",
        a.problems.len(),
        a.problems.join("\n")
    );
}

// ---- The guard's own checks (no program needed) ----------------------------------------------

#[test]
fn a_binding_loop_is_a_problem() {
    let ssm =
        "2026-12-13 09:00:00 qrc:/qml/WindowScreenSaverMode.qml:402:9: QML TabBar: Binding loop \
               detected for property \"implicitWidth\"";
    let dme =
        "2026-12-13 09:00:00 file:///x/DialogDeviceMappingEditor.qml:19:1: Binding loop detected \
               for property \"keysHere\"";
    let new =
        "2026-12-13 09:00:00 qrc:/qml/Home.qml:12:3: Binding loop detected for property \"width\"";
    for line in [ssm, dme, new] {
        assert!(is_problem_line(line), "{line}");
    }
    assert!(!is_problem_line(&format!(
        "2026-12-13 09:00:00 {QT_MARKER}"
    )));
    assert!(is_problem_line(
        "2026-12-13 09:00:00 qrc:/qml/X.qml:1:1: Foo is not a type"
    ));
    assert!(is_problem_line(QT_FULL));
    assert!(!is_problem_line(
        "2026-12-13 09:00:00 propagateSizeHints is fine"
    ));
}

#[test]
fn a_window_read_is_checked_for_bad_sizes() {
    let good = json!({
        "geometry": {"x": 0, "y": 0, "width": 800, "height": 600},
        "items": [
            {"kind": "text", "name": "t", "text": "Hello", "x": 1, "y": 1, "width": 40, "height": 12},
            {"kind": "item", "name": "folded", "text": "", "x": 771, "y": 0, "width": 0, "height": 600},
            {"kind": "button", "name": "b", "text": "Hid", "x": -5, "y": 0, "width": -16, "height": 4, "visible": false},
            {"kind": "item", "name": "chipsSide", "text": "", "x": 0, "y": 0, "width": 260, "height": 600,
             "open": true, "panelWidth": 260},
        ],
    });
    assert!(
        check_window_read(&good).is_empty(),
        "{:?}",
        check_window_read(&good)
    );

    let bad = json!({
        "geometry": {"x": 0, "y": 0, "width": 0, "height": 600},
        "items": [
            {"kind": "text", "name": "nan", "text": "x", "x": 0, "y": 0, "width": null, "height": 12},
            {"kind": "button", "name": "neg", "text": "x", "x": 0, "y": 0, "width": -3, "height": 12},
            {"kind": "text", "name": "flat", "text": "Shown", "x": 0, "y": 0, "width": 0, "height": 12},
            {"kind": "item", "name": "layersSide", "text": "", "x": 0, "y": 0, "width": 7, "height": 600,
             "open": true, "panelWidth": 300},
        ],
    });
    let found = check_window_read(&bad);
    assert_eq!(found.len(), 5, "{found:?}");
}

/// S127 live check, on fixtures: a row with an id missing from the list, a row with neither
/// `action` nor `exempt`, and a repeated listed id are each a problem; a listed action, an
/// exempt row, a hidden row and a text row are not. Fails on the old code (no such check).
#[test]
fn a_window_read_is_checked_against_its_action_list() {
    let list = json!({"actions": [{"id": "library.delete"}, {"id": "library.add"}]});
    let read = json!({"items": [
        {"kind": "button", "name": "d", "text": "Delete", "action": "library.delete"},
        {"kind": "check", "name": "c", "text": "Auto", "exempt": true},
        {"kind": "button", "name": "h", "text": "Hid", "visible": false},
        {"kind": "text", "name": "t", "text": "Label"},
    ]});
    assert!(check_action_rows(&read, &list, "W").is_empty());

    let bad = json!({"items": [
        {"kind": "button", "name": "x", "text": "Gone", "action": "library.gone"},
        {"kind": "check", "name": "y", "text": "Bare"},
    ]});
    let dup = json!({"actions": [{"id": "a.b"}, {"id": "a.b"}]});
    let problems = check_action_rows(&bad, &list, "W");
    assert_eq!(problems.len(), 2, "{problems:?}");
    assert!(problems[0].contains("library.gone"));
    assert!(problems[1].contains("no `action`"));
    assert_eq!(check_action_rows(&json!({"items": []}), &dup, "W").len(), 1);
}

/// To-do 216: a text box is a `field` row and needs an action (or `exempt`) like a button; a
/// read-only field is a `text` row and is not checked; the gap message names the row so it can
/// be put on `ACTION_GAPS`. Fails on the old code (fields were not checked).
#[test]
fn a_field_row_needs_an_action_too() {
    let list = json!({"actions": [{"id": "w.name"}]});
    let ok = json!({"items": [
        {"kind": "field", "name": "n", "text": "x", "action": "w.name"},
        {"kind": "field", "name": "m", "text": "", "exempt": true},
        {"kind": "text", "name": "ro", "text": "read only"},
    ]});
    assert!(check_action_rows(&ok, &list, "W").is_empty());
    let bad = json!({"items": [{"kind": "field", "name": "", "text": "5", "placeholder": "Search"}]});
    let problems = check_action_rows(&bad, &list, "W");
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].contains("\"W\", \"field\", \"\", 1"), "{problems:?}");
    // 13 S129: a named field is covered with no action; a name shared in one window fails
    let named = json!({"items": [{"kind": "field", "name": "a", "text": "5"}]});
    assert!(check_action_rows(&named, &list, "W").is_empty());
    let dup = json!({"items": [
        {"kind": "field", "name": "a", "text": "5"},
        {"kind": "field", "name": "a", "text": "6"},
    ]});
    let problems = check_action_rows(&dup, &list, "W");
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].contains("unique in its window"), "{problems:?}");
    // a named drop-down or slider shares the rule with the text boxes
    let mixed = json!({"items": [
        {"kind": "field", "name": "a", "text": "5"},
        {"kind": "choice", "name": "a", "value": "x"},
        {"kind": "item", "name": "b", "value": 3},
        {"kind": "item", "name": "card"},
    ]});
    assert_eq!(check_action_rows(&mixed, &list, "W").len(), 1);
}

#[test]
fn every_not_run_and_page_command_has_one_place() {
    for (id, why) in NOT_RUN {
        assert!(!why.is_empty(), "{id}");
        assert!(!PAGE_COMMANDS.contains(id), "{id} is in both lists");
        assert_ne!(*id, PALETTE, "{id} has its own step");
    }
    for id in OPENS_NOTHING {
        assert!(!PAGE_COMMANDS.contains(id), "{id} is in both lists");
        assert_ne!(*id, PALETTE, "{id} has its own step");
        assert!(NOT_RUN.iter().all(|e| e.0 != *id), "{id} is also NOT_RUN");
    }
    assert!(
        !PAGE_COMMANDS.contains(&PALETTE),
        "{PALETTE} has its own step"
    );
}

/// 15 S3, S4: `plugins.window` is a window command: the guard runs it like any other and reads
/// the window it opens. It is in neither list above (no plugin is on in test mode, so there is no
/// `plugin.open.<id>` command to know). The control API lists the "plugins" owner too (`Main.qml`
/// `_apiCommandList`), or a plugin's command would be invisible to it.
#[test]
fn plugins_window_command_is_run_as_a_window() {
    assert!(NOT_RUN.iter().all(|e| e.0 != "plugins.window"));
    assert!(!PAGE_COMMANDS.contains(&"plugins.window"));
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let commands = std::fs::read_to_string(root.join("qml/main_commands.js")).unwrap_or_default();
    let at = commands
        .find("id: \"plugins.window\"")
        .unwrap_or(usize::MAX);
    assert!(at != usize::MAX, "main_commands.js has no plugins.window");
    assert!(
        commands[at..]
            .lines()
            .take(3)
            .any(|l| l.contains("window: true")),
        "plugins.window must be marked window: true"
    );
    let main = std::fs::read_to_string(root.join("qml/Main.qml")).unwrap_or_default();
    assert!(
        main.matches("c.owner === \"plugins\"").count() >= 1
            && main.contains("c.owner !== \"plugins\""),
        "the control API must accept the plugins owner"
    );
    assert!(main.contains("owners: [\"main\", \"plugins\"]"));
}
