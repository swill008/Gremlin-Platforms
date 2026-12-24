// SPDX-License-Identifier: GPL-3.0-only

//! The Save Diagnostics dialog's file tree (01 S251; pictures
//! `claude/plans/2026-12-23-tour-pictures/save-diagnostics-tree.png` and
//! `save-diagnostics-suggested.png`): each part is a parent row with a check, a dash or nothing,
//! its files are the children with a checkbox each, the columns Name, Type, Date and Size sort
//! the files inside their part, and **Suggested** / **All** / **None** set every file at once.
//! The dialog opens on Suggested; the button's blue edge shows while the selection matches it.
//! The total is the zip's real size (each file's packed size, from the zip owner). No Qt.
//!
//! The rows come from the zip owner (`gremlin_os_win::diagnostics::files_by_part`,
//! `suggested`, `entry_estimate`) through
//! [`crate::diagnostics_window::DiagnosticsBackend::list`]; until they arrive the parts show
//! with "..." for their sizes ([`Tree::waiting`]).

use std::cmp::Ordering;
use std::collections::BTreeSet;

use serde_json::{json, Value};

const KB: u64 = 1024;
const MB: u64 = 1024 * 1024;

/// A part before its files are known: what the dialog shows at once.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartInfo {
    pub id: String,
    pub label: String,
    /// The report: always in the zip.
    pub fixed: bool,
}

/// One file of a part.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeFile {
    /// The file's name as the dialog shows it (the zip owner's `FileRow.name`).
    pub name: String,
    /// "Log", "Older log", "Text", "JSON lines", "Marker", "Picture" ...
    pub kind: String,
    /// "YYYY-MM-DD HH:MM", or "" when it has none.
    pub modified: String,
    /// Its size on disk (or as written in the zip).
    pub bytes: u64,
    /// What it takes in the zip (`entry_estimate` of this one row).
    pub packed: u64,
    /// An older copy (`.1` and higher, a `-before-` copy, an older trace).
    pub older: bool,
    /// The size is a guess (the window pictures are taken only when the zip is written).
    pub estimated: bool,
    /// A log longer than the cap: the zip holds only its last 8 MB, so the Size cell says so
    /// (the zip owner's `FileRow.capped`).
    pub capped: bool,
    pub selected: bool,
    /// A file on disk: its modified time as listed (the zip owner's `FileRow.at`).
    pub at: Option<std::time::SystemTime>,
}

/// One part: a parent row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreePart {
    pub id: String,
    pub label: String,
    /// The report (README.txt, versions.json): always in the zip, can't be cleared.
    pub fixed: bool,
    pub files: Vec<TreeFile>,
    /// Its files show under it.
    pub open: bool,
    /// Why its files couldn't be listed (the logs folder can't be read); shown at the part's
    /// right where the size goes. The other parts stay selectable and can be saved.
    pub note: Option<String>,
}

/// Whether a part's files are all, some or none selected: its checkbox shows a check, a dash
/// or nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    All,
    Some,
    None,
}

impl Mark {
    fn key(self) -> &'static str {
        match self {
            Mark::All => "all",
            Mark::Some => "some",
            Mark::None => "none",
        }
    }
}

/// The column the files are sorted by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Column {
    Name,
    Type,
    Date,
    Size,
}

impl Column {
    pub const ALL: [Column; 4] = [Column::Name, Column::Type, Column::Date, Column::Size];

    /// The heading's words, and the name the control API takes.
    pub fn label(self) -> &'static str {
        match self {
            Column::Name => "Name",
            Column::Type => "Type",
            Column::Date => "Date",
            Column::Size => "Size",
        }
    }

    /// The heading named `text` (any case).
    pub fn from_label(text: &str) -> Option<Column> {
        Column::ALL
            .into_iter()
            .find(|c| c.label().eq_ignore_ascii_case(text.trim()))
    }

    /// A first click on Size or Date sorts the biggest or newest first; Name and Type A to Z.
    fn starts_descending(self) -> bool {
        matches!(self, Column::Size | Column::Date)
    }
}

/// What the zip owner listed: the parts with their files, and the Suggested selection.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listing {
    pub parts: Vec<TreePart>,
    /// (part id, file name) of every file Suggested selects.
    pub suggested: Vec<(String, String)>,
    /// What the dialog keeps for the checks ([`super::Held`]); the tree doesn't hold it.
    pub held: super::Held,
    /// Parts of a first, quick listing whose files are still being read (the device exports,
    /// the Windows Event Log); the listing holds them as empty waiting parts. Empty in the
    /// complete listing (01 S252: the list shows at once, the slow reads fill in after).
    pub pending: Vec<String>,
    /// Why the files couldn't be listed; the dialog says it where the tree is.
    pub failed: Option<String>,
}

