// SPDX-License-Identifier: GPL-3.0-only

//! Debug › Log Files… (01 S250, picture `7-log-files-window-after.png`): the program's log
//! files, the Input Tester's logs and the crash dumps in six groups, with Suggested / All /
//! None, Clear N Logs, the red Clear All Logs, Empty for a log in use, Show per row and Open
//! Logs Folder. The rules live here: which group a file is in, what can be selected, the
//! texts, the questions and the sort. The files themselves (listing them, emptying a log
//! through its owner, the Recycle Bin, File Explorer) are the program's, behind
//! [`LogFilesEnv`].

use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::sync::Arc;

use serde_json::{json, Value};

use crate::trace_window::size_text;

/// The window's groups, in their order on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    InUse,
    Older,
    Other,
    Tester,
    Dumps,
    Records,
}

impl Group {
    pub const ALL: [Group; 6] = [
        Group::InUse,
        Group::Older,
        Group::Other,
        Group::Tester,
        Group::Dumps,
        Group::Records,
    ];

    /// The group's key (actions and the list name a group by it or by its title).
    pub fn id(self) -> &'static str {
        match self {
            Group::InUse => "inUse",
            Group::Older => "older",
            Group::Other => "other",
            Group::Tester => "tester",
            Group::Dumps => "dumps",
            Group::Records => "records",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Group::InUse => "In use by the program now",
            Group::Older => "Older copies",
            Group::Other => "Other logs",
            Group::Tester => "Input Tester",
            Group::Dumps => "Crash dumps",
            Group::Records => "Program records (kept: the program reads them)",
        }
    }

    /// A file in it can be selected and cleared: a log in use is only emptied, and a program
    /// record is kept.
    pub fn selectable(self) -> bool {
        !matches!(self, Group::InUse | Group::Records)
    }

    /// Unfolded when the window opens, as in the picture.
    fn open_at_start(self) -> bool {
        matches!(self, Group::InUse | Group::Older)
    }

    /// The group by its key or its title (any case).
    pub fn named(name: &str) -> Option<Group> {
        let name = name.trim().to_lowercase();
        Group::ALL
            .into_iter()
            .find(|g| g.id().to_lowercase() == name || g.title().to_lowercase() == name)
    }
}

/// One file as the program found it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    pub path: String,
    pub name: String,
    pub bytes: u64,
    /// "YYYY-MM-DD HH:MM" in local time; "" when the file system didn't say.
    pub modified: String,
}

/// The program's side of the window.
pub trait LogFilesEnv: Send + Sync {
    /// The logs folder (Options › Logs).
    fn logs_dir(&self) -> String;
    /// The Input Tester's folder (`<data folder>\tester`), when known.
    fn tester_dir(&self) -> Option<String>;
    /// The files directly in `folder` (not its subfolders).
    fn files_in(&self, folder: &str) -> Vec<Found>;
    /// The logs the program and its Device Helper write now: listed, never removed (01 S250).
    fn live_logs(&self) -> Vec<String>;
    /// Files the program reads back (the device history, the start environments, the
    /// previous-run marker): listed and kept.
    fn records(&self) -> Vec<String>;
    /// A log's older copies, newest first: the one copies helper every reader uses (01 S249).
    fn copies(&self, log: &str) -> Vec<String>;
    /// Empties a log in place through its owner, as its Clear Log does (01 S249).
    fn empty(&self, path: &str) -> Result<(), String>;
    /// Moves a file to the Recycle Bin.
    fn recycle(&self, path: &str) -> Result<(), String>;
    /// File Explorer with the file selected.
    fn show(&self, path: &str);
    /// File Explorer in a folder.
    fn open_folder(&self, folder: &str);
}

/// The crash log the error report appends to (01 S100); its copies are older copies too.
const CRASH_LOG: &str = "crash.log";
/// The Input Tester's own log (02 S116).
const TESTER_LOG: &str = "tester.log";

/// One file row of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileRow {
    /// `<group id>/<file name>`: what a click and an action name the row by.
    pub key: String,
    pub group: Group,
    pub file: Found,
    /// What the Type column says.
    pub kind: &'static str,
}

/// A column of the list; a click on its heading sorts by it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Column {
    Name,
    Type,
    Date,
    Size,
}

