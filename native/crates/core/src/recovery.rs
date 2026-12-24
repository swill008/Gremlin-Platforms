// SPDX-License-Identifier: GPL-3.0-only

//! Recovery copies of unsaved profile edits
//! (04 S94, Q14; no UI).
//!
//! While the open profile has unsaved changes, a copy of it is kept about every minute in
//! the data folder's `recovery` folder, one file per profile path (Untitled too). On the next
//! open of that profile, or at start after a crash, the program offers it (Restore / Discard /
//! Not now: the UI's part). Save, Discard and a clean close remove the copies this session
//! wrote; a copy put off with Not now stays until it is restored or discarded (or this
//! session's own edits to that profile replace it).
//!
//! The file is `<folder>/<key>.json` with `{path, savedAt, xml}` ([`RecoveryCopy`]), the key
//! from [`profile_recovery_key`]. File access goes through [`RecoveryFs`]; time through the
//! [`Clock`].

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::Value;
use time::macros::format_description;
use time::{OffsetDateTime, UtcOffset};

use crate::clock::Clock;
use crate::fingerprint::profile_recovery_key;
use crate::stores::RecoveryCopy;
use crate::sync::lock;
use crate::threads::TimerHandle;

/// How often the copy is kept (S94: "about every minute").
pub const INTERVAL: Duration = Duration::from_secs(60);

/// The file calls recovery copies need, over their folder.
pub trait RecoveryFs: Send + Sync {
    /// The file's bytes (the reader takes a BOM and bytes that aren't UTF-8, R1).
    fn read_bytes(&self, path: &Path) -> io::Result<Vec<u8>>;
    /// Writes `text`, making the folder first; a half-written file never shows under `path`
    /// (write a `.tmp` file, then replace).
    fn write_atomic(&self, path: &Path, text: &str) -> io::Result<()>;
    /// Removes the file; one that isn't there is no error.
    fn remove(&self, path: &Path) -> io::Result<()>;
    fn is_file(&self, path: &Path) -> bool;
    /// Renames the file `from` to `to` in the same folder; never over a file already at `to`
    /// (an error then), so a copy kept aside is never written over (R2).
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()>;
}

/// The real files.
#[derive(Clone, Copy, Debug, Default)]
pub struct StdFs;

impl RecoveryFs for StdFs {
    fn read_bytes(&self, path: &Path) -> io::Result<Vec<u8>> {
        std::fs::read(path)
    }

    /// Through the one shared save (01 S242), on the program clock.
    fn write_atomic(&self, path: &Path, text: &str) -> io::Result<()> {
        crate::module_file_io::write_bytes(path, text.as_bytes(), crate::clock::program().as_ref())
            .map_err(|e| e.error)
    }

    fn remove(&self, path: &Path) -> io::Result<()> {
        match std::fs::remove_file(path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        }
    }

    fn is_file(&self, path: &Path) -> bool {
        path.is_file()
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        if to.exists() {
            return Err(io::Error::from(io::ErrorKind::AlreadyExists));
        }
        std::fs::rename(from, to)
    }
}

/// What the offer shows (its fields).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    /// The profile's path; empty for Untitled.
    pub path: String,
    /// Its file name, "Untitled" with no path.
    pub name: String,
    /// When the copy was kept (local time, "YYYY-MM-DDTHH:MM:SS"); may be empty.
    pub saved_at: String,
    /// What the offer says about the copy before it is restored: the shared sentence
    /// ([`crate::error::CHARACTERS_REPLACED_SENTENCE`]) when a byte that isn't UTF-8 was
    /// replaced to read it (R1); None when it read cleanly.
    pub warning: Option<String>,
}

/// A copy read back for Restore. The caller builds the profile from `xml` (as opened from
/// `path`) and marks it unsaved against `saved_base` (after the XML is read).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Restored {
    pub xml: String,
    /// The profile's path; None for Untitled.
    pub path: Option<String>,
    /// The saved text to compare with: the current profile's when it is the same profile
    /// (same key), else None (unsaved whatever it holds). The snapshot of the saved file.
    pub saved_base: Option<String>,
}

/// Keeps, offers and removes profile recovery copies.
pub struct ProfileRecovery {
    folder: PathBuf,
    fs: Box<dyn RecoveryFs>,
    clock: Arc<dyn Clock>,
    /// Working directory a relative profile path is made absolute against.
    cwd: String,
    offset: UtcOffset,
    /// Copies this session wrote: file -> the XML in it.
    written: HashMap<PathBuf, String>,
    /// (profile, edit count) at the last tick that left nothing to do.
    seen: Option<(u64, u64)>,
    /// What the start's recovery dialog says of the copies kept aside and not yet handed over
    /// ([`Self::take_set_aside`], R2).
    set_aside: Mutex<Vec<String>>,
    /// Copies [`Self::offer_for`] gave out: a keep may replace these (R1).
    offered: Mutex<std::collections::HashSet<PathBuf>>,
}

