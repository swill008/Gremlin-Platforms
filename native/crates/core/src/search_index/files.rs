// SPDX-License-Identifier: GPL-3.0-only

//! Paths and the profile files of the profiles folder.

use super::*;

// ---- paths ---------------------------------------------------------------------------

/// `str(Path(path))` on Windows: one separator kind, no doubled separators, no "."
/// parts, no trailing separator.
pub fn py_path(path: &Path) -> String {
    let text = path.to_string_lossy().replace('/', "\\");
    let (prefix, rest) = if let Some(rest) = text.strip_prefix("\\\\") {
        ("\\\\", rest)
    } else if text.len() >= 2 && text.as_bytes()[1] == b':' {
        let (drive, rest) = text.split_at(2);
        if rest.starts_with('\\') {
            return format!("{drive}\\{}", parts(rest));
        }
        return format!("{drive}{}", parts(rest));
    } else if let Some(rest) = text.strip_prefix('\\') {
        ("\\", rest)
    } else {
        ("", text.as_str())
    };
    let joined = parts(rest);
    if prefix.is_empty() && joined.is_empty() {
        ".".to_owned()
    } else {
        format!("{prefix}{joined}")
    }
}

pub(super) fn parts(text: &str) -> String {
    text.split('\\')
        .filter(|p| !p.is_empty() && *p != ".")
        .collect::<Vec<_>>()
        .join("\\")
}

/// `Path.stem`.
pub(super) fn stem(path: &str) -> String {
    let name = path.rsplit(['\\', '/']).next().unwrap_or(path);
    match name.rfind('.') {
        Some(dot) if dot > 0 && dot + 1 < name.len() => name[..dot].to_owned(),
        _ => name.to_owned(),
    }
}

/// `Path(path_key(path)).is_relative_to(path_key(folder))`.
pub(super) fn is_inside(path: &str, folder: &str) -> bool {
    let (path, folder) = (refs::path_key(path), refs::path_key(folder));
    if folder.is_empty() {
        return false;
    }
    let base = folder.trim_end_matches('\\');
    path == folder || path == base || path.starts_with(&format!("{base}\\"))
}

/// `sorted(folder.rglob("*.xml"))` as Windows matches and orders them (case ignored).
pub(super) fn xml_files(folder: &Path) -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let is_xml = path
                .extension()
                .is_some_and(|e| e.to_string_lossy().eq_ignore_ascii_case("xml"));
            if is_xml {
                out.push(path.clone());
            }
            let real_dir = fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir());
            if real_dir {
                walk(&path, out);
            }
        }
    }
    let mut found = Vec::new();
    walk(folder, &mut found);
    found.sort_by_cached_key(|p| {
        py_path(p)
            .split('\\')
            .map(str::to_lowercase)
            .collect::<Vec<_>>()
    });
    found
}
