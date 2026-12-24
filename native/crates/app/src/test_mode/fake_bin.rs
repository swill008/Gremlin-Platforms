// SPDX-License-Identifier: GPL-3.0-only

//! Test mode's Recycle Bin (W-13; stage 1 contract section 10 item 9): no test ever reaches the
//! real one, whatever it presses. Test mode switches it on at its start, once the home passed the
//! marker check ([`switch_on`]); from then on the one Recycle Bin owner
//! (`crate::recycle_bin::recycle`: Log Files' Clear, a plugin's Remove, **Delete Old Files…**)
//! hands every path to it and never to the real Recycle Bin. It moves what it is given into
//! `<test home>\Recycle Bin`, so the program sees the file or folder gone as with the real one,
//! and records it for `test.recycle_bin`. It takes only what is inside the marked test home: a
//! path outside it is refused with a log line, and nothing moves.
//!
//! Like real mode (`gremlin_core::real_mode`) it is one process-wide switch, and one-way: it is
//! never switched off, and never switched over to another home.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use super::test_home::check_marked;

/// The fake Recycle Bin's folder, in the test home.
pub(crate) const FOLDER: &str = "Recycle Bin";

/// The control call that reads what the fake was given (test mode only).
pub(crate) const CALL: &str = "test.recycle_bin";

/// One path the fake was given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Sent {
    /// The path as the caller gave it.
    pub(crate) path: PathBuf,
    /// Where it is now, in the fake's folder.
    pub(crate) kept: PathBuf,
}

/// The fake Recycle Bin over one marked test home.
#[derive(Debug)]
pub(crate) struct FakeBin {
    /// The test home as given (what the answers show).
    home: PathBuf,
    /// The test home, resolved: what "inside" is checked against.
    resolved: PathBuf,
    sent: Mutex<Vec<Sent>>,
}

static BIN: OnceLock<FakeBin> = OnceLock::new();

/// Switches test mode's Recycle Bin on over `home` (the USERPROFILE test mode runs in), for good.
/// Refused for a home without the test-home marker. Switching it on again over the same home is
/// a no-op; over another home it is refused and the first stays.
pub(crate) fn switch_on(home: &Path) -> Result<(), String> {
    let wanted = FakeBin::over(home)?;
    let resolved = wanted.resolved.clone();
    let bin = BIN.get_or_init(|| wanted);
    if bin.resolved == resolved {
        Ok(())
    } else {
        Err(format!(
            "The test's Recycle Bin is already on in {}; it can't move to {}.",
            bin.home.display(),
            home.display()
        ))
    }
}

/// Test mode's Recycle Bin, once [`switch_on`] ran.
pub(crate) fn on() -> Option<&'static FakeBin> {
    BIN.get()
}

/// `test.recycle_bin`'s answer: `{on, folder, sent: [{path, kept}]}`, what test mode's Recycle Bin
/// was given, in order. Off (test mode without the program's start, the headless one): `on`
/// false, no folder, nothing sent.
pub(crate) fn answer() -> serde_json::Value {
    let text = |path: &Path| path.display().to_string();
    on().map_or_else(
        || serde_json::json!({"on": false, "folder": "", "sent": []}),
        |bin| {
            let sent: Vec<serde_json::Value> = bin
                .sent()
                .iter()
                .map(|s| serde_json::json!({"path": text(&s.path), "kept": text(&s.kept)}))
                .collect();
            serde_json::json!({"on": true, "folder": text(&bin.folder()), "sent": sent})
        },
    )
}

impl FakeBin {
    /// The fake over `home`: only a home that passes the test-home marker check (13 S137).
    pub(crate) fn over(home: &Path) -> Result<Self, String> {
        check_marked(home)?;
        let resolved = home
            .canonicalize()
            .map_err(|e| format!("The test home {} can't be read: {e}", home.display()))?;
        Ok(Self {
            home: home.to_path_buf(),
            resolved,
            sent: Mutex::new(Vec::new()),
        })
    }

    /// `<test home>\Recycle Bin`.
    pub(crate) fn folder(&self) -> PathBuf {
        self.home.join(FOLDER)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<Sent>> {
        self.sent.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// What it was given, in order.
    pub(crate) fn sent(&self) -> Vec<Sent> {
        self.lock().clone()
    }

    /// True for a path test mode's bin may take: inside the test home, and neither the home's
    /// marker nor the fake's own folder (or anything in it).
    fn takes(&self, path: &Path) -> bool {
        let Ok(resolved) = path.canonicalize() else {
            return false;
        };
        let folder = self.resolved.join(FOLDER);
        resolved.starts_with(&self.resolved)
            && resolved != self.resolved
            && resolved != self.resolved.join(super::snapshots::TEST_HOME_MARKER)
            && !resolved.starts_with(&folder)
    }

    /// Moves `path` (a file or a folder) into the fake's folder and records it. A path outside
    /// the test home is refused and stays where it is.
    pub(crate) fn recycle(&self, path: &Path) -> Result<(), String> {
        if !self.takes(path) {
            ::log::warn!(
                target: "system",
                "Test mode: the test's Recycle Bin refused {} (not inside the test home {})",
                path.display(),
                self.home.display()
            );
            return Err(format!(
                "The test's Recycle Bin takes only what is inside the test home {}; {} was kept.",
                self.home.display(),
                path.display()
            ));
        }
        let mut sent = self.lock();
        let folder = self.folder();
        fs::create_dir_all(&folder).map_err(|e| {
            format!(
                "The test's Recycle Bin {} can't be made: {e}",
                folder.display()
            )
        })?;
        let name = path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let kept = folder.join(format!("{} {name}", next_number(&folder, sent.len())));
        fs::rename(path, &kept).map_err(|e| {
            format!(
                "{} could not go to the test's Recycle Bin: {e}",
                path.display()
            )
        })?;
        ::log::info!(
            target: "system",
            "Test mode: to the test's Recycle Bin: {}",
            path.display()
        );
        sent.push(Sent {
            path: path.to_path_buf(),
            kept,
        });
        Ok(())
    }
}

/// The number of the next item in the fake's `folder`: one more than the highest `<n> <name>`
/// already there, so a later start over the same test home (its count begins again) never
/// replaces an earlier item, and never less than this start's own count.
fn next_number(folder: &Path, sent: usize) -> usize {
    let highest = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let name = entry.ok()?.file_name();
            let (number, _) = name.to_str()?.split_once(' ')?;
            number.parse::<usize>().ok()
        })
        .max()
        .unwrap_or(0);
    highest.max(sent) + 1
}

/// The fake over one marked home per test process, switched on: what the tests of the Recycle
/// Bin's callers share (the switch is one-way, so they all use the same home).
#[cfg(test)]
pub(crate) fn test_bin() -> &'static FakeBin {
    let home = std::env::temp_dir().join(format!("fake-recycle-bin-home-{}", std::process::id()));
    fs::create_dir_all(&home).unwrap();
    fs::write(home.join(super::snapshots::TEST_HOME_MARKER), b"").unwrap();
    switch_on(&home).unwrap();
    on().unwrap()
}

#[cfg(test)]
mod tests;
