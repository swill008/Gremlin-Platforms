// SPDX-License-Identifier: GPL-3.0-only

//! The activity log (Python `gremlin/activity_log.py`): one line per read or save, held in a
//! buffer and appended to `logs.txt` in one write. The owner of the file's bytes: Python's
//! text mode wrote `\n` as `\r\n` on Windows, so does this. When the lines are written
//! (about a second after the last one, on quit, before the Config tab reads) is the caller's:
//! the hybrid's `activity_log.py` schedules it through `deferred_write`.

use std::fs::OpenOptions;
use std::io::{self, Write};
use std::path::Path;
use std::sync::Mutex;

use crate::sync::lock;

/// The line `trace` makes: `action | window | function | path | result`, ended by `\n`
/// (`path` is already as Python's `normcase(abspath(...))` shows it).
pub fn line(action: &str, window: &str, function: &str, path: &str, result: &str) -> String {
    format!("{action} | {window} | {function} | {path} | {result}\n")
}

/// `os.path.normcase(os.path.abspath(path))` (Windows: the full path with `\` separators, lower
/// case): how a traced path is shown in the log.
pub fn shown_path(path: &Path) -> String {
    let full = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    full.display().to_string().replace('/', "\\").to_lowercase()
}

/// The text as Python's text-mode write puts it in the file.
fn as_written(text: &str) -> String {
    if cfg!(windows) {
        text.replace('\n', "\r\n")
    } else {
        text.to_owned()
    }
}

/// The lines waiting for `logs.txt`.
#[derive(Default)]
pub struct ActivityLog {
    buffer: Mutex<Vec<String>>,
}

impl ActivityLog {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds one line to those waiting.
    pub fn push(&self, line: String) {
        lock(&self.buffer).push(line);
    }

    /// Drops the waiting lines (Python `_buffer.clear()`).
    pub fn clear(&self) {
        lock(&self.buffer).clear();
    }

    pub fn pending(&self) -> usize {
        lock(&self.buffer).len()
    }

    /// Appends the waiting lines to `dest` in one write and forgets them. The lines are
    /// taken first, so a failed write loses them (Python's `_write_buffer` did the same).
    pub fn write_to(&self, dest: &Path) -> io::Result<()> {
        let lines = std::mem::take(&mut *lock(&self.buffer));
        if lines.is_empty() {
            return Ok(());
        }
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut file = OpenOptions::new().create(true).append(true).open(dest)?;
        file.write_all(as_written(&lines.concat()).as_bytes())
    }

    /// Starts the file for this run: made empty. Lines waiting are kept (made while the
    /// program was starting).
    pub fn start(&self, dest: &Path) -> io::Result<()> {
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(dest, "")
    }

    /// Clear Log: the waiting lines go and the file is emptied, no line added in between.
    pub fn empty(&self, dest: &Path) -> io::Result<()> {
        let mut buffer = lock(&self.buffer);
        buffer.clear();
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(dest, "")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("activity_log_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn a_line_is_the_five_parts_and_a_newline() {
        assert_eq!(
            line("READ", "Live Log", "start", "C:\\x\\logs.txt", "cleared"),
            "READ | Live Log | start | C:\\x\\logs.txt | cleared\n"
        );
    }

    #[test]
    fn lines_are_appended_in_one_write_with_python_line_ends() {
        let dir = folder("write");
        let dest = dir.join("logs").join("logs.txt");
        let log = ActivityLog::new();
        log.push("a\n".to_owned());
        log.push("caf\u{e9}\n".to_owned());
        log.write_to(&dest).unwrap_or_default();
        assert_eq!(log.pending(), 0);
        log.push("b\n".to_owned());
        log.write_to(&dest).unwrap_or_default();
        let bytes = std::fs::read(&dest).unwrap_or_default();
        let expected: &[u8] = if cfg!(windows) {
            "a\r\ncaf\u{e9}\r\nb\r\n".as_bytes()
        } else {
            "a\ncaf\u{e9}\nb\n".as_bytes()
        };
        assert_eq!(bytes, expected);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn start_empties_the_file_and_keeps_waiting_lines_and_empty_drops_them() {
        let dir = folder("start");
        let dest = dir.join("logs.txt");
        std::fs::create_dir_all(&dir).unwrap_or_default();
        std::fs::write(&dest, "old\n").unwrap_or_default();
        let log = ActivityLog::new();
        log.push("early\n".to_owned());
        log.start(&dest).unwrap_or_default();
        assert_eq!(std::fs::read(&dest).unwrap_or_default().len(), 0);
        assert_eq!(log.pending(), 1);
        log.empty(&dest).unwrap_or_default();
        assert_eq!(log.pending(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_failed_write_loses_the_lines_and_says_so() {
        let dir = folder("fail");
        std::fs::create_dir_all(&dir).unwrap_or_default();
        // A folder where the file should be.
        let dest = dir.join("logs.txt");
        std::fs::create_dir_all(&dest).unwrap_or_default();
        let log = ActivityLog::new();
        log.push("x\n".to_owned());
        assert!(log.write_to(&dest).is_err());
        assert_eq!(log.pending(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn threads_pushing_lose_no_line() {
        let log = ActivityLog::new();
        // Scoped threads: the test needs no `threads.rs` registration.
        std::thread::scope(|scope| {
            for n in 0..8 {
                let log = &log;
                scope.spawn(move || {
                    for i in 0..200 {
                        log.push(format!("{n} {i}\n"));
                    }
                });
            }
        });
        assert_eq!(log.pending(), 1600);
    }
}
