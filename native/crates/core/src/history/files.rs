// SPDX-License-Identifier: GPL-3.0-only

//! The real History folder (`<folder>/<area>.jsonl`, `<folder>/files/<name>`), written as
//! the Python program wrote it: appends as `open(path, "a")`, whole files through
//! `module_file.write_bytes` (a temporary `<name>.<8 hex>.tmp` beside it, then a swap tried
//! again after 0.05, 0.1, 0.2 and 0.4 s, the temporary file removed when it fails, the
//! extended-length form for paths near 260 characters), deletes as `Path.unlink`. A failure
//! is an `io::Error` whose text is Python's `str(OSError)` for the same failure
//! (`[Errno 13] Permission denied: 'C:\\...'`, `[WinError 5] Access is denied: '...'`).

use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use sha1::{Digest, Sha1};

use super::{lock, HistoryFiles};
use crate::clock::{Clock, SystemClock};
use crate::py_repr::str_repr;

/// Waits between swap attempts (`module_file._SWAP_WAITS`).
const SWAP_WAITS: [Duration; 4] = [
    Duration::from_millis(50),
    Duration::from_millis(100),
    Duration::from_millis(200),
    Duration::from_millis(400),
];

/// Which file a path names (`os.stat`'s `st_ino`, `st_dev`); the OS layer gives it.
pub type IdentityFn = fn(&Path) -> Option<(u128, u64)>;

/// The History folder. The folder can change (`history.folder()` is read on every call
/// while the hybrid lives, and the tests point it elsewhere): [`FolderFiles::set_folder`].
/// It can also be one that could not be made ([`FolderFiles::set_folder_error`]): then
/// every write fails with that error, as Python's `folder()` raised at write time.
pub struct FolderFiles {
    folder: Mutex<Result<PathBuf, String>>,
    identity: Option<IdentityFn>,
}

impl FolderFiles {
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        FolderFiles {
            folder: Mutex::new(Ok(folder.into())),
            identity: None,
        }
    }

    /// The store tells a file replaced under its name by `identity` (the read cache).
    #[must_use]
    pub fn with_identity(mut self, identity: IdentityFn) -> Self {
        self.identity = Some(identity);
        self
    }

    /// Points the store at another folder (what is written from now on goes there).
    pub fn set_folder(&self, folder: impl Into<PathBuf>) {
        *lock(&self.folder) = Ok(folder.into());
    }

    /// The folder can't be made: `error` is Python's `str(exception)`.
    pub fn set_folder_error(&self, error: impl Into<String>) {
        *lock(&self.folder) = Err(error.into());
    }

    fn folder(&self) -> Result<PathBuf, String> {
        lock(&self.folder).clone()
    }

    fn area_path(&self, area: &str) -> Result<PathBuf, String> {
        self.folder().map(|f| f.join(format!("{area}.jsonl")))
    }

    fn files_dir(&self) -> Result<PathBuf, String> {
        self.folder().map(|f| f.join("files"))
    }

    /// A file name only: a kept name never leaves the files folder.
    fn kept_path(&self, name: &str) -> Result<PathBuf, String> {
        let leaf = Path::new(name)
            .file_name()
            .map(|n| n.to_os_string())
            .unwrap_or_default();
        self.files_dir().map(|d| d.join(leaf))
    }
}

/// The error a write meets when the folder could not be made.
fn no_folder(text: String) -> io::Error {
    io::Error::other(text)
}

/// `str(path)` as Python shows a `Path`.
fn shown(path: &Path) -> String {
    path.display().to_string()
}

/// How a call reports its failure in Python: the C runtime's `[Errno N]` (open, write) or
/// Windows' `[WinError N]` (mkdir, replace, unlink).
#[derive(Clone, Copy)]
enum Style {
    Errno,
    WinError,
}

/// The C runtime's errno for a Windows error (`_dosmaperr`) and its `strerror` text.
fn errno_of(code: i32) -> (i32, &'static str) {
    match code {
        2 | 3 | 15 | 18 | 53 | 161 => (2, "No such file or directory"),
        4 => (24, "Too many open files"),
        5 | 19 | 32 | 33 | 65 | 82 | 108 | 132 | 145 | 158 | 1816 => (13, "Permission denied"),
        6 | 113 => (9, "Bad file descriptor"),
        8 | 14 => (12, "Not enough space"),
        17 => (18, "Improper link"),
        39 | 112 => (28, "No space left on device"),
        80 | 183 => (17, "File exists"),
        109 => (32, "Broken pipe"),
        _ => (22, "Invalid argument"),
    }
}

