// SPDX-License-Identifier: GPL-3.0-only

//! Tools > Device Library (10 Device Library): the window's rules. Moved from
//! `gremlin/ui/device_library_model.py` (`DeviceLibraryModel` and its helpers): everything in
//! it that has no Qt, thread or file work. No Qt.
//!
//! What is here ("rules"): the text helpers (`size_text`, `count_text`, `inputs_text`,
//! `also_move_text`, ...), the list rows ([`Library::rebuild`]: filters, search matches,
//! twins, open and closed devices), the selection ([`Library::pick`]), the device and saved
//! setup details QML reads ([`Library::details`]), the status line, the lookups (find a device,
//! newest setup, the owners' target, Home card key), the Result map ([`result`]) and the
//! cleaning of what QML hands in (`setSettings`, `_moves`, the ticked guids).
//!
//! What is not here ("model/async", parts 2-3): the ticketed worker operations (`_start`,
//! `_now`, `_finish`, `_emit_done`), the replan timers and plans, the History group of Remove
//! from Library, Undo and Redo steps, the size measure thread, the signals and the owner calls
//! behind [`Reads`].
//!
//! Library dicts (`devices()`) are `serde_json::Value` objects, exactly the shapes Python has;
//! every map QML reads keeps Python's key names, key order and value forms (a `str` is a JSON
//! string, an `int` a JSON integer). Python's `dict.get(k, default)` is [`get_or`], `or` is
//! [`truthy`], `str(x)` is [`py_str`], `int(x)` is [`py_int`].

use std::collections::{HashMap, HashSet};

use gremlin_core::library::PARTS;
use gremlin_core::modules::{guid_key, plain_slug};
use gremlin_core::pytext;
use serde_json::{json, Map, Value};

/// The parts' labels (`PART_LABELS`), in `PARTS` order.
pub const PART_LABELS: [(&str, &str); 5] = [
    ("setup", "Setup"),
    ("device_map", "Device Map"),
    ("appearance", "Appearance"),
    ("calibration", "Calibration"),
    ("bindings", "Bindings"),
];
/// The longer labels in a saved setup's details (S11): `_HOLDS_LABELS`.
const HOLDS_LABELS: [(&str, &str); 5] = [
    ("setup", "Setup (claims, friendly names)"),
    ("device_map", "Device Map and background image"),
    ("appearance", "Appearance"),
    ("calibration", "Calibration"),
    ("setup_damaged", "Setup (damaged file, kept as is)"),
];
/// The parts shown in a saved setup's details, in order: `[*PARTS, "setup_damaged"]`.
const HOLDS_ORDER: [&str; 6] = [
    "setup",
    "device_map",
    "appearance",
    "calibration",
    "bindings",
    "setup_damaged",
];
/// The state filters: `FILTERS`.
pub const FILTERS: [&str; 3] = ["connected", "not_connected", "deleted"];
/// A built-in input with no module file and no saved setup (10 S6, item 61).
pub const NOTHING_SAVED: &str =
    "Nothing saved yet. Set it up on its page, then Save Configuration \
to Library\u{2026}, or bring one in with File \u{203a} Import Device\u{2026}";
/// The text of a change that is refused while another runs (`_BUSY_TEXT`).
pub const BUSY_TEXT: &str =
    "Another change is still running. Wait for it to finish, then try again.";
/// A saved setup's file: a ".gmap" device file, nothing else.
pub const SETUP_SUFFIX: &str = ".gmap";
/// The list's share of the divider (S3): its default and its limits.
pub const SPLIT_DEFAULT: f64 = 0.54;
pub const SPLIT_MIN: f64 = 0.15;
pub const SPLIT_MAX: f64 = 0.85;
/// A replan waits this long for the ticks to settle (section 6).
pub const PLAN_SETTLE_MS: u64 = 150;
/// How long a Remove from Library's History group waits for its end.
pub const GROUP_LIMIT_MS: u64 = 60_000;
/// Changes that are not steps for Undo (S53): Undo and Redo themselves.
pub const NOT_STEPS: [&str; 2] = ["undo", "redo"];

// ---- Python value helpers ------------------------------------------------------------------

/// `dict.get(key)`.
pub fn get<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    v.as_object().and_then(|m| m.get(key))
}

/// `dict.get(key, default)`: the value when the key is there, even a null.
pub fn get_or(v: &Value, key: &str, default: Value) -> Value {
    get(v, key).cloned().unwrap_or(default)
}

/// Python truthiness of an optional JSON value (`None` for a missing key).
pub fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|f| f != 0.0),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(o)) => !o.is_empty(),
    }
}

/// `str(x)` of any JSON value, as Python prints it (`None`, `True`, float repr, list and dict
/// repr), by the core owner.
pub fn py_str(v: &Value) -> String {
    gremlin_core::py_repr::value_str(v)
}

/// `str(d.get(key) or "")`.
fn str_or_empty(v: &Value, key: &str) -> String {
    match get(v, key) {
        Some(x) if truthy(Some(x)) => py_str(x),
        _ => String::new(),
    }
}

/// `int(x)`; `None` where Python raises (`ValueError`, `TypeError`).
pub fn py_int(v: &Value) -> Option<i64> {
    match v {
        Value::Bool(b) => Some(i64::from(*b)),
        Value::Number(n) => n.as_i64().or_else(|| {
            n.as_f64()
                .filter(|f| f.is_finite())
                .map(|f| f.trunc() as i64)
        }),
        Value::String(s) => {
            let t = s.trim();
            let digits = t.strip_prefix(['+', '-']).unwrap_or(t);
            if digits.is_empty()
                || digits.starts_with('_')
                || digits.ends_with('_')
                || digits.contains("__")
                || !digits.chars().all(|c| c.is_ascii_digit() || c == '_')
            {
                return None;
            }
            t.replace('_', "").parse().ok()
        }
        _ => None,
    }
}

