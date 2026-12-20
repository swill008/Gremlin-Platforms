// SPDX-License-Identifier: GPL-3.0-only

//! Folder watching for plugins (15; gripe list 2 items 9 and 15): the folders a plugin's
//! manifest lists under `watch` are looked at every [`POLL`] while the plugin is on, window
//! open or not, and the plugin is told `files_changed {paths}` when a file directly in one
//! was added, changed or removed.
//!
//! - One timer for every plugin (`clock.call_every`, started by the host when the first
//!   watching plugin starts, cancelled when none is left), never a thread per plugin.
//! - Only names, sizes and change times are read, never contents; at most [`MAX_ENTRIES`]
//!   files per folder.
//! - A change is told once it looks the same in two polls in a row (a game writes in steps;
//!   a half-written file is not news). The first poll after the plugin starts only takes the
//!   baseline: the plugin reads its files at `start`.
//! - A folder that is not there is watched for its arrival.
//! - The host's own writes for the plugin (`files.rs`) re-baseline those files, so the plugin
//!   is not told of what it asked Gremlin to write.
//! - The folders are read with no lock held ([`read_listing`]); only the comparison with the
//!   last look ([`PluginWatch::take`]) is done under the host's watch lock, so Disable and
//!   Apply never wait for a slow (network) folder (M7).
//! - Test mode watches only under the test folder and never a real `writes` folder (the
//!   same rule as `files.rs`); with real mode off nothing is watched.
//!
//! Polling rather than `ReadDirectoryChangesW`: no new unsafe code, works on network and
//! cloud folders, and runs on the program clock in tests (study-host.md section 15).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Weak;
use std::time::{Duration, SystemTime};

use gremlin_core::plugins::Manifest;

use super::files;
use super::worker::{Worker, MAX_CHANGED_PATHS};

/// How often the watched folders are looked at.
pub(crate) const POLL: Duration = Duration::from_secs(2);
/// The most files looked at in one folder (a bigger folder is cut, logged once).
pub(crate) const MAX_ENTRIES: usize = 2000;

/// What a file looks like to the watch: size and change time.
type Stat = (u64, Option<SystemTime>);
/// A folder's files by name.
pub(crate) type Listing = BTreeMap<String, Stat>;

/// One watched folder.
pub(crate) struct FolderState {
    /// As the manifest names it (`%VARS%` expanded): the paths the plugin is told use it.
    folder: PathBuf,
    /// What was last told (or taken at the start); None before the first poll.
    baseline: Option<Listing>,
    /// A change seen once, waiting for a second poll that looks the same.
    pending: Option<Listing>,
    /// Cut at [`MAX_ENTRIES`] was logged.
    told_cut: bool,
}

impl FolderState {
    pub(crate) fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            baseline: None,
            pending: None,
            told_cut: false,
        }
    }

    /// Takes one look ([`read_listing`]); the files that changed (two polls alike), as whole
    /// paths.
    pub(crate) fn take(&mut self, now: Listing, cut: bool) -> Vec<PathBuf> {
        if cut && !self.told_cut {
            self.told_cut = true;
            ::log::info!(
                target: "system",
                "Plugin folder watch: {} has more than {MAX_ENTRIES} files; only those are watched",
                self.folder.display()
            );
        }
        self.poll_with(now)
    }

    /// The debounce over one listing (see the module text).
    fn poll_with(&mut self, now: Listing) -> Vec<PathBuf> {
        let Some(baseline) = &self.baseline else {
            self.baseline = Some(now);
            return Vec::new();
        };
        if *baseline == now {
            self.pending = None;
            return Vec::new();
        }
        if self.pending.as_ref() != Some(&now) {
            self.pending = Some(now);
            return Vec::new();
        }
        let changed: Vec<PathBuf> = baseline
            .keys()
            .chain(now.keys())
            .filter(|name| baseline.get(*name) != now.get(*name))
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .map(|name| self.folder.join(name))
            .collect();
        self.baseline = Some(now);
        self.pending = None;
        changed
    }

    /// The files of `paths` in this folder are taken as they are now (the host wrote them).
    pub(crate) fn rebaseline(&mut self, paths: &[PathBuf]) {
        if self.baseline.is_none() {
            return;
        }
        for path in paths {
            let Some(parent) = path.parent() else {
                continue;
            };
            if !same_folder(parent, &self.folder) {
                continue;
            }
            let Some(name) = path.file_name().map(|n| n.to_string_lossy().into_owned()) else {
                continue;
            };
            let key = self.key_for(&name);
            let stat = stat_of(&self.folder.join(&key));
            for listing in [self.baseline.as_mut(), self.pending.as_mut()]
                .into_iter()
                .flatten()
            {
                match stat {
                    Some(stat) => {
                        listing.insert(key.clone(), stat);
                    }
                    None => {
                        listing.remove(&key);
                    }
                }
            }
        }
        if self.pending.is_some() && self.pending == self.baseline {
            self.pending = None;
        }
    }

    /// The listing's own spelling of `name` (Windows names ignore case).
    fn key_for(&self, name: &str) -> String {
        self.baseline
            .as_ref()
            .and_then(|b| b.keys().find(|k| k.eq_ignore_ascii_case(name)).cloned())
            .unwrap_or_else(|| name.to_owned())
    }
}

