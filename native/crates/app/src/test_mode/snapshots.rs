// SPDX-License-Identifier: GPL-3.0-only

//! `test.snapshot` / `test.restore` (13 S59, test mode only): the test home's program state
//! kept under a name and put back, so tests share one program instead of one per module.
//!
//! The files are the test home's own (everything in it but [`KEPT_OUT`]), copied to
//! `<home>/.test-snapshots/<name>/`. What an owner holds in memory goes through its hook
//! ([`SnapshotOwner`]): each owner of program state declares one, named in [`OWNERS`]
//! (design for change: a hook for an owner not listed there is refused, and the restore
//! answer names every declared owner that has no hook yet, so the call never claims more
//! than it put back).
//!
//! Order. Snapshot: every hook's `take` (settings flushed first), then the files. Restore:
//! every hook's `before_restore` (windows closed, the Run stopped), the files, then every
//! hook's `put_back` in [`OWNERS`] order.

use std::any::Any;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use gremlin_core::sync::lock;

/// The owners of program state that keep a snapshot hook, in the order they are put back.
/// A hook for an owner not listed here is refused (the guard: a new owner declares itself).
///
/// - `settings`: `configuration.json` flushed before the copy, the held values put back.
/// - `run`: stopped before a restore; the engine's own open profile opened again.
/// - `devices`: the fake sticks plugged (test.plug / test.unplug), the same set again.
/// - `outputs`: fake outputs at rest and forgotten after a restore (test.reset).
/// - `windows`: the tool windows closed before a restore (program side, `shell::snapshot_hooks`).
/// - `profile`: the open profile's file opened again through the main window (program side,
///   `shell::snapshot_hooks`; unsaved edits are not kept).
/// - `history`, `library`, `plugins`: declared, no hook yet (S82 promises their files, which
///   the copy restores; what they hold in memory may be stale, CTL-B1-SNAPSHOT-SCOPE); a
///   restore names them in `not_put_back`.
pub(crate) const OWNERS: [&str; 9] = [
    "settings", "run", "devices", "outputs", "windows", "profile", "history", "library", "plugins",
];

/// The folder in the test home that holds the snapshots.
const STORE: &str = ".test-snapshots";

/// Top-level names in the test home that are never copied or replaced: the snapshots
/// themselves and the logs (open files the program is writing).
pub(crate) const KEPT_OUT: [&str; 2] = [STORE, "logs"];

