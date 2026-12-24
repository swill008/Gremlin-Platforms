// SPDX-License-Identifier: GPL-3.0-only

//! The Save Diagnostics file tree's rows (01 S251): the files a zip of a [`Plan`] would hold,
//! grouped by part, each with its type, date and size. It only stats files and counts texts
//! the plan already holds: no log is read, so the list shows at once (01 S252).

use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use gremlin_core::device_zip::dumps_indent2;
use gremlin_core::fingerprint::windows_lower;
use gremlin_core::os_errors::OsStyle;

use super::{
    clean_name, file_name, is_dump, shown, Plan, WriteError, MAX_LOG_BYTES, PARTS, TESTER_FILES,
};
use crate::process_paths;

/// What the dialog's tree is made from: a [`Plan`] made for the list.
pub type ZipPlan = Plan;

/// The part that is always in the zip (README.txt and versions.json); it can't be cleared.
pub const REPORT_ID: &str = "report";
/// The report's words in the tree (picture save-diagnostics-tree.png).
pub const REPORT_LABEL: &str = "Report (always included: README.txt, versions.json)";
/// The screenshots part's one row before the pictures are taken (they are taken only when the
/// zip is written): its size is a guess, and choosing it ([`Plan::only_files`]) takes every
/// window's picture.
pub const SHOTS_ROW: &str = "screenshots/*.png";
/// README.txt's size before it is written (its text depends on the other files).
const README_ESTIMATE_BYTES: u64 = 3 * 1024;

/// One file of the zip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileRow {
    /// The name in the zip (already scrubbed as a file name), e.g. `logs/system.log`.
    pub name: String,
    /// "Log", "Older log", "Text", "JSON", "JSON lines", "Marker", "Device export",
    /// "Picture" or "Profile".
    pub kind: &'static str,
    /// "YYYY-MM-DD HH:MM", local time.
    pub modified: String,
    pub bytes: u64,
    /// An older copy (`.1` and higher, `-before-` copies, older traces): Suggested leaves it out.
    pub older: bool,
    /// The size is a guess ([`SHOTS_ROW`]: the pictures aren't taken yet).
    pub estimated: bool,
    /// The file is longer than [`MAX_LOG_BYTES`]: the zip holds only its last part, and `bytes`
    /// is that part's size (the dialog shows "last 8 MB", after-checkpoint question 20).
    pub capped: bool,
    /// A file on disk: its modified time as read (a rotation keeps it, so a chosen copy that is
    /// renamed before the save is found by it, [`Plan::follow_renamed`]); `None` for a text made
    /// now.
    pub at: Option<SystemTime>,
}

/// One part and its files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartFiles {
    pub id: &'static str,
    pub label: &'static str,
    /// The report: always included.
    pub fixed: bool,
    pub files: Vec<FileRow>,
    /// Why the part's files couldn't be listed (the logs folder can't be read), in the words
    /// the save gives; `None` when they could (01 S251: the list shows what the zip will hold).
    pub problem: Option<String>,
}

/// Whether `name` is an older copy of a log: `x.log.1`, `x.1.log`, `x-before-...`, `.old`,
/// `.bak` and a trace file that isn't the current `trace.log`.
pub fn is_older_copy(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if lower.contains("-before-") || lower.ends_with(".old") || lower.ends_with(".bak") {
        return true;
    }
    // `x.log.1`.
    if lower.contains(".log.") && lower.rsplit_once('.').is_some_and(|(_, ext)| digits(ext)) {
        return true;
    }
    // `x.1.log`.
    if let Some(stem) = lower.strip_suffix(".log") {
        if stem.rsplit_once('.').is_some_and(|(_, n)| digits(n)) {
            return true;
        }
    }
    lower.starts_with("trace") && lower.ends_with(".log") && lower != "trace.log"
}

/// The row's type from its name and its part.
pub fn kind_of(name: &str, older: bool) -> &'static str {
    let lower = name.to_ascii_lowercase();
    let ext = lower.rsplit_once('.').map_or("", |(_, e)| e);
    match ext {
        "gmap" => "Device export",
        "png" => "Picture",
        "xml" => "Profile",
        "jsonl" => "JSON lines",
        "json" => "JSON",
        "marker" => "Marker",
        "txt" => "Text",
        _ if lower.contains(".log") || older => {
            if older {
                "Older log"
            } else {
                "Log"
            }
        }
        _ => "Text",
    }
}

