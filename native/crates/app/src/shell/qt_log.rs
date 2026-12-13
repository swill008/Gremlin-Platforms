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
//! The capture is Python's: the error stream (file 2 of the C library) goes into a pipe and a
//! thread copies each read to the console and to qt.log (`os_win::stderr_pipe`), so what a
//! native library writes with `stderr` is kept too. Qt's messages reach the stream through
//! Qt's message handler (`ui_shim`), which writes them there as Qt does itself.

use std::collections::VecDeque;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use gremlin_core::clock::Clock;
use gremlin_core::log::format_line;
use gremlin_core::sync::lock;
use gremlin_core::threads::{self, StopFn, ThreadHandle};
use gremlin_os_win::stderr_pipe::{self, Stopper};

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

/// The most lines [`Recent`] keeps.
pub(crate) const RECENT_LINES: usize = 20_000;

/// The lines of this session in memory, for the `qt.log` call (13 S54): what the file gets, with
/// the time, kept past the file's own cap. Each line has a number (the marker a client
/// passes back); the oldest go when there are more than [`RECENT_LINES`].
#[derive(Default)]
pub(crate) struct Recent {
    state: Mutex<RecentState>,
}

#[derive(Default)]
struct RecentState {
    /// The number of the oldest line kept.
    first: usize,
    lines: VecDeque<String>,
}

impl Recent {
    fn push(&self, line: String) {
        let mut s = lock(&self.state);
        s.lines.push_back(line);
        if s.lines.len() > RECENT_LINES {
            s.lines.pop_front();
            s.first += 1;
        }
    }

    /// (the lines from marker `after` on, the next marker, the oldest kept marker).
    pub(crate) fn since(&self, after: usize) -> (Vec<String>, usize, usize) {
        let s = lock(&self.state);
        let next = s.first + s.lines.len();
        let from = after.clamp(s.first, next) - s.first;
        (s.lines.iter().skip(from).cloned().collect(), next, s.first)
    }
}

/// The session's lines: the one every [`QtLog`] writes to and the `qt.log` call reads.
pub(crate) fn recent() -> Arc<Recent> {
    static RECENT: OnceLock<Arc<Recent>> = OnceLock::new();
    Arc::clone(RECENT.get_or_init(Arc::default))
}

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
    recent: Arc<Recent>,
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
            recent: recent(),
        }
    }

    /// `YYYY-MM-DD HH:MM:SS ` for now: the stamp of every line (Python `time.strftime`).
    fn stamp(&self) -> Vec<u8> {
        let line = format_line(self.clock.now(), ::log::Level::Info, "");
        let mut stamp = line.as_bytes()[..19].to_vec();
        stamp.push(b' ');
        stamp
    }

    /// One read of the stream (Python `_copy`'s loop body, without the console copy the
    /// reader makes): each complete line goes to the file with the time, until the session
    /// cap.
    pub(crate) fn write_chunk(&mut self, chunk: &[u8]) {
        let mut data = std::mem::take(&mut self.partial);
        data.extend_from_slice(chunk);
        let mut lines: Vec<&[u8]> = data.split(|b| *b == b'\n').collect();
        let rest = lines.pop().unwrap_or_default().to_vec();
        let stamp = self.stamp();
        let mut text = Vec::new();
        for line in lines {
            let line = line.strip_suffix(b"\r").unwrap_or(line);
            text.extend_from_slice(&stamp);
            text.extend_from_slice(line);
            text.push(b'\n');
            let mut kept = String::from_utf8_lossy(&stamp).into_owned();
            kept.push_str(&String::from_utf8_lossy(line));
            self.recent.push(kept);
        }
        self.partial = rest;
        if self.out.is_none() || self.full {
            return;
        }
        if self.written + text.len() > self.cap {
            text = stamp;
            text.extend_from_slice(FULL_LINE.as_bytes());
            text.push(b'\n');
            self.full = true;
        }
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
}

/// The capture while it runs: what gives the stream back, and the reading thread.
struct Active {
    stopper: Arc<Mutex<Stopper>>,
    reader: ThreadHandle,
}

static ACTIVE: Mutex<Option<Active>> = Mutex::new(None);

/// How long [`uninstall`] waits for the reading thread.
const STOP_WAIT: Duration = Duration::from_secs(2);

/// Python `install`: the error stream goes into a pipe; a thread copies each read to the
/// console the stream had and to `folder/qt.log` with the time. Qt's message handler writes
/// its messages to the error stream (the caller installs it after this); so do native
/// libraries that write with the C library's `stderr`. Err when the stream can't be moved
/// (nothing changes then). A second call keeps the first.
pub(crate) fn install(folder: &Path, clock: Arc<dyn Clock>) -> Result<(), String> {
    let mut active = lock(&ACTIVE);
    if active.is_some() {
        return Ok(());
    }
    let mut log = QtLog::open(folder, CAP_BYTES, MAX_BYTES, clock);
    let (mut reader, stopper) = stderr_pipe::start().map_err(|e| e.to_string())?;
    let stopper = Arc::new(Mutex::new(stopper));
    let stop_with = Arc::clone(&stopper);
    let stop: StopFn = Box::new(move || lock(&stop_with).stop());
    let copy = move || {
        let mut buffer = vec![0u8; stderr_pipe::READ_SIZE];
        loop {
            let got = reader.read(&mut buffer);
            if got == 0 {
                break;
            }
            reader.write_console(&buffer[..got]);
            log.write_chunk(&buffer[..got]);
        }
        log.finish();
    };
    match threads::start("Qt log", copy, Some(stop)) {
        Ok(handle) => {
            *active = Some(Active {
                stopper,
                reader: handle,
            });
            Ok(())
        }
        Err(error) => {
            lock(&stopper).stop();
            Err(error.to_string())
        }
    }
}

/// Python `_stop`: the error stream goes back, the pipe closes and the thread ends (its
/// last line written).
pub(crate) fn uninstall() {
    let active = lock(&ACTIVE).take();
    if let Some(active) = active {
        lock(&active.stopper).stop();
        active.reader.wait(STOP_WAIT);
    }
}

/// What Qt's message handler does with each formatted message: writes it, and a newline, to
/// the error stream, as Qt does itself (Python set `QT_FORCE_STDERR_LOGGING`). One write, so
/// lines from several threads don't mix.
pub(crate) fn write_to_error_stream(message: &str) {
    let mut line = String::with_capacity(message.len() + 1);
    line.push_str(message);
    line.push(char::from(10));
    let _ = std::io::stderr().write_all(line.as_bytes());
}

#[cfg(test)]
mod recent_tests {
    use super::*;

    #[test]
    fn recent_keeps_the_last_lines_and_numbers_them() {
        let r = Recent::default();
        for n in 0..RECENT_LINES + 5 {
            r.push(format!("line {n}"));
        }
        let (lines, next, first) = r.since(0);
        assert_eq!((first, next), (5, RECENT_LINES + 5));
        assert_eq!(lines.len(), RECENT_LINES);
        assert_eq!(lines[0], "line 5");
        let (lines, _, _) = r.since(RECENT_LINES + 3);
        assert_eq!(lines, vec!["line 20003", "line 20004"]);
        assert!(r.since(usize::MAX).0.is_empty());
    }
}