impl ProfileRecovery {
    /// Copies in `folder` (the data folder's `recovery`), times in the local zone.
    pub fn new(
        folder: PathBuf,
        fs: Box<dyn RecoveryFs>,
        clock: Arc<dyn Clock>,
        cwd: &str,
    ) -> ProfileRecovery {
        ProfileRecovery {
            folder,
            fs,
            clock,
            cwd: cwd.to_string(),
            offset: UtcOffset::current_local_offset().unwrap_or(UtcOffset::UTC),
            written: HashMap::new(),
            seen: None,
            set_aside: Mutex::new(Vec::new()),
            offered: Mutex::new(std::collections::HashSet::new()),
        }
    }

    /// Tests: the zone `savedAt` is written in.
    pub fn with_offset(mut self, offset: UtcOffset) -> ProfileRecovery {
        self.offset = offset;
        self
    }

    /// [`with_offset`](Self::with_offset) in seconds east of UTC (out of range: UTC).
    pub fn with_offset_seconds(self, seconds: i32) -> ProfileRecovery {
        self.with_offset(UtcOffset::from_whole_seconds(seconds).unwrap_or(UtcOffset::UTC))
    }

    /// The copy's file for a profile path (None or empty: Untitled).
    pub fn file_for(&self, path: Option<&str>) -> PathBuf {
        let key = profile_recovery_key(path.unwrap_or(""), &self.cwd);
        self.folder.join(format!("{key}.json"))
    }

    fn key_of(&self, path: Option<&str>) -> String {
        profile_recovery_key(path.unwrap_or(""), &self.cwd)
    }

    // --- keeping ---------------------------------------------------------------

    /// Keeps a copy when the profile has unsaved changes; with none left (everything
    /// undone), removes the copy this session wrote. `profile_id` and `edit_count` say
    /// whether anything changed since the last tick that had nothing to do; `build_xml` is
    /// only called then (the text the unsaved check already builds); `saved_snapshot` is the
    /// profile's text as last saved or opened (None: never matches, so Untitled edits count).
    pub fn tick(
        &mut self,
        profile_id: u64,
        edit_count: u64,
        fpath: Option<&str>,
        build_xml: impl Fn() -> String,
        saved_snapshot: Option<&str>,
    ) {
        self.tick_copy(
            profile_id,
            edit_count,
            fpath,
            &build_xml,
            &build_xml,
            saved_snapshot,
        );
    }

    /// [`tick`](Self::tick) with the copy's own text: `build_xml` is the text the unsaved
    /// check compares, `build_copy` the one written, with the unfinished actions kept so it
    /// reads back whole (unfinished actions kept, J1D2-RECOVERY-UNFINISHED).
    pub fn tick_copy(
        &mut self,
        profile_id: u64,
        edit_count: u64,
        fpath: Option<&str>,
        build_xml: &dyn Fn() -> String,
        build_copy: &dyn Fn() -> String,
        saved_snapshot: Option<&str>,
    ) {
        let seen = (profile_id, edit_count);
        if self.seen == Some(seen) {
            return;
        }
        let target = self.file_for(fpath);
        let text = build_xml();
        // A move of boxes alone writes no copy (04 S104): places are left out of the compare.
        if saved_snapshot.is_some_and(|saved| same_but_places(saved, &text)) {
            if self.written.contains_key(&target) {
                self.remove(&target);
            }
            self.seen = Some(seen);
            return;
        }
        let text = build_copy();
        if self
            .written
            .get(&target)
            .is_some_and(|written| same_but_places(written, &text))
            && self.fs.is_file(&target)
        {
            self.seen = Some(seen);
            return;
        }
        if self.write(&target, fpath, text) {
            self.seen = Some(seen);
        }
    }

    fn saved_at_text(&self) -> String {
        let t = OffsetDateTime::from(self.clock.now()).to_offset(self.offset);
        t.format(format_description!(
            "[year]-[month]-[day]T[hour]:[minute]:[second]"
        ))
        .unwrap_or_default()
    }

    fn write(&mut self, target: &Path, path: Option<&str>, text: String) -> bool {
        // A copy this session didn't write is never written over: one that can't be read (R2), or
        // one never offered (R1), is kept aside first.
        let aside = if self.written.contains_key(target) || !self.fs.is_file(target) {
            None
        } else {
            match self.read_file(target) {
                CopyRead::Missing => None,
                CopyRead::Unreadable => Some(Aside::Unreadable),
                CopyRead::Copy(_) if lock(&self.offered).contains(target) => None,
                CopyRead::Copy(_) => Some(Aside::NotOffered),
            }
        };
        if aside.is_some_and(|why| !self.keep_aside(target, why)) {
            ::log::warn!(
                target: "system",
                "The profile's recovery copy could not be written to {}.",
                target.display()
            );
            return false;
        }
        let doc = RecoveryCopy {
            path: path.unwrap_or("").to_string(),
            saved_at: self.saved_at_text(),
            xml: text.clone(),
        };
        if self.fs.write_atomic(target, &doc.write()).is_err() {
            ::log::warn!(
                target: "system",
                "The profile's recovery copy could not be written to {}.",
                target.display()
            );
            return false;
        }
        self.written.insert(target.to_path_buf(), text);
        true
    }

