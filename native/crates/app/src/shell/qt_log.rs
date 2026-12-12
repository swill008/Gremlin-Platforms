// SPDX-License-Identifier: GPL-3.0-only

//! `logs/qt.log`: Qt's own messages (QML warnings, binding notices, plugin errors) with the
//! time (01 S101, S98a; Python `gremlin/qt_log.py`).
//!
//! The rules are Python's, checked against it by `test/golden_files/make_shell_expected.py`:
//! * qt.log moves to qt.log.1 at start once it is over [`MAX_BYTES`] (the old qt.log.1 goes);
//! * one session writes at most [`CAP_BYTES`], then one line saying so (the console still
//!   gets the rest);
//! * each line starts with the time `YYYY-MM-DD HH:MM:SS ` (local) and loses a trailing
//!   carriage return; a message that ends without a newline is finished when the log closes;
//! * each start writes [`MARKER`] through Qt's own message path, so a qt.log with no marker
//!   after a start means the capture is broken.
//!
//! The capture itself is Qt's message handler (`ui_shim`), which hands each formatted
//! message to [`write`]; no Python code runs inside Qt's call and none is needed. Python had
//! to take the C library's error stream into a pipe because a Python handler deadlocked while
//! QML compiled on Qt's loader thread; the handler here is plain Rust. Anything else a
//! native library writes to the error stream is not captured (a difference from Python,
//! which took the whole stream; recorded on page 01 gap J1-A-1).

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use gremlin_core::clock::Clock;
use gremlin_core::log::format_line;
use gremlin_core::sync::lock;

/// The file's name in the logs folder.
pub(crate) const NAME: &str = "qt.log";
/// The size after which the file moves to `qt.log.1` at start.
pub(crate) const MAX_BYTES: u64 = 1_000_000;
/// The most one session writes.
pub(crate) const CAP_BYTES: usize = 5_000_000;
/// The line each start writes through Qt's message path.
pub(crate) const MARKER: &str = "qt.log: capturing Qt messages";
/// The line that ends a session that reached the cap.
const FULL_LINE: &str = "[qt.log is full for this session]";

/// Python `_rotate`: the file moves to `<name>.1` when it is over `limit` bytes.
pub(crate) fn rotate(path: &Path, limit: u64) {
    let over = std::fs::metadata(path).is_ok_and(|m| m.len() > limit);
    if over {
        let mut moved = path.as_os_str().to_owned();
        moved.push(".1");
        let _ = std::fs::rename(path, PathBuf::from(moved));
    }
}

/// The writer: the file, the bytes written this session and the unfinished line.
pub(crate) struct QtLog {
    out: Option<File>,
    clock: Arc<dyn Clock>,
    cap: usize,
    written: usize,
    partial: Vec<u8>,
    full: bool,
    /// Also copied to the console (stderr), which a program without one ignores.
    console: bool,
}

impl QtLog {
    /// Moves an old file aside, then opens `folder/qt.log` for appending. A file that
    /// can't be opened leaves the console copy only (as Python).
    pub(crate) fn open(folder: &Path, cap: usize, limit: u64, clock: Arc<dyn Clock>) -> QtLog {
        let path = folder.join(NAME);
        rotate(&path, limit);
        let out = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .ok();
        QtLog {
            out,
            clock,
            cap,
            written: 0,
            partial: Vec::new(),
            full: false,
            console: true,
        }
    }

    /// No console copy (tests).
    pub(crate) fn without_console(mut self) -> QtLog {
        self.console = false;
        self
    }

    /// `YYYY-MM-DD HH:MM:SS ` for now: the stamp of every line (Python `time.strftime`).
    fn stamp(&self) -> Vec<u8> {
        let line = format_line(self.clock.now(), ::log::Level::Info, "");
        let mut stamp = line.as_bytes()[..19].to_vec();
        stamp.push(b' ');
        stamp
    }

    /// One read of the stream (Python `_copy`'s loop body): to the console, and to the file
    /// each complete line with the time, until the session cap.
    pub(crate) fn write_chunk(&mut self, chunk: &[u8]) {
        if self.console {
            let _ = std::io::stderr().write_all(chunk);
        }
        if self.out.is_none() || self.full {
            return;
        }
        let mut data = std::mem::take(&mut self.partial);
        data.extend_from_slice(chunk);
        let mut lines: Vec<&[u8]> = data.split(|b| *b == b'\n').collect();
        let rest = lines.pop().unwrap_or_default().to_vec();
        let stamp = self.stamp();
        let mut text = Vec::new();
        for line in lines {
            text.extend_from_slice(&stamp);
            text.extend_from_slice(line.strip_suffix(b"\r").unwrap_or(line));
            text.push(b'\n');
        }
        if self.written + text.len() > self.cap {
            text = stamp;
            text.extend_from_slice(FULL_LINE.as_bytes());
            text.push(b'\n');
            self.full = true;
        }
        self.partial = rest;
        if let Some(file) = self.out.as_mut() {
            if file.write_all(&text).is_ok() {
                self.written += text.len();
            } else {
                self.out = None;
            }
        }
    }

    /// The log closes: an unfinished last line is written.
    pub(crate) fn finish(&mut self) {
        if self.full || self.partial.is_empty() {
            return;
        }
        let mut text = self.stamp();
        let Some(file) = self.out.as_mut() else {
            return;
        };
        let rest = std::mem::take(&mut self.partial);
        text.extend_from_slice(rest.strip_suffix(b"\r").unwrap_or(&rest));
        text.push(b'\n');
        let _ = file.write_all(&text);
    }

    /// One Qt message, as the message handler formats it: the line and its newline.
    pub(crate) fn write_message(&mut self, message: &str) {
        let mut chunk = message.as_bytes().to_vec();
        chunk.push(b'\n');
        self.write_chunk(&chunk);
    }
}

/// The program's one qt.log, written by [`write`].
static ACTIVE: Mutex<Option<QtLog>> = Mutex::new(None);

/// Starts writing `folder/qt.log` (the caller then installs Qt's message handler with
/// [`write`] and writes [`MARKER`] through Qt). A second call keeps the first.
pub(crate) fn install(folder: &Path, clock: Arc<dyn Clock>) {
    let mut active = lock(&ACTIVE);
    if active.is_none() {
        *active = Some(QtLog::open(folder, CAP_BYTES, MAX_BYTES, clock));
    }
}

/// Stops writing; the unfinished line is written and the file closed.
pub(crate) fn uninstall() {
    if let Some(mut log) = lock(&ACTIVE).take() {
        log.finish();
    }
}

/// What Qt's message handler calls with each formatted message (no newline).
pub(crate) fn write(message: &str) {
    if let Some(log) = lock(&ACTIVE).as_mut() {
        log.write_message(message);
    }
}
