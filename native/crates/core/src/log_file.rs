// SPDX-License-Identifier: GPL-3.0-only

//! The writer of a program log file (system.log, user.log, event.log), and the one owner of how
//! a log rotates (01 S249): the numbers Options › Logs sets ([`limits`]), the list of a log's
//! older copies every reader uses ([`copies()`]), the rotation step every writer uses
//! ([`rotate()`]) and the wait after a refused one ([`RotateRetry`]). The caller formats the line
//! (a formatter, or `log::format_line`); this appends it and ends it with a newline.
//!
//! - [`FileMode::Append`] opens the file for appending, made when it is not there.
//! - [`FileMode::Session`] empties the file when it is opened.
//! - [`FileMode::Rotate`]: before a line is written, the size and number of older copies are
//!   asked ([`LimitsFn`], the settings at that moment); when the file's size plus the line's
//!   bytes would pass the size, the file is closed and rotated ([`rotate()`]: the oldest copy is
//!   lost, each other moves up one, the file becomes `<name>.1`), then opened fresh. A refused
//!   rotation keeps the file as it is and is tried again [`RETRY`] later, not at every line.
//!
//! Every `\n` is written as `\r\n` on Windows (`cfg!(windows)`), as the old text mode did. The
//! file is opened when the writer is made, so a folder that is not there fails at once.

use std::fs::{File, OpenOptions};
use std::io::{self, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::clock::{Clock, SystemClock};
use crate::sync::lock;

mod backoff;
mod copies;
pub mod limits;

pub use backoff::{RotateRetry, RETRY};
pub use copies::{copies, due, numbered, numbered_copies, rotate};
pub use limits::{Limits, LimitsFn};

/// How the file is opened and when it rotates.
#[derive(Clone)]
pub enum FileMode {
    /// Appended to; made when missing.
    Append,
    /// Emptied when opened (a new file each session).
    Session,
    /// Appended to; rotated by the size and number of copies asked at each line.
    Rotate(LimitsFn),
}

/// One open log file.
pub struct LogFile {
    path: PathBuf,
    mode: FileMode,
    open: Mutex<Open>,
    /// What a refused rotation's wait is timed by (its `monotonic()`).
    clock: Arc<dyn Clock>,
}

/// The file and its rotation's wait, under one lock.
struct Open {
    file: Option<File>,
    retry: RotateRetry,
}

fn open_for(path: &Path, truncate: bool) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.create(true);
    if truncate {
        options.write(true).truncate(true);
    } else {
        options.append(true);
    }
    options.open(path)
}

impl LogFile {
    /// Opens the file now (an `Err` when it can't be opened).
    pub fn open(path: impl Into<PathBuf>, mode: FileMode) -> io::Result<Self> {
        let path = path.into();
        let file = open_for(&path, matches!(mode, FileMode::Session))?;
        Ok(Self {
            path,
            mode,
            open: Mutex::new(Open {
                file: Some(file),
                retry: RotateRetry::default(),
            }),
            clock: Arc::new(SystemClock),
        })
    }

