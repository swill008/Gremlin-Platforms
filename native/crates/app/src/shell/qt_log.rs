// SPDX-License-Identifier: GPL-3.0-only

//! `logs/qt.log`: Qt's own messages (QML warnings, binding notices, plugin errors) with the
//! time (01 S101, S98a).
//!
//! The rules (the line form held to saved answers, `test/golden_files/shell_expected.json`,
//! kept by hand):
//! * qt.log rotates while it is written, at the size and number of older copies set on
//!   Options › Logs (01 S249; `log_file`'s rotation), so a long run can't push it past the size;
//!   a refused rotation is tried again `log_file::RETRY` later, not at every write;
//! * each line starts with the time `YYYY-MM-DD HH:MM:SS ` (local) and loses a trailing
//!   carriage return; a message that ends without a newline is finished when the log closes;
//! * each start writes [`MARKER`] through Qt's own message path, so a qt.log with no marker
//!   after a start means the capture is broken.
//!
//! The capture works like this: the error stream (file 2 of the C library) goes into a pipe and a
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
use gremlin_core::log_file::{self, LimitsFn, RotateRetry};
use gremlin_core::sync::lock;
use gremlin_core::threads::{self, StopFn, ThreadHandle};
use gremlin_os_win::stderr_pipe::{self, Stopper};

/// The file's name in the logs folder.
pub(crate) const NAME: &str = "qt.log";
/// The line each start writes through Qt's message path.
pub(crate) const MARKER: &str = "qt.log: capturing Qt messages";

/// The most lines [`Recent`] keeps.
pub(crate) const RECENT_LINES: usize = 20_000;

/// The lines of this session in memory, for the `qt.log` call (13 S54): what the file gets, with
/// the time, kept past the file's rotations. Each line has a number (the marker a client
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

fn open_append(path: &Path) -> Option<File> {
    OpenOptions::new().create(true).append(true).open(path).ok()
}

/// The writer: the file, its size and number of copies, its rotation's wait and the unfinished
/// line.
pub(crate) struct QtLog {
    path: PathBuf,
    out: Option<File>,
    limits: LimitsFn,
    retry: RotateRetry,
    clock: Arc<dyn Clock>,
    partial: Vec<u8>,
    recent: Arc<Recent>,
}

impl QtLog {
    /// Opens `folder/qt.log` for appending; it rotates by what `limits` gives at each write. A
    /// file that can't be opened leaves the console copy only.
    pub(crate) fn open(folder: &Path, limits: LimitsFn, clock: Arc<dyn Clock>) -> QtLog {
        let path = folder.join(NAME);
        QtLog {
            out: open_append(&path),
            path,
            limits,
            retry: RotateRetry::default(),
            clock,
            partial: Vec::new(),
            recent: recent(),
        }
    }

    /// `YYYY-MM-DD HH:MM:SS ` for now: the stamp of every line.
    fn stamp(&self) -> Vec<u8> {
        let line = format_line(self.clock.now(), ::log::Level::Info, "");
        let mut stamp = line.as_bytes()[..19].to_vec();
        stamp.push(b' ');
        stamp
    }