/// Python's `str(OSError)` for `error` from a call on `path` (and `to`, for a replace).
fn python_error(error: &io::Error, style: Style, path: &Path, to: Option<&Path>) -> io::Error {
    let Some(code) = error.raw_os_error() else {
        return io::Error::new(error.kind(), error.to_string());
    };
    let names = match to {
        Some(to) => format!("{} -> {}", str_repr(&shown(path)), str_repr(&shown(to))),
        None => str_repr(&shown(path)),
    };
    let text = match style {
        Style::Errno => {
            let (errno, words) = errno_of(code);
            format!("[Errno {errno}] {words}: {names}")
        }
        Style::WinError => {
            // Windows' own words, as CPython keeps them: no trailing line end nor dots.
            let full = io::Error::from_raw_os_error(code).to_string();
            let words = full
                .rsplit_once(" (os error")
                .map_or(full.as_str(), |(w, _)| w)
                .trim_end_matches(['\r', '\n', ' ', '.']);
            format!("[WinError {code}] {words}: {names}")
        }
    };
    io::Error::new(error.kind(), text)
}

/// `path.parent.mkdir(parents=True, exist_ok=True)`.
fn make_parent(path: &Path) -> io::Result<()> {
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => std::fs::create_dir_all(parent)
            .map_err(|e| python_error(&e, Style::WinError, parent, None)),
        _ => Ok(()),
    }
}

/// Eight hex characters for a temporary file's name (`uuid4().hex[:8]`): unique per call.
fn temp_tag() -> String {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let mut h = Sha1::new();
    h.update(SEQ.fetch_add(1, Ordering::Relaxed).to_le_bytes());
    h.update(format!("{:?}", SystemClock.now()));
    h.update(format!("{:?}", std::thread::current().id()));
    h.update(std::process::id().to_le_bytes());
    let mut tag = hex::encode(h.finalize());
    tag.truncate(8);
    tag
}

/// `module_file._long`: the extended-length form (`\\?\C:\...`) near the 260 limit.
fn long_form(path: &Path) -> PathBuf {
    if !cfg!(windows) {
        return path.to_path_buf();
    }
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let text = absolute.display().to_string();
    if text.chars().count() < 240 || text.starts_with("\\\\") {
        return path.to_path_buf();
    }
    PathBuf::from(format!("\\\\?\\{text}"))
}

/// `module_file.write_bytes`: the whole file, safely.
pub fn write_bytes(path: &Path, data: &[u8]) -> io::Result<()> {
    make_parent(path)?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let temporary = long_form(&path.with_file_name(format!("{name}.{}.tmp", temp_tag())));
    let result = std::fs::write(&temporary, data)
        .map_err(|e| python_error(&e, Style::Errno, &temporary, None))
        .and_then(|()| swap(&temporary, path));
    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    result
}

/// `module_file._swap`: `os.replace`, tried again after each wait, then the last refusal.
fn swap(temporary: &Path, path: &Path) -> io::Result<()> {
    for wait in SWAP_WAITS {
        if std::fs::rename(temporary, path).is_ok() {
            return Ok(());
        }
        SystemClock.sleep(wait);
    }
    std::fs::rename(temporary, path)
        .map_err(|e| python_error(&e, Style::WinError, temporary, Some(path)))
}

/// `Path.unlink()`.
fn unlink(path: &Path) -> io::Result<()> {
    std::fs::remove_file(path).map_err(|e| python_error(&e, Style::WinError, path, None))
}

impl HistoryFiles for FolderFiles {
    fn read_area(&self, area: &str) -> Option<Vec<u8>> {
        let path = self.area_path(area).ok()?;
        // `path.is_file()`: a folder of that name is no file.
        if !path.is_file() {
            return None;
        }
        std::fs::read(path).ok()
    }

