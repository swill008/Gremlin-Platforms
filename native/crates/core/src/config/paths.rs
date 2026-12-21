// SPDX-License-Identifier: GPL-3.0-only

//! Windows path words: `normalise_path`, `os.path.normpath` and the same-program check.

use super::*;

/// Python `PureWindowsPath(text)` printed again (`str(Path(value))`, what `Path` settings
/// hold after a load): slashes become backslashes, repeated and trailing separators and `.`
/// parts go, an empty path is `.`; a drive, a root and a UNC share (`\\server\share\`) are kept.
pub fn normalise_path(text: &str) -> String {
    let unified = text.replace('/', "\\");
    let (drive, root, rest) = split_windows_root(&unified);
    let parts: Vec<&str> = rest
        .split('\\')
        .filter(|p| !p.is_empty() && *p != ".")
        .collect();
    let mut out = format!("{drive}{root}{}", parts.join("\\"));
    if drive.is_empty() && root.is_empty() && parts.is_empty() {
        out.push('.');
    }
    out
}

/// `ntpath.splitroot` for a path whose slashes are already backslashes, plus pathlib's rule
/// that a UNC drive (`\\server\share`) takes the root separator.
fn split_windows_root(p: &str) -> (String, String, String) {
    let empty = String::new;
    let first = p.chars().next();
    let second = p.chars().nth(1);
    if first == Some('\\') {
        if second == Some('\\') {
            let start = if p
                .get(..8)
                .is_some_and(|h| h.eq_ignore_ascii_case("\\\\?\\UNC\\"))
            {
                8
            } else {
                2
            };
            let Some(index) = p[start..].find('\\').map(|i| i + start) else {
                return (p.to_owned(), empty(), empty());
            };
            let Some(index2) = p[index + 1..].find('\\').map(|i| i + index + 1) else {
                // `\\server\share` with nothing after: pathlib adds the root.
                return finish_unc(p, empty());
            };
            return (
                p[..index2].to_owned(),
                "\\".to_owned(),
                p[index2 + 1..].to_owned(),
            );
        }
        return (empty(), "\\".to_owned(), p[1..].to_owned());
    }
    if second == Some(':') {
        if p.chars().nth(2) == Some('\\') {
            return (p[..2].to_owned(), "\\".to_owned(), p[3..].to_owned());
        }
        return (p[..2].to_owned(), empty(), p[2..].to_owned());
    }
    (empty(), empty(), p.to_owned())
}

fn finish_unc(p: &str, rest: String) -> (String, String, String) {
    // ntpath returns the whole text as the drive; pathlib gives a four-part drive
    // (`\\server\share`) the root separator, and not `\\.\device` / `\\?\device`.
    let pieces = p.split('\\').count();
    let root = if (pieces == 4 && !matches!(p.split('\\').nth(2), Some("?" | "."))) || pieces == 6 {
        "\\"
    } else {
        ""
    };
    (p.to_owned(), root.to_owned(), rest)
}

/// Python `os.path.normpath` on Windows: slashes become backslashes, `.` and empty parts go,
/// `..` removes the part before it (above a root it is dropped, in a relative path it stays),
/// an empty result is `.`.
fn py_normpath(text: &str) -> String {
    let unified = text.replace('/', "\\");
    let (drive, root, rest) = split_windows_root(&unified);
    let mut parts: Vec<&str> = Vec::new();
    for part in rest.split('\\') {
        match part {
            "" | "." => {}
            ".." => {
                if parts.last().is_some_and(|last| *last != "..") {
                    parts.pop();
                } else if root.is_empty() {
                    parts.push("..");
                }
            }
            other => parts.push(other),
        }
    }
    let joined = parts.join("\\");
    if drive.is_empty() && root.is_empty() && joined.is_empty() {
        return ".".to_owned();
    }
    format!("{drive}{root}{joined}")
}

/// Paths name the same program whichever slashes or case were typed (Python `_same_program`).
pub fn same_program(a: &str, b: &str) -> bool {
    fn clean(path: &str) -> String {
        windows_lower(&py_normpath(path.trim())).replace('\\', "/")
    }
    !a.trim().is_empty() && clean(a) == clean(b)
}
