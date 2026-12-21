// SPDX-License-Identifier: GPL-3.0-only

//! Paths and URLs as Python's `WindowsPath` shows them, and the export file's name.

use gremlin_core::pytext;

use crate::device_library_window::SETUP_SUFFIX;

/// A path as Python's `WindowsPath` shows it (`str(Path(text))`): "\" separators, doubled and
/// trailing separators gone, "." parts dropped, "." for an empty path. Returns the text and the
/// last part's name ("" for a root or an empty path).
fn windows_path(text: &str) -> (String, String) {
    let t = text.replace('/', "\\");
    let (drive, rest) = if let Some(unc) = t.strip_prefix("\\\\") {
        let mut parts = unc.splitn(3, '\\');
        let server = parts.next().unwrap_or("");
        let share = parts.next().unwrap_or("");
        let after = parts.next();
        let drive = format!("\\\\{server}\\{share}");
        match after {
            Some(a) => (drive, format!("\\{a}")),
            None => (drive, String::new()),
        }
    } else if t.len() >= 2 && t.as_bytes()[1] == b':' && t.as_bytes()[0].is_ascii_alphabetic() {
        (t[..2].to_owned(), t[2..].to_owned())
    } else {
        (String::new(), t.clone())
    };
    let root = rest.starts_with('\\');
    let comps: Vec<&str> = rest
        .split('\\')
        .filter(|c| !c.is_empty() && *c != ".")
        .collect();
    let name = comps.last().map_or("", |c| c).to_owned();
    let mut out = format!(
        "{drive}{}{}",
        if root { "\\" } else { "" },
        comps.join("\\")
    );
    if out.is_empty() {
        out = ".".to_owned();
    }
    (out, name)
}

/// `str(to_local_path(url))`: a path, or a "file:" URL, as Python's `Path` shows it. Also
/// returns the last part's name.
pub fn to_local_path(path_or_url: &str) -> (String, String) {
    let text = path_or_url.trim();
    if text.is_empty() {
        return windows_path("");
    }
    if text.starts_with("file:") {
        return windows_path(&crate::local_file::local_file(text));
    }
    windows_path(text)
}

/// S14, S44: where an export goes. A picked ".gmap" stays; any other name gets ".gmap" added
/// (`_export_dest`). `None` where Python raises (a path with no name).
pub fn export_dest(url: &str) -> Option<String> {
    let (path, name) = to_local_path(url);
    // Path.suffix: the last "." of the name, unless it is the first or last character.
    let suffix = match name.rfind('.') {
        Some(i) if i > 0 && i + 1 < name.len() => &name[i..],
        _ => "",
    };
    if pytext::lower(suffix) == SETUP_SUFFIX {
        return Some(path);
    }
    if name.is_empty() {
        return None;
    }
    let keep = path.len() - name.len();
    Some(format!("{}{name}{SETUP_SUFFIX}", &path[..keep]))
}