    fn area_stat(&self, area: &str) -> Option<(u128, u64)> {
        let meta = std::fs::metadata(self.area_path(area).ok()?).ok()?;
        let ns = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_nanos());
        Some((ns, meta.len()))
    }

    fn read_area_from(&self, area: &str, offset: usize) -> Option<Vec<u8>> {
        let mut f = std::fs::File::open(self.area_path(area).ok()?).ok()?;
        f.seek(SeekFrom::Start(offset as u64)).ok()?;
        let mut data = Vec::new();
        f.read_to_end(&mut data).ok()?;
        Some(data)
    }

    /// `_ends_cut`: the last byte only.
    fn ends_cut(&self, area: &str) -> bool {
        let Some(Ok(mut f)) = self.area_path(area).ok().map(std::fs::File::open) else {
            return false;
        };
        match f.seek(SeekFrom::End(0)) {
            Ok(0) | Err(_) => false,
            Ok(_) => {
                let mut last = [0u8; 1];
                f.seek(SeekFrom::End(-1)).is_ok()
                    && f.read_exact(&mut last).is_ok()
                    && last[0] != b'\n'
            }
        }
    }

    /// `_append`: the folder made, then `open(path, "a", newline="")` and one write.
    fn append_area(&self, area: &str, text: &str) -> io::Result<()> {
        let path = self.area_path(area).map_err(no_folder)?;
        make_parent(&path)?;
        let mut out = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .map_err(|e| python_error(&e, Style::Errno, &path, None))?;
        out.write_all(text.as_bytes())
            .map_err(|e| python_error(&e, Style::Errno, &path, None))
    }

    fn write_area(&self, area: &str, text: &str) -> io::Result<()> {
        write_bytes(&self.area_path(area).map_err(no_folder)?, text.as_bytes())
    }

    fn remove_area(&self, area: &str) -> io::Result<()> {
        unlink(&self.area_path(area).map_err(no_folder)?)
    }

    fn area_size(&self, area: &str) -> u64 {
        self.area_path(area)
            .ok()
            .and_then(|p| std::fs::metadata(p).ok())
            .map_or(0, |m| m.len())
    }

    fn kept_read(&self, name: &str) -> Option<Vec<u8>> {
        let path = self.kept_path(name).ok()?;
        if !path.is_file() {
            return None;
        }
        std::fs::read(path).ok()
    }

    /// `keep_file`'s write: the files folder made first (`files_folder()`), then the copy.
    fn kept_write(&self, name: &str, data: &[u8]) -> io::Result<()> {
        write_bytes(&self.kept_path(name).map_err(no_folder)?, data)
    }

    fn kept_list(&self) -> Vec<(String, u64)> {
        let Some(Ok(dir)) = self.files_dir().ok().map(std::fs::read_dir) else {
            return Vec::new();
        };
        dir.flatten()
            .filter_map(|e| {
                let meta = std::fs::metadata(e.path()).ok()?;
                meta.is_file()
                    .then(|| (e.file_name().to_string_lossy().into_owned(), meta.len()))
            })
            .collect()
    }

    fn kept_remove(&self, name: &str) -> io::Result<()> {
        unlink(&self.kept_path(name).map_err(no_folder)?)
    }

    /// `str(path)`; when the folder could not be made, Python's `f"{area}.jsonl"`.
    fn area_file(&self, area: &str) -> String {
        match self.area_path(area) {
            Ok(path) => shown(&path),
            Err(_) => format!("{area}.jsonl"),
        }
    }

    fn make_files_folder(&self) {
        if let Ok(dir) = self.files_dir() {
            let _ = std::fs::create_dir_all(dir);
        }
    }

    fn area_identity(&self, area: &str) -> Option<(u128, u64)> {
        let identity = self.identity?;
        identity(&self.area_path(area).ok()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_read_as_python_words_them() {
        let path = Path::new(r"C:\Gone\settings.jsonl");
        let e = python_error(&io::Error::from_raw_os_error(5), Style::Errno, path, None);
        assert_eq!(
            e.to_string(),
            r"[Errno 13] Permission denied: 'C:\\Gone\\settings.jsonl'"
        );
        let e = python_error(
            &io::Error::from_raw_os_error(2),
            Style::WinError,
            path,
            None,
        );
        if cfg!(windows) {
            assert_eq!(
                e.to_string(),
                r"[WinError 2] The system cannot find the file specified: 'C:\\Gone\\settings.jsonl'"
            );
        }
        let e = python_error(
            &io::Error::from_raw_os_error(5),
            Style::WinError,
            Path::new("a.tmp"),
            Some(Path::new("a")),
        );
        assert!(e.to_string().ends_with(": 'a.tmp' -> 'a'"), "{e}");
    }

    #[test]
    fn a_whole_file_is_written_by_a_swap_and_leaves_no_temporary() {
        let dir = std::env::temp_dir().join(format!("gremlin-history-files-{}", temp_tag()));
        let path = dir.join("files").join("x.png");
        write_bytes(&path, b"one").unwrap();
        write_bytes(&path, b"two").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"two");
        let names: Vec<_> = std::fs::read_dir(path.parent().unwrap())
            .unwrap()
            .flatten()
            .map(|e| e.file_name())
            .collect();
        assert_eq!(names.len(), 1);
        let files = FolderFiles::new(&dir);
        assert!(!files.ends_cut("settings"));
        files.append_area("settings", "{}").unwrap();
        assert!(files.ends_cut("settings"));
        files.append_area("settings", "\n").unwrap();
        assert!(!files.ends_cut("settings"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