/// A snapshot name: 1-40 of `a-z`, `0-9`, `_`, `-` (never a path).
pub(crate) fn valid_name(name: &str) -> bool {
    (1..=40).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

/// What one owner keeps in memory for a snapshot.
pub(crate) type Taken = Box<dyn Any + Send + Sync>;

/// One owner's snapshot hook.
pub(crate) trait SnapshotOwner: Send + Sync {
    /// Its name in [`OWNERS`].
    fn owner(&self) -> &'static str;
    /// Writes what it holds to the test home (a flush) and gives what it must put back
    /// itself.
    fn take(&self) -> Result<Taken, String>;
    /// Before the files are replaced: closes or stops what holds them; what it closed.
    fn before_restore(&self) -> Result<Vec<String>, String> {
        Ok(Vec::new())
    }
    /// After the files are back: puts back what `take` gave, reads its files again.
    fn put_back(&self, taken: &Taken) -> Result<(), String>;
}

/// The test home's snapshots and the owners' hooks.
pub(crate) struct Snapshots {
    home: PathBuf,
    hooks: Mutex<Vec<Arc<dyn SnapshotOwner>>>,
    /// Per snapshot name, per owner, what its `take` gave.
    kept: Mutex<BTreeMap<String, BTreeMap<&'static str, Taken>>>,
}

impl Snapshots {
    pub(crate) fn new(home: PathBuf) -> Self {
        Self {
            home,
            hooks: Mutex::default(),
            kept: Mutex::default(),
        }
    }

    /// Adds `hook`; refused for an owner not in [`OWNERS`] or one that already has a hook.
    pub(crate) fn add_hook(&self, hook: Arc<dyn SnapshotOwner>) -> Result<(), String> {
        let owner = hook.owner();
        if !OWNERS.contains(&owner) {
            return Err(format!(
                "'{owner}' is not a snapshot owner; add it to test_mode::snapshots::OWNERS."
            ));
        }
        let mut hooks = lock(&self.hooks);
        if hooks.iter().any(|h| h.owner() == owner) {
            return Err(format!("'{owner}' already has a snapshot hook."));
        }
        hooks.push(hook);
        hooks.sort_by_key(|h| OWNERS.iter().position(|o| *o == h.owner()));
        Ok(())
    }

    /// The owners that have a hook, in [`OWNERS`] order.
    pub(crate) fn hooked(&self) -> Vec<&'static str> {
        lock(&self.hooks).iter().map(|h| h.owner()).collect()
    }

    /// The declared owners with no hook yet: what a restore doesn't put back in memory.
    pub(crate) fn unhooked(&self) -> Vec<&'static str> {
        let hooked = self.hooked();
        OWNERS
            .iter()
            .copied()
            .filter(|o| !hooked.contains(o))
            .collect()
    }

    fn hooks(&self) -> Vec<Arc<dyn SnapshotOwner>> {
        lock(&self.hooks).clone()
    }

    fn store(&self, name: &str) -> PathBuf {
        self.home.join(STORE).join(name)
    }

    /// Takes snapshot `name` (replacing one of that name): the hooks first, then the files.
    /// Answers how many files and bytes were kept.
    pub(crate) fn snapshot(&self, name: &str) -> Result<(u64, u64), String> {
        if !valid_name(name) {
            return Err(BAD_NAME.to_owned());
        }
        let mut taken = BTreeMap::new();
        for hook in self.hooks() {
            let blob = hook
                .take()
                .map_err(|e| format!("'{}' couldn't keep its state: {e}", hook.owner()))?;
            taken.insert(hook.owner(), blob);
        }
        let store = self.store(name);
        remove_entry(&store).map_err(|e| file_error(&store, &e))?;
        fs::create_dir_all(&store).map_err(|e| file_error(&store, &e))?;
        let mut count = Count::default();
        for entry in home_entries(&self.home)? {
            copy_entry(&self.home.join(&entry), &store.join(&entry), &mut count)?;
        }
        lock(&self.kept).insert(name.to_owned(), taken);
        Ok((count.files, count.bytes))
    }

    /// Restores snapshot `name`: every hook's `before_restore`, the home's files replaced by
    /// the snapshot's, then every hook's `put_back`.
    pub(crate) fn restore(&self, name: &str) -> Result<Restored, String> {
        if !valid_name(name) {
            return Err(BAD_NAME.to_owned());
        }
        if !lock(&self.kept).contains_key(name) {
            return Err(format!("No snapshot called '{name}'."));
        }
        let store = self.store(name);
        if !store.is_dir() {
            return Err(format!("The snapshot '{name}' has no files any more."));
        }
        let hooks = self.hooks();
        let mut closed = Vec::new();
        for hook in &hooks {
            closed.extend(
                hook.before_restore()
                    .map_err(|e| format!("'{}' couldn't get ready: {e}", hook.owner()))?,
            );
        }
        for entry in home_entries(&self.home)? {
            let path = self.home.join(&entry);
            remove_entry(&path).map_err(|e| file_error(&path, &e))?;
        }
        let mut count = Count::default();
        for entry in dir_names(&store)? {
            copy_entry(&store.join(&entry), &self.home.join(&entry), &mut count)?;
        }
        let kept = lock(&self.kept);
        let mut put_back = Vec::new();
        if let Some(taken) = kept.get(name) {
            for hook in &hooks {
                if let Some(blob) = taken.get(hook.owner()) {
                    hook.put_back(blob).map_err(|e| {
                        format!("'{}' couldn't put its state back: {e}", hook.owner())
                    })?;
                    put_back.push(hook.owner());
                }
            }
        }
        Ok(Restored {
            files: count.files,
            closed,
            put_back,
            unhooked: self.unhooked(),
        })
    }
}

/// What a restore did.
#[derive(Debug)]
pub(crate) struct Restored {
    pub files: u64,
    /// What the hooks closed first (window titles).
    pub closed: Vec<String>,
    /// The owners that put their state back.
    pub put_back: Vec<&'static str>,
    /// Declared owners with no hook: their in-memory state was not put back.
    pub unhooked: Vec<&'static str>,
}

const BAD_NAME: &str = "A snapshot name is 1-40 of a-z, 0-9, _ and -.";

#[derive(Default)]
struct Count {
    files: u64,
    bytes: u64,
}

fn file_error(path: &Path, error: &std::io::Error) -> String {
    format!("'{}': {error}", path.display())
}

/// The names in `dir`, sorted.
fn dir_names(dir: &Path) -> Result<Vec<String>, String> {
    let mut names = Vec::new();
    for entry in fs::read_dir(dir).map_err(|e| file_error(dir, &e))? {
        let entry = entry.map_err(|e| file_error(dir, &e))?;
        names.push(entry.file_name().to_string_lossy().into_owned());
    }
    names.sort();
    Ok(names)
}