impl Listing {
    /// Nothing listed and nothing wrong: a job with no quick listing to give.
    pub fn is_blank(&self) -> bool {
        self.parts.is_empty() && self.failed.is_none()
    }

    /// A listing that failed: `why` is shown to the person.
    pub fn failure(why: &str) -> Listing {
        Listing {
            failed: Some(why.to_owned()),
            ..Listing::default()
        }
    }
}

/// (part id, file name) of files.
type Keys = BTreeSet<(String, String)>;

/// A file's name as the tree shows it: after its part's folder (`logs/system.log` shows
/// `system.log`, as the pictures); the zip name stays the row's key.
pub fn shown_name<'a>(part: &str, name: &'a str) -> &'a str {
    name.strip_prefix(part)
        .and_then(|rest| rest.strip_prefix('/'))
        .filter(|rest| !rest.is_empty())
        .unwrap_or(name)
}

/// The dialog's tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tree {
    parts: Vec<TreePart>,
    suggested: BTreeSet<(String, String)>,
    column: Column,
    descending: bool,
    /// The files are known (a listing arrived).
    listed: bool,
    /// Part ids whose files are still being read ([`Listing::pending`]).
    pending: BTreeSet<String>,
}

/// "12 KB", "2.4 MB".
pub fn bytes_text(bytes: u64) -> String {
    let kb = bytes.div_ceil(KB);
    if kb < 1024 {
        format!("{kb} KB")
    } else {
        format!("{:.1} MB", bytes as f64 / MB as f64)
    }
}

/// "about 500 KB", "about 2 MB": a size that is a guess.
pub fn estimate_text(bytes: u64) -> String {
    let text = if bytes >= MB / 2 {
        format!("{} MB", ((bytes + MB / 2) / MB).max(1))
    } else {
        format!("{} KB", bytes.div_ceil(KB).max(1))
    };
    format!("about {text}")
}

/// "3.2 of 13.0 MB", "12 of 58 KB": part of a whole, in the whole's unit.
pub fn part_of_text(part: u64, whole: u64) -> String {
    if whole >= MB {
        format!(
            "{:.1} of {:.1} MB",
            part as f64 / MB as f64,
            whole as f64 / MB as f64
        )
    } else {
        format!("{} of {} KB", part.div_ceil(KB), whole.div_ceil(KB))
    }
}

impl Tree {
    /// The parts before their files are known. Sizes show "...".
    pub fn waiting(parts: Vec<PartInfo>) -> Tree {
        Tree {
            parts: parts
                .into_iter()
                .map(|p| TreePart {
                    id: p.id,
                    label: p.label,
                    fixed: p.fixed,
                    files: Vec::new(),
                    open: false,
                    note: None,
                })
                .collect(),
            suggested: BTreeSet::new(),
            column: Column::Size,
            descending: true,
            listed: false,
            pending: BTreeSet::new(),
        }
    }

    /// The listing arrived: the parts and files replace the waiting rows, a part that was
    /// open stays open, and the selection is Suggested (the dialog opens on it).
    ///
    /// A quick first listing (some parts [`Listing::pending`]) is followed by the complete one:
    /// a file the person already knew keeps the person's choice, a file that is new takes
    /// Suggested's. A failed listing leaves the parts waiting with no files.
    pub fn set_listing(&mut self, listing: Listing) {
        if listing.failed.is_some() {
            self.listed = true;
            self.pending.clear();
            return;
        }
        let earlier: Option<(Keys, Keys)> = self.listed.then(|| {
            let keys = |only_selected: bool| {
                self.parts
                    .iter()
                    .flat_map(|p| p.files.iter().map(move |f| (p, f)))
                    .filter(|(_, f)| f.selected || !only_selected)
                    .map(|(p, f)| (p.id.clone(), f.name.clone()))
                    .collect()
            };
            (keys(false), keys(true))
        });
        let open: Vec<String> = self
            .parts
            .iter()
            .filter(|p| p.open)
            .map(|p| p.id.clone())
            .collect();
        self.parts = listing.parts;
        for part in &mut self.parts {
            part.open = part.open || open.contains(&part.id);
        }
        self.suggested = listing.suggested.into_iter().collect();
        self.pending = listing.pending.into_iter().collect();
        self.listed = true;
        match earlier {
            None => self.select_suggested(),
            Some((known, chosen)) => {
                let suggested = std::mem::take(&mut self.suggested);
                self.select_where(|part, file| {
                    let key = (part.to_owned(), file.name.clone());
                    if known.contains(&key) {
                        chosen.contains(&key)
                    } else {
                        suggested.contains(&key)
                    }
                });
                self.suggested = suggested;
            }
        }
    }

