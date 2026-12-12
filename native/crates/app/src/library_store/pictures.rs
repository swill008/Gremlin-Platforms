// SPDX-License-Identifier: GPL-3.0-only

//! The module store's picture rules, as the Library's ports use them (the Rust twins of
//! `gremlin/modules/store.py`: `picture_path`, `find_picture`, `_free_picture_name`,
//! `_copy_into`, `copy_pictures`, `background_key`, `device_photo_key`). Pure functions over
//! the disk; the writes go through [`super::LibraryStore`], which is the one writer.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use gremlin_core::device_pack::safe_picture_name;
use gremlin_core::device_zip::{normal_ref, picture_ref};
use serde_json::Value;

/// `store.PICTURES`.
pub const PICTURES: &str = "pictures";
/// `store.DEVICE_PHOTO`.
pub const DEVICE_PHOTO: &str = "device-photo.png";
/// `store.DEVICE_PHOTO_KEY`: the text key of the background picture's header.
pub const DEVICE_PHOTO_KEY: &str = "GremlinBackgroundKey";
/// `store.RENDER_VERSION`.
pub const RENDER_VERSION: u32 = 1;

/// `store._is_outside_ref`.
pub fn is_outside_ref(text: &str) -> bool {
    if text.to_lowercase().starts_with("file:") {
        return true;
    }
    let b = text.as_bytes();
    if text.starts_with("\\\\") || text.starts_with("//") {
        return true;
    }
    b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/')
}

