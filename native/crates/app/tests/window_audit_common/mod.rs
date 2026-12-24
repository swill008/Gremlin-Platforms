// SPDX-License-Identifier: GPL-3.0-only

//! The window audit's shared parts (moved unchanged out of `window_audit.rs`, Stage 1 wave 2
//! addendum 2.2): finding, starting and stopping the built program over a temporary
//! `USERPROFILE`, the control client, reading windows and their action lists, and sorting
//! Qt's messages. `window_audit.rs` and `window_audit_flow.rs` say `mod window_audit_common;`;
//! what each file runs, and why, is in its own header. Each test file uses a part of it.

#![allow(
    dead_code,
    reason = "each test file that includes this module uses a part of it"
)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_ctl::client::{self, Client, ClientError};
use serde_json::{json, Map, Value};

pub const START_LIMIT_S: u64 = 60;
pub const WINDOWS_LIMIT_S: u64 = 40;
pub const RUN_LIMIT_S: u64 = 170;
pub const CALL_TIMEOUT_S: f64 = 20.0;
pub const EXIT_LIMIT_S: u64 = 15;
pub const TICK: Duration = Duration::from_millis(100);
pub const PAGE_SETTLE: Duration = Duration::from_millis(300);
pub const WINDOW_SETTLE: Duration = Duration::from_millis(250);
pub const WINDOW_WAIT: Duration = Duration::from_secs(3);
pub const CLOSE_WAIT: Duration = Duration::from_secs(2);
/// What the program prints when it won't start beside another copy.
pub const ANOTHER_COPY: &str = "Another Gremlin-Platforms window is already running";
/// The line each start writes through Qt's message path (`shell/qt_log.rs` MARKER).
pub const QT_MARKER: &str = "qt.log: capturing Qt messages";
pub const QT_FULL: &str = "[qt.log is full for this session]";
pub const REQUIRE_ENV: &str = "GREMLIN_WINDOW_AUDIT_REQUIRE";

/// The Command Palette's menu command. The palette is a popup of the main window (it is in
/// `window.list` as a popup, S53), not a window: the guard opens it, sees the popup, and closes it
/// the way a user does. Its search box has the focus but opts out of the leave-the-box Esc, so
/// one Esc closes the palette (01 S134, D-END-Q-2-0-0 2a; S68). Finding K4: with the old two-Esc
/// behaviour a hand run pressed one Esc, then Enter, and read that as "cannot be closed".
pub const PALETTE: &str = "view.palette";

// ---- Reading qt.log and window reads (pure; their own tests are in window_audit.rs) ---------