    /// Every part's files are known (no quick listing is still waiting for its slow reads).
    pub fn complete(&self) -> bool {
        self.listed && self.pending.is_empty()
    }

    /// The files are known.
    pub fn listed(&self) -> bool {
        self.listed
    }

    pub fn parts(&self) -> &[TreePart] {
        &self.parts
    }

    /// A part's mark; the report is always all.
    pub fn mark(part: &TreePart) -> Mark {
        if part.fixed {
            return Mark::All;
        }
        let selected = part.files.iter().filter(|f| f.selected).count();
        if selected == 0 {
            Mark::None
        } else if selected == part.files.len() {
            Mark::All
        } else {
            Mark::Some
        }
    }

    fn part_mut(&mut self, id: &str) -> Option<&mut TreePart> {
        self.parts.iter_mut().find(|p| p.id == id)
    }

    /// Selects or clears every file of a part; false for an unknown or fixed part.
    pub fn select_part(&mut self, id: &str, on: bool) -> bool {
        match self.part_mut(id) {
            Some(part) if !part.fixed => {
                for file in &mut part.files {
                    file.selected = on;
                }
                true
            }
            _ => false,
        }
    }

    /// Selects or clears one file; false when there is no such file or its part is fixed.
    pub fn select_file(&mut self, part: &str, name: &str, on: bool) -> bool {
        let Some(part) = self.part_mut(part).filter(|p| !p.fixed) else {
            return false;
        };
        match part.files.iter_mut().find(|f| f.name == name) {
            Some(file) => {
                file.selected = on;
                true
            }
            None => false,
        }
    }

    fn select_where(&mut self, pick: impl Fn(&str, &TreeFile) -> bool) {
        for part in &mut self.parts {
            let fixed = part.fixed;
            for file in &mut part.files {
                file.selected = fixed || pick(&part.id, file);
            }
        }
    }

    /// **All**: every file.
    pub fn select_all(&mut self) {
        self.select_where(|_, _| true);
    }

    /// **None**: nothing but the report.
    pub fn select_none(&mut self) {
        self.select_where(|_, _| false);
    }

    /// **Suggested** (01 S251).
    pub fn select_suggested(&mut self) {
        let suggested = std::mem::take(&mut self.suggested);
        self.select_where(|part, file| suggested.contains(&(part.to_owned(), file.name.clone())));
        self.suggested = suggested;
    }

    /// The selection is Suggested's: the button shows its blue edge.
    pub fn on_suggested(&self) -> bool {
        self.listed
            && self.parts.iter().filter(|p| !p.fixed).all(|p| {
                p.files
                    .iter()
                    .all(|f| f.selected == self.suggested.contains(&(p.id.clone(), f.name.clone())))
            })
    }

    /// Opens or folds a part; false for an unknown part.
    pub fn set_open(&mut self, id: &str, open: bool) -> bool {
        match self.part_mut(id) {
            Some(part) => {
                part.open = open;
                true
            }
            None => false,
        }
    }

    /// A click on a heading: the same column turns the order round, another sorts by it.
    pub fn sort_by(&mut self, column: Column) {
        if self.column == column {
            self.descending = !self.descending;
        } else {
            self.column = column;
            self.descending = column.starts_descending();
        }
    }

    pub fn sort(&self) -> (Column, bool) {
        (self.column, self.descending)
    }

    fn compare(&self, a: &TreeFile, b: &TreeFile) -> Ordering {
        let by_name = || a.name.to_lowercase().cmp(&b.name.to_lowercase());
        if self.column == Column::Size {
            // Only the size turns round; equal sizes stay A to Z either way (01 S251).
            let size = a.bytes.cmp(&b.bytes);
            let size = if self.descending {
                size.reverse()
            } else {
                size
            };
            return size.then_with(by_name);
        }
        let order = match self.column {
            Column::Name => by_name(),
            Column::Type => a.kind.cmp(&b.kind).then_with(by_name),
            _ => a.modified.cmp(&b.modified).then_with(by_name),
        };
        if self.descending {
            order.reverse()
        } else {
            order
        }
    }