    fn remove(&mut self, target: &Path) {
        self.written.remove(target);
        let _ = self.fs.remove(target);
    }

    // --- removing --------------------------------------------------------------

    /// After a Save (or Save As to `path`): this session's copies and `path`'s copy go; the
    /// edits are in the file now.
    pub fn saved(&mut self, path: Option<&str>) {
        self.forget_session();
        let target = self.file_for(path);
        self.remove(&target);
    }

    /// Discard (the profile was replaced after Save / Discard) or a clean close: the copies
    /// this session wrote go. A copy put off with Not now stays.
    pub fn forget_session(&mut self) {
        let targets: Vec<PathBuf> = self.written.keys().cloned().collect();
        for target in targets {
            self.remove(&target);
        }
        self.seen = None;
    }

    /// The offer's Discard.
    pub fn discard(&mut self, path: Option<&str>) {
        let target = self.file_for(path);
        self.remove(&target);
    }

    // --- offering --------------------------------------------------------------

    /// The copy's `(savedAt, xml)` and whether a byte that isn't UTF-8 had to be replaced to
    /// read it; None when there is none or it is damaged (not JSON, not an object, no `xml`
    /// string). A BOM in front is read past (R1). A damaged one is kept aside (R2).
    fn read(&self, path: Option<&str>) -> Option<(String, String, bool)> {
        let file = self.file_for(path);
        match self.read_file(&file) {
            CopyRead::Copy(copy) => Some(copy),
            CopyRead::Missing => None,
            CopyRead::Unreadable => {
                self.keep_aside(&file, Aside::Unreadable);
                None
            }
        }
    }

    /// The copy in `file`, as [`Self::read`] reads it.
    fn read_file(&self, file: &Path) -> CopyRead {
        let data = match self.fs.read_bytes(file) {
            Ok(data) => data,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return CopyRead::Missing,
            Err(_) => return CopyRead::Unreadable,
        };
        let data = data.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&data);
        let text = String::from_utf8_lossy(data);
        let replaced = matches!(text, std::borrow::Cow::Owned(_));
        let Ok(Value::Object(doc)) = crate::pyjson::parse(&text) else {
            return CopyRead::Unreadable;
        };
        let Some(xml) = doc.get("xml").and_then(Value::as_str) else {
            return CopyRead::Unreadable;
        };
        let saved_at = doc
            .get("savedAt")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        CopyRead::Copy((saved_at, xml.to_string(), replaced))
    }

    /// R2 (the lead's words): an unreadable copy is kept aside, renamed "<name> (couldn't be
    /// read <date time>).json" in the same folder (the date time as the Library's setups write
    /// it, with no ':' a Windows name can't hold), named in a log line and, through
    /// [`Self::take_set_aside`], in the start's recovery dialog: "A recovery copy couldn't be read
    /// and was kept as <file>.". It is never written over: when that name is taken, nothing is
    /// renamed. False when it wasn't moved.
    fn keep_aside(&self, file: &Path, why: Aside) -> bool {
        let stem = file
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let t = OffsetDateTime::from(self.clock.now()).to_offset(self.offset);
        let stamp = t
            .format(format_description!(
                "[year]-[month]-[day] [hour][minute][second]"
            ))
            .unwrap_or_default();
        let aside = file.with_file_name(match why {
            Aside::Unreadable => format!("{stem} (couldn't be read {stamp}).json"),
            Aside::NotOffered => format!("{stem} (kept {stamp}).json"),
        });
        if self.fs.is_file(&aside) || self.fs.rename(file, &aside).is_err() {
            return false;
        }
        let said = match why {
            Aside::Unreadable => format!(
                "A recovery copy couldn't be read and was kept as {}.",
                aside.display()
            ),
            Aside::NotOffered => format!("A recovery copy was kept as {}.", aside.display()),
        };
        ::log::warn!(target: "system", "{said}");
        lock(&self.set_aside).push(said);
        true
    }

    /// What the start's recovery dialog says of the copies kept aside since the last call
    /// (R2: "A recovery copy couldn't be read and was kept as <file>."), each once.
    pub fn take_set_aside(&self) -> Vec<String> {
        std::mem::take(&mut *lock(&self.set_aside))
    }

    /// The copy kept for this profile path, or None. A copy this session wrote is no crash's
    /// copy.
    pub fn offer_for(&self, path: Option<&str>) -> Option<Offer> {
        if self.written.contains_key(&self.file_for(path)) {
            return None;
        }
        let (saved_at, _, replaced) = self.read(path)?;
        lock(&self.offered).insert(self.file_for(path));
        let where_ = path.unwrap_or("");
        let name = if where_.is_empty() {
            "Untitled".to_string()
        } else {
            where_.rsplit(['\\', '/']).next().unwrap_or("").to_string()
        };
        Some(Offer {
            path: where_.to_string(),
            name,
            saved_at,
            warning: replaced.then(|| crate::error::CHARACTERS_REPLACED_SENTENCE.to_owned()),
        })
    }

    /// The copy for `path` as a profile to open unsaved, or None when it can't be read.
    /// `current_path` and `current_snapshot` are the open profile's (the one as opened from
    /// its file). This session carries the copy on: Save or Discard removes it.
    pub fn restore(
        &mut self,
        path: Option<&str>,
        current_path: Option<&str>,
        current_snapshot: Option<&str>,
    ) -> Option<Restored> {
        self.restore_with(path, current_path, current_snapshot, |restored, _| {
            Some(restored.clone())
        })
    }

    /// Restores with the profile built by `build` (the copy's XML, written first
    /// to the scratch file `<key>.restoring.xml` next to the copy, which `build` gets and
    /// which is removed after): None when the copy can't be read, the scratch file can't
    /// be written or `build` gives None (each logged as "The recovery copy ...
    /// could not be read."; `build` logs its own). Only a built profile carries the copy on
    /// (this session wrote it: Save or Discard removes it).
    pub fn restore_with<T>(
        &mut self,
        path: Option<&str>,
        current_path: Option<&str>,
        current_snapshot: Option<&str>,
        build: impl FnOnce(&Restored, &Path) -> Option<T>,
    ) -> Option<T> {
        let (_, xml, _) = self.read(path)?;
        let target = self.file_for(path);
        let scratch = target.with_extension("restoring.xml");
        let same = self.key_of(current_path) == self.key_of(path);
        let saved_base = if same {
            current_snapshot
                .filter(|s| !s.is_empty())
                .map(str::to_string)
        } else {
            None
        };
        let restored = Restored {
            xml: xml.clone(),
            path: path.filter(|p| !p.is_empty()).map(str::to_string),
            saved_base,
        };
        let built = match self.fs.write_atomic(&scratch, &xml) {
            Ok(()) => build(&restored, &scratch),
            Err(_) => {
                ::log::error!(
                    target: "system",
                    "The recovery copy {} could not be read.",
                    target.display()
                );
                None
            }
        };
        let _ = self.fs.remove(&scratch);
        let built = built?;
        self.written.insert(target, xml);
        self.seen = None;
        Some(built)
    }
}