/// Words that make a qt.log line a problem. A line that names a `.qml` file is one too.
pub const PROBLEM_WORDS: &[&str] = &[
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

pub fn is_problem_line(line: &str) -> bool {
    if line.contains(QT_MARKER) {
        return false;
    }
    if line.contains(QT_FULL) {
        return true;
    }
    let low = line.to_lowercase();
    low.contains(".qml") || PROBLEM_WORDS.iter().any(|w| low.contains(w))
}

pub fn num(v: &Value) -> Option<f64> {
    v.as_f64().filter(|f| f.is_finite())
}

pub fn row_label(row: &Value) -> String {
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
pub fn check_window_read(read: &Value) -> Vec<String> {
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

/// The kinds of `window.read` row that a user operates: buttons, checks and (to-do 216) fields.
/// A combo box, a tab-less list row (a mouse area with no objectName), a `?` mark and a stock
/// dialog button are not rows of their own in `window.read`; the source guard
/// (`action_guard.rs`, `every_operable_control_kind_has_an_action_or_a_reason`) covers them.
pub fn operable(kind: Option<&str>) -> bool {
    matches!(kind, Some("button" | "check" | "field"))
}

/// The live half of the action guard (13 S127): what is wrong between one `window.read` answer
/// (with details) and the same window's `action.list` answer, for the window titled `window`. A
/// row of kind button, check or field must give an `action` that is in the list, or `exempt:
/// true` (its `noAction`), a field with a unique objectName is covered (13 S129); the listed ids are unique. Hidden
/// rows are not checked (as in `check_window_read`).
pub fn check_action_rows(read: &Value, list: &Value, window: &str) -> Vec<String> {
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
        if n > 1 {
            out.push(format!(
                "{n} field rows in '{window}' are named '{name}': a value box's objectName must be \
                 unique in its window (13 S129)"
            ));
        }
    }
    for ((kind, name), labels) in gaps {
        out.push(format!(
            "{} {kind} row(s) named '{name}' have no `action` and are not `exempt` (set \
             actionId, or noAction with a reason; a field or drop-down: an objectName unique \
             in its window, 13 S129): {}",
            labels.len(),
            labels.join("; ")
        ));
    }
    out
}

// ---- The program under test -----------------------------------------------------------------

pub fn require() -> bool {
    std::env::var_os(REQUIRE_ENV).is_some_and(|v| !v.is_empty() && v != "0")
}

/// Why this run cannot happen here; a skip, or a failure when `GREMLIN_WINDOW_AUDIT_REQUIRE`.
pub struct Skip(pub String);

pub fn repo_root() -> PathBuf {
    // native/crates/app -> the repository.
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(3)
        .expect("the manifest folder is inside the repository")
        .to_path_buf()
}

pub fn find_exe() -> Result<PathBuf, Skip> {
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

/// The program has its Qt beside it. Its run-time DLL loads look only in its own folder and
/// System32 (`dll_search.rs`, first thing in `main`), not on `PATH`, so the QML modules' own
/// Qt DLLs (`Qt6QuickControls2.dll`, not one of the exe's imports) must be there.
pub fn check_deployed(exe: &Path) -> Result<(), Skip> {
    let folder = exe.parent().unwrap_or(Path::new("."));
    if folder.join("Qt6QuickControls2.dll").is_file() {
        Ok(())
    } else {
        Err(Skip(format!(
            "{} has no Qt beside it (no Qt6QuickControls2.dll); the program loads DLLs only \
             from its own folder and System32, so deploy it (tools/deploy_batch.py) and set \
             GREMLIN_WINDOW_AUDIT_EXE",
            exe.display()
        )))
    }
}

/// The Qt plugin folder that has the off-screen platform: the audit found the deployed folder
/// ships only qwindows.dll, and a start without qoffscreen.dll hangs with no window.
pub fn find_plugins(exe: &Path) -> Result<PathBuf, Skip> {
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

pub fn copy_tree(from: &Path, to: &Path) {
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
pub struct Guard {
    pub child: Child,
    pub home: PathBuf,
    pub output: PathBuf,
}

impl Guard {
    pub fn output(&self, chars: usize) -> String {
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

pub struct Audit {
    pub guard: Guard,
    pub client: Client,
    pub clock: SystemClock,
    pub begun: Duration,
    /// Windows shown at the start (the main window).
    pub base: Vec<String>,
    pub problems: Vec<String>,
    pub notes: Vec<String>,
    /// The lines of Qt's messages looked at so far (the `qt.log` call's marker).
    pub qt_marker: u64,
    pub marker_seen: bool,
    pub reads: usize,
    pub out_dir: Option<PathBuf>,
}

pub fn args(v: &Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}

pub fn file_safe(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}

impl Audit {
    pub fn elapsed(&self) -> Duration {
        self.clock.monotonic().saturating_sub(self.begun)
    }

    pub fn pause(&self, d: Duration) {
        self.clock.sleep(d);
    }

    pub fn problem(&mut self, ctx: &str, text: String) {
        self.problems.push(format!("[{ctx}] {text}"));
    }

    /// One control call, within the run's time limit.
    pub fn call(&mut self, name: &str, a: &Value) -> Result<Value, ClientError> {
        assert!(
            self.elapsed() < Duration::from_secs(RUN_LIMIT_S),
            "the window audit ran past its {RUN_LIMIT_S} s limit (a call to '{name}' was next); \
             problems so far:\n{}",
            self.problems.join("\n")
        );
        self.client.call(name, args(a))
    }

    pub fn windows(&mut self) -> Vec<(String, bool)> {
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
    pub fn popups(&mut self) -> Vec<String> {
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

    pub fn visible(&mut self) -> Vec<String> {
        self.windows()
            .into_iter()
            .filter(|(_, v)| *v)
            .map(|(t, _)| t)
            .collect()
    }

    pub fn save(&self, name: &str, bytes: &[u8]) {
        if let Some(dir) = &self.out_dir {
            let _ = fs::write(dir.join(name), bytes);
        }
    }

    /// Reads one visible window with details and checks it.
    pub fn read_window(&mut self, ctx: &str, title: &str) {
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

    pub fn close_window(&mut self, ctx: &str, title: &str) {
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
    pub fn scan_qt_log(&mut self, ctx: &str) {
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
    pub fn scan_qt_file(&mut self, ctx: &str) {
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

    pub fn take_qt_lines(&mut self, ctx: &str, lines: &[String]) {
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
    pub fn run_command(&mut self, id: &str, opens_window: bool, opens_nothing: bool) {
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
    pub fn palette(&mut self) {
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

pub fn spawn(exe: &Path, plugins: &Path) -> Result<Guard, Skip> {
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
    // The program runs in test mode only in a marked home (13 S137).
    fs::write(home.join("gremlin-test-home.marker"), b"").unwrap();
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
    // No Qt folder on PATH: the program has its Qt beside it (`check_deployed`) and its
    // run-time loads never look on PATH.
    let qt_root = plugins.parent().map(Path::to_path_buf);
    let mut command = Command::new(exe);
    command
        .arg("--test-api")
        .current_dir(&root)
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
pub fn connect(guard: &mut Guard, clock: &SystemClock) -> Result<Client, Skip> {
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

pub fn start() -> Result<Audit, Skip> {
    let exe = find_exe()?;
    check_deployed(&exe)?;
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
    // The program has windows and menu commands only when it was built with the Qt side; a
    // build without it registers no window calls at all.
    if let Err(e) = audit.call("window.list", &json!({})) {
        if e.code() == "unknown_call" {
            return Err(Skip(format!(
                "{} has no window calls (built without the qt feature)",
                exe.display()
            )));
        }
    }
    let mut waited = Duration::ZERO;
    loop {
        let shown = audit.visible();
        let ready = !shown.is_empty()
            && audit
                .call("commands", &json!({}))
                .is_ok_and(|v| v["commands"].as_array().is_some_and(|a| !a.is_empty()));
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
