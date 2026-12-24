// SPDX-License-Identifier: GPL-3.0-only

//! The privacy check kept per file (01 S252): a file's result is kept by its path, size and
//! modified time, so selecting or clearing one file checks only what is new, and the check can
//! report its progress. One cache serves one program run; a path keeps only its newest result,
//! and every result goes when what the check compares against (the names, the folders) changes.
//! [`PrivacyCache::check_plan`] is the dialog's check of a zip's plan: it goes through the zip's
//! own entries ([`super::pending`]), so it checks the same texts the zip writes, and a file whose
//! result is kept is not read again. [`PrivacyCache::check_and_read`] is a save's check (01 S240):
//! each text is read once, checked as read and written as checked ([`ZipTexts`]), so nothing a
//! log gains between the check and the write goes in unchecked (DIAG-FIX3-LEFT 5).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

use super::{pending, readme_of, Plan, Source, WriteError, MAX_LOG_BYTES};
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
        FileKey {
            path: name.to_owned(),
            size: text.len() as u64,
            modified: fnv(text),
        }
    }
}

/// FNV-1a of a text.
fn fnv(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// What the check compares against ([`privacy_check::check`]'s arguments).
pub struct CheckContext<'a> {
    pub names: &'a [String],
    pub computer: &'a [String],
    pub allowed: &'a [PathBuf],
}

/// One file's result: (kind, line, text) of each finding (the entry's name is added when the
/// report is made), the length of its text as the zip writes it (README.txt lists it), and a hash
/// of that text (a result stands for a text only when the text it was made from is the same).
#[derive(Clone, Debug, Default)]
struct Kept {
    found: Vec<(Kind, usize, String)>,
    len: u64,
    hash: u64,
}

/// The text entries of a zip as a save read them, README.txt first: checked by
/// [`PrivacyCache::check_and_read`], then written as they are ([`super::save_checked_files`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ZipTexts {
    pub(crate) entries: Vec<(String, String)>,
}

impl ZipTexts {
    /// (name, text) of each entry, in the zip's order.
    pub fn entries(&self) -> &[(String, String)] {
        &self.entries
    }
}

#[derive(Default)]
struct Store {
    kept: HashMap<FileKey, Kept>,
    /// What the kept results were checked against (the names, computer names, allowed and
    /// hidden folders); another one clears them.
    against: u64,
}

#[derive(Default)]
pub struct PrivacyCache {
    store: Mutex<Store>,
}

