// SPDX-License-Identifier: GPL-3.0-only

//! The real History folder (`<folder>/<area>.jsonl`, `<folder>/files/<name>`), written through
//! the one shared save (01 S242): appends through `module_file_io::append_guarded`, whole files
//! through `module_file_io::write_bytes_unnoted` (a temporary `<name>.<8 hex>.tmp` beside it,
//! then a swap tried again after 0.05, 0.1, 0.2 and 0.4 s, the temporary file removed when it
//! fails, the extended-length form for paths near 260 characters), deletes as `Path.unlink`.
//! A failure is an `io::Error` whose text is the old program's `str(OSError)` for the same
//! failure (`[Errno 13] Permission denied: 'C:\\...'`, `[WinError 5] Access is denied: '...'`).

use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use super::HistoryFiles;
use crate::clock::SystemClock;
use crate::module_file_io::{append_guarded, write_bytes_unnoted, WriteError};
use crate::py_repr::str_repr;

/// The History folder.
pub struct FolderFiles {
    folder: PathBuf,
}

impl FolderFiles {
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        FolderFiles {
            folder: folder.into(),
        }
    }

    fn area_path(&self, area: &str) -> PathBuf {
        self.folder.join(format!("{area}.jsonl"))
    }

    fn files_dir(&self) -> PathBuf {
        self.folder.join("files")
    }

    /// A file name only: a kept name never leaves the files folder.
    fn kept_path(&self, name: &str) -> PathBuf {
        let leaf = Path::new(name)
            .file_name()
            .map(|n| n.to_os_string())
            .unwrap_or_default();
        self.files_dir().join(leaf)
    }
}

/// `str(path)` as the old program shows a `Path`.
fn shown(path: &Path) -> String {
    path.display().to_string()
}

/// The old program's `str(OSError)` for `error` from `Path.unlink()` on `path`: Windows'
/// `[WinError N]` (appends and whole files get theirs from the shared save).
fn python_error(error: &io::Error, path: &Path) -> io::Error {
    let Some(code) = error.raw_os_error() else {
        return io::Error::new(error.kind(), error.to_string());
    };
    // Windows' own words, as the C runtime keeps them: no trailing line end nor dots.
    let full = io::Error::from_raw_os_error(code).to_string();
    let words = full
        .rsplit_once(" (os error")
        .map_or(full.as_str(), |(w, _)| w)
        .trim_end_matches(['\r', '\n', ' ', '.']);
    let text = format!("[WinError {code}] {words}: {}", str_repr(&shown(path)));
    io::Error::new(error.kind(), text)
}

/// A failure of the shared save as History reports it: the OS error's kind with the old
/// program's text.
fn io_of(error: WriteError) -> io::Error {
    io::Error::new(error.error.kind(), error.text)
}

/// `module_file.write_bytes`: the whole file, safely, through the shared save. Not the user's
/// save, so its failure never replaces the file a save's notice names (gripe 93).
#[track_caller]
pub fn write_bytes(path: &Path, data: &[u8]) -> io::Result<()> {
    write_bytes_unnoted(path, data, &SystemClock).map_err(io_of)
}

/// `Path.unlink()`.
fn unlink(path: &Path) -> io::Result<()> {
    std::fs::remove_file(path).map_err(|e| python_error(&e, path))
}

impl HistoryFiles for FolderFiles {
    fn read_area(&self, area: &str) -> Option<Vec<u8>> {
        let path = self.area_path(area);
        // `path.is_file()`: a folder of that name is no file.
        if !path.is_file() {
            return None;
        }
        std::fs::read(path).ok()
    }

    fn area_stat(&self, area: &str) -> Option<(u128, u64)> {
        let meta = std::fs::metadata(self.area_path(area)).ok()?;
        let ns = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_nanos());
        Some((ns, meta.len()))
    }

    fn read_area_from(&self, area: &str, offset: usize) -> Option<Vec<u8>> {
        let mut f = std::fs::File::open(self.area_path(area)).ok()?;
        f.seek(SeekFrom::Start(offset as u64)).ok()?;
        let mut data = Vec::new();
        f.read_to_end(&mut data).ok()?;
        Some(data)
    }

    /// `_ends_cut`: the last byte only.
    fn ends_cut(&self, area: &str) -> bool {
        let Ok(mut f) = std::fs::File::open(self.area_path(area)) else {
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

    /// `_append`: the folder made, then `open(path, "a", newline="")` and one write, through
    /// the shared save's guarded append (01 S242).
    fn append_area(&self, area: &str, text: &str) -> io::Result<()> {
        append_guarded(&self.area_path(area), text.as_bytes(), &SystemClock).map_err(io_of)
    }

    fn write_area(&self, area: &str, text: &str) -> io::Result<()> {
        write_bytes(&self.area_path(area), text.as_bytes())
    }

    fn remove_area(&self, area: &str) -> io::Result<()> {
        unlink(&self.area_path(area))
    }

    fn area_size(&self, area: &str) -> u64 {
        std::fs::metadata(self.area_path(area)).map_or(0, |m| m.len())
    }

    fn kept_read(&self, name: &str) -> Option<Vec<u8>> {
        let path = self.kept_path(name);
        if !path.is_file() {
            return None;
        }
        std::fs::read(path).ok()
    }

    /// `keep_file`'s write: the files folder made first (`files_folder()`), then the copy.
    fn kept_write(&self, name: &str, data: &[u8]) -> io::Result<()> {
        write_bytes(&self.kept_path(name), data)
    }

    fn kept_list(&self) -> Vec<(String, u64)> {
        let Ok(dir) = std::fs::read_dir(self.files_dir()) else {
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
        unlink(&self.kept_path(name))
    }

    /// `str(path)`.
    fn area_file(&self, area: &str) -> String {
        shown(&self.area_path(area))
    }

    fn make_files_folder(&self) {
        let _ = std::fs::create_dir_all(self.files_dir());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_read_as_python_words_them() {
        let path = Path::new(r"C:\Gone\settings.jsonl");
        let e = python_error(&io::Error::from_raw_os_error(2), path);
        if cfg!(windows) {
            assert_eq!(
                e.to_string(),
                r"[WinError 2] The system cannot find the file specified: 'C:\\Gone\\settings.jsonl'"
            );
            let files = FolderFiles::new(r"C:\Gone");
            let e = files.remove_area("settings").unwrap_err();
            assert!(e.to_string().starts_with("[WinError "), "{e}");
            assert!(
                e.to_string().ends_with(r": 'C:\\Gone\\settings.jsonl'"),
                "{e}"
            );
        }
    }

    #[test]
    fn a_whole_file_is_written_by_a_swap_and_leaves_no_temporary() {
        let dir =
            std::env::temp_dir().join(format!("gremlin-history-files-{}", std::process::id()));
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
