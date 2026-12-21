// SPDX-License-Identifier: GPL-3.0-only

//! The texts the window shows: sizes, counts, dates, state labels, device and setup lines.

use gremlin_core::modules::guid_key;
use gremlin_core::pytext;
use serde_json::{json, Value};

use crate::device_library_window::{
    get, get_or, int_or_zero, py_int, py_str, s, str_or_empty, truthy,
};

/// A size on disk for the status bar, e.g. "48 MB" (`size_text`).
pub fn size_text(count: i64) -> String {
    if count < 1024 {
        return format!("{count} bytes");
    }
    let mut size = count as f64;
    for unit in ["KB", "MB", "GB"] {
        size /= 1024.0;
        if size < 1024.0 || unit == "GB" {
            return if size >= 10.0 {
                format!("{size:.0} {unit}")
            } else {
                format!("{size:.1} {unit}")
            };
        }
    }
    String::new()
}

/// "No configurations" / "1 configuration" / "N configurations" (10 S72, S74).
pub fn count_text(count: i64) -> String {
    match count {
        0 => "No configurations".to_owned(),
        1 => "1 configuration".to_owned(),
        n => format!("{n} configurations"),
    }
}

/// `STATE_LABELS.get(state, state)`.
pub fn state_label(state: &Value) -> Value {
    match state.as_str() {
        Some("connected") => json!("Connected"),
        Some("not_connected") => json!("Not connected"),
        Some("deleted") => json!("Deleted"),
        Some("builtin") => json!("Built-in input"),
        _ => state.clone(),
    }
}

/// `QUrl.fromLocalFile(path).toString()` for the paths the Library holds: native separators
/// become "/", a drive path or a "//server/share" path becomes a file URL, a relative path is
/// "file:" plus the path; `"#%<>?[]^` and the backtick, braces and bar are percent-encoded
/// (checked against Qt for every printable ASCII character, `testdata/golden.json`).
pub fn qurl_from_local_file(path: &str) -> String {
    if path.is_empty() {
        return String::new();
    }
    let p = path.replace('\\', "/");
    let enc = |text: &str| {
        let mut out = String::new();
        for c in text.chars() {
            if matches!(
                c,
                '"' | '#' | '%' | '<' | '>' | '?' | '[' | ']' | '^' | '`' | '{' | '|' | '}'
            ) {
                out.push_str(&format!("%{:02X}", c as u32));
            } else {
                out.push(c);
            }
        }
        out
    };
    if let Some(rest) = p.strip_prefix("//") {
        let (host, tail) = rest.split_once('/').map_or((rest, ""), |(h, t)| (h, t));
        let tail = if tail.is_empty() && !rest.contains('/') {
            String::new()
        } else {
            format!("/{tail}")
        };
        return format!("file://{}{}", host, enc(&tail));
    }
    let mut it = p.chars();
    let drive = matches!((it.next(), it.next()), (Some(a), Some(':')) if a.is_ascii_alphabetic());
    if p.starts_with('/') {
        format!("file://{}", enc(&p))
    } else if drive {
        format!("file:///{}", enc(&p))
    } else {
        format!("file:{}", enc(&p))
    }
}

/// `fileUrl(path)`: "" for no path.
pub fn file_url(path: &str) -> String {
    qurl_from_local_file(path)
}

/// A picture for an Image: a URL is kept; a file path (with an optional "?t=" stamp) becomes a
/// file URL (`_image_url`).
pub fn image_url(value: &str) -> String {
    if value.is_empty()
        || value.contains("://")
        || value.starts_with("qrc:")
        || value.starts_with("file:")
    {
        return value.to_owned();
    }
    match value.split_once('?') {
        Some((path, query)) if !query.is_empty() => {
            format!("{}?{query}", qurl_from_local_file(path))
        }
        _ => qurl_from_local_file(path_of(value)),
    }
}

/// `value.partition("?")[0]`.
fn path_of(value: &str) -> &str {
    value.split('?').next().unwrap_or("")
}