impl Column {
    pub fn named(name: &str) -> Option<Column> {
        match name.trim().to_lowercase().as_str() {
            "name" => Some(Column::Name),
            "type" => Some(Column::Type),
            "date" => Some(Column::Date),
            "size" => Some(Column::Size),
            _ => None,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Column::Name => "Name",
            Column::Type => "Type",
            Column::Date => "Date",
            Column::Size => "Size",
        }
    }
}

/// `os.path.normcase`: Windows paths compare without case and with either slash.
fn fold(path: &str) -> String {
    path.replace('/', "\\").to_lowercase()
}

fn join(folder: &str, name: &str) -> String {
    let folder = folder.trim_end_matches(['\\', '/']);
    format!("{folder}\\{name}")
}

fn is_dump(name: &str) -> bool {
    let name = name.to_lowercase();
    name.starts_with("crash-") && name.ends_with(".dmp")
}

/// The Type column for a file that is not an older copy or a dump.
fn kind_by_extension(name: &str) -> &'static str {
    let lower = name.to_lowercase();
    match lower.rsplit_once('.').map_or("", |(_, ext)| ext) {
        "log" => "Log",
        "txt" => "Text",
        "jsonl" => "JSON lines",
        "json" => "JSON",
        "marker" => "Marker",
        "dmp" => "Crash dump",
        _ => "File",
    }
}

fn row(group: Group, file: Found, copy: bool) -> FileRow {
    let kind = if copy || group == Group::Older {
        "Older log"
    } else if group == Group::Dumps {
        "Crash dump"
    } else {
        kind_by_extension(&file.name)
    };
    FileRow {
        key: format!("{}/{}", group.id(), file.name),
        group,
        file,
        kind,
    }
}

/// Sorts what the program found into the window's groups (01 S250): program records first
/// (kept), then the logs written now, their older copies (with crash.log's and the
/// `-before-` copies made by hand), the crash dumps, and every other file of the logs folder;
/// then the Input Tester's log and its copies from its own folder.
pub fn classify(env: &dyn LogFilesEnv) -> Vec<FileRow> {
    let logs = env.logs_dir();
    let live_paths = env.live_logs();
    let live: BTreeSet<String> = live_paths.iter().map(|p| fold(p)).collect();
    let records: BTreeSet<String> = env.records().iter().map(|p| fold(p)).collect();
    let mut copies: BTreeSet<String> = BTreeSet::new();
    for log in live_paths.iter().cloned().chain([join(&logs, CRASH_LOG)]) {
        copies.extend(env.copies(&log).iter().map(|p| fold(p)));
    }
    let mut rows = Vec::new();
    for file in env.files_in(&logs) {
        let path = fold(&file.path);
        let group = if records.contains(&path) {
            Group::Records
        } else if live.contains(&path) {
            Group::InUse
        } else if copies.contains(&path) || file.name.to_lowercase().contains("-before-") {
            Group::Older
        } else if is_dump(&file.name) {
            Group::Dumps
        } else {
            Group::Other
        };
        rows.push(row(group, file, false));
    }
    if let Some(tester) = env.tester_dir() {
        let log = join(&tester, TESTER_LOG);
        let older: BTreeSet<String> = env.copies(&log).iter().map(|p| fold(p)).collect();
        for file in env.files_in(&tester) {
            let path = fold(&file.path);
            if path == fold(&log) || older.contains(&path) {
                let copy = older.contains(&path);
                rows.push(row(Group::Tester, file, copy));
            }
        }
    }
    rows
}

fn plural(count: usize, one: &str, many: &str) -> String {
    if count == 1 {
        format!("1 {one}")
    } else {
        format!("{count} {many}")
    }
}

/// The window's state: the files, the selection, which groups are open and the sort.
pub struct LogFiles {
    env: Arc<dyn LogFilesEnv>,
    rows: Vec<FileRow>,
    selected: BTreeSet<String>,
    open: BTreeSet<Group>,
    sort: Column,
    descending: bool,
    message: String,
    failed: bool,
}

