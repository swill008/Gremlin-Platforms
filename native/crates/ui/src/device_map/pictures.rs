// SPDX-License-Identifier: GPL-3.0-only

//! The picture-reference rules of the module store that the Device Mapping Editor's slots use
//! (`gremlin/modules/store.py`: `safe_picture_name`, `picture_ref`, `normal_ref`,
//! `picture_path`, `find_picture`, `_layer_refs`) and Python's `pathlib` name rules they sit on.
//! They belong with the module store once that moves to `core`; they are here so the editor's
//! rules can be tested on their own.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use gremlin_core::device_zip::template::local_path;
use gremlin_core::pytext;
use serde_json::Value;

/// `store.PICTURES`.
pub const PICTURES: &str = "pictures";
/// `store.PICTURE_EXT`.
pub const PICTURE_EXT: [&str; 5] = [".jpg", ".jpeg", ".png", ".webp", ".bmp"];
/// `store.RESERVED`: folders of the program's own, never a device's (lower case).
pub const RESERVED: [&str; 6] = [
    "cache",
    "templates",
    "library",
    "recovery",
    "imported",
    "backup",
];

const BACKSLASH: char = '\u{5c}';

/// `pathlib` `PurePath.suffix` of a file name.
pub fn suffix(name: &str) -> &str {
    match name.rfind('.') {
        Some(i) if i > 0 && i + 1 < name.len() => &name[i..],
        _ => "",
    }
}

/// `pathlib` `PurePath.stem` of a file name.
pub fn stem(name: &str) -> &str {
    match name.rfind('.') {
        Some(i) if i > 0 && i + 1 < name.len() => &name[..i],
        _ => name,
    }
}

/// `Path(text).name` for text with "/" separators (and "\\" on Windows): the last part,
/// "" for no parts.
pub fn path_name(text: &str) -> String {
    let t = text.replace(BACKSLASH, "/");
    let mut parts: Vec<&str> = t
        .split('/')
        .filter(|p| !p.is_empty() && *p != ".")
        .collect();
    // A UNC drive ("//server/share") is no part of the name either.
    if t.starts_with("//") && !t.starts_with("///") {
        let drop = parts.len().min(2);
        parts.drain(..drop);
    }
    // A leading drive ("C:", "C:rel") is not part of the name.
    if let Some(first) = parts.first().copied() {
        let b = first.as_bytes();
        if b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':' {
            if first.len() == 2 {
                parts.remove(0);
            } else {
                parts[0] = &first[2..];
            }
        }
    }
    parts
        .last()
        .map_or_else(String::new, |last| (*last).to_owned())
}

/// `safe_picture_name`: only letters, digits, ".", "_" and "-", always with a picture
/// extension.
pub fn safe_picture_name(name: &str, fallback: &str) -> String {
    let raw = path_name(name);
    if raw.is_empty() {
        return fallback.to_owned();
    }
    let kept: String = raw
        .chars()
        .map(|c| {
            if pytext::is_alnum(c) || "._-".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    let mut out = kept.trim_matches(['.', '_']).to_owned();
    if out.is_empty() {
        out = fallback.to_owned();
    }
    if !PICTURE_EXT.contains(&pytext::lower(suffix(&out)).as_str()) {
        out.push_str(suffix(fallback));
    }
    out
}

/// `picture_ref`: "pictures/<name>".
pub fn picture_ref(name: &str) -> String {
    format!("{PICTURES}/{}", path_name(name))
}

fn is_absolute(text: &str) -> bool {
    Path::new(text).is_absolute()
}

/// `_is_outside_ref`: a `file:` URL or an absolute path.
pub fn is_outside_ref(text: &str) -> bool {
    text.to_lowercase().starts_with("file:") || is_absolute(text)
}

/// `normal_ref`: any stored reference as "pictures/<file name>"; a `file:` URL or an
/// absolute path stays; "" stays.
pub fn normal_ref(stored: &str) -> String {
    let text = pytext::strip(stored);
    if text.is_empty() {
        return String::new();
    }
    if is_outside_ref(text) {
        return text.to_owned();
    }
    let name = path_name(text);
    if name.is_empty() {
        String::new()
    } else {
        picture_ref(&name)
    }
}

/// `picture_path`: where a picture a device folder's module file names is (it may not
/// exist).
pub fn picture_path(folder: &Path, reference: &str) -> PathBuf {
    let text = normal_ref(reference);
    if text.is_empty() {
        return folder.join(PICTURES);
    }
    if text.to_lowercase().starts_with("file:") {
        return local_path(&text);
    }
    if is_absolute(&text) {
        return PathBuf::from(text);
    }
    folder.join(text)
}

/// `find_picture`: the file a stored reference names: in the edit's staged pictures first,
/// then the device folder's, or a `file:` URL / absolute path. None when it is not there.
pub fn find_picture(folder: &Path, stored: &str, staged: Option<&Path>) -> Option<PathBuf> {
    let text = normal_ref(stored);
    if text.is_empty() {
        return None;
    }
    if is_outside_ref(&text) {
        let local = picture_path(folder, &text);
        let shown = local.to_string_lossy();
        return (!shown.is_empty() && shown != "." && local.is_file()).then_some(local);
    }
    if let Some(staged) = staged {
        let candidate = staged.join(path_name(&text));
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    let found = picture_path(folder, &text);
    found.is_file().then_some(found)
}

/// `_layer_refs`: the pictures a document's picture layers name (also inside groups).
pub fn layer_refs(doc: &Value) -> BTreeSet<String> {
    fn walk(value: &Value, out: &mut BTreeSet<String>) {
        match value {
            Value::Object(map) => {
                if is_picture(map) {
                    out.insert(
                        pytext::strip(&gremlin_core::py_repr::value_str(&map["src"])).to_owned(),
                    );
                }
                for inner in map.values() {
                    walk(inner, out);
                }
            }
            Value::Array(items) => items.iter().for_each(|i| walk(i, out)),
            _ => {}
        }
    }
    let mut refs = BTreeSet::new();
    if let Some(nodes) = doc.get("nodes") {
        walk(nodes, &mut refs);
    }
    refs.remove("");
    refs
}

/// `_is_picture` (`hardware_profile`): a map item that shows a picture file.
pub fn is_picture(value: &serde_json::Map<String, Value>) -> bool {
    let kind = value.get("shape").and_then(Value::as_str) == Some("image")
        || value.get("kind").and_then(Value::as_str) == Some("image");
    kind && super::pynum::truthy(value.get("src"))
}
