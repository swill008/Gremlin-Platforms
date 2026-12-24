// SPDX-License-Identifier: GPL-3.0-only

//! Debug › Log Files… (01 S250), the program's side: which logs it writes now, its records,
//! how each log in use is emptied through its own owner (the program's three logs through
//! their open handles, trace.log through the tracer, logs.txt through the activity log; any
//! other log, such as qt.log or the Device Helper's, which only append, is written empty), the
//! Recycle Bin and File Explorer. Installed with the other screens before any QML loads.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gremlin_core::activity_log::ActivityLog;
use gremlin_core::data_folder::DataFolders;
use gremlin_core::real_mode;
use gremlin_core::start_records::{self, Record};
use gremlin_core::trace;
use gremlin_ui::backends::log_files::{LogFilesPorts, RustLogFilesBackend};
use gremlin_ui_shim::app_ffi::app_shim;

/// Windows paths compare without case and with either slash.
fn same(a: &Path, b: &Path) -> bool {
    let fold = |p: &Path| p.display().to_string().replace('/', "\\").to_lowercase();
    fold(a) == fold(b)
}

/// The logs the program and its Device Helper write now (01 S250: listed, never removed).
/// The Device Helper's log is where the helper itself writes it (`<profile>\Gremlin
/// Platforms\logs`), whichever data folder Options names.
fn live_logs(logs_dir: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = crate::logs::open_files()
        .iter()
        .map(|(_, file)| file.path().to_path_buf())
        .collect();
    out.extend(trace::global().file_path());
    out.push(logs_dir.join(crate::shell::qt_log::NAME));
    out.push(crate::activity::log_path(logs_dir));
    out.push(gremlin_helper::cli::jobs_log());
    out
}

/// Empties a log in use in place through its owner, as its Clear Log does (01 S249).
fn empty(path: &Path, logs_dir: &Path, activity: Option<&Arc<ActivityLog>>) -> Result<(), String> {
    for (_, file) in crate::logs::open_files() {
        if same(file.path(), path) {
            return if file.truncate() {
                Ok(())
            } else {
                Err("the log could not be emptied".to_owned())
            };
        }
    }
    if trace::global()
        .file_path()
        .is_some_and(|trace| same(&trace, path))
    {
        return trace::global().clear_file();
    }
    let activity_path = crate::activity::log_path(logs_dir);
    if let Some(activity) = activity.filter(|_| same(&activity_path, path)) {
        return activity.empty(path).map_err(|e| e.to_string());
    }
    // qt.log and the Device Helper's log are only appended to: a write after this goes to the
    // new end of the empty file.
    std::fs::write(path, b"").map_err(|e| e.to_string())
}

/// File Explorer with `path` selected.
fn show(path: &Path) {
    if real_mode::refused() {
        return; // the file manager is the real desktop (SAFETY-REAL-MODE)
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let started = std::process::Command::new("explorer.exe")
            .raw_arg(format!("/select,\"{}\"", path.display()))
            .spawn();
        if let Err(e) = started {
            ::log::warn!(target: "system", "Log Files: File Explorer did not start: {e}");
        }
    }
}

/// Moves a file to the Recycle Bin (nothing is deleted outright, 01 S250).
fn recycle(path: &Path) -> Result<(), String> {
    if real_mode::refused() {
        return Err(real_mode::REFUSED_TEXT.to_owned());
    }
    let error = app_shim::file_move_to_trash(&path.display().to_string());
    if error.is_empty() {
        Ok(())
    } else {
        Err(error)
    }
}

/// Installs the Log Files window's backend over the program's folders and owners.
pub(crate) fn install(folders: &DataFolders, activity: Option<Arc<ActivityLog>>) {
    let logs_dir = folders.logs_dir();
    let data_dir = PathBuf::from(folders.data_folder());
    let records = vec![
        start_records::path(&logs_dir, Record::DeviceHistory),
        start_records::path(&logs_dir, Record::Environments),
        logs_dir.join(crate::previous_run::MARKER),
    ];
    let live_logs_dir = logs_dir.clone();
    let empty_logs_dir = logs_dir.clone();
    let ports = LogFilesPorts {
        logs_dir,
        tester_dir: Some(crate::diag_source::tester_dir(&data_dir)),
        live_logs: Arc::new(move || live_logs(&live_logs_dir)),
        records,
        empty: Arc::new(move |path: &Path| empty(path, &empty_logs_dir, activity.as_ref())),
        recycle: Arc::new(recycle),
        show: Arc::new(show),
        open_folder: Arc::new(|folder: &Path| {
            if !real_mode::refused() {
                app_shim::open_local_folder(&folder.display().to_string());
            }
        }),
    };
    gremlin_ui::backends::log_files::install(Arc::new(RustLogFilesBackend::new(ports)));
}

#[cfg(test)]
mod tests {
    use super::*;

    // S6 of the logs review: the Device Helper's log is listed as in use where the helper
    // writes it, not under the data folder Options names. Fails on the old code: the path
    // was made from the data folder, so with a moved data folder the helper's log was a
    // plain file that Clear could take.
    #[test]
    fn the_device_helpers_log_is_in_use_where_the_helper_writes_it() {
        let live = live_logs(Path::new("D:\\moved\\logs"));
        let helper = gremlin_helper::cli::jobs_log();
        assert!(
            live.iter().any(|p| same(p, &helper)),
            "{live:?} lacks {helper:?}"
        );
    }

    /// Windows paths compare without case and with either slash.
    #[test]
    fn same_compares_without_case_and_with_either_slash() {
        assert!(same(Path::new("C:/A/b.log"), Path::new(r"c:\a\B.LOG")));
        assert!(!same(Path::new("C:/A/b.log"), Path::new("C:/A/c.log")));
    }

    /// A log that no owner holds (qt.log, the Device Helper's) is emptied by writing it empty,
    /// in place: same path, zero bytes.
    #[test]
    fn empty_truncates_a_plain_file_in_place() {
        let dir = std::env::temp_dir().join(format!("log-files-host-empty-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("plain-not-owned.log");
        std::fs::write(&file, b"line one\nline two\n").unwrap();
        empty(&file, &dir, None).unwrap();
        assert_eq!(std::fs::metadata(&file).unwrap().len(), 0);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