impl LogFiles {
    /// Lists the files and selects Suggested (01 S250: the selection the window opens with).
    pub fn new(env: Arc<dyn LogFilesEnv>) -> Self {
        let mut list = LogFiles {
            env,
            rows: Vec::new(),
            selected: BTreeSet::new(),
            open: Group::ALL
                .into_iter()
                .filter(|g| g.open_at_start())
                .collect(),
            sort: Column::Size,
            descending: true,
            message: String::new(),
            failed: false,
        };
        list.refresh();
        list.select_suggested();
        list
    }

    /// Lists the files again; a selected file that is still there stays selected.
    pub fn refresh(&mut self) {
        self.rows = classify(&*self.env);
        let keys: BTreeSet<String> = self.selectable().map(|r| r.key.clone()).collect();
        self.selected.retain(|k| keys.contains(k));
    }

    pub fn rows(&self) -> &[FileRow] {
        &self.rows
    }

    fn selectable(&self) -> impl Iterator<Item = &FileRow> {
        self.rows.iter().filter(|r| r.group.selectable())
    }

    fn row(&self, key: &str) -> Option<&FileRow> {
        self.rows.iter().find(|r| r.key == key)
    }

    /// Suggested: the older copies (01 S250).
    pub fn suggested(&self) -> BTreeSet<String> {
        self.rows
            .iter()
            .filter(|r| r.group == Group::Older)
            .map(|r| r.key.clone())
            .collect()
    }

    pub fn select_suggested(&mut self) {
        self.selected = self.suggested();
    }

    pub fn select_all(&mut self) {
        self.selected = self.selectable().map(|r| r.key.clone()).collect();
    }

    pub fn select_none(&mut self) {
        self.selected.clear();
    }

    /// The selection matches Suggested (the button's blue edge).
    pub fn is_suggested(&self) -> bool {
        self.selected == self.suggested()
    }

    pub fn is_selected(&self, key: &str) -> bool {
        self.selected.contains(key)
    }

    /// Selects or clears one file; false for a file that isn't listed or can't be selected.
    pub fn set_selected(&mut self, key: &str, on: bool) -> bool {
        if !self.row(key).is_some_and(|r| r.group.selectable()) {
            return false;
        }
        if on {
            self.selected.insert(key.to_owned());
        } else {
            self.selected.remove(key);
        }
        true
    }

    /// Selects or clears every file of a group; false for a group that can't be selected.
    pub fn set_group_selected(&mut self, group: Group, on: bool) -> bool {
        if !group.selectable() {
            return false;
        }
        let keys: Vec<String> = self
            .rows
            .iter()
            .filter(|r| r.group == group)
            .map(|r| r.key.clone())
            .collect();
        for key in keys {
            if on {
                self.selected.insert(key);
            } else {
                self.selected.remove(&key);
            }
        }
        true
    }

