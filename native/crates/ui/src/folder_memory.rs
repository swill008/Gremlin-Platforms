// SPDX-License-Identifier: GPL-3.0-only

//! MAIN-HOSTS (J3): the last folder used for each kind of file (`gremlin/ui/folder_memory.py`,
//! 01 S143, D-01-SHARED-PIECES) as Qt-free rules. Every file and folder chooser
//! (`qml/FilePicker.qml`) opens where the user last picked that kind of file; the map of kind
//! to local folder is the setting global/internal/last-folders, through a [`FolderStore`].
//! The `FolderMemory` QML object (`folder_memory_model.rs`) adds Qt's URL handling.

use gremlin_core::file_refs::Places;
use serde_json::{Map, Value};

/// `KINDS`.
pub const KINDS: [&str; 10] = [
    "device",
    "picture",
    "profile",
    "script",
    "export",
    "module-file",
    "log",
    "diagnostics",
    "template",
    "other",
];

/// The setting global/internal/last-folders (`ensure()` registers it with what it holds).
pub trait FolderStore: Send + Sync {
    /// The map now (`{}` when the setting holds no dictionary).
    fn folders(&self) -> Map<String, Value>;
    /// `cfg.set(SECTION, GROUP, KEY, folders)`.
    fn set_folders(&self, folders: Map<String, Value>);
    /// The folders whose names a path in a device file hides (`<user>`, `<profiles>`), as
    /// they are on this PC (05 S184).
    fn places(&self) -> Places;
}

/// `os.path.normpath(path)` on Windows: separators made `\`, `.` and `..` parts folded; a
/// relative path stays relative.
pub fn normpath(path: &str) -> String {
    if path.is_empty() {
        return ".".to_owned();
    }
    let text = path.replace('/', "\\");
    let (prefix, rest) = if let Some(unc) = text.strip_prefix("\\\\") {
        let mut parts = unc.splitn(3, '\\');
        let server = parts.next().unwrap_or("");
        let share = parts.next().unwrap_or("");
        let after = parts.next().unwrap_or("");
        (format!("\\\\{server}\\{share}"), format!("\\{after}"))
    } else if text.len() >= 2 && text.as_bytes()[1] == b':' {
        (text[..2].to_owned(), text[2..].to_owned())
    } else {
        (String::new(), text.clone())
    };
    let rooted = rest.starts_with('\\');
    let mut parts: Vec<&str> = Vec::new();
    for part in rest.split('\\') {
        match part {
            "" | "." => {}
            ".." => {
                if parts.last().is_some_and(|p| *p != "..") {
                    parts.pop();
                } else if !rooted {
                    parts.push("..");
                }
            }
            other => parts.push(other),
        }
    }
    let body = parts.join("\\");
    let out = format!("{prefix}{}{body}", if rooted { "\\" } else { "" });
    if out.is_empty() {
        ".".to_owned()
    } else {
        out
    }
}

/// `_local_path(url)`: a local path from a file URL or a plain path; "" for another URL.
/// `local_file` is Qt's `QUrl(url).toLocalFile()` when the URL is a local file, else `None`.
pub fn local_path(url: &str, local_file: &dyn Fn(&str) -> Option<String>) -> String {
    let url = gremlin_core::pytext::strip(url);
    if url.is_empty() {
        return String::new();
    }
    if let Some(local) = local_file(url) {
        return normpath(&local);
    }
    if url.contains("://") {
        return String::new();
    }
    normpath(url)
}

/// `_folder_of(path)`: the folder itself, or the folder a (possibly new) file goes in.
pub fn folder_of(path: &str) -> String {
    let is_dir = |p: &str| !p.is_empty() && std::path::Path::new(p).is_dir();
    if is_dir(path) {
        return path.to_owned();
    }
    let parent = crate::main_window::backend::ntpath_dirname(path);
    if is_dir(&parent) {
        parent
    } else {
        String::new()
    }
}

/// The folder Link… opens in for a path as the file gave it: where that file would be on
/// this PC; "" when that folder isn't here (the chooser then opens where it last did) (05 S184).
pub fn link_folder(store: &dyn FolderStore, path: &str) -> String {
    folder_of(&store.places().show(path))
}

/// `last_folder(kind)`: the remembered folder as a local path; "" for an unknown kind, none
/// yet, or a folder that no longer exists.
pub fn last_folder(store: &dyn FolderStore, kind: &str) -> String {
    if !KINDS.contains(&kind) {
        return String::new();
    }
    match store.folders().get(kind) {
        Some(Value::String(stored))
            if !stored.is_empty() && std::path::Path::new(stored).is_dir() =>
        {
            stored.clone()
        }
        _ => String::new(),
    }
}

/// `remember(kind, url)`: keeps the folder of a picked file or folder for its kind.
pub fn remember(
    store: &dyn FolderStore,
    kind: &str,
    url: &str,
    local_file: &dyn Fn(&str) -> Option<String>,
) -> bool {
    if !KINDS.contains(&kind) {
        log::warn!(target: "system", "Unknown file kind '{kind}' not remembered");
        return false;
    }
    let folder = folder_of(&local_path(url, local_file));
    if folder.is_empty() {
        return false;
    }
    let mut folders = store.folders();
    if folders.get(kind).and_then(Value::as_str) == Some(folder.as_str()) {
        return true;
    }
    folders.insert(kind.to_owned(), Value::String(folder));
    store.set_folders(folders);
    true
}

#[cfg(test)]
#[cfg(feature = "qt_base")] // its one test reads `file:` text (Qt)
mod tests;
