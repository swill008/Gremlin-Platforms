// SPDX-License-Identifier: GPL-3.0-only

//! Debug › Log Files… (01 S250), Rust backend: [`RustLogFilesBackend`] is the window's
//! [`LogFilesEnv`] over the real folders. It lists the files itself, asks the one copies helper
//! for each log's older copies (01 S249) and gives file times in local time. What only the
//! program knows comes in as [`LogFilesPorts`]: which logs it writes now, its records, how each
//! log in use is emptied (through that log's own owner), the Recycle Bin and File Explorer.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gremlin_os_win::process_paths;

use crate::log_files_window::{Found, LogFilesEnv};

/// A path in, a result out (`Err` says why).
pub type PathJob = Arc<dyn Fn(&Path) -> Result<(), String> + Send + Sync>;

/// What the program gives the window.
pub struct LogFilesPorts {
    /// The logs folder (Options › Logs).
    pub logs_dir: PathBuf,
    /// `<data folder>\tester`, the Input Tester's folder.
    pub tester_dir: Option<PathBuf>,
    /// The logs the program and its Device Helper write now.
    pub live_logs: Arc<dyn Fn() -> Vec<PathBuf> + Send + Sync>,
    /// The files the program reads back (kept, never selectable).
    pub records: Vec<PathBuf>,
    /// Empties a log in use in place through its owner (Clear Log's way, 01 S249).
    pub empty: PathJob,
    /// Moves a file to the Recycle Bin.
    pub recycle: PathJob,
    /// File Explorer with the file selected.
    pub show: Arc<dyn Fn(&Path) + Send + Sync>,
    /// File Explorer in a folder.
    pub open_folder: Arc<dyn Fn(&Path) + Send + Sync>,
}

/// [`LogFilesEnv`] over the program's folders and owners.
pub struct RustLogFilesBackend {
    ports: LogFilesPorts,
}

impl RustLogFilesBackend {
    pub fn new(ports: LogFilesPorts) -> Self {
        Self { ports }
    }
}

fn text(path: &Path) -> String {
    path.display().to_string()
}

/// "YYYY-MM-DD HH:MM" in the local zone, as the Date column shows it.
fn local_minutes(time: std::time::SystemTime) -> String {
    let Ok(since) = time.duration_since(std::time::UNIX_EPOCH) else {
        return String::new();
    };
    let secs = i64::try_from(since.as_secs()).unwrap_or(i64::MAX);
    process_paths::unix_to_local(secs, 0, &process_paths::local_offset).map_or_else(
        String::new,
        |t| {
            format!(
                "{:04}-{:02}-{:02} {:02}:{:02}",
                t.year, t.month, t.day, t.hour, t.minute
            )
        },
    )
}

impl LogFilesEnv for RustLogFilesBackend {
    fn logs_dir(&self) -> String {
        text(&self.ports.logs_dir)
    }

    fn tester_dir(&self) -> Option<String> {
        self.ports.tester_dir.as_deref().map(text)
    }

    fn files_in(&self, folder: &str) -> Vec<Found> {
        let Ok(entries) = std::fs::read_dir(folder) else {
            return Vec::new();
        };
        entries
            .flatten()
            .filter_map(|entry| {
                let meta = entry.metadata().ok().filter(std::fs::Metadata::is_file)?;
                Some(Found {
                    path: text(&entry.path()),
                    name: entry.file_name().to_string_lossy().into_owned(),
                    bytes: meta.len(),
                    modified: meta.modified().map(local_minutes).unwrap_or_default(),
                })
            })
            .collect()
    }

    fn live_logs(&self) -> Vec<String> {
        (self.ports.live_logs)().iter().map(|p| text(p)).collect()
    }

    fn records(&self) -> Vec<String> {
        self.ports.records.iter().map(|p| text(p)).collect()
    }

    fn copies(&self, log: &str) -> Vec<String> {
        gremlin_core::log_file::copies(Path::new(log))
            .iter()
            .map(|p| text(p))
            .collect()
    }

    fn empty(&self, path: &str) -> Result<(), String> {
        (self.ports.empty)(Path::new(path))
    }

    fn recycle(&self, path: &str) -> Result<(), String> {
        (self.ports.recycle)(Path::new(path))
    }

    fn show(&self, path: &str) {
        (self.ports.show)(Path::new(path));
    }

    fn open_folder(&self, folder: &str) {
        (self.ports.open_folder)(Path::new(folder));
    }
}

/// The program's wiring: the Log Files window uses this backend from now on.
#[cfg(feature = "qt_base")]
pub fn install(backend: Arc<RustLogFilesBackend>) {
    crate::log_files_model::set_backend(backend);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    fn folder(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("gremlin-log-files-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        dir
    }

    fn ports(logs: &Path, calls: Arc<Mutex<Vec<String>>>) -> LogFilesPorts {
        let (a, b, c, d) = (calls.clone(), calls.clone(), calls.clone(), calls);
        LogFilesPorts {
            logs_dir: logs.to_path_buf(),
            tester_dir: None,
            live_logs: Arc::new({
                let live = logs.join("system.log");
                move || vec![live.clone()]
            }),
            records: vec![logs.join("running.marker")],
            empty: Arc::new(move |p| {
                a.lock().unwrap().push(format!("empty {}", p.display()));
                Ok(())
            }),
            recycle: Arc::new(move |p| {
                b.lock().unwrap().push(format!("recycle {}", p.display()));
                Ok(())
            }),
            show: Arc::new(move |p| c.lock().unwrap().push(format!("show {}", p.display()))),
            open_folder: Arc::new(move |p| d.lock().unwrap().push(format!("open {}", p.display()))),
        }
    }

    /// The backend lists the files of the folder (not its subfolders) with their sizes and a
    /// local "YYYY-MM-DD HH:MM" time, and hands every job to the program's ports.
    #[test]
    fn it_lists_the_folders_files_and_hands_jobs_to_the_ports() {
        let logs = folder("list");
        std::fs::write(logs.join("system.log"), "12345").unwrap();
        std::fs::write(logs.join("running.marker"), "x").unwrap();
        let calls = Arc::new(Mutex::new(Vec::new()));
        let backend = RustLogFilesBackend::new(ports(&logs, calls.clone()));
        let mut found = backend.files_in(&text(&logs));
        found.sort_by(|a, b| a.name.cmp(&b.name));
        let names: Vec<&str> = found.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["running.marker", "system.log"]);
        assert_eq!(found[1].bytes, 5);
        let stamp = found[1].modified.as_bytes();
        assert_eq!(stamp.len(), 16, "{}", found[1].modified);
        assert_eq!((stamp[4], stamp[10], stamp[13]), (b'-', b' ', b':'));
        assert_eq!(backend.live_logs(), [text(&logs.join("system.log"))]);
        assert_eq!(backend.records(), [text(&logs.join("running.marker"))]);
        let log = text(&logs.join("system.log"));
        backend.empty(&log).unwrap();
        backend.recycle(&log).unwrap();
        backend.show(&log);
        backend.open_folder(&text(&logs));
        assert_eq!(
            *calls.lock().unwrap(),
            [
                format!("empty {log}"),
                format!("recycle {log}"),
                format!("show {log}"),
                format!("open {}", text(&logs)),
            ]
        );
        let _ = std::fs::remove_dir_all(&logs);
    }
}