    /// "all", "some" or "none" of a group's files are selected; "" for a group without a
    /// checkbox (in use) and "locked" for the program records.
    pub fn group_check(&self, group: Group) -> &'static str {
        match group {
            Group::InUse => return "",
            Group::Records => return "locked",
            _ => {}
        }
        let (mut on, mut all) = (0, 0);
        for r in self.rows.iter().filter(|r| r.group == group) {
            all += 1;
            if self.selected.contains(&r.key) {
                on += 1;
            }
        }
        if all > 0 && on == all {
            "all"
        } else if on > 0 {
            "some"
        } else {
            "none"
        }
    }

    pub fn is_open(&self, group: Group) -> bool {
        self.open.contains(&group)
    }

    /// Folds or unfolds a group.
    pub fn toggle_open(&mut self, group: Group) {
        if !self.open.remove(&group) {
            self.open.insert(group);
        }
    }

    pub fn sort(&self) -> (Column, bool) {
        (self.sort, self.descending)
    }

    /// A click on a heading: the same column turns the order round; another column sorts by
    /// it, names and types A to Z, dates and sizes newest and largest first.
    pub fn sort_by(&mut self, column: Column) {
        if self.sort == column {
            self.descending = !self.descending;
        } else {
            self.sort = column;
            self.descending = matches!(column, Column::Date | Column::Size);
        }
    }

    fn compare(&self, a: &FileRow, b: &FileRow) -> Ordering {
        let by = match self.sort {
            Column::Name => a.file.name.to_lowercase().cmp(&b.file.name.to_lowercase()),
            Column::Type => a.kind.cmp(b.kind),
            Column::Date => a.file.modified.cmp(&b.file.modified),
            Column::Size => a.file.bytes.cmp(&b.file.bytes),
        };
        let by = if self.descending { by.reverse() } else { by };
        by.then_with(|| a.file.name.to_lowercase().cmp(&b.file.name.to_lowercase()))
    }

    /// A group's files in the shown order.
    pub fn group_rows(&self, group: Group) -> Vec<&FileRow> {
        let mut rows: Vec<&FileRow> = self.rows.iter().filter(|r| r.group == group).collect();
        rows.sort_by(|a, b| self.compare(a, b));
        rows
    }

    fn bytes_of<'a>(rows: impl Iterator<Item = &'a FileRow>) -> u64 {
        rows.map(|r| r.file.bytes).sum()
    }

    fn selected_rows(&self) -> Vec<&FileRow> {
        self.selectable()
            .filter(|r| self.selected.contains(&r.key))
            .collect()
    }

    /// "Log files (20, 12.9 MB)".
    pub fn heading_text(&self) -> String {
        format!(
            "Log files ({}, {})",
            self.rows.len(),
            size_text(Self::bytes_of(self.rows.iter()))
        )
    }

    /// "7 selected, 9.8 MB. Cleared files go to the Recycle Bin."
    pub fn summary_text(&self) -> String {
        let chosen = self.selected_rows();
        format!(
            "{} selected, {}. Cleared files go to the Recycle Bin.",
            chosen.len(),
            size_text(Self::bytes_of(chosen.iter().copied()))
        )
    }

    pub fn selected_count(&self) -> usize {
        self.selected_rows().len()
    }

    pub fn clearable_count(&self) -> usize {
        self.selectable().count()
    }

    /// "Clear 7 Logs (9.8 MB)"; "Clear Logs" with nothing selected.
    pub fn clear_text(&self) -> String {
        let chosen = self.selected_rows();
        if chosen.is_empty() {
            return "Clear Logs".to_owned();
        }
        let what = if chosen.len() == 1 { "Log" } else { "Logs" };
        format!(
            "Clear {} {what} ({})",
            chosen.len(),
            size_text(Self::bytes_of(chosen.iter().copied()))
        )
    }

    /// "Clear All Logs (10.3 MB)": every file that can be cleared.
    pub fn clear_all_text(&self) -> String {
        if self.clearable_count() == 0 {
            return "Clear All Logs".to_owned();
        }
        format!(
            "Clear All Logs ({})",
            size_text(Self::bytes_of(self.selectable()))
        )
    }

    /// The shared question before clearing (01 S140): `{title, text, note, action}`.
    pub fn clear_question(&self, all: bool) -> Value {
        let rows: Vec<&FileRow> = if all {
            self.selectable().collect()
        } else {
            self.selected_rows()
        };
        let size = size_text(Self::bytes_of(rows.iter().copied()));
        let (title, action) = if all {
            ("Clear all logs?".to_owned(), "Clear All Logs")
        } else {
            (
                format!("Clear {}?", plural(rows.len(), "log", "logs")),
                "Clear Logs",
            )
        };
        let text = if all {
            format!(
                "Every log file that isn't in use goes to the Recycle Bin: {} ({size}). Logs in \
                 use and the program records stay.",
                plural(rows.len(), "file", "files")
            )
        } else {
            format!(
                "The selected {} ({size}) go to the Recycle Bin.",
                if rows.len() == 1 { "file" } else { "files" }
            )
        };
        json!({
            "title": title,
            "text": text,
            "note": "You can restore them from the Recycle Bin.",
            "action": action,
        })
    }

    /// The shared question before Empty (01 S140, S249), or `None` for a row that isn't a log
    /// in use.
    pub fn empty_question(&self, key: &str) -> Option<Value> {
        let row = self.row(key).filter(|r| r.group == Group::InUse)?;
        Some(json!({
            "title": format!("Empty {}?", row.file.name),
            "text": "Its lines are removed. The program keeps writing to it.",
            "note": "",
            "action": "Empty",
        }))
    }

    /// The last Clear or Empty: what happened, and whether something failed.
    pub fn message(&self) -> (&str, bool) {
        (&self.message, self.failed)
    }

    fn finish(&mut self, moved: usize, failures: Vec<String>) {
        self.failed = !failures.is_empty();
        self.message = if failures.is_empty() {
            format!(
                "{} moved to the Recycle Bin.",
                plural(moved, "file", "files")
            )
        } else {
            format!(
                "{} moved to the Recycle Bin. Not moved: {}.",
                plural(moved, "file", "files"),
                failures.join("; ")
            )
        };
        self.refresh();
    }

    fn recycle(&mut self, keys: Vec<String>) {
        let mut moved = 0;
        let mut failures = Vec::new();
        for key in keys {
            let Some(row) = self.row(&key).filter(|r| r.group.selectable()).cloned() else {
                continue;
            };
            match self.env.recycle(&row.file.path) {
                Ok(()) => {
                    moved += 1;
                    self.selected.remove(&key);
                }
                Err(why) => failures.push(format!("{} ({why})", row.file.name)),
            }
        }
        self.finish(moved, failures);
    }

    /// Clear N Logs: the selected files go to the Recycle Bin (after the question).
    pub fn clear_selected(&mut self) {
        let keys: Vec<String> = self.selected_rows().iter().map(|r| r.key.clone()).collect();
        self.recycle(keys);
    }

    /// Clear All Logs: every file that can be cleared goes to the Recycle Bin.
    pub fn clear_all(&mut self) {
        let keys: Vec<String> = self.selectable().map(|r| r.key.clone()).collect();
        self.recycle(keys);
    }

    /// Empty: a log in use is emptied in place through its owner. False for a row that isn't a
    /// log in use.
    pub fn empty(&mut self, key: &str) -> bool {
        let Some(row) = self.row(key).filter(|r| r.group == Group::InUse).cloned() else {
            return false;
        };
        match self.env.empty(&row.file.path) {
            Ok(()) => {
                self.failed = false;
                self.message = format!("{} emptied.", row.file.name);
            }
            Err(why) => {
                self.failed = true;
                self.message = format!("{} couldn't be emptied: {why}", row.file.name);
            }
        }
        self.refresh();
        true
    }

    /// Show: File Explorer with the file selected. False for a row that isn't listed.
    pub fn show(&self, key: &str) -> bool {
        match self.row(key) {
            Some(row) => {
                self.env.show(&row.file.path);
                true
            }
            None => false,
        }
    }

    /// Open Logs Folder.
    pub fn open_folder(&self) {
        self.env.open_folder(&self.env.logs_dir());
    }

    /// Every file row (for the actions' row lookup), in the shown order of each group.
    pub fn files_json(&self) -> Value {
        let mut out = Vec::new();
        for group in Group::ALL {
            for r in self.group_rows(group) {
                out.push(self.file_json(r));
            }
        }
        Value::Array(out)
    }

    fn file_json(&self, r: &FileRow) -> Value {
        let in_use = r.group == Group::InUse;
        json!({
            "type": "file",
            "key": r.key,
            "group": r.group.id(),
            "name": r.file.name,
            "kind": r.kind,
            "date": r.file.modified,
            "size": size_text(r.file.bytes),
            "selectable": r.group.selectable(),
            "selected": self.selected.contains(&r.key),
            "inUse": in_use,
            "locked": r.group == Group::Records,
            "tip": if in_use {
                "In use: the program is writing this file, so it can't be removed. Empty clears it."
            } else if r.group == Group::Records {
                "The program reads this file back, so it is kept."
            } else {
                ""
            },
        })
    }

    /// The list as shown: each group's row, then its files while it is open.
    pub fn list_json(&self) -> Value {
        let mut out = Vec::new();
        for group in Group::ALL {
            let rows = self.group_rows(group);
            out.push(json!({
                "type": "group",
                "key": group.id(),
                "name": group.title(),
                "count": rows.len(),
                "size": if rows.is_empty() {
                    "none".to_owned()
                } else {
                    size_text(Self::bytes_of(rows.iter().copied()))
                },
                "check": self.group_check(group),
                "selectable": group.selectable() && !rows.is_empty(),
                "open": self.is_open(group),
                "foldable": !rows.is_empty(),
            }));
            if self.is_open(group) {
                out.extend(rows.into_iter().map(|r| self.file_json(r)));
            }
        }
        Value::Array(out)
    }
}

#[cfg(test)]
mod tests;