impl PrivacyCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// The file's result is kept already (the tests' view of the cache).
    #[cfg(test)]
    pub(crate) fn knows(&self, key: &FileKey) -> bool {
        self.store().kept.contains_key(key)
    }

    /// How many files' results are kept (the tests' view of the cache).
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.store().kept.len()
    }

    fn store(&self) -> std::sync::MutexGuard<'_, Store> {
        self.store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn kept(&self, key: &FileKey) -> Option<Kept> {
        self.store().kept.get(key).cloned()
    }

    /// Keeps a result; the same path's older result goes (a growing log keeps one entry).
    fn keep(&self, key: FileKey, kept: Kept) {
        let mut store = self.store();
        store.kept.retain(|k, _| k.path != key.path);
        store.kept.insert(key, kept);
    }

    /// The kept results go when the check is asked against other names or folders.
    fn check_against(&self, context: &CheckContext<'_>, plan: &Plan) {
        let against = fnv(&format!(
            "{:?}|{:?}|{:?}|{:?}",
            context.names, context.computer, context.allowed, plan.folders
        ));
        let mut store = self.store();
        if store.against != against {
            store.kept.clear();
            store.against = against;
        }
    }

    /// The kept result of `key`, when it was made from this very text.
    fn kept_for(&self, key: &FileKey, text: &str) -> Option<Kept> {
        self.kept(key).filter(|kept| kept.hash == fnv(text))
    }

    /// One text's result: kept (made from the same text), or checked now and kept.
    fn result(&self, key: FileKey, name: &str, text: &str, context: &CheckContext<'_>) -> Kept {
        if let Some(kept) = self.kept_for(&key, text) {
            return kept;
        }
        let one = [(name.to_owned(), text.to_owned())];
        let report = privacy_check::check(&one, context.names, context.computer, context.allowed);
        let kept = Kept {
            found: report
                .findings
                .into_iter()
                .map(|f| (f.kind, f.line, f.text))
                .collect(),
            len: text.len() as u64,
            hash: fnv(text),
        };
        self.keep(key, kept.clone());
        kept
    }

    /// The check of the texts a zip of `plan` holds (pictures and .gmap files aren't text), in
    /// the zip's order, README.txt first: the same entries the zip writes ([`super::pending`]),
    /// scrubbed as it scrubs them. A file on disk is keyed by its path, size and modified time
    /// taken before it is read (a file that grows afterwards is checked again next time); one
    /// whose result is kept is not read again, and its kept size goes into README.txt as the zip
    /// writes it. `progress(done, total, file)` moves with each file as it is read, scrubbed and
    /// checked (the bytes read now; a kept file adds none). `Err` when the logs folder can't be
    /// listed.
    pub fn check_plan(
        &self,
        plan: &Plan,
        context: &CheckContext<'_>,
        progress: &dyn Fn(u64, u64, &str),
    ) -> Result<PrivacyReport, WriteError> {
        self.check_against(context, plan);
        let (list, dumps) = pending(plan)?;
        // (key, kept result, bytes to read now) of each entry, the key taken before any read.
        let plans: Vec<(Option<FileKey>, Option<Kept>, u64)> = list
            .iter()
            .map(|entry| match &entry.source {
                Source::Disk { path, .. } => {
                    let key = FileKey::of_file(path);
                    let kept = key.as_ref().and_then(|k| self.kept(k));
                    let size = match (&key, &kept) {
                        (Some(k), None) => k.size.min(MAX_LOG_BYTES),
                        _ => 0,
                    };
                    (key, kept, size)
                }
                Source::Text(text) => (None, None, text.len() as u64),
            })
            .collect();
        let total: u64 = plans.iter().map(|(_, _, size)| size).sum();
        progress(0, total, "");
        let mut done = 0_u64;
        let mut results: Vec<(String, Kept)> = Vec::new();
        for (entry, (key, kept, size)) in list.iter().zip(plans) {
            if let Some(kept) = kept {
                results.push((entry.name.clone(), kept));
                continue;
            }
            progress(done, total, &entry.name);
            let (name, text) = entry.read(plan, MAX_LOG_BYTES);
            progress(done + size / 2, total, &name);
            // A note (the file couldn't be read) is keyed by its own text.
            let key = key
                .filter(|_| name == entry.name)
                .unwrap_or_else(|| FileKey::of_text(&name, &text));
            let kept = self.result(key, &name, &text, context);
            done += size;
            progress(done, total, &name);
            results.push((name, kept));
        }
        let sizes: Vec<(String, u64)> = results.iter().map(|(n, k)| (n.clone(), k.len)).collect();
        let readme = readme_of(plan, &sizes, &dumps);
        let readme_kept = self.result(
            FileKey::of_text("README.txt", &readme),
            "README.txt",
            &readme,
            context,
        );
        Ok(report_of(readme_kept, results))
    }

    /// A save's check (01 S240; DIAG-FIX3-LEFT 5): each text entry of a zip of `plan`, in the
    /// zip's order, is read once and checked as read, and README.txt is made from those texts;
    /// the zip then writes these very texts ([`ZipTexts`], [`super::save_checked_files`]). A kept
    /// result stands for a file only when it was made from the same text, so lines a log gained
    /// since the dialog's check are checked now. `progress(done, total, file)` moves with each
    /// text checked now (a file whose kept result stands adds none). `Err` when the logs folder
    /// can't be listed.
    pub fn check_and_read(
        &self,
        plan: &Plan,
        context: &CheckContext<'_>,
        progress: &dyn Fn(u64, u64, &str),
    ) -> Result<(PrivacyReport, ZipTexts), WriteError> {
        self.check_against(context, plan);
        let (list, dumps) = pending(plan)?;
        // (key, bytes to check) of each entry, the key taken before the read.
        let plans: Vec<(Option<FileKey>, u64)> = list
            .iter()
            .map(|entry| match &entry.source {
                Source::Disk { path, .. } => {
                    let key = FileKey::of_file(path);
                    let size = match &key {
                        Some(k) if self.kept(k).is_none() => k.size.min(MAX_LOG_BYTES),
                        _ => 0,
                    };
                    (key, size)
                }
                Source::Text(text) => (None, text.len() as u64),
            })
            .collect();
        let mut total: u64 = plans.iter().map(|(_, size)| size).sum();
        progress(0, total, "");
        let mut done = 0_u64;
        let mut texts: Vec<(String, String)> = Vec::with_capacity(list.len() + 1);
        let mut results: Vec<(String, Kept)> = Vec::with_capacity(list.len());
        for (entry, (key, planned)) in list.iter().zip(plans) {
            let (name, text) = entry.read(plan, MAX_LOG_BYTES);
            // A note (the file couldn't be read) is keyed by its own text.
            let key = key
                .filter(|_| name == entry.name)
                .unwrap_or_else(|| FileKey::of_text(&name, &text));
            let stands = self.kept_for(&key, &text).is_some();
            // A file kept by its key whose text is not the one checked is checked now.
            let size = if planned == 0 && !stands {
                total += text.len() as u64;
                text.len() as u64
            } else {
                planned
            };
            if size > 0 {
                progress(done, total, &name);
            }
            let kept = self.result(key, &name, &text, context);
            done += size;
            if size > 0 {
                progress(done, total, &name);
            }
            results.push((name.clone(), kept));
            texts.push((name, text));
        }
        let sizes: Vec<(String, u64)> = texts
            .iter()
            .map(|(n, t)| (n.clone(), t.len() as u64))
            .collect();
        let readme = readme_of(plan, &sizes, &dumps);
        let readme_kept = self.result(
            FileKey::of_text("README.txt", &readme),
            "README.txt",
            &readme,
            context,
        );
        texts.insert(0, ("README.txt".to_owned(), readme));
        Ok((report_of(readme_kept, results), ZipTexts { entries: texts }))
    }
}

/// The report of README.txt's result and each entry's, in the zip's order.
fn report_of(readme: Kept, results: Vec<(String, Kept)>) -> PrivacyReport {
    let mut findings: Vec<Finding> = found_in("README.txt", readme).collect();
    for (name, kept) in results {
        findings.extend(found_in(&name, kept));
    }
    PrivacyReport { findings }
}

/// A kept result's findings, named by their entry.
fn found_in(name: &str, kept: Kept) -> impl Iterator<Item = Finding> + '_ {
    kept.found
        .into_iter()
        .map(move |(kind, line, text)| Finding {
            kind,
            file: name.to_owned(),
            line,
            text,
        })
}