fn chars_prefix(text: &str, n: usize) -> String {
    text.chars().take(n).collect()
}

/// `(at or "")[:10]`.
pub fn date(at: Option<&Value>) -> String {
    chars_prefix(at.and_then(Value::as_str).unwrap_or(""), 10)
}

/// `(at or "")[:16].replace("T", " ")`.
pub fn date_time(at: Option<&Value>) -> String {
    chars_prefix(at.and_then(Value::as_str).unwrap_or(""), 16).replace('T', " ")
}

/// S8: "32 buttons, 6 axes, 1 hat" ("" when not known) (`inputs_text`). A count Python's
/// `int()` can't read gives "" (the model's `try` around the call).
pub fn inputs_text(counts: Option<&Value>) -> String {
    let Some(counts) = counts.filter(|c| truthy(Some(c))) else {
        return String::new();
    };
    let mut words = Vec::new();
    for (key, one, many) in [
        ("buttons", "button", "buttons"),
        ("axes", "axis", "axes"),
        ("hats", "hat", "hats"),
    ] {
        let Some(n) = int_or_zero(counts, key) else {
            return String::new();
        };
        words.push(if n == 0 {
            format!("no {many}")
        } else {
            format!("{n} {}", if n == 1 { one } else { many })
        });
    }
    words.join(", ")
}

/// A few characters of a device id, to tell twins apart (`_short_id`).
pub fn short_id(guid: &Value) -> String {
    let text = if truthy(Some(guid)) {
        py_str(guid)
    } else {
        String::new()
    };
    gremlin_core::library::short_id(&text)
}

/// The row icon of a built-in input (10 S6): "keyboard" for Keyboard, "" for the rest.
pub fn built_in_icon(dev: &Value) -> String {
    if !truthy(get(dev, "builtIn")) {
        return String::new();
    }
    let guid = guid_key(&get(dev, "guid").map_or_else(String::new, |g| {
        if truthy(Some(g)) {
            py_str(g)
        } else {
            String::new()
        }
    }));
    let keyboard = guid_key(gremlin_core::event::UUID_KEYBOARD);
    let name = pytext::casefold(&s(dev, "name", ""));
    if guid == keyboard || (guid.is_empty() && name == "keyboard") {
        "keyboard".to_owned()
    } else {
        String::new()
    }
}

/// The device's name, with its short id when another device has the same name (`names` are the
/// casefolded names of every device) (`_twin_label`).
pub fn twin_label(dev: &Value, names: &[String]) -> String {
    let name = s(dev, "name", "");
    let short = short_id(&get_or(dev, "guid", json!("")));
    let same = names
        .iter()
        .filter(|n| **n == pytext::casefold(&name))
        .count();
    if !short.is_empty() && same > 1 {
        format!("{name} [{short}]")
    } else {
        name
    }
}

/// "a", "a and b", "a, b and c" (`_and`).
pub fn and_words(words: &[String]) -> String {
    match words {
        [] => String::new(),
        [one] => one.clone(),
        _ => format!(
            "{} and {}",
            words[..words.len() - 1].join(", "),
            words[words.len() - 1]
        ),
    }
}

/// S30: "Also move Left stick from vJoy 2 to vJoy 1 (swap them)", every other stick on a target
/// vJoy named with its own from and to (`also_move_text`).
pub fn also_move_text(others: &[Value]) -> String {
    let mut groups: Vec<((i64, i64), Vec<String>)> = Vec::new();
    for row in others {
        let (Some(a), Some(b)) = (int_or_zero(row, "vjoy"), int_or_zero(row, "to")) else {
            continue;
        };
        let name = str_or_empty(row, "name");
        let at = match groups.iter().position(|(k, _)| *k == (a, b)) {
            Some(i) => i,
            None => {
                groups.push(((a, b), Vec::new()));
                groups.len() - 1
            }
        };
        let names = &mut groups[at].1;
        if !name.is_empty() && !names.contains(&name) {
            names.push(name);
        }
    }
    let parts: Vec<String> = groups
        .iter()
        .filter(|(_, names)| !names.is_empty())
        .map(|((a, b), names)| format!("{} from vJoy {a} to vJoy {b}", and_words(names)))
        .collect();
    if parts.is_empty() {
        String::new()
    } else {
        format!("Also move {} (swap them)", parts.join(", and "))
    }
}