/// The test home's top-level names that a snapshot holds (all but [`KEPT_OUT`]).
fn home_entries(home: &Path) -> Result<Vec<String>, String> {
    if !home.is_dir() {
        return Ok(Vec::new());
    }
    Ok(dir_names(home)?
        .into_iter()
        .filter(|n| !KEPT_OUT.iter().any(|k| k.eq_ignore_ascii_case(n)))
        .collect())
}

fn remove_entry(path: &Path) -> std::io::Result<()> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
        Ok(meta) if meta.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
    }
}

/// Copies a file or a folder (with everything in it); links are not followed.
fn copy_entry(from: &Path, to: &Path, count: &mut Count) -> Result<(), String> {
    let meta = fs::symlink_metadata(from).map_err(|e| file_error(from, &e))?;
    if meta.is_dir() {
        fs::create_dir_all(to).map_err(|e| file_error(to, &e))?;
        for name in dir_names(from)? {
            copy_entry(&from.join(&name), &to.join(&name), count)?;
        }
    } else if meta.is_file() {
        count.bytes += fs::copy(from, to).map_err(|e| file_error(from, &e))?;
        count.files += 1;
    }
    Ok(())
}

/// The file the test harnesses create in the temporary USERPROFILE root (the folder that holds
/// `Gremlin Platforms`). Snapshots work only where it exists (audit M1, Q4).
pub(crate) const TEST_HOME_MARKER: &str = "gremlin-test-home.marker";

