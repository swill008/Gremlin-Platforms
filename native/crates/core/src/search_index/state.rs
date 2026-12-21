// SPDX-License-Identifier: GPL-3.0-only

//! The index's shared state: parts, stamps, callbacks and the open profile's rows.

use super::*;

// ---- the index -----------------------------------------------------------------------

/// A place to search: its rows, or why it failed (`Lister`; Python's exception).
pub type Lister = Arc<dyn Fn() -> Result<Vec<SearchRow>, String> + Send + Sync>;
/// A change notice (`on_change`, listeners).
pub type Callback = Arc<dyn Fn() + Send + Sync>;
/// A snapshot of the rows; it never changes once handed out.
pub type Rows = Arc<Vec<Arc<SearchRow>>>;

/// Where the index stands (`status()`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    /// "ready" | "building"
    pub state: &'static str,
    pub done: usize,
    pub total: usize,
    /// (file path or source name, why).
    pub unreadable: Vec<(String, String)>,
}

/// What an index is made over.
pub struct IndexConfig {
    /// The profiles folder (`util.profiles_dir`), asked at each build.
    pub folder: Arc<dyn Fn() -> PathBuf + Send + Sync>,
    pub facts: Arc<dyn IndexFacts>,
    /// What a profile read needs.
    pub ctx: LoadContext,
    pub clock: Arc<dyn Clock>,
    /// Where the index's threads are listed (the program's, or a test's own).
    pub registry: &'static Registry,
    /// The open profile ([`SearchIndex::build`] and the follow timer read it).
    pub open: Option<Arc<dyn OpenProfile>>,
    /// The Device Library: registered as the "Device Library" source (`library=True`).
    pub library: Option<Arc<Library>>,
}

impl IndexConfig {
    /// Real time, the program's threads, no open profile, no Library.
    pub fn new(
        folder: impl Fn() -> PathBuf + Send + Sync + 'static,
        facts: Arc<dyn IndexFacts>,
    ) -> Self {
        Self {
            folder: Arc::new(folder),
            facts,
            ctx: LoadContext::default(),
            clock: Arc::new(SystemClock),
            registry: threads::global(),
            open: None,
            library: None,
        }
    }
}

pub(super) struct State {
    /// Registered sources, in the order first registered (a dict).
    pub(super) sources: Vec<(String, Lister)>,
    /// Rows by part: "file:<path key>", "open", "source:<name>", in the order first
    /// added (a dict).
    pub(super) parts: Vec<(String, Vec<Arc<SearchRow>>)>,
    pub(super) open_key: String,
    pub(super) snapshot: Rows,
    pub(super) state: &'static str,
    pub(super) done: usize,
    pub(super) total: usize,
    pub(super) unreadable: Vec<(String, String)>,
    pub(super) generation: u64,
    /// The running build's stop request.
    pub(super) stop: Arc<Event>,
    /// The ticket of the open rows shown.
    pub(super) open_ticket: u64,
    /// The ticket of each file part's rows shown.
    pub(super) file_tickets: HashMap<String, u64>,
    /// Each file part's path and the stamp (length, modified time) it was read at, so a
    /// window opening can tell which files are new, changed or gone without reading them.
    pub(super) file_stamps: HashMap<String, (PathBuf, Option<FileStamp>)>,
}

/// A file's length and modified time (ns): what tells that it changed since it was read.
pub(super) type FileStamp = (u64, u128);

pub(super) fn stamp_of(path: &Path) -> Option<FileStamp> {
    let meta = fs::metadata(path).ok()?;
    let ns = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_nanos();
    Some((meta.len(), ns))
}

/// A file's modified time as milliseconds since 1970 (what a row's `stamp_ms` holds).
pub(super) fn stamp_ms_of(path: &Path) -> Option<u64> {
    let (_, ns) = stamp_of(path)?;
    u64::try_from(ns / 1_000_000).ok()
}

/// Rows with the time of the place they came from.
pub(super) fn stamped(mut rows: Vec<SearchRow>, stamp_ms: Option<u64>) -> Vec<SearchRow> {
    for row in &mut rows {
        row.stamp_ms = stamp_ms;
    }
    rows
}

impl State {
    pub(super) fn set_part(&mut self, key: String, rows: Vec<Arc<SearchRow>>) {
        match self.parts.iter_mut().find(|(k, _)| *k == key) {
            Some(part) => part.1 = rows,
            None => self.parts.push((key, rows)),
        }
    }

    /// `_assemble`: the snapshot from the parts; the open profile's rows stand in for its
    /// file's.
    pub(super) fn assemble(&mut self) {
        let hidden = if self.open_key.is_empty() {
            String::new()
        } else {
            format!("file:{}", self.open_key)
        };
        let mut found: Vec<Arc<SearchRow>> = self
            .parts
            .iter()
            .find(|(k, _)| k == "open")
            .map(|(_, rows)| rows.clone())
            .unwrap_or_default();
        let mut files: Vec<&(String, Vec<Arc<SearchRow>>)> = self
            .parts
            .iter()
            .filter(|(k, _)| k.starts_with("file:") && *k != hidden)
            .collect();
        files.sort_by(|a, b| a.0.cmp(&b.0));
        for (_, rows) in files {
            found.extend(rows.iter().cloned());
        }
        for (key, rows) in &self.parts {
            if key.starts_with("source:") {
                found.extend(rows.iter().cloned());
            }
        }
        self.snapshot = Arc::new(found);
    }

    pub(super) fn note_problem(&mut self, shown: &str, problem: Option<(String, String)>) {
        self.unreadable.retain(|u| u.0 != shown);
        self.unreadable.extend(problem);
    }
}

#[derive(Default)]
pub(super) struct Callbacks {
    pub(super) on_change: Option<Callback>,
    pub(super) listeners: Vec<Callback>,
}

/// The open profile's rows, computed while the profile was held.
pub(super) struct OpenRows {
    pub(super) ticket: u64,
    pub(super) key: String,
    pub(super) rows: Vec<Arc<SearchRow>>,
}

pub(super) struct NoHistory;

impl ProfileHistory for NoHistory {
    fn record_save(
        &self,
        _path: &str,
        _before: Option<&str>,
        _text: &str,
        _by_api: &[crate::profile_model::InputKey],
    ) {
    }
}