/// `YYYY-MM-DD HH:MM` of a file time, in the local zone ("" when it can't be read).
pub fn stamp_of(time: SystemTime) -> String {
    let Ok(since) = time.duration_since(SystemTime::UNIX_EPOCH) else {
        return String::new();
    };
    process_paths::unix_to_local(since.as_secs() as i64, 0, &process_paths::local_offset)
        .map(|t| {
            format!(
                "{:04}-{:02}-{:02} {:02}:{:02}",
                t.year, t.month, t.day, t.hour, t.minute
            )
        })
        .unwrap_or_default()
}

/// The plan's own time ("2026-12-23T08:59:12") as `YYYY-MM-DD HH:MM`, for files made now.
fn made_stamp(made: &str) -> String {
    made.get(..16)
        .map(|s| s.replace('T', " "))
        .unwrap_or_default()
}

/// Only the logs (the program's and the Input Tester's) have older copies: a profile, a device
/// export or a picture named `-before-`, `.old` or `.bak` is the person's own file and is
/// Suggested like any other (01 S251).
fn has_older_copies(zip_name: &str) -> bool {
    zip_name.starts_with("logs/") || zip_name.starts_with("tester/")
}

fn row(plan: &Plan, name: &str, bytes: u64, modified: &str) -> FileRow {
    let older = has_older_copies(name) && is_older_copy(name.rsplit('/').next().unwrap_or(name));
    FileRow {
        name: clean_name(plan, name),
        kind: kind_of(name, older),
        modified: modified.to_owned(),
        bytes,
        older,
        estimated: false,
        capped: false,
        at: None,
    }
}

/// A real file's row: its size (as far as the zip takes) and modified time.
fn disk_row(plan: &Plan, zip_name: &str, path: &Path) -> Option<FileRow> {
    let meta = std::fs::metadata(path).ok()?;
    let at = meta.modified().ok();
    let modified = at.map(stamp_of).unwrap_or_default();
    Some(FileRow {
        at,
        capped: meta.len() > MAX_LOG_BYTES,
        ..row(plan, zip_name, meta.len().min(MAX_LOG_BYTES), &modified)
    })
}

fn part(id: &'static str) -> PartFiles {
    PartFiles {
        id,
        label: PARTS
            .iter()
            .find(|p| p.id == id)
            .map_or(REPORT_LABEL, |p| p.label),
        fixed: id == REPORT_ID,
        files: Vec::new(),
        problem: None,
    }
}

/// The files of the zip a `plan` holds, by part, in the dialog's order: the report first, then
/// [`PARTS`]. A part the plan leaves out is not listed. A part with no files is listed empty.
pub fn files_by_part(plan: &ZipPlan) -> Vec<PartFiles> {
    let now = made_stamp(&plan.made);
    let mut report = part(REPORT_ID);
    report
        .files
        .push(row(plan, "README.txt", README_ESTIMATE_BYTES, &now));
    let versions = dumps_indent2(&plan.versions).len() as u64;
    report
        .files
        .push(row(plan, "versions.json", versions, &now));
    let mut out = vec![report];
    for p in &PARTS {
        if !plan.has(p.id) {
            continue;
        }
        let mut files = part(p.id);
        match p.id {
            "logs" => files.problem = logs_rows(plan, &now, &mut files.files),
            "settings" => {
                if let Some(path) = &plan.settings {
                    let zip_name = format!("settings/{}", file_name(path));
                    files.files.extend(disk_row(plan, &zip_name, path));
                }
            }
            "devices" => {
                let bytes = dumps_indent2(&plan.devices).len() as u64;
                files.files.push(row(plan, "devices.json", bytes, &now));
            }
            "modules" => {
                for (folder, text) in &plan.modules {
                    let name = format!("modules/{folder}/module.json");
                    files.files.push(row(plan, &name, text.len() as u64, &now));
                }
            }
            // A device export keeps its pictures (01 S251): the bytes are as Export made them.
            "exports" => {
                for (name, result) in &plan.exports {
                    let (zip_name, bytes) = match result {
                        Ok(data) => (format!("exports/{name}.gmap"), data.len() as u64),
                        Err(why) => (format!("exports/{name}.not-exported.txt"), why.len() as u64),
                    };
                    files.files.push(row(plan, &zip_name, bytes, &now));
                }
            }
            "history" => {
                for (name, text) in &plan.history {
                    files.files.push(row(
                        plan,
                        &format!("history/{name}"),
                        text.len() as u64,
                        &now,
                    ));
                }
            }
            "vjoy_report" => {
                if !plan.vjoy_report.is_empty() {
                    let bytes = plan.vjoy_report.len() as u64;
                    files.files.push(row(plan, "vjoy-report.txt", bytes, &now));
                }
            }
            "screenshots" => screenshot_rows(plan, &now, &mut files.files),
            "profile" => {
                if let Some(text) = &plan.profile_text {
                    let name = if plan.profile_name.is_empty() {
                        "profile.xml"
                    } else {
                        &plan.profile_name
                    };
                    files.files.push(row(
                        plan,
                        &format!("profile/{name}"),
                        text.len() as u64,
                        &now,
                    ));
                }
            }
            "windows-errors" => {
                if let Some(text) = &plan.windows_errors {
                    files
                        .files
                        .push(row(plan, "windows-errors.txt", text.len() as u64, &now));
                }
            }
            _ => {}
        }
        out.push(files);
    }
    out
}

