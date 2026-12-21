// SPDX-License-Identifier: GPL-3.0-only

//! The writer of a program log file (system.log, user.log, event.log; trace.log reuses it):
//! what Python's `logging.FileHandler` and `RotatingFileHandler` did to the file, byte for
//! byte. The caller formats the line (Python's `Formatter`, or Rust's `log::format_line`);
//! this appends it and ends it with a newline.
//!
//! - [`FileMode::Append`] (`FileHandler` default) opens the file for appending, made when it
//!   is not there.
//! - [`FileMode::Session`] (`FileHandler(mode="w")`) empties the file when it is opened.
//! - [`FileMode::Rotate`] (`RotatingFileHandler(maxBytes, backupCount)`): before a line is
//!   written, when the file's size in bytes plus the line's length in characters (with its
//!   newline) reaches `max_bytes`, the file is closed and renamed to `<name>.1` (an older
//!   `.1` goes to `.2` and so on up to `backups`; the oldest is removed), then opened fresh.
//!   With no backups nothing is renamed and the file keeps growing, as in Python. A
//!   `max_bytes` of 0 never rotates.
//!
//! Python's text mode wrote every `\n` as `\r\n` on Windows; so does this (`cfg!(windows)`).
//! The file is opened when the writer is made (Python's `delay=False`), so a folder that is
//! not there fails at once, as `logging` did.

use std::fs::{File, OpenOptions};
use std::io::{self, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::sync::lock;

/// How the file is opened and when it rotates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileMode {
    /// Appended to; made when missing.
    Append,
    /// Emptied when opened (a new file each session).
    Session,
    /// Appended to; rotated by size (Python's `RotatingFileHandler`).
    Rotate { max_bytes: u64, backups: u32 },
}

/// One open log file.
pub struct LogFile {
    path: PathBuf,
    state: Mutex<State>,
}

struct State {
    mode: FileMode,
    file: Option<File>,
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

/// `<path>.<n>` (Python's `rotation_filename`).
fn numbered(path: &Path, n: u32) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(format!(".{n}"));
    PathBuf::from(name)
}

impl LogFile {
    /// Opens the file now (an `Err` when it can't be opened, as `logging.FileHandler` raised).
    pub fn open(path: impl Into<PathBuf>, mode: FileMode) -> io::Result<Self> {
        let path = path.into();
        let file = open_for(&path, mode == FileMode::Session)?;
        Ok(Self {
            path,
            state: Mutex::new(State {
                mode,
                file: Some(file),
            }),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn mode(&self) -> FileMode {
        lock(&self.state).mode
    }

    /// Changes the rotation size of a `Rotate` file from the next line on (Python code set
    /// `RotatingFileHandler.maxBytes` while the handler was in use: trace.log's Max size).
    /// Other modes are left as they are.
    #[cfg(test)]
    pub fn set_max_bytes(&self, max_bytes: u64) {
        let mut state = lock(&self.state);
        if let FileMode::Rotate { backups, .. } = state.mode {
            state.mode = FileMode::Rotate { max_bytes, backups };
        }
    }

    /// Appends `text` and a newline, rotating first when the mode says so.
    pub fn emit(&self, text: &str) -> io::Result<()> {
        let mut state = lock(&self.state);
        if state.file.is_none() {
            // Closed (or a rotation that failed half way): opened again, as `logging` did.
            state.file = Some(open_for(&self.path, false)?);
        }
        let message = format!("{text}\n");
        if let FileMode::Rotate { max_bytes, backups } = state.mode {
            if max_bytes > 0 {
                let Some(file) = state.file.as_mut() else {
                    return Ok(());
                };
                let size = file.seek(SeekFrom::End(0))?;
                if size + message.chars().count() as u64 >= max_bytes {
                    state.file = None;
                    self.rotate(backups)?;
                    state.file = Some(open_for(&self.path, false)?);
                }
            }
        }
        let written = if cfg!(windows) {
            message.replace('\n', "\r\n")
        } else {
            message
        };
        match state.file.as_mut() {
            Some(file) => file.write_all(written.as_bytes()),
            None => Ok(()),
        }
    }

    /// Python's `doRollover` after the file is closed.
    fn rotate(&self, backups: u32) -> io::Result<()> {
        if backups == 0 {
            return Ok(());
        }
        for n in (1..backups).rev() {
            let (from, to) = (numbered(&self.path, n), numbered(&self.path, n + 1));
            if from.exists() {
                if to.exists() {
                    std::fs::remove_file(&to)?;
                }
                std::fs::rename(&from, &to)?;
            }
        }
        let first = numbered(&self.path, 1);
        if first.exists() {
            std::fs::remove_file(&first)?;
        }
        if self.path.exists() {
            std::fs::rename(&self.path, &first)?;
        }
        Ok(())
    }

    /// Empties the file while it stays open (the Live Log Reader's Clear: Python took the
    /// handler's stream, flushed it, seeked to 0 and truncated it). Later lines start at the
    /// beginning because the writer appends. False when the file is closed or can't be emptied
    /// (Python skipped such a handler).
    pub fn truncate(&self) -> bool {
        let state = lock(&self.state);
        if state.file.is_none() {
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
        lock(&self.state).file = None;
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
        let mode = FileMode::Rotate {
            max_bytes: 40,
            backups: 1,
        };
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

    #[test]
    fn a_new_size_applies_from_the_next_line() {
        let dir = folder("resize");
        let path = dir.join("z.log");
        let mode = FileMode::Rotate {
            max_bytes: 0,
            backups: 1,
        };
        let log = LogFile::open(&path, mode).unwrap_or_else(|_| unreachable!());
        for n in 0..5 {
            log.emit(&format!("line {n}")).unwrap_or_default();
        }
        assert!(!numbered(&path, 1).exists());
        log.set_max_bytes(30);
        assert_eq!(
            log.mode(),
            FileMode::Rotate {
                max_bytes: 30,
                backups: 1
            }
        );
        log.emit("line 5").unwrap_or_default();
        assert!(numbered(&path, 1).exists());
        assert_eq!(read(&path), eol("line 5\n"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