    /// The same file with a refused rotation's wait timed by `clock` (the real clock by default).
    pub fn with_clock(mut self, clock: Arc<dyn Clock>) -> Self {
        self.clock = clock;
        self
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Appends `text` and a newline, rotating first when the mode says so.
    pub fn emit(&self, text: &str) -> io::Result<()> {
        // Asked before the file's lock: the settings and the clock have locks of their own.
        let limits = match &self.mode {
            FileMode::Rotate(limits) => Some((limits(), self.clock.monotonic())),
            FileMode::Append | FileMode::Session => None,
        };
        let message = format!("{text}\n");
        let written = if cfg!(windows) {
            message.replace('\n', "\r\n")
        } else {
            message
        };
        let mut open = lock(&self.open);
        if open.file.is_none() {
            // Closed (or a rotation that failed half way): opened again.
            open.file = Some(open_for(&self.path, false)?);
        }
        if let Some((limits, now)) = limits {
            let size = match open.file.as_mut() {
                Some(file) => file.seek(SeekFrom::End(0))?,
                None => 0,
            };
            if due(size, written.len() as u64, limits.max_bytes) && open.retry.may_try(now) {
                open.file = None;
                // A rotation that is refused (another program holds the file) is tried again
                // `RETRY` later, not at every line; this line is still written.
                let outcome = rotate(&self.path, limits.copies);
                open.retry.tried(&outcome, now);
                open.file = Some(open_for(&self.path, false)?);
            }
        }
        match open.file.as_mut() {
            Some(file) => file.write_all(written.as_bytes()),
            None => Ok(()),
        }
    }

    /// Empties the file while it stays open (the Live Log Reader's Clear: the old program took the
    /// handler's stream, flushed it, seeked to 0 and truncated it). Later lines start at the
    /// beginning because the writer appends. False when the file is closed or can't be emptied
    /// (the old program skipped such a handler).
    pub fn truncate(&self) -> bool {
        // Held while the file is cut, so no line is written half way through it.
        let open = lock(&self.open);
        if open.file.is_none() {
            return false;
        }
        // The appending handle has no right to cut the file; a second handle does.
        OpenOptions::new()
            .write(true)
            .truncate(true)
            .open(&self.path)
            .is_ok()
    }

    /// Closes the file; a later `emit` opens it again for appending.
    pub fn close(&self) {
        lock(&self.open).file = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("log_file_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap_or_default();
        dir
    }

    fn read(path: &Path) -> String {
        String::from_utf8(std::fs::read(path).unwrap_or_default()).unwrap_or_default()
    }

    fn eol(text: &str) -> String {
        if cfg!(windows) {
            text.replace('\n', "\r\n")
        } else {
            text.to_owned()
        }
    }

    #[test]
    fn append_keeps_old_lines_and_session_empties_the_file() {
        let dir = folder("modes");
        let path = dir.join("a.log");
        std::fs::write(&path, "old\n").unwrap_or_default();
        let log = LogFile::open(&path, FileMode::Append).unwrap_or_else(|_| unreachable!());
        log.emit("one").unwrap_or_default();
        assert_eq!(read(&path), format!("old\n{}", eol("one\n")));
        let log = LogFile::open(&path, FileMode::Session).unwrap_or_else(|_| unreachable!());
        assert_eq!(read(&path), "");
        log.emit("two\nthree").unwrap_or_default();
        assert_eq!(read(&path), eol("two\nthree\n"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn truncate_empties_an_open_file_and_later_lines_start_at_the_top() {
        let dir = folder("truncate");
        let path = dir.join("t.log");
        let log = LogFile::open(&path, FileMode::Append).unwrap_or_else(|_| unreachable!());
        log.emit("one").unwrap_or_default();
        log.emit("two").unwrap_or_default();
        assert!(log.truncate());
        assert_eq!(read(&path), "");
        log.emit("three").unwrap_or_default();
        assert_eq!(
            read(&path),
            eol("three
")
        );
        log.close();
        assert!(!log.truncate());
        assert_eq!(
            read(&path),
            eol("three
")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_missing_folder_fails_at_open() {
        let dir = folder("missing");
        assert!(LogFile::open(dir.join("no").join("a.log"), FileMode::Append).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rotation_moves_the_file_to_dot_1_and_drops_older_ones() {
        let dir = folder("rotate");
        let path = dir.join("r.log");
        let mode = FileMode::Rotate(limits::fixed(Limits {
            max_bytes: 40,
            copies: 1,
        }));
        let log = LogFile::open(&path, mode).unwrap_or_else(|_| unreachable!());
        for n in 0..12 {
            log.emit(&format!("line {n:02} caf\u{e9}"))
                .unwrap_or_default();
        }
        let current = read(&path);
        let kept = read(&numbered(&path, 1));
        assert!(!kept.is_empty() && !current.is_empty());
        assert!(!numbered(&path, 2).exists());
        // The newest line is in the current file; no line is split.
        assert!(current.ends_with(&eol("line 11 caf\u{e9}\n")));
        assert!(kept.lines().all(|l| l.starts_with("line ")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    // Fails on the old code: the size and the number of copies were fixed when the file
    // opened (01 S249: they follow Options › Logs while the log is written).
    #[test]
    fn the_size_and_copies_are_asked_at_each_line() {
        use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
        use std::sync::Arc;
        let dir = folder("live");
        let path = dir.join("z.log");
        let size = Arc::new(AtomicU64::new(1000));
        let keep = Arc::new(AtomicU32::new(1));
        let (s, k) = (Arc::clone(&size), Arc::clone(&keep));
        let mode = FileMode::Rotate(Arc::new(move || Limits {
            max_bytes: s.load(Ordering::SeqCst),
            copies: k.load(Ordering::SeqCst),
        }));
        let log = LogFile::open(&path, mode).unwrap_or_else(|_| unreachable!());
        for n in 0..5 {
            log.emit(&format!("line {n}")).unwrap_or_default();
        }
        assert!(copies(&path).is_empty());
        // A smaller size applies from the next line.
        size.store(30, Ordering::SeqCst);
        log.emit("line 5").unwrap_or_default();
        assert_eq!(copies(&path), [numbered(&path, 1)]);
        assert_eq!(read(&path), eol("line 5\n"));
        // More copies: the older ones are kept up to the number.
        keep.store(3, Ordering::SeqCst);
        size.store(10, Ordering::SeqCst);
        for n in 6..10 {
            log.emit(&format!("line {n}")).unwrap_or_default();
        }
        assert_eq!(
            copies(&path),
            [numbered(&path, 1), numbered(&path, 2), numbered(&path, 3)]
        );
        assert_eq!(read(&path), eol("line 9\n"));
        assert_eq!(read(&numbered(&path, 3)), eol("line 6\n"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    // 01 S249: a refused rotation is tried once and then again `RETRY` later, not at every
    // line. Fails on the old code: each line tried it again, so the line after the way was
    // clear rotated at once.
    #[test]
    fn a_refused_rotation_is_tried_once_not_per_line() {
        use crate::clock::VirtualClock;
        use std::time::{Duration, SystemTime};
        let dir = folder("refused");
        let path = dir.join("b.log");
        // A folder where the first older copy goes: the log can't become `.1`, so the rotation
        // is refused and the log stays where it is.
        let blocker = numbered(&path, 1);
        std::fs::create_dir_all(blocker.join("in the way")).unwrap_or_default();
        let clock = VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::ZERO);
        let mode = FileMode::Rotate(limits::fixed(Limits {
            max_bytes: 40,
            copies: 1,
        }));
        let log = LogFile::open(&path, mode)
            .unwrap_or_else(|_| unreachable!())
            .with_clock(Arc::new(clock.clone()));
        // Each line is 8 bytes (9 on Windows): the rotation is due after the first four or five.
        for n in 0..10 {
            log.emit(&format!("line {n:02}")).unwrap_or_default();
        }
        assert_eq!(
            read(&path).lines().count(),
            10,
            "a refused rotation loses no line"
        );
        // The way is clear, but within `RETRY` no line tries again.
        assert!(
            std::fs::remove_dir_all(&blocker).is_ok(),
            "the folder could go"
        );
        clock.step(RETRY - Duration::from_secs(1));
        log.emit("line 10").unwrap_or_default();
        assert!(!blocker.exists(), "tried again before RETRY");
        assert_eq!(read(&path).lines().count(), 11);
        // `RETRY` after the refusal: the next line rotates.
        clock.step(Duration::from_secs(1));
        log.emit("line 11").unwrap_or_default();
        assert_eq!(copies(&path), std::slice::from_ref(&blocker));
        assert_eq!(read(&blocker).lines().count(), 11);
        assert_eq!(read(&path), eol("line 11\n"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
