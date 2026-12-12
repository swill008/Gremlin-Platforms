// SPDX-License-Identifier: GPL-3.0-only

//! The path words of the Device Pack slots: `gremlin.ui.util.to_local_path` (a file URL or a
//! path text to a Windows `Path`), the `pathlib.WindowsPath` parts the slots read (`name`,
//! `suffix`, `with_suffix`, `stem`) and `Path.as_uri`. Pure text; nothing touches the disk.

use gremlin_core::pytext;

/// `" ".join(str(text or "").split())`: the name with white space runs folded to one space.
pub fn fold_spaces(text: &str) -> String {
    text.split(pytext::is_space)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = |b: u8| (b as char).to_digit(16);
            if let (Some(h), Some(l)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `QUrl(text).toLocalFile()` for a `file:` URL on Windows ("" when it is not one).
fn url_to_local_file(text: &str) -> String {
    let lower = text.get(..5).map(|s| s.to_ascii_lowercase());
    if lower.as_deref() != Some("file:") {
        return String::new();
    }
    let mut rest = &text[5..];
    if let Some(at) = rest.find('#') {
        rest = &rest[..at];
    }
    if let Some(at) = rest.find('?') {
        rest = &rest[..at];
    }
    let (host, path) = match rest.strip_prefix("//") {
        Some(after) => match after.find('/') {
            Some(at) => (&after[..at], &after[at..]),
            None => (after, ""),
        },
        None => ("", rest),
    };
    let path = percent_decode(path);
    let host = percent_decode(host).to_lowercase();
    if !host.is_empty() {
        if path.starts_with('/') || path.is_empty() {
            format!("//{host}{path}")
        } else {
            format!("//{host}/{path}")
        }
    } else {
        let chars: Vec<char> = path.chars().collect();
        if chars.len() > 2 && chars[0] == '/' && chars[2] == ':' {
            chars[1..].iter().collect()
        } else {
            path
        }
    }
}

/// `str(WindowsPath(text))`: `/` becomes `\`, repeated separators and `.` parts go, a
/// trailing separator goes; nothing left is `.`.
pub fn win_path(text: &str) -> String {
    let s = text.replace('/', "\\");
    let chars: Vec<char> = s.chars().collect();
    let mut prefix = String::new();
    let mut rest: &str = &s;
    if chars.len() >= 2 && chars[1] == ':' && chars[0].is_alphabetic() {
        prefix.push_str(&s[..chars[0].len_utf8() + 1]);
        rest = &s[chars[0].len_utf8() + 1..];
    } else if s.starts_with("\\\\") && !s.starts_with("\\\\\\") {
        let mut it = s[2..].splitn(3, '\\');
        let server = it.next().unwrap_or("");
        let share = it.next().unwrap_or("");
        let tail = it.next().unwrap_or("");
        if !server.is_empty() && !share.is_empty() {
            let prefix = format!("\\\\{server}\\{share}");
            return join_parts(&prefix, true, tail);
        }
    }
    let rooted = rest.starts_with('\\');
    join_parts(&prefix, rooted, rest)
}

fn join_parts(prefix: &str, rooted: bool, rest: &str) -> String {
    let parts: Vec<&str> = rest
        .split('\\')
        .filter(|p| !p.is_empty() && *p != ".")
        .collect();
    let mut out = prefix.to_owned();
    if rooted {
        out.push('\\');
    }
    out.push_str(&parts.join("\\"));
    if out.is_empty() {
        ".".to_owned()
    } else {
        out
    }
}

/// `to_local_path(text)` as the path text: "" and a `file:` URL with no local file are `.`.
pub fn to_local_path(text: &str) -> String {
    let text = pytext::strip(text);
    if text.is_empty() {
        return ".".to_owned();
    }
    if text.starts_with("file:") {
        let local = url_to_local_file(text);
        return if local.is_empty() {
            ".".to_owned()
        } else {
            win_path(&local)
        };
    }
    win_path(text)
}

/// `Path.name` of a path text made by [`win_path`].
pub fn name_of(path: &str) -> String {
    if path == "." {
        return String::new();
    }
    let mut tail = path.rsplit('\u{5c}').next().unwrap_or("");
    // A drive with no root (`C:x`): the drive is not part of the name.
    let chars: Vec<char> = tail.chars().collect();
    if !path.contains('\u{5c}') && chars.len() >= 2 && chars[1] == ':' && chars[0].is_alphabetic() {
        tail = &tail[chars[0].len_utf8() + 1..];
    }
    tail.to_owned()
}

/// `Path.suffix`.
pub fn suffix_of(path: &str) -> String {
    let name = name_of(path);
    match name.rfind('.') {
        Some(i) if i > 0 && i < name.len() - 1 => name[i..].to_owned(),
        _ => String::new(),
    }
}

/// `Path.stem`.
pub fn stem_of(path: &str) -> String {
    let name = name_of(path);
    let suffix = suffix_of(path);
    name[..name.len() - suffix.len()].to_owned()
}

/// `Path.with_suffix(new)` (the name is not empty).
pub fn with_suffix(path: &str, new: &str) -> String {
    let name = name_of(path);
    let stem = stem_of(path);
    let parent = &path[..path.len() - name.len()];
    format!("{parent}{stem}{new}")
}

/// `dir / name`.
pub fn join(dir: &str, name: &str) -> String {
    win_path(&format!("{dir}\\{name}"))
}

fn quote(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-' | b'~' | b'/') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// `Path.as_uri()` of an absolute Windows path, or the `ValueError` text.
pub fn as_uri(path: &str) -> Result<String, String> {
    let chars: Vec<char> = path.chars().collect();
    if chars.len() >= 3 && chars[1] == ':' && chars[2] == '\\' {
        let posix = path[2..].replace('\\', "/");
        return Ok(format!("file:///{}{}", &path[..2], quote(&posix)));
    }
    if let Some(unc) = path.strip_prefix("\\\\") {
        return Ok(format!("file://{}", quote(&unc.replace('\\', "/"))));
    }
    Err("relative path can't be expressed as a file URI".to_owned())
}