/// `setup.get("origin") == "autosave" and not setup.get("own")` (`_is_autosave`).
pub fn is_autosave(setup: &Value) -> bool {
    get(setup, "origin").and_then(Value::as_str) == Some("autosave") && !truthy(get(setup, "own"))
}

/// The prefix of a configuration's list row (a device's folding line for its autosaved ones).
pub(super) const FOLD_PREFIX: &str = "fold:";

/// The key of a device's "Autosaved Configurations" line (10 S74).
pub fn fold_key(device_key: &str) -> String {
    format!("{FOLD_PREFIX}{device_key}")
}

/// When a configuration was saved: its `made`, else the date it came into the Library.
pub(super) fn stamp(setup: &Value) -> Option<&Value> {
    match get(setup, "made") {
        Some(made) if truthy(Some(made)) => Some(made),
        _ => get(setup, "created"),
    }
}

/// "Alex" of a configuration somebody else made ("" for the user's own).
pub(super) fn made_by(setup: &Value) -> String {
    str_or_empty(setup, "madeBy")
}

/// The line under a configuration's title (10 S74): "Saved 2026-12-18 \u{b7} edited since
/// saved", "From Alex \u{b7} created 2026-12-02 \u{b7} imported 2026-12-18", "Saved \u{b7} no
/// name"; an autosaved one shows the time it was kept.
pub fn setup_sub(setup: &Value, edited: bool) -> String {
    if is_autosave(setup) {
        return date_time(stamp(setup));
    }
    let mut parts: Vec<String> = Vec::new();
    if get(setup, "origin").and_then(Value::as_str) == Some("pack") {
        let by = made_by(setup);
        if by.is_empty() {
            parts.push(format!("Created {}", date(stamp(setup))));
        } else {
            parts.push(format!("From {by}"));
            parts.push(format!("created {}", date(stamp(setup))));
        }
        parts.push(format!("imported {}", date(get(setup, "created"))));
    } else if truthy(get(setup, "name")) {
        parts.push(format!("Saved {}", date(stamp(setup))));
    } else {
        parts.push("Saved".to_owned());
        parts.push("no name".to_owned());
    }
    if edited {
        parts.push("edited since saved".to_owned());
    }
    parts.join(" \u{b7} ")
}

/// "Sends to vJoy 1 (38 inputs) and vJoy 2 (4 inputs)" (`_vjoy_text`).
pub fn vjoy_text(vjoys: &Value) -> String {
    let Some(map) = vjoys.as_object() else {
        return String::new();
    };
    let mut items: Vec<(i64, &Value)> = map
        .iter()
        .map(|(k, v)| (py_int(&Value::String(k.clone())).unwrap_or(0), v))
        .collect();
    items.sort_by_key(|(n, _)| *n);
    let parts: Vec<String> = items
        .iter()
        .map(|(number, count)| {
            // `count != 1`: True and 1.0 equal 1; text and null never do.
            let one = match count {
                Value::Bool(b) => *b,
                Value::Number(n) => n.as_f64() == Some(1.0),
                _ => false,
            };
            let plural = if one { "" } else { "s" };
            format!("vJoy {number} ({} input{plural})", py_str(count))
        })
        .collect();
    match parts.as_slice() {
        [] => String::new(),
        [one] => format!("Sends to {one}"),
        _ => format!(
            "Sends to {} and {}",
            parts[..parts.len() - 1].join(", "),
            parts[parts.len() - 1]
        ),
    }
}