/// The paths a read of the logs folder gave, sorted as the save sorts them; or, when the folder
/// couldn't be read, why, in the words the save gives ([`super::pending`]).
pub(super) fn sorted_paths(
    dir: &Path,
    read: io::Result<Vec<PathBuf>>,
) -> Result<Vec<PathBuf>, String> {
    let mut paths =
        read.map_err(|e| WriteError::from_io(e, &[&shown(dir)], OsStyle::WinError).to_string())?;
    paths.sort_by_key(|p| windows_lower(&file_name(p)));
    Ok(paths)
}

/// The logs part's rows; the problem when the logs folder can't be read (its rows are then
/// missing, and the save can't be made either).
fn logs_rows(plan: &Plan, now: &str, files: &mut Vec<FileRow>) -> Option<String> {
    let mut problem = None;
    if let Some(dir) = plan.logs.as_ref().filter(|p| p.is_dir()) {
        let read =
            std::fs::read_dir(dir).map(|rd| rd.filter_map(Result::ok).map(|e| e.path()).collect());
        match sorted_paths(dir, read) {
            Ok(paths) => {
                for path in paths.iter().filter(|p| p.is_file() && !is_dump(p)) {
                    files.extend(disk_row(plan, &format!("logs/{}", file_name(path)), path));
                }
            }
            Err(why) => problem = Some(why),
        }
    }
    if let Some(tester) = &plan.tester {
        for name in TESTER_FILES {
            let path = tester.join(name);
            if path.is_file() {
                files.extend(disk_row(plan, &format!("tester/{name}"), &path));
            }
        }
    }
    let texts = [
        ("window-state.txt", plan.window_state.len()),
        ("recent-window-events.txt", plan.recent_events.len()),
        ("state.txt", plan.state.len()),
    ];
    for (name, len) in texts {
        files.push(row(plan, name, len as u64, now));
    }
    if !plan.running_now.is_empty() {
        let bytes = super::running_now::build(&plan.running_now, gremlin_core::doctor::Scope::FULL)
            .len() as u64;
        files.push(row(plan, super::running_now::FILE_NAME, bytes, now));
    }
    problem
}

/// The pictures when they were taken; before that (the list's plan takes none) one estimated
/// row for every open window.
fn screenshot_rows(plan: &Plan, now: &str, files: &mut Vec<FileRow>) {
    if plan.screenshots.is_empty() {
        // An unknown count (the window's thread didn't answer) gives no row, as no window does;
        // window-state.txt says it is unknown.
        if let Some(count) = plan.window_count.filter(|n| *n > 0) {
            let bytes = count as u64 * super::SHOT_ESTIMATE_BYTES;
            files.push(FileRow {
                estimated: true,
                ..row(plan, SHOTS_ROW, bytes, now)
            });
        }
        return;
    }
    for (name, result) in &plan.screenshots {
        let (zip_name, bytes) = match result {
            Ok(data) => (format!("screenshots/{name}.png"), data.len() as u64),
            Err(why) => (
                format!("screenshots/{name}.not-taken.txt"),
                why.len() as u64,
            ),
        };
        files.push(row(plan, &zip_name, bytes, now));
    }
}