/// True when `home` (the `Gremlin Platforms` folder) sits in a USERPROFILE that a test
/// harness marked as its own temporary home. Anything else, the account's own profile
/// included, is never touched by a snapshot or a restore.
pub(crate) fn is_marked_test_home(home: &Path) -> bool {
    home.parent()
        .is_some_and(|root| root.join(TEST_HOME_MARKER).is_file())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn temp_home(tag: &str) -> PathBuf {
        let home =
            std::env::temp_dir().join(format!("gremlin-snapshots-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        fs::create_dir_all(home.join("logs")).unwrap();
        home
    }

    /// An owner that keeps a number in memory and records its calls.
    struct Counter {
        name: &'static str,
        value: Arc<AtomicUsize>,
        order: Arc<Mutex<Vec<String>>>,
    }

    impl SnapshotOwner for Counter {
        fn owner(&self) -> &'static str {
            self.name
        }
        fn take(&self) -> Result<Taken, String> {
            lock(&self.order).push(format!("take {}", self.name));
            Ok(Box::new(self.value.load(Ordering::SeqCst)))
        }
        fn before_restore(&self) -> Result<Vec<String>, String> {
            lock(&self.order).push(format!("before {}", self.name));
            Ok(vec![format!("{} window", self.name)])
        }
        fn put_back(&self, taken: &Taken) -> Result<(), String> {
            lock(&self.order).push(format!("put_back {}", self.name));
            let value = taken.downcast_ref::<usize>().ok_or("wrong blob")?;
            self.value.store(*value, Ordering::SeqCst);
            Ok(())
        }
    }

    fn counter(
        name: &'static str,
        order: &Arc<Mutex<Vec<String>>>,
    ) -> (Arc<Counter>, Arc<AtomicUsize>) {
        let value = Arc::new(AtomicUsize::new(1));
        let hook = Arc::new(Counter {
            name,
            value: Arc::clone(&value),
            order: Arc::clone(order),
        });
        (hook, value)
    }

    /// The round trip: files changed, added and removed after a snapshot come back as they
    /// were; the logs and the store are left alone; each owner's memory is put back, hooks
    /// before the files on restore. Fails on the old code: no snapshot owner existed.
    #[test]
    fn a_restore_puts_the_test_homes_files_and_owners_back() {
        let home = temp_home("round");
        fs::create_dir_all(home.join("profiles")).unwrap();
        fs::write(home.join("configuration.json"), "{\"a\": 1}").unwrap();
        fs::write(home.join("profiles").join("one.xml"), "<one/>").unwrap();
        fs::write(home.join("logs").join("system.log"), "line 1\n").unwrap();
        let snaps = Snapshots::new(home.clone());
        let order = Arc::new(Mutex::new(Vec::new()));
        let (settings, settings_value) = counter("settings", &order);
        let (devices, devices_value) = counter("devices", &order);
        // Added out of order: put back in OWNERS order.
        snaps.add_hook(devices).unwrap();
        snaps.add_hook(settings).unwrap();
        let (files, bytes) = snaps.snapshot("clean").unwrap();
        assert_eq!(files, 2);
        assert!(bytes > 0);
        assert_eq!(
            *lock(&order),
            vec!["take settings".to_owned(), "take devices".to_owned()]
        );
        // The test changes things.
        fs::write(home.join("configuration.json"), "{\"a\": 2}").unwrap();
        fs::remove_file(home.join("profiles").join("one.xml")).unwrap();
        fs::write(home.join("library.json"), "[]").unwrap();
        fs::write(home.join("logs").join("system.log"), "line 1\nline 2\n").unwrap();
        settings_value.store(7, Ordering::SeqCst);
        devices_value.store(9, Ordering::SeqCst);
        lock(&order).clear();

        let restored = snaps.restore("clean").unwrap();
        assert_eq!(restored.files, 2);
        assert_eq!(
            fs::read_to_string(home.join("configuration.json")).unwrap(),
            "{\"a\": 1}"
        );
        assert_eq!(
            fs::read_to_string(home.join("profiles").join("one.xml")).unwrap(),
            "<one/>"
        );
        assert!(!home.join("library.json").exists(), "a newer file goes");
        assert_eq!(
            fs::read_to_string(home.join("logs").join("system.log")).unwrap(),
            "line 1\nline 2\n",
            "the logs are never replaced"
        );
        assert_eq!(settings_value.load(Ordering::SeqCst), 1);
        assert_eq!(devices_value.load(Ordering::SeqCst), 1);
        assert_eq!(
            *lock(&order),
            vec![
                "before settings".to_owned(),
                "before devices".to_owned(),
                "put_back settings".to_owned(),
                "put_back devices".to_owned(),
            ]
        );
        assert_eq!(restored.closed, vec!["settings window", "devices window"]);
        assert_eq!(restored.put_back, vec!["settings", "devices"]);
        assert!(restored.unhooked.contains(&"history"));
        assert!(!restored.unhooked.contains(&"settings"));
        let _ = fs::remove_dir_all(&home);
    }

    /// The guard (design for change): a hook for an owner not declared in OWNERS is
    /// refused, a second hook for one owner too, and every declared owner without a hook
    /// is named.
    #[test]
    fn only_declared_owners_get_a_hook_and_unhooked_ones_are_named() {
        let home = temp_home("guard");
        let snaps = Snapshots::new(home.clone());
        let order = Arc::new(Mutex::new(Vec::new()));
        let (stray, _) = counter("undo stack", &order);
        let err = snaps.add_hook(stray).unwrap_err();
        assert!(err.contains("OWNERS"), "{err}");
        let (first, _) = counter("settings", &order);
        let (second, _) = counter("settings", &order);
        snaps.add_hook(first).unwrap();
        assert!(snaps.add_hook(second).is_err());
        assert_eq!(snaps.hooked(), vec!["settings"]);
        assert_eq!(snaps.unhooked().len(), OWNERS.len() - 1);
        let _ = fs::remove_dir_all(&home);
    }

    #[test]
    fn names_are_never_paths_and_unknown_snapshots_are_refused() {
        let home = temp_home("names");
        let snaps = Snapshots::new(home.clone());
        let long = "x".repeat(41);
        for bad in ["", "..", "a/b", "a\\b", "C:", "Upper", long.as_str()] {
            assert!(snaps.snapshot(bad).is_err(), "{bad:?}");
        }
        assert!(valid_name("before-test_2"));
        let err = snaps.restore("never").unwrap_err();
        assert_eq!(err, "No snapshot called 'never'.");
        let _ = fs::remove_dir_all(&home);
    }

    /// Audit M1/Q4: only a home whose USERPROFILE root holds the harness's marker file counts
    /// as a test home. Fails on the old code: it compared the folder's name to the account's
    /// own profile path as text, so any other real folder (another drive, another name)
    /// passed, and a marked temporary home had no way to say it was one.
    #[test]
    fn only_a_marked_home_is_a_test_home() {
        let root = temp_home("marker");
        let home = root.join("Gremlin Platforms");
        fs::create_dir_all(&home).unwrap();
        assert!(!is_marked_test_home(&home), "no marker: refused");
        fs::write(root.join(TEST_HOME_MARKER), b"").unwrap();
        assert!(is_marked_test_home(&home));
        // A marker inside the folder itself (not the USERPROFILE root) does not count.
        let other = temp_home("marker-inner");
        let inner = other.join("Gremlin Platforms");
        fs::create_dir_all(&inner).unwrap();
        fs::write(inner.join(TEST_HOME_MARKER), b"").unwrap();
        assert!(!is_marked_test_home(&inner));
        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&other);
    }
}
