// SPDX-License-Identifier: GPL-3.0-only

//! The privacy check kept per file (01 S252): a file's result is kept by its path, size and
//! modified time, so selecting or clearing one file checks only what is new, and the check can
//! report its progress. One cache serves one program run: the names and folders it checks
//! against don't change meanwhile. [`PrivacyCache::check_plan`] is the check of a zip's plan:
//! a file whose result is kept is not read again.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use super::file_rows::{files_by_part, FileRow};
use super::{entries, Plan, WriteError, MAX_LOG_BYTES};
use crate::privacy_check::{self, Finding, Kind, PrivacyReport};

/// What identifies a file's content: where it is, how big, and when it changed. A generated
/// text (no file behind it) uses its name, its length and a hash of the text.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FileKey {
    pub path: String,
    pub size: u64,
    pub modified: u64,
}

impl FileKey {
    /// A real file: its path, size and modified time (seconds); `None` when it can't be read.
    pub fn of_file(path: &std::path::Path) -> Option<FileKey> {
        let meta = std::fs::metadata(path).ok()?;
        let secs = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::SystemTime::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs());
        Some(FileKey {
            path: path.to_string_lossy().into_owned(),
            size: meta.len(),
            modified: secs,
        })
    }

    /// A generated text: it has no modified time, so a hash of its content stands in.
    pub fn of_text(name: &str, text: &str) -> FileKey {
        // FNV-1a.
        let hash = text.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        });
        FileKey {
            path: name.to_owned(),
            size: text.len() as u64,
            modified: hash,
        }
    }
}

/// One text to check: the zip entry's name, its text, and its key.
pub struct CheckItem<'a> {
    pub key: FileKey,
    pub name: &'a str,
    pub text: &'a str,
}

/// What the check compares against ([`privacy_check::check`]'s arguments).
pub struct CheckContext<'a> {
    pub names: &'a [String],
    pub computer: &'a [String],
    pub allowed: &'a [PathBuf],
}

/// (kind, line, text) of one finding; the entry's name is added when the report is made.
type Kept = Vec<(Kind, usize, String)>;

#[derive(Default)]
pub struct PrivacyCache {
    kept: Mutex<HashMap<FileKey, Kept>>,
}

impl PrivacyCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// The file's result is kept already (the caller can leave its text unread).
    pub fn knows(&self, key: &FileKey) -> bool {
        self.map().contains_key(key)
    }

    /// How many files' results are kept.
    pub fn len(&self) -> usize {
        self.map().len()
    }

    pub fn is_empty(&self) -> bool {
        self.map().is_empty()
    }

    fn map(&self) -> std::sync::MutexGuard<'_, HashMap<FileKey, Kept>> {
        self.kept
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The report over `items`, in their order. A file whose key is kept costs nothing; the
    /// others are checked and kept. `progress(done_bytes, total_bytes, file)` is called before
    /// the first file (with an empty name) and after each file.
    pub fn check(
        &self,
        items: &[CheckItem<'_>],
        context: &CheckContext<'_>,
        progress: &dyn Fn(u64, u64, &str),
    ) -> PrivacyReport {
        let total: u64 = items.iter().map(|i| i.text.len() as u64).sum();
        progress(0, total, "");
        let mut done = 0_u64;
        let mut findings = Vec::new();
        for item in items {
            let cached = self.map().get(&item.key).cloned();
            let kept = cached.unwrap_or_else(|| {
                let one = [(item.name.to_owned(), item.text.to_owned())];
                let report =
                    privacy_check::check(&one, context.names, context.computer, context.allowed);
                let kept: Kept = report
                    .findings
                    .into_iter()
                    .map(|f| (f.kind, f.line, f.text))
                    .collect();
                self.map().insert(item.key.clone(), kept.clone());
                kept
            });
            findings.extend(kept.into_iter().map(|(kind, line, text)| Finding {
                kind,
                file: item.name.to_owned(),
                line,
                text,
            }));
            done += item.text.len() as u64;
            progress(done, total, item.name);
        }
        PrivacyReport { findings }
    }

    /// The check of the texts a zip of `plan` holds (pictures and .gmap files aren't text), in
    /// the file tree's order ([`files_by_part`]). A file on disk whose result is kept (the same
    /// path, size and modified time) is not read again: only the other files are read and
    /// scrubbed as the zip writes them ([`entries`]) and checked. `progress` counts the bytes
    /// checked now. `Err` when the logs folder can't be listed.
    pub fn check_plan(
        &self,
        mut plan: Plan,
        context: &CheckContext<'_>,
        progress: &dyn Fn(u64, u64, &str),
    ) -> Result<PrivacyReport, WriteError> {
        let rows: Vec<FileRow> = files_by_part(&plan)
            .into_iter()
            .flat_map(|p| p.files)
            .filter(|r| plan.wants(&r.name))
            .collect();
        let disk_key = |row: &FileRow| row.path.as_deref().and_then(FileKey::of_file);
        let known: HashMap<&str, FileKey> = rows
            .iter()
            .filter_map(|r| {
                let key = disk_key(r)?;
                self.knows(&key).then_some((r.name.as_str(), key))
            })
            .collect();
        plan.only_files = Some(
            rows.iter()
                .filter(|r| !known.contains_key(r.name.as_str()))
                .map(|r| r.name.clone())
                .collect(),
        );
        let texts: Vec<(String, String)> = entries(&plan, MAX_LOG_BYTES)?;
        let paths: HashMap<&str, &Path> = rows
            .iter()
            .filter_map(|r| Some((r.name.as_str(), r.path.as_deref()?)))
            .collect();
        let fresh_key = |name: &str, text: &str| {
            paths
                .get(name)
                .copied()
                .and_then(FileKey::of_file)
                .unwrap_or_else(|| FileKey::of_text(name, text))
        };
        let mut items: Vec<CheckItem<'_>> = Vec::new();
        for row in &rows {
            let name = row.name.as_str();
            if let Some(key) = known.get(name) {
                // Kept: no text read, nothing to count.
                items.push(CheckItem {
                    key: key.clone(),
                    name,
                    text: "",
                });
            } else if let Some((_, text)) = texts.iter().find(|(n, _)| n == name) {
                items.push(CheckItem {
                    key: fresh_key(name, text),
                    name,
                    text,
                });
            }
        }
        Ok(self.check(&items, context, progress))
    }
}