    /// A part's files in the heading's order.
    pub fn sorted_files<'a>(&self, part: &'a TreePart) -> Vec<&'a TreeFile> {
        let mut files: Vec<&TreeFile> = part.files.iter().collect();
        files.sort_by(|a, b| self.compare(a, b));
        files
    }

    /// (part id, file name) of every selected file but the report's, in the parts' order: what
    /// the zip holds besides the report.
    pub fn selected(&self) -> Vec<(String, String)> {
        self.parts
            .iter()
            .filter(|p| !p.fixed)
            .flat_map(|p| {
                p.files
                    .iter()
                    .filter(|f| f.selected)
                    .map(|f| (p.id.clone(), f.name.clone()))
            })
            .collect()
    }

    /// (file name, modified time as listed) of each selected file on disk besides the report.
    pub fn selected_times(&self) -> Vec<(String, std::time::SystemTime)> {
        self.parts
            .iter()
            .filter(|p| !p.fixed)
            .flat_map(|p| p.files.iter())
            .filter(|f| f.selected)
            .filter_map(|f| f.at.map(|at| (f.name.clone(), at)))
            .collect()
    }

    /// Files in the zip, the report's included.
    pub fn selected_count(&self) -> usize {
        self.parts
            .iter()
            .flat_map(|p| p.files.iter())
            .filter(|f| f.selected)
            .count()
    }

    /// "Files in the zip (52 selected)"; "(...)" until the files are known.
    pub fn heading(&self) -> String {
        if !self.listed {
            return "Files in the zip (...)".to_owned();
        }
        format!("Files in the zip ({} selected)", self.selected_count())
    }

    /// The zip's size: the packed size of every selected file, and the zip's one end record.
    pub fn zip_bytes(&self) -> u64 {
        self.parts
            .iter()
            .flat_map(|p| p.files.iter())
            .filter(|f| f.selected)
            .map(|f| f.packed)
            .sum::<u64>()
            + gremlin_os_win::diagnostics::ZIP_END_BYTES
    }

    /// Save… works once the complete listing has arrived (the zip holds the slow exports and
    /// Windows errors too, 01 S212) and at least one file besides the report is selected.
    pub fn can_save(&self) -> bool {
        self.complete() && !self.selected().is_empty()
    }

    /// "About 7.9 MB" beside Save… (the zip's real size); "Nothing selected"; "About ..."
    /// until the files are known.
    pub fn total_text(&self) -> String {
        if !self.complete() {
            return "About ...".to_owned();
        }
        if self.selected().is_empty() {
            return "Nothing selected".to_owned();
        }
        format!("About {}", bytes_text(self.zip_bytes()))
    }

    /// The size at a part's right: "58 KB", "3.2 of 13.0 MB" when only some files are
    /// selected, "about 500 KB" for a guess, "..." until the files are known.
    pub fn part_size_text(&self, part: &TreePart) -> String {
        if !self.listed || self.pending.contains(&part.id) {
            return "...".to_owned();
        }
        if let Some(note) = &part.note {
            return note.clone();
        }
        let whole: u64 = part.files.iter().map(|f| f.bytes).sum();
        if part.files.iter().any(|f| f.estimated) {
            return estimate_text(whole);
        }
        match Tree::mark(part) {
            Mark::Some => {
                let chosen = part
                    .files
                    .iter()
                    .filter(|f| f.selected)
                    .map(|f| f.bytes)
                    .sum();
                part_of_text(chosen, whole)
            }
            _ => bytes_text(whole),
        }
    }

    fn file_size_text(file: &TreeFile) -> String {
        if file.capped {
            format!(
                "last {} MB",
                gremlin_os_win::diagnostics::MAX_LOG_BYTES / MB
            )
        } else if file.estimated {
            estimate_text(file.bytes)
        } else {
            bytes_text(file.bytes)
        }
    }

    /// The tree for QML: `{heading, listed, onSuggested, sort, descending, parts: [{id, label,
    /// fixed, open, mark, size, files: [{name, shown, type, date, size, selected, older}]}]}`,
    /// the files in the heading's order; `name` is the row's key, `shown` its words.
    pub fn to_json(&self) -> String {
        let parts: Vec<Value> = self
            .parts
            .iter()
            .map(|p| {
                let files: Vec<Value> = self
                    .sorted_files(p)
                    .into_iter()
                    .map(|f| {
                        json!({
                            "name": f.name,
                            "shown": shown_name(&p.id, &f.name),
                            "type": f.kind,
                            "date": f.modified,
                            "size": Tree::file_size_text(f),
                            "selected": f.selected,
                            "older": f.older,
                        })
                    })
                    .collect();
                json!({
                    "id": p.id,
                    "label": p.label,
                    "fixed": p.fixed,
                    "open": p.open,
                    "mark": Tree::mark(p).key(),
                    "size": self.part_size_text(p),
                    "note": p.note,
                    "files": files,
                })
            })
            .collect();
        json!({
            "heading": self.heading(),
            "listed": self.listed,
            "complete": self.complete(),
            "onSuggested": self.on_suggested(),
            "sort": self.column.label(),
            "descending": self.descending,
            "parts": parts,
        })
        .to_string()
    }
}