    /// One read of the stream (without the console copy the
    /// reader makes): each complete line goes to the file with the time.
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
        self.write(&text);
    }

    /// Writes `text`, rotating the file first when it would pass the size.
    fn write(&mut self, text: &[u8]) {
        if text.is_empty() {
            return;
        }
        if self.out.is_none() {
            // Not open (a refused open after a rotation, a failed write): tried at every write,
            // so qt.log doesn't stay dark for the rest of the run.
            self.out = open_append(&self.path);
            if self.out.is_none() {
                return;
            }
        }
        let limits = (self.limits)();
        let size = self
            .out
            .as_ref()
            .and_then(|f| f.metadata().ok())
            .map_or(0, |m| m.len());
        let now = self.clock.monotonic();
        if log_file::due(size, text.len() as u64, limits.max_bytes) && self.retry.may_try(now) {
            self.out = None;
            // A rotation that is refused (a viewer holds the file) is tried again
            // `log_file::RETRY` later, not at every write; the text is still written.
            let outcome = log_file::rotate(&self.path, limits.copies);
            self.retry.tried(&outcome, now);
            self.out = open_append(&self.path);
        }
        if let Some(file) = self.out.as_mut() {
            if file.write_all(text).is_err() {
                self.out = None;
            }
        }
    }

    /// The log closes: an unfinished last line is written.
    pub(crate) fn finish(&mut self) {
        if self.partial.is_empty() {
            return;
        }
        let mut text = self.stamp();
        let rest = std::mem::take(&mut self.partial);
        text.extend_from_slice(rest.strip_suffix(b"\r").unwrap_or(&rest));
        text.push(b'\n');
        self.write(&text);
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

/// Installs the capture: the error stream goes into a pipe; a thread copies each read to the
/// console the stream had and to `folder/qt.log` with the time. Qt's message handler writes
/// its messages to the error stream (the caller installs it after this); so do native
/// libraries that write with the C library's `stderr`. Err when the stream can't be moved
/// (nothing changes then). A second call keeps the first.
pub(crate) fn install(folder: &Path, clock: Arc<dyn Clock>) -> Result<(), String> {
    let mut active = lock(&ACTIVE);
    if active.is_some() {
        return Ok(());
    }
    let mut log = QtLog::open(folder, Arc::new(crate::log_settings::limits), clock);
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

/// Stops the capture: the error stream goes back, the pipe closes and the thread ends (its
/// last line written).
pub(crate) fn uninstall() {
    let active = lock(&ACTIVE).take();
    if let Some(active) = active {
        lock(&active.stopper).stop();
        active.reader.wait(STOP_WAIT);
    }
}

/// What Qt's message handler does with each formatted message: writes it, and a newline, to
/// the error stream, as Qt does itself (`QT_FORCE_STDERR_LOGGING` is set). One write, so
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

#[cfg(test)]
mod rotate_tests {
    use super::*;
    use gremlin_core::clock::VirtualClock;
    use gremlin_core::log_file::limits::fixed;
    use gremlin_core::log_file::{copies, numbered, Limits, RETRY};

    // 01 S101, S249: a refused rotation of qt.log is tried again `RETRY` later, not at every
    // write. Fails on the old code: each write tried it again (a close, a folder read, a refused
    // move and an open per write), so the write after the way was clear rotated at once.
    #[test]
    fn a_refused_rotation_waits_before_it_is_tried_again() {
        let folder = std::env::temp_dir().join(format!("qt_log_refused_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let path = folder.join(NAME);
        // A folder where the first older copy goes: qt.log can't become `.1`, so the rotation
        // is refused and qt.log stays where it is.
        let blocker = numbered(&path, 1);
        std::fs::create_dir_all(blocker.join("in the way")).unwrap();
        let clock = VirtualClock::starting_now();
        let limits = fixed(Limits {
            max_bytes: 100,
            copies: 1,
        });
        let mut log = QtLog::open(&folder, limits, Arc::new(clock.clone()));
        let lines = |file: &Path| {
            std::fs::read_to_string(file)
                .unwrap_or_default()
                .lines()
                .count()
        };
        // Each line is the 20-character stamp, 14 characters and the newline: 35 bytes, so the
        // rotation is due from the third line on.
        for n in 0..6 {
            log.write_chunk(format!("qml: message {n}\n").as_bytes());
        }
        assert_eq!(lines(&path), 6, "a refused rotation loses no line");
        // The way is clear, but within `RETRY` no write tries again.
        assert!(
            std::fs::remove_dir_all(&blocker).is_ok(),
            "the folder could go"
        );
        clock.step(RETRY - Duration::from_secs(1));
        log.write_chunk(b"qml: message 6\n");
        assert!(!blocker.exists(), "tried again before RETRY");
        assert_eq!(lines(&path), 7);
        // `RETRY` after the refusal: the next write rotates.
        clock.step(Duration::from_secs(1));
        log.write_chunk(b"qml: message 7\n");
        assert_eq!(copies(&path), std::slice::from_ref(&blocker));
        assert_eq!(lines(&blocker), 7);
        assert_eq!(lines(&path), 1);
        drop(log);
        let _ = std::fs::remove_dir_all(&folder);
    }
}
