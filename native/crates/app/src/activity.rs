// SPDX-License-Identifier: GPL-3.0-only

//! When the activity log's waiting lines reach `logs.txt` (J3; Python `gremlin/activity_log.py`
//! `start`, `_write_buffer` and its `deferred_write.schedule("activity-log", hold=True)`): the
//! file is made empty at start (lines made while starting are kept) and its start line added;
//! after that the waiting lines are appended in one write about a second after the last one
//! (a check each second: written once a tick saw no new line), and always at quit.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use gremlin_core::activity_log::{self, ActivityLog};
use gremlin_core::threads::{self, TimerHandle};

/// How often the waiting lines are looked at (`deferred_write`'s delay).
const QUIET: Duration = Duration::from_secs(1);

/// `logs.txt` in the logs folder.
pub(crate) fn log_path(logs_dir: &Path) -> PathBuf {
    logs_dir.join("logs.txt")
}

/// The program's activity log writer.
pub(crate) struct ActivityWriter {
    log: Arc<ActivityLog>,
    path: PathBuf,
    _timer: Option<TimerHandle>,
}

impl ActivityWriter {
    /// `activity_log.start()`: the file is emptied for this run and the start traced; then
    /// the writes follow the lines.
    pub(crate) fn start(log: Arc<ActivityLog>, logs_dir: &Path) -> Self {
        let path = log_path(logs_dir);
        if log.start(&path).is_ok() {
            log.push(activity_log::line(
                "READ",
                "Live Log",
                "start",
                &activity_log::shown_path(&path),
                "cleared",
            ));
        }
        let seen = Arc::new(AtomicUsize::new(0));
        let (tick_log, tick_path) = (Arc::clone(&log), path.clone());
        let timer = threads::repeat(
            "activity-log",
            QUIET,
            Arc::new(move || {
                let pending = tick_log.pending();
                // Written once a whole tick passed with no new line.
                if pending > 0 && seen.swap(pending, Ordering::SeqCst) == pending {
                    seen.store(0, Ordering::SeqCst);
                    let _ = tick_log.write_to(&tick_path);
                }
            }),
        )
        .ok();
        Self {
            log,
            path,
            _timer: timer,
        }
    }

    /// The waiting lines now (quit, `deferred_write.flush_all`).
    pub(crate) fn flush(&self) {
        let _ = self.log.write_to(&self.path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_empties_the_file_and_quit_writes_the_waiting_lines() {
        let dir = std::env::temp_dir().join(format!("j3-activity-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(log_path(&dir), "old\n").unwrap();
        let log = Arc::new(ActivityLog::new());
        let writer = ActivityWriter::start(Arc::clone(&log), &dir);
        log.push(activity_log::line("SAVE", "Options", "save", "x", "ok"));
        writer.flush();
        let text = std::fs::read_to_string(log_path(&dir)).unwrap();
        assert!(!text.contains("old"), "{text}");
        assert!(
            text.contains("Live Log") && text.contains("cleared"),
            "{text}"
        );
        assert!(text.contains("Options"), "{text}");
        assert_eq!(log.pending(), 0);
        drop(writer);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