/// `int(d.get(key) or 0)`.
fn int_or_zero(v: &Value, key: &str) -> Option<i64> {
    match get(v, key) {
        Some(x) if truthy(Some(x)) => py_int(x),
        _ => Some(0),
    }
}

fn s(v: &Value, key: &str, default: &str) -> String {
    get(v, key).map_or_else(|| default.to_owned(), py_str)
}

// ---- Text helpers --------------------------------------------------------------------------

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
const FOLD_PREFIX: &str = "fold:";

/// The key of a device's "Autosaved Configurations" line (10 S74).
pub fn fold_key(device_key: &str) -> String {
    format!("{FOLD_PREFIX}{device_key}")
}

/// When a configuration was saved: its `made`, else the date it came into the Library.
fn stamp(setup: &Value) -> Option<&Value> {
    match get(setup, "made") {
        Some(made) if truthy(Some(made)) => Some(made),
        _ => get(setup, "created"),
    }
}

/// "Alex" of a configuration somebody else made ("" for the user's own).
fn made_by(setup: &Value) -> String {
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

// ---- Paths ---------------------------------------------------------------------------------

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

// ---- Result maps and slot input ------------------------------------------------------------

/// A Result map for QML: always op, ok, error, warnings, notes (`_result`).
pub fn result(op: &str, value: &Value) -> Value {
    let mut out: Map<String, Value> = match value {
        Value::Object(m) => m.clone(),
        other => {
            let mut m = Map::new();
            m.insert("ok".to_owned(), json!(truthy(Some(other))));
            m
        }
    };
    out.insert("op".to_owned(), json!(op));
    out.entry("ok").or_insert(json!(true));
    out.entry("error").or_insert(json!(""));
    for key in ["warnings", "notes"] {
        let list = match out.get(key) {
            Some(Value::Array(a)) => Value::Array(a.clone()),
            Some(Value::String(t)) => {
                Value::Array(t.chars().map(|c| json!(c.to_string())).collect())
            }
            _ => json!([]),
        };
        out.insert(key.to_owned(), list);
    }
    Value::Object(out)
}

/// `min(_SPLIT_MAX, max(_SPLIT_MIN, float(share)))`.
pub fn clamp_split(share: f64) -> f64 {
    SPLIT_MAX.min(SPLIT_MIN.max(share))
}

/// What `setSettings` hands the Library: "keep" at least 1, the known parts, the folder as a
/// local path (`""` for none). `None` where Python raises (a "keep" that is not a number).
pub fn clean_settings(values: &Value) -> Option<Map<String, Value>> {
    let mut clean = Map::new();
    if let Some(keep) = get(values, "keep") {
        clean.insert("keep".to_owned(), json!(py_int(keep)?.max(1)));
    }
    if let Some(parts) = get(values, "default_parts") {
        let kept: Vec<Value> = parts
            .as_array()?
            .iter()
            .filter(|p| p.as_str().is_some_and(|t| PARTS.contains(&t)))
            .cloned()
            .collect();
        clean.insert("default_parts".to_owned(), Value::Array(kept));
    }
    if let Some(folder) = get(values, "folder") {
        let text = match folder.as_str() {
            Some(t) if !t.is_empty() => to_local_path(t).0,
            _ => String::new(),
        };
        clean.insert("folder".to_owned(), json!(text));
    }
    Some(clean)
}

/// `{int(k): int(v)}` (`_moves`), in Python's dict order (a repeated key keeps its first place,
/// the last value). `None` where Python raises.
pub fn moves(moves: &Value) -> Option<Vec<(i64, i64)>> {
    let mut out: Vec<(i64, i64)> = Vec::new();
    if let Some(map) = moves.as_object() {
        for (k, v) in map {
            let key = py_int(&Value::String(k.clone()))?;
            let val = py_int(v)?;
            match out.iter_mut().find(|(a, _)| *a == key) {
                Some(slot) => slot.1 = val,
                None => out.push((key, val)),
            }
        }
    }
    Some(out)
}

/// The ticked guids as the owners take them: `[str(g) for g in guids if str(g)]`.
pub fn clean_guids(guids: &[Value]) -> Vec<String> {
    guids.iter().map(py_str).filter(|g| !g.is_empty()).collect()
}

/// `profilesUsing`, the part before the background read: the open profile's path, and the row
/// to keep (dropped when it has no bindings and the caller did not ask for it always).
pub fn profiles_open_row(row: Option<&Value>, always_open: bool) -> (String, Option<Value>) {
    let Some(row) = row else {
        return (String::new(), None);
    };
    let open_path = if truthy(Some(row)) {
        str_or_empty(row, "path")
    } else {
        String::new()
    };
    let keep = always_open || int_or_zero(row, "actions").unwrap_or(0) != 0;
    (open_path, keep.then(|| row.clone()))
}

/// `profilesUsing`, the Result the background work gives: the open row first, then the saved
/// profiles, each with its path as text.
pub fn profiles_result(row: Option<&Value>, found: &[Value]) -> Value {
    let rows = row.into_iter().chain(found.iter()).map(|p| {
        let mut m = p.as_object().cloned().unwrap_or_default();
        m.insert("path".to_owned(), json!(s(p, "path", "")));
        Value::Object(m)
    });
    json!({"ok": true, "profiles": Value::Array(rows.collect())})
}

/// The Library's `removal_plan` failing: what is still known (`removalPlan`).
pub fn removal_plan_fallback(dev: Option<&Value>) -> Value {
    json!({"module_file": dev.map_or_else(String::new, |d| s(d, "module", ""))})
}

/// `partList`: the parts, in the order they are shown.
pub fn part_list() -> Value {
    Value::Array(
        PART_LABELS
            .iter()
            .map(|(k, l)| json!({"key": k, "label": l}))
            .collect(),
    )
}

// ---- The reads the rules ask the owners for ------------------------------------------------

/// What the model reads from the Library's owner (`api.library`). Each returns `None` where
/// the owner has no such function, gave nothing or raised (Python logs and goes on with "").
pub trait Reads {
    /// `library.search(text)`: the keys of the matching devices and saved setups. `None`: it
    /// failed (the matches are then empty).
    fn search(&mut self, text: &str) -> Option<Vec<String>>;
    /// `library.inputs(key)`: the counts of buttons, axes and hats.
    fn inputs(&mut self, key: &str) -> Option<Value>;
    /// `library.photo(key)`: a saved setup's photo path.
    fn photo(&mut self, key: &str) -> Option<String>;
    /// `library.device_photo(folder)`: a module's shown picture, a path or a URL.
    fn device_photo(&mut self, folder: &str) -> Option<String>;
    /// `library.note_seen(changed)` (`_note_seen`): told in `refresh` before the rows are
    /// rebuilt, as Python tells it. The default tells nothing.
    fn note_seen(&mut self, _changed: &[String]) {}
    /// `library.edited(device_key)` (10 S82): `{setup, module, bindings}` of the device's
    /// active configuration when the stick was edited since, `{}` when not. The default
    /// knows of no edits.
    fn edited(&mut self, _device_key: &str) -> Option<Value> {
        None
    }
}

// ---- The list's state ----------------------------------------------------------------------

/// What the model keeps for the list, the selection and the details, and every rule on it.
#[derive(Debug, Clone)]
pub struct Library {
    pub devices: Vec<Value>,
    pub settings: Map<String, Value>,
    pub open: HashSet<String>,
    pub selected: String,
    pub picked: Vec<String>,
    /// The state filters and "autosaves", in `FILTERS` order.
    pub filters: Vec<(String, bool)>,
    pub search: String,
    pub matches: Option<HashSet<String>>,
    pub size: Option<i64>,
    pub seen: HashSet<String>,
    pub rows: Vec<Value>,
    /// A change is running: `refresh` waits for it.
    pub busy: bool,
    inputs: HashMap<String, String>,
    photos: HashMap<String, String>,
    thumbs: HashMap<String, String>,
    /// Device key -> its active configuration was edited since it was saved.
    edits: HashMap<String, bool>,
}

impl Default for Library {
    fn default() -> Self {
        Self::new()
    }
}

impl Library {
    pub fn new() -> Library {
        let mut settings = Map::new();
        settings.insert("keep".to_owned(), json!(10));
        settings.insert("default_parts".to_owned(), json!([]));
        settings.insert("folder".to_owned(), json!(""));
        Library {
            devices: Vec::new(),
            settings,
            open: HashSet::new(),
            selected: String::new(),
            picked: Vec::new(),
            filters: FILTERS.iter().map(|f| ((*f).to_owned(), true)).collect(),
            search: String::new(),
            matches: None,
            size: None,
            seen: HashSet::new(),
            rows: Vec::new(),
            busy: false,
            inputs: HashMap::new(),
            photos: HashMap::new(),
            thumbs: HashMap::new(),
            edits: HashMap::new(),
        }
    }

    fn filter(&self, name: &str) -> Option<bool> {
        self.filters
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, on)| *on)
    }

    fn key_of(item: &Value) -> String {
        s(item, "key", "")
    }

    fn setups_of(dev: &Value) -> Vec<Value> {
        get(dev, "setups")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    }

    /// Reads the Library again (`refresh`): `devices` and `settings` are what the owner gave
    /// (`None`: it failed; a failed list is empty, failed settings are kept). Returns the guids
    /// to tell the Library as seen (the plugged-in sticks when that set changed, with the
    /// ones just unplugged), or `None` when the set did not change. While a change runs
    /// (`busy`) nothing happens and `None` comes back.
    pub fn refresh(
        &mut self,
        devices: Option<Vec<Value>>,
        settings: Option<Map<String, Value>>,
        reads: &mut dyn Reads,
    ) -> Option<Vec<String>> {
        if self.busy {
            return None;
        }
        self.devices = devices.unwrap_or_default();
        if let Some(settings) = settings {
            self.settings = settings;
        }
        if !self.search.is_empty() {
            self.matches = Some(self.search_keys(&self.search.clone(), reads));
        }
        let mut keys: HashSet<String> = HashSet::new();
        for dev in &self.devices {
            keys.insert(Self::key_of(dev));
            for setup in Self::setups_of(dev) {
                keys.insert(Self::key_of(&setup));
                if is_autosave(&setup) {
                    keys.insert(fold_key(&Self::key_of(dev)));
                }
            }
        }
        self.open.retain(|k| keys.contains(k));
        if !self.selected.is_empty() && !keys.contains(&self.selected) {
            self.selected.clear();
        }
        self.picked.retain(|k| keys.contains(k));
        if !self.selected.is_empty() && !self.picked.contains(&self.selected) {
            self.picked = vec![self.selected.clone()];
        }
        self.inputs.clear();
        self.photos.clear();
        self.thumbs.clear();
        self.edits.clear();
        let noted = self.note_seen();
        if let Some(changed) = &noted {
            reads.note_seen(changed);
        }
        self.rebuild(reads);
        noted
    }

    /// `_note_seen`: the sticks plugged in now; the guids to tell the Library when the set
    /// changed (sorted, with the ones just unplugged).
    pub fn note_seen(&mut self) -> Option<Vec<String>> {
        let now: HashSet<String> = self
            .devices
            .iter()
            .filter(|d| get(d, "state").and_then(Value::as_str) == Some("connected"))
            .filter(|d| truthy(get(d, "guid")))
            .map(|d| s(d, "guid", ""))
            .collect();
        if now == self.seen {
            return None;
        }
        let mut changed: Vec<String> = now.union(&self.seen).cloned().collect();
        changed.sort();
        self.seen = now;
        Some(changed)
    }

    fn search_keys(&self, text: &str, reads: &mut dyn Reads) -> HashSet<String> {
        reads
            .search(text)
            .map(|v| v.into_iter().collect())
            .unwrap_or_default()
    }

    fn inputs_of(&mut self, key: &str, reads: &mut dyn Reads) -> String {
        if !self.inputs.contains_key(key) {
            let text = inputs_text(reads.inputs(key).as_ref());
            self.inputs.insert(key.to_owned(), text);
        }
        self.inputs[key].clone()
    }

    fn photo_of(&mut self, key: &str, reads: &mut dyn Reads) -> String {
        if !self.photos.contains_key(key) {
            let path = reads.photo(key).unwrap_or_default();
            self.photos.insert(key.to_owned(), path);
        }
        self.photos[key].clone()
    }

    /// A device row's small picture (S6): its module's shown picture as a URL, "" for none.
    fn thumb_of(&mut self, folder: &str, reads: &mut dyn Reads) -> String {
        if folder.is_empty() {
            return String::new();
        }
        if !self.thumbs.contains_key(folder) {
            let url = reads
                .device_photo(folder)
                .map(|p| image_url(&p))
                .unwrap_or_default();
            self.thumbs.insert(folder.to_owned(), url);
        }
        self.thumbs[folder].clone()
    }

    /// The device's active configuration was edited since it was saved (10 S82): asked of
    /// the owner once per read of the Library.
    fn edited_of(&mut self, dev: &Value, reads: &mut dyn Reads) -> bool {
        let active = str_or_empty(dev, "active");
        if active.is_empty() {
            return false;
        }
        let key = Self::key_of(dev);
        if !self.edits.contains_key(&key) {
            let got = reads.edited(&key).unwrap_or(Value::Null);
            let edited = str_or_empty(&got, "setup") == active
                && (truthy(get(&got, "module")) || truthy(get(&got, "bindings")));
            self.edits.insert(key.clone(), edited);
        }
        self.edits[&key]
    }

    /// Rebuilds the rows (`_rebuild`): state filters (never on built-in inputs), the search
    /// matches (a matching configuration opens its device, a matching autosaved one also the
    /// device's fold), open devices listing their configurations and, under them, the folding
    /// line of the autosaved ones (10 S74).
    pub fn rebuild(&mut self, reads: &mut dyn Reads) {
        let mut rows: Vec<Value> = Vec::new();
        let names: Vec<String> = self
            .devices
            .iter()
            .map(|d| pytext::casefold(&s(d, "name", "")))
            .collect();
        let devices = self.devices.clone();
        for dev in &devices {
            let state = get_or(dev, "state", json!("not_connected"));
            let built_in = truthy(get(dev, "builtIn"));
            let state_on = state
                .as_str()
                .is_none_or(|n| self.filter(n).unwrap_or(true));
            if !built_in && !state_on {
                continue;
            }
            let mut setups = Self::setups_of(dev);
            let key = Self::key_of(dev);
            let mut opened = self.open.contains(&key);
            let mut fold_hit = false;
            if let Some(matches) = &self.matches {
                let hits: Vec<Value> = setups
                    .iter()
                    .filter(|st| matches.contains(&Self::key_of(st)))
                    .cloned()
                    .collect();
                if !matches.contains(&key) {
                    if hits.is_empty() {
                        continue;
                    }
                    setups = hits.clone();
                }
                opened = opened || !hits.is_empty();
                fold_hit = hits.iter().any(is_autosave);
            }
            let count = Self::setups_of(dev)
                .iter()
                .filter(|st| !is_autosave(st))
                .count() as i64;
            let module = if truthy(get(dev, "module")) {
                s(dev, "module", "")
            } else {
                String::new()
            };
            let section = if built_in { "builtin" } else { "" };
            rows.push(json!({
                "kind": "device",
                "key": key,
                "device": key,
                "name": get_or(dev, "name", json!("")),
                "label": twin_label(dev, &names),
                "description": get_or(dev, "description", json!("")),
                "state": state,
                "stateLabel": state_label(&state),
                "count": count,
                "countText": count_text(count),
                "open": opened,
                "hasChildren": !Self::setups_of(dev).is_empty(),
                "builtIn": built_in,
                "icon": built_in_icon(dev),
                "photo": self.thumb_of(&module, reads),
                "section": section,
            }));
            if !opened {
                continue;
            }
            let active = str_or_empty(dev, "active");
            let edited = self.edited_of(dev, reads);
            let (autosaved, own): (Vec<Value>, Vec<Value>) =
                setups.into_iter().partition(is_autosave);
            let row_of = |setup: &Value| {
                let setup_key = Self::key_of(setup);
                let is_active = !active.is_empty() && setup_key == active;
                let name = str_or_empty(setup, "name");
                json!({
                    "kind": "setup",
                    "key": setup_key,
                    "device": key,
                    "name": name,
                    "title": str_or_empty(setup, "title"),
                    "unnamed": name.is_empty(),
                    "description": get_or(setup, "description", json!("")),
                    "sub": setup_sub(setup, is_active && edited),
                    "date": date(stamp(setup)),
                    "active": is_active,
                    "edited": is_active && edited,
                    "autosave": is_autosave(setup),
                    "state": state,
                    "builtIn": built_in,
                    "section": section,
                })
            };
            rows.extend(own.iter().map(row_of));
            if autosaved.is_empty() {
                continue;
            }
            let fold = fold_key(&key);
            let fold_open = fold_hit || self.open.contains(&fold);
            rows.push(json!({
                "kind": "fold",
                "key": fold,
                "device": key,
                "label": format!("Autosaved Configurations ({})", autosaved.len()),
                "date": date(stamp(&autosaved[0])),
                "open": fold_open,
                "state": state,
                "builtIn": built_in,
                "section": section,
            }));
            if fold_open {
                rows.extend(autosaved.iter().map(row_of));
            }
        }
        self.rows = rows;
    }

    /// `_device(key)`.
    pub fn device(&self, key: &str) -> Option<&Value> {
        self.devices.iter().find(|d| Self::key_of(d) == key)
    }

    /// `_setup(key)`: the device and the saved setup.
    pub fn setup(&self, key: &str) -> Option<(&Value, Value)> {
        for dev in &self.devices {
            for setup in Self::setups_of(dev) {
                if Self::key_of(&setup) == key {
                    return Some((dev, setup));
                }
            }
        }
        None
    }

    /// `_kind(key)`.
    pub fn kind(&self, key: &str) -> &'static str {
        if self.device(key).is_some() {
            "device"
        } else {
            "setup"
        }
    }

    // | List and selection

    /// `toggleOpen`: a device, or a device's "Autosaved Configurations" line (a fold key).
    pub fn toggle_open(&mut self, key: &str, reads: &mut dyn Reads) {
        if !self.open.remove(key) {
            self.open.insert(key.to_owned());
        }
        self.rebuild(reads);
    }

    /// `setAllOpen`: View > Expand All / Collapse All. The autosaved lines stay as they are
    /// when everything opens.
    pub fn set_all_open(&mut self, on: bool, reads: &mut dyn Reads) {
        if on {
            let with_setups: Vec<String> = self
                .devices
                .iter()
                .filter(|d| !Self::setups_of(d).is_empty())
                .map(Self::key_of)
                .collect();
            self.open.extend(with_setups);
        } else {
            self.open.clear();
        }
        self.rebuild(reads);
    }

    /// `select`. Returns true when the rows were rebuilt (the key is a configuration, whose
    /// device opens, and its fold when it is an autosaved one); otherwise only the selection
    /// changed. A fold line is not selected (it only folds).
    pub fn select(&mut self, key: &str, reads: &mut dyn Reads) -> bool {
        if key.starts_with(FOLD_PREFIX) {
            return false;
        }
        self.selected = key.to_owned();
        self.picked = if key.is_empty() {
            Vec::new()
        } else {
            vec![key.to_owned()]
        };
        let found = self
            .setup(key)
            .map(|(d, st)| (Self::key_of(d), is_autosave(&st)));
        match found {
            Some((dk, autosaved)) => {
                if autosaved {
                    self.open.insert(fold_key(&dk));
                }
                self.open.insert(dk);
                self.rebuild(reads);
                true
            }
            None => false,
        }
    }

    /// `pick` (S50): Ctrl-click ("toggle") adds or takes away a row, Shift-click ("range")
    /// selects the rows from the last one clicked to this one. Several saved setups, or several
    /// devices: a row of the other kind starts a new selection. Anything else selects only this
    /// row.
    pub fn pick(&mut self, key: &str, how: &str, reads: &mut dyn Reads) {
        if (how != "toggle" && how != "range") || self.picked.is_empty() {
            self.select(key, reads);
            return;
        }
        let kind = self.kind(key);
        let mut same: Vec<String> = self
            .picked
            .iter()
            .filter(|k| self.kind(k) == kind)
            .cloned()
            .collect();
        if same.is_empty() {
            self.select(key, reads);
            return;
        }
        if how == "toggle" {
            if let Some(at) = same.iter().position(|k| k == key) {
                same.remove(at);
                if same.is_empty() {
                    self.select("", reads);
                    return;
                }
                self.picked = same.clone();
                if self.selected == key {
                    self.selected = same[same.len() - 1].clone();
                }
            } else {
                same.push(key.to_owned());
                self.picked = same;
                self.selected = key.to_owned();
            }
        } else {
            let order: Vec<String> = self
                .rows
                .iter()
                .filter(|r| get(r, "kind").and_then(Value::as_str) == Some(kind))
                .map(Self::key_of)
                .collect();
            let anchor = if same.contains(&self.selected) {
                self.selected.clone()
            } else {
                same[same.len() - 1].clone()
            };
            let (Some(ia), Some(ib)) = (
                order.iter().position(|k| *k == anchor),
                order.iter().position(|k| k == key),
            ) else {
                self.select(key, reads);
                return;
            };
            let (a, b) = (ia.min(ib), ia.max(ib));
            self.picked = order[a..=b].to_vec();
            self.selected = key.to_owned();
        }
    }

    /// `setFilter`: a known filter name only.
    pub fn set_filter(&mut self, name: &str, on: bool, reads: &mut dyn Reads) {
        if let Some(slot) = self.filters.iter_mut().find(|(n, _)| n == name) {
            slot.1 = on;
            self.rebuild(reads);
        }
    }

    /// `setSearch`: the trimmed text; no text clears the matches.
    pub fn set_search(&mut self, text: &str, reads: &mut dyn Reads) {
        self.search = python_strip(text);
        self.matches = if self.search.is_empty() {
            None
        } else {
            Some(self.search_keys(&self.search.clone(), reads))
        };
        self.rebuild(reads);
    }

    // | Properties

    /// `filters`: name to on, in `FILTERS` order.
    pub fn filters_map(&self) -> Value {
        Value::Object(
            self.filters
                .iter()
                .map(|(n, on)| (n.clone(), json!(on)))
                .collect(),
        )
    }

    /// `statusText`: "5 devices · 6 configurations     Autosaved: the newest 10 per stick     Library: 48 MB".
    pub fn status_text(&self) -> String {
        let devices = self.devices.len();
        let setups: i64 = self
            .devices
            .iter()
            .flat_map(Self::setups_of)
            .filter(|st| !is_autosave(st))
            .count() as i64;
        let mut parts = vec![
            format!(
                "{devices} device{} \u{b7} {}",
                if devices == 1 { "" } else { "s" },
                count_text(setups).to_lowercase()
            ),
            format!(
                "Autosaved: the newest {} per stick",
                self.settings
                    .get("keep")
                    .map_or_else(|| "10".to_owned(), py_str)
            ),
        ];
        if let Some(size) = self.size {
            parts.push(format!("Library: {}", size_text(size)));
        }
        parts.join("     ")
    }

    /// `folderText`.
    pub fn folder_text(&self) -> String {
        self.settings.get("folder").map_or_else(String::new, py_str)
    }

    /// `_take_size`: a measured size (negative: unknown).
    pub fn take_size(&mut self, value: i64) {
        self.size = (value >= 0).then_some(value);
    }

    /// `details`: the selected row's details map for QML, `{}` for none.
    pub fn details(&mut self, reads: &mut dyn Reads) -> Value {
        if self.selected.is_empty() {
            return json!({});
        }
        let key = self.selected.clone();
        if let Some(dev) = self.device(&key).cloned() {
            return self.device_details(&dev, reads);
        }
        match self.setup(&key).map(|(d, st)| (d.clone(), st)) {
            Some((dev, setup)) => self.setup_details(&dev, &setup, reads),
            None => json!({}),
        }
    }

    /// `_device_details`.
    pub fn device_details(&mut self, dev: &Value, reads: &mut dyn Reads) -> Value {
        let state = get_or(dev, "state", json!("not_connected"));
        let setups = Self::setups_of(dev);
        let count = setups.iter().filter(|st| !is_autosave(st)).count() as i64;
        let key = Self::key_of(dev);
        let connected = state.as_str() == Some("connected");
        let built_in = truthy(get(dev, "builtIn"));
        let module = truthy(get(dev, "module"));
        let module_folder = if module {
            s(dev, "module", "")
        } else {
            String::new()
        };
        // `_date_time(str(dev.get("seen") or ""))`: the text of any value.
        let seen = Value::String(str_or_empty(dev, "seen"));
        let active_key = str_or_empty(dev, "active");
        let edited = self.edited_of(dev, reads);
        let active = setups
            .iter()
            .find(|st| !active_key.is_empty() && Self::key_of(st) == active_key)
            .map(|st| {
                json!({
                    "key": active_key,
                    "title": str_or_empty(st, "title"),
                    "edited": edited,
                })
            });
        json!({
            "kind": "device",
            "key": key,
            "deviceKey": key,
            "crumb": "Device",
            "name": get_or(dev, "name", json!("")),
            "description": get_or(dev, "description", json!("")),
            "state": state,
            "stateLabel": state_label(&state),
            "guid": get_or(dev, "guid", json!("")),
            "module": get_or(dev, "module", json!("")),
            "inputs": self.inputs_of(&key, reads),
            "lastSeen": if connected { "now".to_owned() } else { date_time(Some(&seen)) },
            "hasCurrent": module || connected,
            "emptyText": if built_in && !module && count == 0 { NOTHING_SAVED } else { "" },
            "countText": count_text(count),
            "count": count,
            "connected": connected,
            "renamed": truthy(get(dev, "renamed")),
            "canDeleteDevice": !connected && !module && !built_in,
            "builtIn": built_in,
            "photo": self.thumb_of(&module_folder, reads),
            "active": active,
            "activity": device_activity(&setups),
        })
    }

    /// `_setup_details`.
    pub fn setup_details(&mut self, dev: &Value, setup: &Value, reads: &mut dyn Reads) -> Value {
        let holds: Vec<Value> = get(setup, "holds")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let holds_has = |part: &str| holds.iter().any(|h| h.as_str() == Some(part));
        let origin = get_or(setup, "origin", json!("user"));
        let own = truthy(get(setup, "own"));
        let autosave = is_autosave(setup);
        let name = str_or_empty(setup, "name");
        let by = made_by(setup);
        let dates_text = if origin.as_str() == Some("pack") {
            format!(
                "Created {} \u{b7} Imported {}",
                date(stamp(setup)),
                date(get(setup, "created"))
            )
        } else if autosave {
            format!("Kept by the program {}", date_time(stamp(setup)))
        } else {
            format!("Saved {}", date_time(stamp(setup)))
        };
        let profiles: Vec<Value> = get(setup, "profiles")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut modes: Vec<Value> = Vec::new();
        for prof in &profiles {
            if let Some(list) = get(prof, "modes").and_then(Value::as_array) {
                for mode in list {
                    if !modes.contains(mode) {
                        modes.push(mode.clone());
                    }
                }
            }
        }
        let state = get_or(dev, "state", json!("not_connected"));
        let connected = state.as_str() == Some("connected");
        let mut history: Vec<(String, String)> = get(setup, "history")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .map(|h| (str_or_empty(h, "at"), s(h, "text", "")))
                    .collect()
            })
            .unwrap_or_default();
        history.sort_by(|a, b| b.0.cmp(&a.0));
        let activity: Vec<Value> = history
            .iter()
            .map(|(at, text)| json!({"text": text, "at": date_time(Some(&json!(at)))}))
            .collect();
        let labels: Vec<&str> = HOLDS_ORDER
            .iter()
            .filter(|p| holds_has(p))
            .filter_map(|p| HOLDS_LABELS.iter().find(|(k, _)| k == p).map(|(_, l)| *l))
            .collect();
        let vjoys = match get(setup, "vjoys") {
            Some(v) if truthy(Some(v)) => v.clone(),
            _ => json!({}),
        };
        let setup_key = Self::key_of(setup);
        let active_key = str_or_empty(dev, "active");
        let active = !active_key.is_empty() && active_key == setup_key;
        let edited = active && self.edited_of(dev, reads);
        let module_folder = if truthy(get(dev, "module")) {
            s(dev, "module", "")
        } else {
            String::new()
        };
        // Its own picture, else its stick's.
        let own_photo = self.photo_of(&setup_key, reads);
        let photo = if own_photo.is_empty() {
            self.thumb_of(&module_folder, reads)
        } else {
            image_url(&own_photo)
        };
        let dev_name = get_or(dev, "name", json!(""));
        json!({
            "kind": "setup",
            "key": setup_key,
            "deviceKey": Self::key_of(dev),
            "deviceName": dev_name,
            "crumb": format!(
                "{} \u{203a} {}",
                py_str(&dev_name),
                if autosave { "autosaved configuration" } else { "configuration" }
            ),
            "name": name,
            "title": str_or_empty(setup, "title"),
            "unnamed": name.is_empty(),
            "description": get_or(setup, "description", json!("")),
            "active": active,
            "edited": edited,
            "autosave": autosave,
            "madeBy": by,
            "madeText": if by.is_empty() { String::new() } else { format!("Made by {by}") },
            "datesText": dates_text,
            "own": own,
            "origin": origin,
            "holds": holds,
            "holdsLabels": labels,
            "modes": modes,
            "sends": vjoy_text(&vjoys),
            "activity": activity,
            "photo": photo,
            "state": state,
            "guid": get_or(dev, "guid", json!("")),
            "connected": connected,
            "module": get_or(dev, "module", json!("")),
            "hasCurrent": truthy(get(dev, "module")) || connected,
            "builtIn": truthy(get(dev, "builtIn")),
        })
    }

    // | Lookups

    /// `findDevice`: the key of the device with that id (or name), "" when none.
    pub fn find_device(&self, name: &str, guid: &str) -> String {
        let clean = |v: &str| pytext::lower(v.trim_matches(|c| c == '{' || c == '}'));
        if !guid.is_empty() {
            for dev in &self.devices {
                let theirs = if truthy(get(dev, "guid")) {
                    s(dev, "guid", "")
                } else {
                    String::new()
                };
                if clean(&theirs) == clean(guid) {
                    return Self::key_of(dev);
                }
            }
        }
        for dev in &self.devices {
            if !name.is_empty() && get(dev, "name").and_then(Value::as_str) == Some(name) {
                return Self::key_of(dev);
            }
        }
        String::new()
    }

    /// `newestSetup`: the device's newest saved setup, "" when it has none.
    pub fn newest_setup(&self, device_key: &str) -> String {
        self.device(device_key)
            .and_then(|d| Self::setups_of(d).first().map(Self::key_of))
            .unwrap_or_default()
    }

    /// `_target`: (name, guid) for the owners: the device's own name where the Library gives it
    /// (the shown name can be a Home alias, S7), and always its id.
    pub fn target(&self, key: &str) -> (String, String) {
        let Some(dev) = self.device(key) else {
            return (String::new(), String::new());
        };
        let name = if truthy(get(dev, "ownName")) {
            s(dev, "ownName", "")
        } else {
            s(dev, "name", "")
        };
        (name, str_or_empty(dev, "guid"))
    }

    /// `_shown`: a row's name for a step's title: a device's, or a configuration's title.
    pub fn shown(&self, key: &str) -> String {
        if let Some(dev) = self.device(key) {
            return str_or_empty(dev, "name");
        }
        match self.setup(key) {
            Some((_, setup)) if truthy(get(&setup, "title")) => s(&setup, "title", ""),
            _ => "a configuration".to_owned(),
        }
    }

    /// `configurationsOf`: a device's configurations for the Compare choice, in list order
    /// (its own ones, then the autosaved ones).
    pub fn configurations_of(&self, device_key: &str) -> Value {
        let setups = self
            .device(device_key)
            .map(Self::setups_of)
            .unwrap_or_default();
        let active = self
            .device(device_key)
            .map(|d| str_or_empty(d, "active"))
            .unwrap_or_default();
        let (autosaved, own): (Vec<Value>, Vec<Value>) = setups.into_iter().partition(is_autosave);
        Value::Array(
            own.iter()
                .chain(autosaved.iter())
                .map(|st| {
                    let key = Self::key_of(st);
                    json!({
                        "key": key,
                        "title": str_or_empty(st, "title"),
                        "active": !active.is_empty() && key == active,
                        "autosave": is_autosave(st),
                    })
                })
                .collect(),
        )
    }

    /// `ownSticks`: the user's sticks an imported configuration can be added to: the ones
    /// plugged in and the unplugged ones set up here (the Copy list's), as `{key, label}`.
    pub fn own_sticks(&self) -> Value {
        let sticks = self.copy_targets();
        Value::Array(
            sticks
                .as_array()
                .map(|list| {
                    list.iter()
                        .map(|d| {
                            json!({
                                "key": get_or(d, "key", json!("")),
                                "guid": get_or(d, "guid", json!("")),
                                "label": get_or(d, "label", json!("")),
                            })
                        })
                        .collect()
                })
                .unwrap_or_default(),
        )
    }

    /// `deviceTarget`: a device's own name, id and Home card key (`{}` for no such device).
    pub fn device_target(&self, key: &str) -> Value {
        let Some(dev) = self.device(key) else {
            return json!({});
        };
        let (name, guid) = self.target(key);
        let slug = plain_slug(&name);
        json!({
            "key": key,
            "name": name,
            "guid": guid,
            "shown": s(dev, "name", ""),
            "slug": if slug.is_empty() { "device".to_owned() } else { slug },
            "module": str_or_empty(dev, "module"),
            "state": s(dev, "state", ""),
        })
    }

    /// `copyTargets`: the To list of Copy to Another Stick (10 S22): the sticks plugged in now
    /// first, then the copyable ones that aren't, each with " (Not connected)" after its name
    /// (the `label` only; `name` stays plain). A stick with no module file here, never plugged
    /// in, is left out.
    pub fn copy_targets(&self) -> Value {
        let away = |d: &&Value| {
            get(d, "state").and_then(Value::as_str) == Some("not_connected")
                && truthy(get(d, "module"))
                && truthy(get(d, "guid"))
                && !truthy(get(d, "builtIn"))
        };
        let connected = self.connected_sticks();
        let others: Vec<&Value> = self.devices.iter().filter(away).collect();
        let plugged: Vec<&Value> = connected
            .as_array()
            .map_or_else(Vec::new, |a| a.iter().collect());
        let names: Vec<String> = plugged
            .iter()
            .copied()
            .chain(others.iter().copied())
            .map(|d| pytext::casefold(&s(d, "name", "")))
            .collect();
        let mut out: Vec<Value> = plugged.into_iter().cloned().collect();
        out.extend(others.iter().map(|dev| {
            let mut label = format!("{} (Not connected)", twin_label(dev, &names));
            if truthy(get(dev, "description")) {
                label.push_str(&format!("  ({})", s(dev, "description", "")));
            }
            json!({
                "key": get_or(dev, "key", json!("")),
                "name": get_or(dev, "name", json!("")),
                "guid": get_or(dev, "guid", json!("")),
                "label": label,
            })
        }));
        Value::Array(out)
    }

    /// `connectedSticks`: the devices plugged in now, for the To lists (S22, S26).
    pub fn connected_sticks(&self) -> Value {
        let connected: Vec<&Value> = self
            .devices
            .iter()
            .filter(|d| get(d, "state").and_then(Value::as_str) == Some("connected"))
            .collect();
        let names: Vec<String> = connected
            .iter()
            .map(|d| pytext::casefold(&s(d, "name", "")))
            .collect();
        Value::Array(
            connected
                .iter()
                .map(|dev| {
                    let mut label = twin_label(dev, &names);
                    if truthy(get(dev, "description")) {
                        label.push_str(&format!("  ({})", s(dev, "description", "")));
                    }
                    json!({
                        "key": get_or(dev, "key", json!("")),
                        "name": get_or(dev, "name", json!("")),
                        "guid": get_or(dev, "guid", json!("")),
                        "label": label,
                    })
                })
                .collect(),
        )
    }
}