/// Why a copy is kept aside ([`ProfileRecovery::keep_aside`]).
#[derive(Clone, Copy)]
enum Aside {
    /// It can't be read (R2).
    Unreadable,
    /// A good copy no offer gave out, in the way of a keep (R1, question 2 (a)).
    NotOffered,
}

/// What a copy's file holds, as [`ProfileRecovery::read`] reads it.
enum CopyRead {
    /// No file.
    Missing,
    /// A file that holds no copy that can be read (R2).
    Unreadable,
    /// `(savedAt, xml, a byte was replaced)`.
    Copy((String, String, bool)),
}

/// The two texts are the same, or differ only in boxes' places (04 S104, 16 S97).
fn same_but_places(a: &str, b: &str) -> bool {
    a == b || crate::flow::strip_places_text(a) == crate::flow::strip_places_text(b)
}

/// The repeating timer behind the copy: calls `tick`
/// every [`INTERVAL`] on the clock until stopped.
pub struct RecoveryTimer {
    stopped: Arc<AtomicBool>,
    current: Arc<Mutex<Option<TimerHandle>>>,
}

impl RecoveryTimer {
    /// Starts the timer. `tick` does the keeping (it locks the keeper and calls
    /// [`ProfileRecovery::tick`] with the open profile).
    pub fn start(
        clock: Arc<dyn Clock>,
        interval: Duration,
        tick: Arc<dyn Fn() + Send + Sync>,
    ) -> RecoveryTimer {
        let timer = RecoveryTimer {
            stopped: Arc::new(AtomicBool::new(false)),
            current: Arc::new(Mutex::new(None)),
        };
        arm(
            clock,
            interval,
            tick,
            Arc::clone(&timer.stopped),
            Arc::clone(&timer.current),
        );
        timer
    }

    /// Stops the timer; no tick starts after this returns.
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        let current = lock(&self.current).take();
        if let Some(handle) = current {
            handle.cancel();
        }
    }

    pub fn is_running(&self) -> bool {
        !self.stopped.load(Ordering::SeqCst)
    }
}

impl Drop for RecoveryTimer {
    fn drop(&mut self) {
        self.stop();
    }
}

fn arm(
    clock: Arc<dyn Clock>,
    interval: Duration,
    tick: Arc<dyn Fn() + Send + Sync>,
    stopped: Arc<AtomicBool>,
    current: Arc<Mutex<Option<TimerHandle>>>,
) {
    let (c, t, s, cur) = (
        Arc::clone(&clock),
        Arc::clone(&tick),
        Arc::clone(&stopped),
        Arc::clone(&current),
    );
    let handle = clock.call_after(
        "Profile recovery copy",
        interval,
        Box::new(move || {
            if s.load(Ordering::SeqCst) {
                return;
            }
            t();
            if !s.load(Ordering::SeqCst) {
                arm(c, interval, t, s, cur);
            }
        }),
    );
    let mut slot = lock(&current);
    if stopped.load(Ordering::SeqCst) {
        handle.cancel();
    } else {
        *slot = Some(handle);
    }
}