/// The files directly in `folder` (none when it is not there), and whether the list was cut at
/// [`MAX_ENTRIES`]. Reads the disk: called with no lock held.
pub(crate) fn read_listing(folder: &Path) -> (Listing, bool) {
    let mut out = Listing::new();
    let Ok(read) = std::fs::read_dir(folder) else {
        return (out, false);
    };
    for entry in read.filter_map(Result::ok) {
        if out.len() >= MAX_ENTRIES {
            return (out, true);
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        out.insert(
            entry.file_name().to_string_lossy().into_owned(),
            (meta.len(), meta.modified().ok()),
        );
    }
    (out, false)
}

fn stat_of(path: &Path) -> Option<Stat> {
    let meta = std::fs::metadata(path).ok()?;
    meta.is_file().then(|| (meta.len(), meta.modified().ok()))
}

/// Folder text without the `\\?\` prefix and trailing separators, lower case.
fn folder_key(path: &Path) -> String {
    let text = path.to_string_lossy().replace('/', "\\");
    let text = text.strip_prefix(r"\\?\").unwrap_or(&text);
    text.trim_end_matches('\\').to_lowercase()
}

fn same_folder(a: &Path, b: &Path) -> bool {
    if folder_key(a) == folder_key(b) {
        return true;
    }
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => folder_key(&a) == folder_key(&b),
        _ => false,
    }
}

/// The path as the system names it, for a folder that may not be there yet: its nearest
/// existing parent made canonical, the rest added back.
fn resolve(path: &Path) -> Option<PathBuf> {
    let mut rest: Vec<std::ffi::OsString> = Vec::new();
    let mut at = path.to_path_buf();
    loop {
        if let Ok(found) = std::fs::canonicalize(&at) {
            let mut out = found;
            for part in rest.iter().rev() {
                out.push(part);
            }
            return Some(out);
        }
        rest.push(at.file_name()?.to_os_string());
        at = at.parent()?.to_path_buf();
    }
}

/// The folders the plugin's manifest may have watched here, or why none.
pub(crate) fn folders_for(test_mode: bool, manifest: &Manifest) -> Result<Vec<PathBuf>, String> {
    if manifest.watch.is_empty() {
        return Ok(Vec::new());
    }
    let env = |name: &str| std::env::var(name).ok();
    let wanted: Vec<PathBuf> = manifest
        .watch
        .iter()
        .filter_map(|w| files::expand(w, &env))
        .map(PathBuf::from)
        .collect();
    if test_mode {
        let root = files::test_root()?;
        let real = files::write_folders(manifest);
        return Ok(wanted
            .into_iter()
            .filter(|folder| {
                resolve(folder).is_some_and(|full| {
                    full.starts_with(&root) && !real.iter().any(|r| full.starts_with(r))
                })
            })
            .collect());
    }
    if gremlin_core::real_mode::refused() {
        return Err(format!(
            "Folders outside Gremlin's folders are not watched: {}.",
            gremlin_core::real_mode::REFUSED_TEXT
        ));
    }
    Ok(wanted)
}

/// One plugin's watch: tied to the worker it was made for (a new worker, a new baseline).
pub(crate) struct PluginWatch {
    pub worker: Weak<Worker>,
    pub folders: Vec<FolderState>,
}

impl PluginWatch {
    pub(crate) fn new(worker: Weak<Worker>, folders: Vec<PathBuf>) -> Self {
        Self {
            worker,
            folders: folders.into_iter().map(FolderState::new).collect(),
        }
    }

    /// The folders to read, in order (for [`read_listing`], outside the lock).
    pub(crate) fn folders(&self) -> Vec<PathBuf> {
        self.folders.iter().map(|f| f.folder.clone()).collect()
    }

    /// One look at every folder, `listings` in [`Self::folders`]' order; the `files_changed`
    /// arguments when something changed. Listings for another set of folders are ignored.
    pub(crate) fn take(&mut self, listings: Vec<(Listing, bool)>) -> Option<serde_json::Value> {
        if listings.len() != self.folders.len() {
            return None;
        }
        let mut paths: Vec<String> = Vec::new();
        for (folder, (now, cut)) in self.folders.iter_mut().zip(listings) {
            for path in folder.take(now, cut) {
                let text = path.display().to_string();
                if !paths.contains(&text) {
                    paths.push(text);
                }
            }
        }
        if paths.is_empty() {
            return None;
        }
        let truncated = paths.len() > MAX_CHANGED_PATHS;
        paths.truncate(MAX_CHANGED_PATHS);
        let mut args = serde_json::json!({ "paths": paths });
        if truncated {
            args["truncated"] = true.into();
        }
        Some(args)
    }

    pub(crate) fn rebaseline(&mut self, paths: &[PathBuf]) {
        for folder in &mut self.folders {
            folder.rebaseline(paths);
        }
    }
}

#[cfg(test)]
mod tests {
    //! The debounce over listings made by hand (no folder, no clock). Fails on the old code:
    //! there was no folder watch.

    use super::*;

    fn listing(items: &[(&str, u64)]) -> Listing {
        items
            .iter()
            .map(|(n, size)| ((*n).to_owned(), (*size, None)))
            .collect()
    }

    #[test]
    fn baseline_is_silent_and_a_change_needs_two_polls_alike() {
        let mut f = FolderState::new(PathBuf::from(r"C:\w"));
        assert!(f.poll_with(listing(&[("a.binds", 1)])).is_empty());
        assert!(f.poll_with(listing(&[("a.binds", 1)])).is_empty());
        // Half-written: seen once, then again different, then settled.
        assert!(f.poll_with(listing(&[("a.binds", 2)])).is_empty());
        assert!(f.poll_with(listing(&[("a.binds", 3)])).is_empty());
        assert_eq!(
            f.poll_with(listing(&[("a.binds", 3)])),
            [PathBuf::from(r"C:\w\a.binds")]
        );
        assert!(f.poll_with(listing(&[("a.binds", 3)])).is_empty());
    }

    #[test]
    fn added_and_removed_files_are_told() {
        let mut f = FolderState::new(PathBuf::from(r"C:\w"));
        f.poll_with(listing(&[("a", 1), ("b", 1)]));
        let now = listing(&[("b", 1), ("c", 1)]);
        assert!(f.poll_with(now.clone()).is_empty());
        assert_eq!(
            f.poll_with(now),
            [PathBuf::from(r"C:\w\a"), PathBuf::from(r"C:\w\c")]
        );
    }

    #[test]
    fn a_change_that_goes_back_is_not_told() {
        let mut f = FolderState::new(PathBuf::from(r"C:\w"));
        f.poll_with(listing(&[("a", 1)]));
        assert!(f.poll_with(listing(&[("a", 2)])).is_empty());
        assert!(f.poll_with(listing(&[("a", 1)])).is_empty());
        assert!(f.poll_with(listing(&[("a", 1)])).is_empty());
    }
}