/// A device's Activity (10 S78): one line for each configuration it has, newest first.
fn device_activity(setups: &[Value]) -> Value {
    let mut lines: Vec<(String, String)> = setups
        .iter()
        .filter(|st| !is_autosave(st))
        .map(|st| {
            let name = str_or_empty(st, "name");
            let text = if get(st, "origin").and_then(Value::as_str) == Some("pack") {
                let by = made_by(st);
                let from = if by.is_empty() {
                    String::new()
                } else {
                    format!(" from {by}")
                };
                format!(
                    "Imported \u{201c}{}\u{201d}{from}",
                    str_or_empty(st, "title")
                )
            } else if name.is_empty() {
                "Saved a configuration with no name".to_owned()
            } else {
                format!("Saved \u{201c}{name}\u{201d}")
            };
            let at = match get(st, "origin").and_then(Value::as_str) {
                Some("pack") => str_or_empty(st, "created"),
                _ => stamp(st).map_or_else(String::new, py_str),
            };
            (at, text)
        })
        .collect();
    lines.sort_by(|a, b| b.0.cmp(&a.0));
    Value::Array(
        lines
            .iter()
            .map(|(at, text)| json!({"text": text, "at": date_time(Some(&json!(at)))}))
            .collect(),
    )
}

/// `str.strip()`: Python's whitespace (Unicode `White_Space` plus the separators 0x1c-0x1f).
pub fn python_strip(text: &str) -> String {
    text.trim_matches(|c: char| c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c))
        .to_owned()
}

#[cfg(test)]
mod tests;