/// `store._local_path`: a `file:` URL as a local path (empty: it names no local file).
fn local_path(text: &str) -> PathBuf {
    let text = text.trim();
    let Some(rest) = text
        .get(..5)
        .filter(|h| h.eq_ignore_ascii_case("file:"))
        .map(|_| &text[5..])
    else {
        return PathBuf::from(text);
    };
    // file:///C:/dir/a%20b.png -> C:/dir/a b.png ; file://host/share -> //host/share
    let (host, path) = match rest.strip_prefix("//") {
        Some(after) => match after.find('/') {
            Some(i) => (&after[..i], &after[i..]),
            None => (after, ""),
        },
        None => ("", rest),
    };
    let decoded = percent_decode(path);
    if !host.is_empty() && !host.eq_ignore_ascii_case("localhost") {
        return PathBuf::from(format!("//{host}{decoded}"));
    }
    // `url2pathname("/C:/dir")` is `C:\dir`.
    let local = if decoded.len() >= 3 && decoded.starts_with('/') && decoded.as_bytes()[2] == b':' {
        &decoded[1..]
    } else {
        decoded.as_str()
    };
    PathBuf::from(local)
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(v) = u8::from_str_radix(&text[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `store.picture_path(path, ref)`: where a picture a device folder's module file names is
/// (it may not exist).
pub fn picture_path(dir: &Path, reference: &str) -> PathBuf {
    let text = normal_ref(reference);
    if text.is_empty() {
        return dir.join(PICTURES);
    }
    if text.to_lowercase().starts_with("file:") {
        return local_path(&text);
    }
    if is_outside_ref(&text) {
        return PathBuf::from(text);
    }
    dir.join(text)
}

/// `store.find_picture(path, stored)` (no staged folder): the file a stored reference
/// names, None when it isn't there.
pub fn find_picture(dir: &Path, stored: &str) -> Option<PathBuf> {
    let text = normal_ref(stored);
    if text.is_empty() {
        return None;
    }
    let found = picture_path(dir, &text);
    if is_outside_ref(&text) {
        let shown = found.to_string_lossy();
        if shown.is_empty() || shown == "." {
            return None;
        }
    }
    found.is_file().then_some(found)
}

/// `store._reserved`: the device's background picture's name.
pub fn reserved(name: &str) -> bool {
    name.to_lowercase() == DEVICE_PHOTO.to_lowercase()
}

/// `store.dir_of_picture`: the device folder whose `pictures/` holds `path`.
pub fn dir_of_picture(path: &Path) -> PathBuf {
    let parent = path.parent().unwrap_or(Path::new(""));
    if parent
        .file_name()
        .is_some_and(|n| n.to_string_lossy() == PICTURES)
    {
        return parent.parent().unwrap_or(Path::new("")).to_path_buf();
    }
    parent.to_path_buf()
}

/// `store._free_picture_name`: a file name for `data` in the first of `places`: `name` when
/// it is free in all of them (or holds the same bytes: `(name, true)`, nothing to write),
/// else `<stem>_<n><ext>`.
pub fn free_picture_name(name: &str, data: &[u8], places: &[PathBuf]) -> (String, bool) {
    let path = Path::new(name);
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ext = path
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    let mut number = 0;
    let mut candidate = name.to_owned();
    loop {
        let mut same = false;
        let mut taken = reserved(&candidate);
        if !taken {
            for place in places {
                let found = place.join(&candidate);
                if found.is_file() {
                    // `reuse_first` is true: a file in the first place is reused too.
                    match fs::read(&found) {
                        Ok(held) if held == data => {
                            same = true;
                            continue;
                        }
                        _ => taken = true,
                    }
                } else if found.exists() {
                    taken = true;
                }
            }
        }
        if !taken {
            return (candidate, same);
        }
        number += 1;
        candidate = format!("{stem}_{number}{ext}");
    }
}

/// A file to write: (name, data).
pub type Write = (String, Vec<u8>);

/// `store._copy_into` without the writes: for each picture `refs` name in device folder
/// `src_dir`, the bytes to put in `dest` under a free name. Returns `{old ref: new ref}` and
/// the files to write (name, data); a missing picture is left out.
pub fn plan_copy(
    src_dir: &Path,
    refs: &[String],
    dest: &Path,
) -> (BTreeMap<String, String>, Vec<Write>) {
    let mut moved = BTreeMap::new();
    let mut writes: Vec<Write> = Vec::new();
    let mut sorted: Vec<String> = refs
        .iter()
        .filter(|r| !r.trim().is_empty())
        .cloned()
        .collect();
    sorted.sort();
    sorted.dedup();
    for reference in sorted {
        if normal_ref(&reference) == picture_ref(DEVICE_PHOTO) {
            continue;
        }
        let Some(src) = find_picture(src_dir, &reference) else {
            continue;
        };
        let Ok(data) = fs::read(&src) else {
            continue;
        };
        let file_name = src
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let name = safe_picture_name(&file_name, &file_name);
        let (name, same) = free_picture_name(&name, &data, &[dest.to_path_buf()]);
        if !same {
            writes.push((name.clone(), data));
        }
        moved.insert(reference, picture_ref(&name));
    }
    (moved, writes)
}

/// `QImageReader(path).text(key)` for a PNG: the `tEXt` / uncompressed `iTXt` chunk text with
/// this key ("" when there is none).
pub fn png_text(data: &[u8], key: &str) -> String {
    const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    if data.len() < 8 || data[..8] != SIGNATURE {
        return String::new();
    }
    let mut at = 8;
    while at + 8 <= data.len() {
        let len = u32::from_be_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]) as usize;
        let kind = &data[at + 4..at + 8];
        let body_end = at + 8 + len;
        if body_end > data.len() {
            break;
        }
        let body = &data[at + 8..body_end];
        match kind {
            b"tEXt" => {
                if let Some(i) = body.iter().position(|b| *b == 0) {
                    if &body[..i] == key.as_bytes() {
                        return body[i + 1..].iter().map(|b| char::from(*b)).collect();
                    }
                }
            }
            b"iTXt" => {
                if let Some(i) = body.iter().position(|b| *b == 0) {
                    if &body[..i] == key.as_bytes() && body.len() > i + 2 && body[i + 1] == 0 {
                        // compression flag 0: language\0 translated\0 text
                        let rest = &body[i + 3..];
                        let mut parts = rest.splitn(3, |b| *b == 0);
                        parts.next();
                        parts.next();
                        if let Some(text) = parts.next() {
                            return String::from_utf8_lossy(text).into_owned();
                        }
                    }
                }
            }
            b"IEND" => break,
            _ => {}
        }
        at = body_end + 4;
    }
    String::new()
}

/// The picture sizes of a background key: `{ref: byte size}` (-1 when missing).
pub fn sizes_of(dir: Option<&Path>, refs: &[String]) -> BTreeMap<String, i64> {
    refs.iter()
        .map(|r| {
            let size = dir
                .and_then(|d| find_picture(d, r))
                .and_then(|p| fs::metadata(p).ok())
                .map(|m| m.len() as i64)
                .unwrap_or(-1);
            (r.clone(), size)
        })
        .collect()
}

/// `store._key_view`: the value without the screen-only keys, at every depth.
pub fn key_view(value: &Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.iter()
                .filter(|(k, _)| {
                    !matches!(k.as_str(), "srcUrl" | "lookUrl" | "selected") && !k.starts_with('_')
                })
                .map(|(k, v)| (k.clone(), key_view(v)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(key_view).collect()),
        other => other.clone(),
    }
}
