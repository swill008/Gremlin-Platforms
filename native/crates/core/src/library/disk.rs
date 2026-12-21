// SPDX-License-Identifier: GPL-3.0-only

//! The folder the Library keeps its files in: [`LibraryFs`], [`LibraryRoot`] and the disk
//! implementation [`DiskFs`].

use super::*;

/// A folder the Library keeps its files in; paths are relative to it, with
/// `/` as the separator.
pub trait LibraryFs: Send + Sync {
    /// The file's bytes, `None` when there is no such file.
    fn read(&self, rel: &str) -> io::Result<Option<Vec<u8>>>;
    /// Writes the whole file safely (a temporary file, then a swap).
    fn write(&self, rel: &str, data: &[u8]) -> io::Result<()>;
    fn remove_file(&self, rel: &str) -> io::Result<()>;
    fn exists(&self, rel: &str) -> bool;
    /// A file's size in bytes, 0 when it can't be read.
    fn size(&self, rel: &str) -> u64;
    /// The folders directly in the library folder (names).
    fn dirs(&self) -> Vec<String>;
    /// Every file below a folder, as paths relative to the library folder.
    fn files_below(&self, dir: &str) -> Vec<String>;
    /// Removes a folder when it is empty; anything else is left.
    fn remove_dir_if_empty(&self, dir: &str);
    /// The full path of a file, for display.
    fn display(&self, rel: &str) -> String;
}

/// The Library's folder, shared by whoever reads or moves it (`device_library.folder()`, which
/// Python read from the settings on every call): Move… (10 S36) switches it for them all.
#[derive(Debug, Clone)]
pub struct LibraryRoot(Arc<RwLock<PathBuf>>);

impl LibraryRoot {
    pub fn new(folder: impl Into<PathBuf>) -> LibraryRoot {
        LibraryRoot(Arc::new(RwLock::new(folder.into())))
    }

    /// The folder now.
    pub fn get(&self) -> PathBuf {
        self.0.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub(super) fn set(&self, folder: &Path) {
        *self.0.write().unwrap_or_else(|e| e.into_inner()) = folder.to_path_buf();
    }
}

/// [`LibraryFs`] over a real folder.
#[derive(Debug, Clone)]
pub struct DiskFs {
    root: LibraryRoot,
}

impl DiskFs {
    pub fn new(root: impl Into<PathBuf>) -> DiskFs {
        DiskFs {
            root: LibraryRoot::new(root),
        }
    }

    /// The folder, for whoever else reads it or moves the Library ([`Library::move_to`]).
    pub fn root(&self) -> &LibraryRoot {
        &self.root
    }

    fn path(&self, rel: &str) -> PathBuf {
        let mut p = self.root.get();
        for part in rel.split('/').filter(|s| !s.is_empty()) {
            p.push(part);
        }
        p
    }
}

impl LibraryFs for DiskFs {
    fn read(&self, rel: &str) -> io::Result<Option<Vec<u8>>> {
        match std::fs::read(self.path(rel)) {
            Ok(b) => Ok(Some(b)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    fn write(&self, rel: &str, data: &[u8]) -> io::Result<()> {
        use std::sync::atomic::{AtomicU64, Ordering};
        static N: AtomicU64 = AtomicU64::new(0);
        let path = self.path(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut name = path.as_os_str().to_owned();
        name.push(format!(
            ".{}-{}.tmp",
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        ));
        let tmp = PathBuf::from(name);
        let done = std::fs::write(&tmp, data).and_then(|()| std::fs::rename(&tmp, &path));
        if done.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        done
    }

    fn remove_file(&self, rel: &str) -> io::Result<()> {
        std::fs::remove_file(self.path(rel))
    }

    fn exists(&self, rel: &str) -> bool {
        self.path(rel).exists()
    }

    fn size(&self, rel: &str) -> u64 {
        std::fs::metadata(self.path(rel)).map_or(0, |m| m.len())
    }

    fn dirs(&self) -> Vec<String> {
        let Ok(rd) = std::fs::read_dir(self.root.get()) else {
            return Vec::new();
        };
        let mut out: Vec<String> = rd
            .filter_map(|e| e.ok())
            .filter(|e| e.path().is_dir())
            .filter_map(|e| e.file_name().into_string().ok())
            .collect();
        out.sort();
        out
    }

    fn files_below(&self, dir: &str) -> Vec<String> {
        fn walk(base: &PathBuf, cur: &PathBuf, out: &mut Vec<String>) {
            let Ok(rd) = std::fs::read_dir(cur) else {
                return;
            };
            for entry in rd.filter_map(|e| e.ok()) {
                let p = entry.path();
                if p.is_dir() {
                    walk(base, &p, out);
                } else if let Ok(rel) = p.strip_prefix(base) {
                    let parts: Vec<String> = rel
                        .components()
                        .map(|c| c.as_os_str().to_string_lossy().into_owned())
                        .collect();
                    out.push(parts.join("/"));
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.root.get(), &self.path(dir), &mut out);
        out.sort();
        out
    }

    fn remove_dir_if_empty(&self, dir: &str) {
        let _ = std::fs::remove_dir(self.path(dir));
    }

    fn display(&self, rel: &str) -> String {
        self.path(rel).to_string_lossy().into_owned()
    }
}