#[cfg(test)]
mod tests {
    //! Mirror the old recovery tests (the module-level tests, not the
    //! off-screen program ones) and the golden recovery file.
    use super::*;
    use crate::clock::VirtualClock;
    use std::time::SystemTime;

    #[derive(Clone, Default)]
    struct MemFs {
        files: Arc<Mutex<HashMap<PathBuf, Vec<u8>>>>,
        fail_writes: Arc<AtomicBool>,
    }

    impl MemFs {
        /// The file as text (the tests' files are UTF-8).
        fn read(&self, path: &Path) -> io::Result<String> {
            self.read_bytes(path)
                .map(|data| String::from_utf8_lossy(&data).into_owned())
        }
    }

    impl RecoveryFs for MemFs {
        fn read_bytes(&self, path: &Path) -> io::Result<Vec<u8>> {
            lock(&self.files)
                .get(path)
                .cloned()
                .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
        }
        fn write_atomic(&self, path: &Path, text: &str) -> io::Result<()> {
            if self.fail_writes.load(Ordering::SeqCst) {
                return Err(io::Error::from(io::ErrorKind::PermissionDenied));
            }
            lock(&self.files).insert(path.to_path_buf(), text.as_bytes().to_vec());
            Ok(())
        }
        fn remove(&self, path: &Path) -> io::Result<()> {
            lock(&self.files).remove(path);
            Ok(())
        }
        fn is_file(&self, path: &Path) -> bool {
            lock(&self.files).contains_key(path)
        }
        fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
            let mut files = lock(&self.files);
            if files.contains_key(to) {
                return Err(io::Error::from(io::ErrorKind::AlreadyExists));
            }
            let data = files
                .remove(from)
                .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
            files.insert(to.to_path_buf(), data);
            Ok(())
        }
    }

    const CWD: &str = "C:\\Windows";
    const A: &str = "C:/Profiles/a.xml";

    fn keeper_on(fs: &MemFs, clock: &VirtualClock) -> ProfileRecovery {
        ProfileRecovery::new(
            PathBuf::from("C:/data/recovery"),
            Box::new(fs.clone()),
            Arc::new(clock.clone()),
            CWD,
        )
        .with_offset(UtcOffset::UTC)
    }

    /// 2026-12-11 10:30:00 UTC.
    fn clock() -> VirtualClock {
        VirtualClock::new(
            SystemTime::UNIX_EPOCH + Duration::from_secs(1_796_985_000),
            Duration::ZERO,
        )
    }

    fn setup() -> (MemFs, VirtualClock, ProfileRecovery) {
        let fs = MemFs::default();
        let clock = clock();
        let keeper = keeper_on(&fs, &clock);
        (fs, clock, keeper)
    }

    const SAVED: &str = "<profile>saved</profile>";
    const EDITED: &str = "<profile>Combat</profile>";

    // test_kept_about_every_minute
    #[test]
    fn kept_about_every_minute() {
        assert!((30..=90).contains(&INTERVAL.as_secs()));
    }

    // golden: the recovery name recipe
    #[test]
    fn name_recipe_matches_golden() {
        let (_, _, keeper) = setup();
        let file = keeper.file_for(Some("C:/Users/Test/Profiles/My Profile.xml"));
        assert_eq!(
            file.file_name().unwrap().to_str().unwrap(),
            "profile-my_profile-b7082928bd7ebe14.json"
        );
        assert_eq!(file.parent().unwrap(), Path::new("C:/data/recovery"));
    }

    // test_one_file_per_profile_path_and_untitled
    #[test]
    fn one_file_per_profile_path_and_untitled() {
        let (_, _, keeper) = setup();
        let a = keeper.file_for(Some("C:/Profiles/a.xml"));
        let b = keeper.file_for(Some("C:/Profiles/b.xml"));
        assert_ne!(a, b);
        assert_eq!(a.parent(), b.parent());
        assert_eq!(keeper.file_for(Some("C:\\PROFILES\\A.XML")), a);
        assert_eq!(
            keeper.file_for(None).file_name().unwrap(),
            "profile-untitled.json"
        );
        assert_eq!(keeper.file_for(Some("")), keeper.file_for(None));
    }

    // test_nothing_unsaved_keeps_no_copy
    #[test]
    fn nothing_unsaved_keeps_no_copy() {
        let (fs, _, mut keeper) = setup();
        keeper.tick(1, 0, Some(A), || SAVED.into(), Some(SAVED));
        assert!(!fs.is_file(&keeper.file_for(Some(A))));
        keeper.tick(2, 0, None, || SAVED.into(), Some(SAVED));
        assert!(!fs.is_file(&keeper.file_for(None)));
    }

    // test_unsaved_edits_are_kept_and_undoing_them_removes_the_copy
    #[test]
    fn unsaved_edits_are_kept_and_undoing_them_removes_the_copy() {
        let (fs, _, mut keeper) = setup();
        keeper.tick(1, 1, Some(A), || EDITED.into(), Some(SAVED));
        let copy = keeper.file_for(Some(A));
        let doc = RecoveryCopy::read(&fs.read(&copy).unwrap()).unwrap();
        assert_eq!(doc.xml, EDITED);
        assert_eq!(doc.path, A);
        assert_eq!(doc.saved_at, "2026-12-11T10:30:00");
        // Its own copy is no crash's: not offered in this session.
        assert!(keeper.offer_for(Some(A)).is_none());
        keeper.tick(1, 2, Some(A), || SAVED.into(), Some(SAVED));
        assert!(!fs.is_file(&copy));
    }

    // Debounce: nothing changed since the last tick means no work.
    #[test]
    fn unchanged_profile_is_not_rebuilt_or_rewritten() {
        let (fs, _, mut keeper) = setup();
        keeper.tick(1, 1, Some(A), || EDITED.into(), Some(SAVED));
        let copy = keeper.file_for(Some(A));
        lock(&fs.files).insert(copy.clone(), "marker".into());
        keeper.tick(
            1,
            1,
            Some(A),
            || panic!("xml built for an unchanged profile"),
            Some(SAVED),
        );
        assert_eq!(fs.read(&copy).unwrap(), "marker");
        // A new edit count writes again.
        keeper.tick(
            1,
            2,
            Some(A),
            || "<profile>More</profile>".into(),
            Some(SAVED),
        );
        assert!(fs.read(&copy).unwrap().contains("More"));
    }

    // Same text again after an edit count change: not written twice.
    #[test]
    fn same_text_with_the_copy_in_place_is_not_rewritten() {
        let (fs, _, mut keeper) = setup();
        keeper.tick(1, 1, Some(A), || EDITED.into(), Some(SAVED));
        let copy = keeper.file_for(Some(A));
        lock(&fs.files).insert(copy.clone(), "marker".into());
        keeper.tick(1, 2, Some(A), || EDITED.into(), Some(SAVED));
        assert_eq!(fs.read(&copy).unwrap(), "marker");
        // But the copy gone from disk is written again.
        lock(&fs.files).remove(&copy);
        keeper.tick(1, 3, Some(A), || EDITED.into(), Some(SAVED));
        assert!(fs.is_file(&copy));
    }

    // A write that fails is tried again at the next tick.
    #[test]
    fn a_failed_write_is_retried() {
        let (fs, _, mut keeper) = setup();
        fs.fail_writes.store(true, Ordering::SeqCst);
        keeper.tick(1, 1, Some(A), || EDITED.into(), Some(SAVED));
        assert!(!fs.is_file(&keeper.file_for(Some(A))));
        fs.fail_writes.store(false, Ordering::SeqCst);
        keeper.tick(1, 1, Some(A), || EDITED.into(), Some(SAVED));
        assert!(fs.is_file(&keeper.file_for(Some(A))));
    }

    // Untitled has no saved text: edits count (test_one_file_per_profile_path_and_untitled).
    #[test]
    fn untitled_edits_are_kept() {
        let (fs, _, mut keeper) = setup();
        keeper.tick(1, 1, None, || "<profile>Draft</profile>".into(), None);
        assert!(fs.read(&keeper.file_for(None)).unwrap().contains("Draft"));
    }

    // test_save_and_a_clean_close_remove_the_copy
    #[test]
    fn save_and_a_clean_close_remove_the_copy() {
        let (fs, _, mut keeper) = setup();
        keeper.tick(1, 1, Some(A), || EDITED.into(), Some(SAVED));
        keeper.saved(Some(A));
        assert!(!fs.is_file(&keeper.file_for(Some(A))));
        keeper.tick(
            1,
            2,
            Some(A),
            || "<profile>Other</profile>".into(),
            Some(EDITED),
        );
        assert!(fs.is_file(&keeper.file_for(Some(A))));
        keeper.forget_session();
        assert!(!fs.is_file(&keeper.file_for(Some(A))));
    }

    // Save As elsewhere: this session's copy and the target's old copy both go.
    #[test]
    fn saved_removes_this_sessions_copies_and_the_targets() {
        let (fs, clock, mut keeper) = setup();
        let mut other = keeper_on(&fs, &clock);
        other.tick(
            9,
            1,
            Some("C:/Profiles/b.xml"),
            || EDITED.into(),
            Some(SAVED),
        );
        keeper.tick(1, 1, Some(A), || EDITED.into(), Some(SAVED));
        keeper.saved(Some("C:/Profiles/b.xml"));
        assert!(!fs.is_file(&keeper.file_for(Some(A))));
        assert!(!fs.is_file(&keeper.file_for(Some("C:/Profiles/b.xml"))));
    }

    fn crash_copy(fs: &MemFs, clock: &VirtualClock, path: Option<&str>, xml: &str) {
        keeper_on(fs, clock).tick(7, 1, path, || xml.into(), Some(SAVED));
    }

    // test_a_crash_copy_is_offered_and_restore_makes_it_unsaved
    #[test]
    fn a_crash_copy_is_offered_and_restore_makes_it_unsaved() {
        let (fs, clock, mut keeper) = setup();
        crash_copy(&fs, &clock, Some(A), "<profile>Recovered</profile>");
        let offer = keeper.offer_for(Some(A)).unwrap();
        assert_eq!(offer.name, "a.xml");
        assert_eq!(offer.path, A);
        assert_eq!(offer.saved_at, "2026-12-11T10:30:00");
        let restored = keeper.restore(Some(A), Some(A), Some(SAVED)).unwrap();
        assert!(restored.xml.contains("Recovered"));
        assert_eq!(restored.path.as_deref(), Some(A));
        // Compared with the profile as opened from its file: unsaved.
        assert_eq!(restored.saved_base.as_deref(), Some(SAVED));
        // The session carries the copy on: no longer offered, Save removes it.
        assert!(keeper.offer_for(Some(A)).is_none());
        keeper.saved(Some(A));
        assert!(!fs.is_file(&keeper.file_for(Some(A))));
    }

    // 04 S104: a move of boxes alone writes no copy; with a real change kept, a move rewrites none.
    // Fails on the old code: the text differed by the place, so a copy was written.
    #[test]
    fn a_move_of_boxes_alone_writes_no_copy() {
        let (fs, _clock, mut keeper) = setup();
        let saved = "<profile><library><action id=\"a\"><place x=\"1\" y=\"1\"/></action></library></profile>";
        let moved = "<profile><library><action id=\"a\"><place x=\"9\" y=\"9\"/></action></library></profile>";
        let edited = "<profile><library><action id=\"a\" type=\"t\"><place x=\"9\" y=\"9\"/></action></library></profile>";
        let target = keeper.file_for(Some(A));
        keeper.tick(1, 1, Some(A), || moved.to_owned(), Some(saved));
        assert!(!fs.is_file(&target), "a move alone kept a copy");
        keeper.tick(1, 2, Some(A), || edited.to_owned(), Some(saved));
        assert!(fs.is_file(&target));
        let kept = fs.read(&target).unwrap();
        // Moved again: the copy is not written again.
        let moved_more = edited.replace("x=\"9\"", "x=\"50\"");
        keeper.tick(1, 3, Some(A), || moved_more.clone(), Some(saved));
        assert_eq!(fs.read(&target).unwrap(), kept);
    }

    // A restore into a different open profile has nothing to compare with.
    #[test]
    fn restore_into_another_profile_has_no_base() {
        let (fs, clock, mut keeper) = setup();
        crash_copy(&fs, &clock, Some(A), "<profile>Recovered</profile>");
        let restored = keeper
            .restore(Some(A), Some("C:/Profiles/b.xml"), Some(SAVED))
            .unwrap();
        assert_eq!(restored.saved_base, None);
    }

    // test_untitled_crash_copy_restores_as_untitled
    #[test]
    fn untitled_crash_copy_restores_as_untitled() {
        let (fs, clock, mut keeper) = setup();
        crash_copy(&fs, &clock, None, "<profile>Draft</profile>");
        let offer = keeper.offer_for(None).unwrap();
        assert_eq!(offer.name, "Untitled");
        assert_eq!(offer.path, "");
        let restored = keeper.restore(None, None, None).unwrap();
        assert_eq!(restored.path, None);
        assert!(restored.xml.contains("Draft"));
    }

    // test_not_now_keeps_the_copy_and_discard_deletes_it
    #[test]
    fn not_now_keeps_the_copy_and_discard_deletes_it() {
        let (fs, clock, mut keeper) = setup();
        crash_copy(&fs, &clock, Some(A), "<profile>Recovered</profile>");
        // Not now: nothing is done; a clean close leaves a copy it didn't write.
        keeper.forget_session();
        assert!(keeper.offer_for(Some(A)).is_some());
        keeper.discard(Some(A));
        assert!(keeper.offer_for(Some(A)).is_none());
        assert!(!fs.is_file(&keeper.file_for(Some(A))));
    }

    // Damaged copies are ignored: no offer, no restore (reading gives None).
    #[test]
    fn a_damaged_copy_is_ignored() {
        let (fs, _, mut keeper) = setup();
        let file = keeper.file_for(Some(A));
        for bad in [
            "",
            "{not json",
            "[1, 2]",
            "\"text\"",
            "{\"xml\": 5}",
            "{\"path\": \"x\"}",
        ] {
            lock(&fs.files).insert(file.clone(), bad.into());
            assert!(keeper.offer_for(Some(A)).is_none(), "{bad}");
            assert!(keeper.restore(Some(A), Some(A), None).is_none(), "{bad}");
        }
        // Nothing the session didn't write is carried on or removed by the failed restore.
        assert!(keeper.written.is_empty());
        // A copy without savedAt still offers, with an empty date.
        lock(&fs.files).insert(file, "{\"xml\": \"<profile/>\"}".into());
        assert_eq!(keeper.offer_for(Some(A)).unwrap().saved_at, "");
    }

    // The golden file reads back as an offer and restore.
    // A copy that can't be built (from_xml raised) isn't carried on, so
    // it is still offered; the scratch file goes either way.
    #[test]
    fn a_copy_that_cant_be_built_stays_offered_and_leaves_no_scratch_file() {
        let (fs, clock, mut keeper) = setup();
        crash_copy(&fs, &clock, Some(A), EDITED);
        let built: Option<()> = keeper.restore_with(Some(A), Some(A), Some(SAVED), |r, scratch| {
            assert_eq!(r.xml, EDITED);
            assert!(fs.is_file(scratch));
            None
        });
        assert!(built.is_none());
        assert!(keeper.offer_for(Some(A)).is_some());
        assert_eq!(lock(&fs.files).len(), 1, "only the copy is left");
        let built = keeper.restore_with(Some(A), Some(A), Some(SAVED), |r, _| Some(r.clone()));
        assert_eq!(built.unwrap().saved_base.as_deref(), Some(SAVED));
        assert!(
            keeper.offer_for(Some(A)).is_none(),
            "this session carries it on now"
        );
    }

    #[test]
    fn the_golden_copy_is_offered() {
        let (fs, _, mut keeper) = setup();
        let path = "C:/Users/Test/Profiles/My Profile.xml";
        let golden = include_str!(
            "../../../../test/golden_files/stores/samples/recovery/profile-my_profile-b7082928bd7ebe14.json"
        );
        lock(&fs.files).insert(keeper.file_for(Some(path)), golden.into());
        let offer = keeper.offer_for(Some(path)).unwrap();
        assert_eq!(offer.name, "My Profile.xml");
        assert_eq!(offer.saved_at, "2026-12-11T10:30:00");
        let restored = keeper.restore(Some(path), None, None).unwrap();
        assert!(restored.xml.contains("Größe 日本"));
    }

    // A copy written at a local offset reads as that zone's clock time.
    #[test]
    fn saved_at_is_local_time() {
        let fs = MemFs::default();
        let clock = clock();
        let mut keeper = keeper_on(&fs, &clock).with_offset(UtcOffset::from_hms(2, 0, 0).unwrap());
        keeper.tick(1, 1, None, || EDITED.into(), None);
        let doc = RecoveryCopy::read(&fs.read(&keeper.file_for(None)).unwrap()).unwrap();
        assert_eq!(doc.saved_at, "2026-12-11T12:30:00");
    }

    // Write timing under the VirtualClock: one tick per minute, none after stop.
    #[test]
    fn the_timer_keeps_a_copy_every_minute_until_stopped() {
        let (fs, clock, keeper) = setup();
        let keeper = Arc::new(Mutex::new(keeper));
        let edits = Arc::new(Mutex::new(0u64));
        let ticks = Arc::new(Mutex::new(0u32));
        let tick: Arc<dyn Fn() + Send + Sync> = {
            let (keeper, edits, ticks) =
                (Arc::clone(&keeper), Arc::clone(&edits), Arc::clone(&ticks));
            Arc::new(move || {
                *lock(&ticks) += 1;
                let n = *lock(&edits);
                lock(&keeper).tick(
                    1,
                    n,
                    Some(A),
                    || format!("<profile>edit {n}</profile>"),
                    Some(SAVED),
                );
            })
        };
        let timer = RecoveryTimer::start(Arc::new(clock.clone()), INTERVAL, tick);
        let file = lock(&keeper).file_for(Some(A));
        clock.step(Duration::from_secs(59));
        assert_eq!(*lock(&ticks), 0);
        assert!(!fs.is_file(&file));
        *lock(&edits) = 1;
        clock.step(Duration::from_secs(1));
        assert_eq!(*lock(&ticks), 1);
        assert!(fs.read(&file).unwrap().contains("edit 1"));
        // An edit between ticks waits for the next minute.
        *lock(&edits) = 2;
        clock.step(Duration::from_secs(30));
        assert!(fs.read(&file).unwrap().contains("edit 1"));
        clock.step(Duration::from_secs(30));
        assert_eq!(*lock(&ticks), 2);
        assert!(fs.read(&file).unwrap().contains("edit 2"));
        assert!(timer.is_running());
        timer.stop();
        assert!(!timer.is_running());
        *lock(&edits) = 3;
        clock.step(Duration::from_secs(120));
        assert_eq!(*lock(&ticks), 2);
        assert!(fs.read(&file).unwrap().contains("edit 2"));
        assert_eq!(clock.timers(), 0);
    }

    /// The damaged-file study's recovery copy faults (Q3b R1, R2).
    mod damaged;
}
