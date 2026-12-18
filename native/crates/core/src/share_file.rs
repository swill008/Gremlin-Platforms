// SPDX-License-Identifier: GPL-3.0-only

//! The last step of both exports (08 S138): a device file as it may leave this PC. Nothing in
//! it names the user, an image has no hidden details, and the Library's exact copy of the
//! folder stays here.

use serde_json::Value;

use crate::device_zip::{dumps_indent2, EXACT_ENTRY, GMAP_JSON, PICTURES, WIRES_ENTRY};
use crate::file_refs::Places;
use crate::pack_refs::{rewrite, FileMoves, RefMoves};
use crate::stores::PackMembers;

/// Keys whose text the user typed or the program shows as a name. Their text is never a path
/// the program uses, so it is never changed, even when it looks like one.
const FREE_TEXT: [&str; 13] = [
    "name",
    "device",
    "deviceName",
    "note",
    "notes",
    "madeBy",
    "author",
    "title",
    "label",
    "description",
    "comment",
    "text",
    "tooltip",
];

/// The device file `data`, fit to give to somebody else; `Err` says why it can't be made.
/// Cleaning a clean file gives the same bytes.
pub fn clean(data: &[u8], places: &Places) -> Result<Vec<u8>, String> {
    let pack = PackMembers::read(data).map_err(|e| {
        let why = e.to_string();
        why.strip_prefix("pack: ").unwrap_or(&why).to_owned()
    })?;
    let mut changed = false;
    let mut members = Vec::with_capacity(pack.members.len());
    for (name, bytes) in pack.members {
        if name.starts_with(EXACT_ENTRY) {
            changed = true;
            continue;
        }
        let cleaned = if name.ends_with(".json") {
            clean_json(&name, &bytes, places)
        } else if name.contains(PICTURES) {
            crate::image_details::strip(&bytes)
        } else {
            bytes.clone()
        };
        changed |= cleaned != bytes;
        members.push((name, cleaned));
    }
    if !changed {
        return Ok(data.to_vec());
    }
    PackMembers { members }.write().map_err(|e| e.to_string())
}

/// A JSON member with every path of the user hidden. The member as it was when it can't be read
/// as JSON, and when nothing in it needs hiding (so its bytes stay the same).
fn clean_json(name: &str, bytes: &[u8], places: &Places) -> Vec<u8> {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return bytes.to_vec();
    };
    let Ok(mut doc) = crate::pyjson::parse(text) else {
        return bytes.to_vec();
    };
    let mut changed = false;
    // The actions of the wires are action blocks: `pack_refs` owns what in one names a file.
    if name == WIRES_ENTRY {
        let moves = RefMoves {
            files: FileMoves {
                hide: Some(places.clone()),
                ..FileMoves::default()
            },
            ..RefMoves::default()
        };
        if let Some(Value::Array(blocks)) = doc.get_mut("actions") {
            for block in blocks {
                if let Value::String(text) = block {
                    let hidden = rewrite(text, &moves);
                    if hidden != *text {
                        *text = hidden;
                        changed = true;
                    }
                }
            }
        }
    }
    hide_paths(&mut doc, "", name == GMAP_JSON, places, &mut changed);
    if !changed {
        return bytes.to_vec();
    }
    let mut out = dumps_indent2(&doc);
    out.push('\n');
    out.into_bytes()
}

/// Hides the user in every string of `value` that is a path. A string is a path when all of it
/// is: a drive letter, a network share or a `file:` address first. Text with a path inside it
/// (a name, a note, anything the user typed) is left alone, and so is any string under a key of
/// [`FREE_TEXT`]. The one exception is the reason a file is damaged (`gmap.json`), which is
/// the program's own text and names the file it couldn't read.
fn hide_paths(value: &mut Value, key: &str, is_head: bool, places: &Places, changed: &mut bool) {
    match value {
        Value::Object(map) => {
            for (k, v) in map.iter_mut() {
                hide_paths(v, k, is_head, places, changed);
            }
        }
        Value::Array(items) => {
            for v in items {
                hide_paths(v, key, is_head, places, changed);
            }
        }
        Value::String(text) => {
            let reason = is_head && key == "damaged";
            if reason || (!FREE_TEXT.contains(&key) && looks_like_path(text)) {
                let hidden = places.hide(text);
                if hidden != *text {
                    *text = hidden;
                    *changed = true;
                }
            }
        }
        _ => {}
    }
}

/// Whether the whole text is a path on this PC or a network share.
fn looks_like_path(text: &str) -> bool {
    let text = text.trim();
    if text.contains(['\n', '\r']) {
        return false;
    }
    let b = text.as_bytes();
    let drive =
        b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'\\' | b'/');
    drive
        || text.starts_with("\\\\")
        || text
            .get(..5)
            .is_some_and(|head| head.eq_ignore_ascii_case("file:"))
}

#[cfg(test)]
#[path = "share_file_tests.rs"]
mod tests;
