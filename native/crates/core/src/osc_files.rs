// SPDX-License-Identifier: GPL-3.0-only

//! OSC's own module file (D-09-OSC-FILE; J1 group E,
//! RUST-OSC-FILE-WRITERS): the one owner that writes it. The address list under "inputs",
//! the server and behaviour settings under "server", the "targets" and "feedback" lists and
//! the layout and names the OSC page keeps, all inside `<modules>/OSC/module.json`; every
//! other key of the file is left as it is.
//!
//! Writes go through the module store ([`ModuleStoreOwner::update_path`]), so module-file
//! History records them. What the owner reaches the program for is [`OscFilesHooks`]: the
//! file's path, the activity trace ("Setup and files"), new ids, and the engine's
//! `osc_file_changed` after every write (RUST-OSC-FILE-WRITERS). Notices go out through the
//! [`NoticeHub`]. No lock is held across a hook, a store call or a notice.
//!
//! The cleaners (`clean_server`, `clean_targets`, `clean_feedback`, `clean_senders`) keep
//! the old program's rules for every value the file may hold: `str()` of anything, `int()` and
//! `float()` of text, truthiness, key order, which key stays where. A value the old program would
//! fail on (`int(float("inf"))`) is an [`OscError::Overflow`].

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use serde_json::{Map, Number, Value as Json};
use sha1::{Digest, Sha1};

use crate::history_modules::truthy;
use crate::notices::{Notice, NoticeHub, Origin, Topic};
use crate::os_errors::plain_error_reason;
use crate::owners::{Doc, FileOwner, ModuleStoreOwner, OscFilesOwner};
use crate::py_repr::value_str as repr_str;
use crate::pyfloat::{python_float, python_int};
use crate::pyjson;
use crate::pytext;

mod feedback_source;
pub use feedback_source::{action_ids, set_action_ids};

pub const KEY: &str = "inputs";
pub const SERVER_KEY: &str = "server";
pub const TARGETS_KEY: &str = "targets";
pub const FEEDBACK_KEY: &str = "feedback";
pub const WHO: &str = "OSC";
/// Your names for OSC's inputs are the claim's friendly names under this.
pub const NAME_PREFIX: &str = "osc:";
pub const REPLY: &str = "reply";
pub const DEFAULT_TARGET: &str = "Default";
pub const DEFAULT_TARGET_HOST: &str = "127.0.0.1";
pub const DEFAULT_TARGET_PORT: i64 = 8000;
pub const COMPANION_TARGET: &str = "Companion";
pub const COMPANION_HOST: &str = "127.0.0.1";
pub const COMPANION_PORT: i64 = 12321;
const LAYOUT_KEY: &str = "layout";
const OLD_SERVER_KEYS: [&str; 2] = ["output_host", "output_port"];
pub const SOURCE_KINDS: [&str; 7] = [
    "mode",
    "vjoy_button",
    "vjoy_axis",
    "logical",
    "osc_input",
    "action_state",
    "paused",
];
pub const VALUE_TYPES: [&str; 5] = ["auto", "int", "float", "bool", "text"];
pub const TEMPLATES: [&str; 3] = ["companion_variable", "companion_text", "companion_color"];
const BOOL_KEYS: [&str; 9] = [
    "output_enabled",
    "reply_to_sender",
    "announce",
    "find_devices",
    "feedback_enabled",
    "resend_run",
    "resend_mode",
    "resend_profile",
    "sync_enabled",
];

/// Why an owner call failed where the old program raised something other than a written-file error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OscError {
    /// `int(float("inf"))`: the `OverflowError` text.
    Overflow(String),
    /// A hook or the store failed (the facade holds the exception and raises it).
    Hook(String),
}

impl std::fmt::Display for OscError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OscError::Overflow(t) | OscError::Hook(t) => f.write_str(t),
        }
    }
}

impl std::error::Error for OscError {}

pub type OscResult<T> = Result<T, OscError>;

const INF_TEXT: &str = "cannot convert float infinity to integer";

// -- Values as the Python program made them --------------------------------------------------

/// `str(value)` of a parsed value: a held NaN, infinity or big integer reads as the
/// number the old program made of it.
pub(crate) fn value_str(value: &Json) -> String {
    if let Json::String(s) = value {
        match pyjson::non_finite_of(s) {
            Some("NaN") => return "nan".to_owned(),
            Some("Infinity") => return "inf".to_owned(),
            Some(_) => return "-inf".to_owned(),
            None => {}
        }
        if let Some(digits) = pyjson::held_literal(s) {
            return digits.to_owned();
        }
    }
    repr_str(value)
}

/// `str(value or "")`.
pub(crate) fn text_or_empty(value: Option<&Json>) -> String {
    if truthy(value) {
        value.map(value_str).unwrap_or_default()
    } else {
        String::new()
    }
}

/// `str(value or "").strip()`.
pub(crate) fn stripped(value: Option<&Json>) -> String {
    pytext::strip(&text_or_empty(value)).to_owned()
}

/// `str(value)` of a value that may be missing (`dict.get`): None is "None".
fn text_of(value: Option<&Json>) -> String {
    value.map_or_else(|| "None".to_owned(), value_str)
}

fn is_held(text: &str) -> bool {
    pyjson::held_literal(text).is_some()
}

/// Whether the value is an integer or a float (not a bool).
fn is_number(value: &Json) -> bool {
    match value {
        Json::Number(_) => true,
        Json::String(s) => is_held(s),
        _ => false,
    }
}

/// A float as a JSON value (a held text for NaN and the infinities).
pub fn float_value(f: f64) -> Json {
    if f.is_nan() {
        return Json::String("\u{0}py-float:NaN".to_owned());
    }
    if f.is_infinite() {
        let name = if f > 0.0 { "Infinity" } else { "-Infinity" };
        return Json::String(format!("\u{0}py-float:{name}"));
    }
    Number::from_f64(f).map_or(Json::Null, Json::Number)
}

fn int_value(n: i64) -> Json {
    Json::Number(n.into())
}

/// An integer-valued float as the integer it makes (held as text when over 64 bits).
fn big_int_value(f: f64) -> Json {
    if f.abs() < 9.0e18 {
        return Json::Number((f as i64).into());
    }
    Json::String(format!("\u{0}py-int:{f:.0}"))
}

/// Equality (`a == b`) of two parsed JSON values.
fn py_eq(a: &Json, b: &Json) -> bool {
    fn number(v: &Json) -> Option<f64> {
        match v {
            Json::Number(n) => n.as_f64(),
            Json::Bool(b) => Some(f64::from(u8::from(*b))),
            Json::String(s) => match pyjson::non_finite_of(s) {
                Some("NaN") => Some(f64::NAN),
                Some("Infinity") => Some(f64::INFINITY),
                Some(_) => Some(f64::NEG_INFINITY),
                None => None,
            },
            _ => None,
        }
    }
    match (a, b) {
        (Json::Object(x), Json::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| py_eq(v, w)))
        }
        (Json::Array(x), Json::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(v, w)| py_eq(v, w))
        }
        (Json::Number(x), Json::Number(y)) => match (x.as_i64(), y.as_i64()) {
            (Some(i), Some(j)) => i == j,
            _ => match (x.as_u64(), y.as_u64()) {
                (Some(i), Some(j)) => i == j,
                _ => x.as_f64() == y.as_f64(),
            },
        },
        (Json::String(x), Json::String(y)) => {
            if x == y {
                // a held NaN is not equal to itself (separately read objects)
                pyjson::non_finite_of(x) != Some("NaN")
            } else {
                false
            }
        }
        _ => match (number(a), number(b)) {
            (Some(x), Some(y)) => x == y,
            _ => a == b,
        },
    }
}

/// `_flag(value, default)`.
fn flag(value: Option<&Json>, default: bool) -> bool {
    match value {
        Some(Json::Bool(b)) => *b,
        Some(Json::String(s)) if !is_held(s) => match pytext::lower(pytext::strip(s)).as_str() {
            "true" | "1" | "yes" | "on" => true,
            "false" | "0" | "no" | "off" | "" => false,
            _ => default,
        },
        // a number: bool(value) (NaN and the infinities are true, 0 is false)
        Some(Json::Number(n)) => n.as_f64() != Some(0.0),
        Some(Json::String(_)) => true,
        _ => default,
    }
}

/// `str(...).replace(",", "").strip()` of a value.
fn number_text(text: &str) -> String {
    pytext::strip(&text.replace(',', "")).to_owned()
}

/// `_port(value, default)`.
fn port(value: Option<&Json>, default: i64) -> i64 {
    let text = number_text(&text_or_empty(value));
    if text.is_empty() {
        return default;
    }
    match python_int(&text) {
        Some(n) if (1..=65535).contains(&n) => n,
        _ => default,
    }
}

/// `int(float(text))` of what the value says: None for a `ValueError`, an overflow for
/// infinity, else the float truncated toward zero (as an f64, so any size).
fn truncated(value: Option<&Json>) -> OscResult<Option<f64>> {
    let text = number_text(&text_of(value));
    match python_float(&text) {
        None => Ok(None),
        Some(f) if f.is_nan() => Ok(None),
        Some(f) if f.is_infinite() => Err(OscError::Overflow(INF_TEXT.to_owned())),
        Some(f) => Ok(Some(f.trunc())),
    }
}

/// `_delay(value, default)`.
fn delay(value: Option<&Json>, default: i64) -> OscResult<i64> {
    Ok(match truncated(value)? {
        None => default,
        Some(f) if f >= 10000.0 => 10000,
        Some(f) if f <= 0.0 => 0,
        Some(f) => f as i64,
    })
}

/// `_rate(value, default)`.
fn rate(value: Option<&Json>, default: i64) -> OscResult<Json> {
    Ok(match truncated(value)? {
        Some(f) if f >= 1.0 => big_int_value(f),
        _ => int_value(default),
    })
}

/// `_float(value, default)`.
fn float_of(value: Option<&Json>, default: f64) -> Json {
    let text = number_text(&text_of(value));
    float_value(python_float(&text).unwrap_or(default))
}

fn dict_of(value: Option<&Json>) -> Map<String, Json> {
    match value {
        Some(Json::Object(m)) => m.clone(),
        _ => Map::new(),
    }
}

// -- allowed senders -------------------------------------------------------------------

/// The IPv4 netmask of a prefix length.
pub fn mask_v4(prefix: u8) -> u32 {
    u32::MAX.checked_shl(32 - u32::from(prefix)).unwrap_or(0)
}

/// The IPv6 netmask of a prefix length.
pub fn mask_v6(prefix: u8) -> u128 {
    u128::MAX.checked_shl(128 - u32::from(prefix)).unwrap_or(0)
}

/// The prefix length of a dotted mask: a netmask, else a hostmask, as `ip_network`
/// reads them.
pub fn dotted_prefix(text: &str) -> Option<u8> {
    let bits = u32::from(text.parse::<std::net::Ipv4Addr>().ok()?);
    if bits.leading_ones() + bits.trailing_zeros() == 32 {
        return u8::try_from(bits.leading_ones()).ok();
    }
    let host = !bits;
    if host.leading_ones() + host.trailing_zeros() == 32 {
        return u8::try_from(host.leading_ones()).ok();
    }
    None
}

/// `osc_device_file.sender_entry(text)`: `str(ip_address(raw))`, or with a "/" in it
/// `str(ip_network(raw, strict=False))`; None when it is neither.
pub fn sender_entry(text: &str) -> Option<String> {
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
    let raw = pytext::strip(text);
    if raw.is_empty() {
        return None;
    }
    if let Some((host, prefix)) = raw.split_once('/') {
        let addr: IpAddr = host.parse().ok()?;
        let width = if addr.is_ipv4() { 32 } else { 128 };
        let prefix = if addr.is_ipv4() && prefix.contains('.') {
            dotted_prefix(prefix)?
        } else if !prefix.is_empty() && prefix.chars().all(|c| c.is_ascii_digit()) {
            prefix.parse::<u8>().ok().filter(|p| *p <= width)?
        } else {
            return None;
        };
        return Some(match addr {
            IpAddr::V4(a) => format!(
                "{}/{prefix}",
                Ipv4Addr::from(u32::from(a) & mask_v4(prefix))
            ),
            IpAddr::V6(a) => format!(
                "{}/{prefix}",
                Ipv6Addr::from(u128::from(a) & mask_v6(prefix))
            ),
        });
    }
    if let Ok(addr) = raw.parse::<Ipv4Addr>() {
        return Some(addr.to_string());
    }
    // IPv6, with the scope id Python 3.9 and later keeps ("fe80::1%eth0").
    let (address, scope) = match raw.split_once('%') {
        Some((a, s)) if !s.is_empty() && !s.contains('%') => (a, Some(s)),
        Some(_) => return None,
        None => (raw, None),
    };
    let addr: Ipv6Addr = address.parse().ok()?;
    Some(match scope {
        Some(s) => format!("{addr}%{s}"),
        None => addr.to_string(),
    })
}

/// `clean_senders(raw)`: the entries in their usual form, bad ones dropped, each once.
pub fn clean_senders(raw: Option<&Json>) -> Vec<Json> {
    let Some(Json::Array(items)) = raw else {
        return Vec::new();
    };
    let mut out: Vec<String> = Vec::new();
    for item in items {
        let text = if item.is_null() {
            String::new()
        } else {
            value_str(item)
        };
        if let Some(entry) = sender_entry(&text) {
            if !out.contains(&entry) {
                out.push(entry);
            }
        }
    }
    out.into_iter().map(Json::String).collect()
}

// -- the cleaners ----------------------------------------------------------------------

/// The server settings with every key and their defaults (`SERVER_DEFAULTS`).
pub fn server_defaults() -> Doc {
    let mut d = Map::new();
    for (key, value) in [
        ("enabled", Json::Bool(true)),
        ("host", Json::String(String::new())),
        ("port", int_value(8001)),
        ("autorelease_no_arg", Json::Bool(true)),
        ("autorelease_delay_ms", int_value(250)),
        ("pad_args", Json::Bool(false)),
        ("output_enabled", Json::Bool(true)),
        ("reply_to_sender", Json::Bool(true)),
        ("announce", Json::Bool(false)),
        ("find_devices", Json::Bool(false)),
        ("feedback_enabled", Json::Bool(true)),
        ("resend_run", Json::Bool(true)),
        ("resend_mode", Json::Bool(true)),
        ("resend_profile", Json::Bool(true)),
        ("sync_enabled", Json::Bool(true)),
        ("sync_address", Json::String("/gremlin/sync".to_owned())),
        ("feedback_rate", int_value(50)),
        ("allow_senders", Json::Array(Vec::new())),
    ] {
        d.insert(key.to_owned(), value);
    }
    d
}

/// `clean_server(raw)`: every key, defaults for missing or bad values; unknown keys kept,
/// the old layout's keys dropped.
pub fn clean_server(raw: Option<&Json>) -> OscResult<Doc> {
    let given = dict_of(raw);
    let d = server_defaults();
    let default_bool = |key: &str| d.get(key).and_then(Json::as_bool).unwrap_or(false);
    let mut out: Doc = given
        .iter()
        .filter(|(k, _)| !OLD_SERVER_KEYS.contains(&k.as_str()))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    out.insert(
        "enabled".into(),
        Json::Bool(flag(given.get("enabled"), default_bool("enabled"))),
    );
    out.insert("host".into(), Json::String(stripped(given.get("host"))));
    out.insert("port".into(), int_value(port(given.get("port"), 8001)));
    out.insert(
        "autorelease_no_arg".into(),
        Json::Bool(flag(
            given.get("autorelease_no_arg"),
            default_bool("autorelease_no_arg"),
        )),
    );
    out.insert(
        "autorelease_delay_ms".into(),
        int_value(delay(given.get("autorelease_delay_ms"), 250)?),
    );
    out.insert(
        "pad_args".into(),
        Json::Bool(flag(given.get("pad_args"), default_bool("pad_args"))),
    );
    for key in BOOL_KEYS {
        out.insert(
            key.into(),
            Json::Bool(flag(given.get(key), default_bool(key))),
        );
    }
    let address = stripped(given.get("sync_address"));
    out.insert(
        "sync_address".into(),
        Json::String(if address.starts_with('/') {
            address
        } else {
            "/gremlin/sync".to_owned()
        }),
    );
    out.insert(
        "feedback_rate".into(),
        rate(given.get("feedback_rate"), 50)?,
    );
    out.insert(
        "allow_senders".into(),
        Json::Array(clean_senders(given.get("allow_senders"))),
    );
    Ok(out)
}

/// Fixed: the "Default" target keeps one id everywhere.
const ORIGIN: [u8; 16] = [
    0x0b, 0x8e, 0x6a, 0x52, 0x3f, 0x4d, 0x4c, 0x1e, 0xa7, 0xd9, 0x91, 0xc2, 0xf5, 0xe8, 0x3b, 0x47,
];

/// `uuid.uuid5(_ORIGIN, "target:default").hex`.
fn default_target_id() -> String {
    let mut hasher = Sha1::new();
    hasher.update(ORIGIN);
    hasher.update(b"target:default");
    let digest = hasher.finalize();
    let mut bytes = [0_u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    bytes[6] = (bytes[6] & 0x0f) | 0x50;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    hex::encode(bytes)
}

/// `default_target()`: the "Default" target, 127.0.0.1:8000.
pub fn default_target() -> Doc {
    let mut t = Map::new();
    t.insert("id".into(), Json::String(default_target_id()));
    t.insert("name".into(), Json::String(DEFAULT_TARGET.into()));
    t.insert("host".into(), Json::String(DEFAULT_TARGET_HOST.into()));
    t.insert("port".into(), int_value(DEFAULT_TARGET_PORT));
    t
}

/// `clean_targets(raw)`: {id, name, host, port} rows; rows that aren't dicts are dropped, a
/// missing or repeated id is made (`new_id`), a bad port becomes 8000.
pub fn clean_targets(
    raw: Option<&Json>,
    new_id: &mut dyn FnMut() -> OscResult<String>,
) -> OscResult<Vec<Doc>> {
    let mut out = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let Some(Json::Array(entries)) = raw else {
        return Ok(out);
    };
    for entry in entries {
        let Json::Object(source) = entry else {
            continue;
        };
        let mut row = source.clone();
        let mut tid = stripped(row.get("id"));
        if tid.is_empty() || seen.contains(&tid) || tid == REPLY {
            tid = new_id()?;
        }
        seen.push(tid.clone());
        row.insert("id".into(), Json::String(tid));
        row.insert("name".into(), Json::String(stripped(row.get("name"))));
        row.insert("host".into(), Json::String(stripped(row.get("host"))));
        let p = port(row.get("port"), DEFAULT_TARGET_PORT);
        row.insert("port".into(), int_value(p));
        out.push(row);
    }
    Ok(out)
}

/// `_source(raw)`: the kind, device and input, and the box or boxes an action-state row names
/// ([`action_ids`]: `action`, or `actions` for two or more).
fn source_of(raw: Option<&Json>) -> Json {
    let given = dict_of(raw);
    let mut kind = text_or_empty(given.get("kind"));
    if !SOURCE_KINDS.contains(&kind.as_str()) {
        kind = "mode".to_owned();
    }
    let part = |value: Option<&Json>| -> Json {
        match value {
            None | Some(Json::Null) => Json::Null,
            Some(Json::String(s)) if s.is_empty() => Json::Null,
            Some(v @ Json::Number(n)) if !n.is_f64() => v.clone(),
            Some(Json::String(s)) if is_held(s) && pyjson::non_finite_of(s).is_none() => {
                Json::String(s.clone())
            }
            Some(other) => Json::String(value_str(other)),
        }
    };
    let mut out = Map::new();
    out.insert("kind".into(), Json::String(kind));
    out.insert("device".into(), part(given.get("device")));
    out.insert("input".into(), part(given.get("input")));
    // The box it names, or the converter's copies of a split box (16 S311, S312).
    set_action_ids(&mut out, &action_ids(&given));
    Json::Object(out)
}

/// `_off_on(value)`: None (not set), a number, or text such as "#2a7a46".
fn off_on(value: Option<Json>) -> Option<Json> {
    match value {
        None | Some(Json::Null | Json::Bool(_)) => None,
        Some(v) if is_number(&v) => Some(v),
        Some(other) => {
            let text = pytext::strip(&value_str(&other)).to_owned();
            if text.is_empty() {
                None
            } else {
                Some(Json::String(text))
            }
        }
    }
}

/// `clean_feedback(raw)`: rows with every key; defaults for missing or bad values; unknown
/// keys kept; ids unique (`new_id`).
pub fn clean_feedback(
    raw: Option<&Json>,
    new_id: &mut dyn FnMut() -> OscResult<String>,
) -> OscResult<Vec<Doc>> {
    let mut out = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let Some(Json::Array(entries)) = raw else {
        return Ok(out);
    };
    for entry in entries {
        let Json::Object(source) = entry else {
            continue;
        };
        let mut row = source.clone();
        let mut fid = stripped(row.get("id"));
        if fid.is_empty() || seen.contains(&fid) {
            fid = new_id()?;
        }
        seen.push(fid.clone());
        row.insert("id".into(), Json::String(fid));
        let enabled = flag(row.get("enabled"), true);
        row.insert("enabled".into(), Json::Bool(enabled));
        let source = source_of(row.get("source"));
        row.insert("source".into(), source);
        let target = if truthy(row.get("target")) {
            stripped(row.get("target"))
        } else {
            REPLY.to_owned()
        };
        let target = if target.is_empty() {
            REPLY.to_owned()
        } else {
            target
        };
        row.insert("target".into(), Json::String(target));
        row.insert("address".into(), Json::String(stripped(row.get("address"))));
        let min = float_of(row.get("min"), 0.0);
        row.insert("min".into(), min);
        let max = float_of(row.get("max"), 1.0);
        row.insert("max".into(), max);
        let kind = {
            let text = if truthy(row.get("type")) {
                text_or_empty(row.get("type"))
            } else {
                "auto".to_owned()
            };
            pytext::lower(pytext::strip(&text))
        };
        row.insert(
            "type".into(),
            Json::String(if VALUE_TYPES.contains(&kind.as_str()) {
                kind
            } else {
                "auto".to_owned()
            }),
        );
        for key in ["off_value", "on_value"] {
            let popped = row.shift_remove(key);
            if let Some(value) = off_on(popped) {
                row.insert(key.into(), value);
            }
        }
        let template = row.shift_remove("template");
        if let Some(Json::String(t)) = &template {
            if TEMPLATES.contains(&t.as_str()) {
                row.insert("template".into(), Json::String(t.clone()));
            }
        }
        let under = row.shift_remove("input");
        let under = stripped(under.as_ref());
        if !under.is_empty() {
            row.insert("input".into(), Json::String(under));
        }
        out.push(row);
    }
    Ok(out)
}

/// `_clean(inputs)`: the input rows as dicts, whatever was read (a dict holding "inputs",
/// or the list itself).
fn clean_inputs(inputs: Option<&Json>) -> Vec<Json> {
    let inner = match inputs {
        Some(Json::Object(m)) => m.get(KEY),
        other => other,
    };
    match inner {
        Some(Json::Array(rows)) => rows.iter().filter(|r| r.is_object()).cloned().collect(),
        _ => Vec::new(),
    }
}

/// `_raw(inputs)`: the file's input entries as they are, unreadable ones too.
pub fn raw_inputs(inputs: Option<&Json>) -> Vec<Json> {
    let inner = match inputs {
        Some(Json::Object(m)) => m.get(KEY),
        other => other,
    };
    match inner {
        Some(Json::Array(rows)) => rows.clone(),
        _ => Vec::new(),
    }
}

/// `_read_names(doc)`: your names for OSC's inputs, the claim's "osc:<uid>" friendly names.
pub fn read_names(doc: &Doc) -> Doc {
    let mut names = Map::new();
    let friendly = doc
        .get("claim")
        .and_then(Json::as_object)
        .and_then(|c| c.get("friendly"))
        .and_then(Json::as_object);
    for (key, value) in friendly.into_iter().flatten() {
        let text = stripped(Some(value));
        if key.starts_with(NAME_PREFIX) && key != NAME_PREFIX && !text.is_empty() {
            names.insert(key.clone(), Json::String(text));
        }
    }
    names
}

/// `find_companion_target(targets)`: the target named "Companion", else one at
/// 127.0.0.1:12321.
pub fn find_companion_target(targets: &[Doc]) -> Option<Doc> {
    for target in targets {
        if pytext::casefold(&text_or_empty(target.get("name")))
            == pytext::casefold(COMPANION_TARGET)
        {
            return Some(target.clone());
        }
    }
    let host = Json::String(COMPANION_HOST.to_owned());
    let port = int_value(COMPANION_PORT);
    for target in targets {
        let (h, p) = (
            target.get("host").unwrap_or(&Json::Null),
            target.get("port").unwrap_or(&Json::Null),
        );
        if py_eq(h, &host) && py_eq(p, &port) {
            return Some(target.clone());
        }
    }
    None
}

/// `_put_identity(doc)`: what makes it OSC's module file for the Library and Import; kept as
/// they are when already there.
fn put_identity(doc: &mut Doc) {
    for (key, value) in [
        ("kind", "control.hardware"),
        ("device", WHO),
        ("direction", "source"),
        ("boundName", WHO),
        (
            "boundGuidLocal",
            crate::modules::UUID_OSC.to_uppercase().as_str(),
        ),
    ] {
        if !truthy(doc.get(key)) {
            doc.insert(key.into(), Json::String(value.to_owned()));
        }
    }
}

/// `_put_layout(doc, layout, names, loaded)`: the page's groups, order and names into the
/// file's "layout" key and the claim's "osc:<uid>" friendly names. Only names the page
/// changed since it read the file are written or removed; others are kept.
fn put_layout(doc: &mut Doc, layout: &Json, names: &Doc, loaded: &Doc) {
    let empty = serde_json::json!({"groups": [], "order": [], "group_of": {}});
    if !truthy(Some(layout)) || py_eq(layout, &empty) {
        doc.shift_remove(LAYOUT_KEY);
    } else {
        doc.insert(LAYOUT_KEY.into(), layout.clone());
    }
    let mut claim = dict_of(doc.get("claim"));
    let mut friendly = dict_of(claim.get("friendly"));
    for key in loaded.keys() {
        if !names.contains_key(key) {
            friendly.shift_remove(key);
        }
    }
    for (key, name) in names {
        let was = loaded.get(key).unwrap_or(&Json::Null);
        if truthy(Some(name)) && !py_eq(was, name) {
            friendly.insert(key.clone(), name.clone());
        }
    }
    if friendly.is_empty() {
        claim.shift_remove("friendly");
    } else {
        claim.insert("friendly".into(), Json::Object(friendly));
    }
    if claim.is_empty() {
        doc.shift_remove("claim");
    } else {
        doc.insert("claim".into(), Json::Object(claim));
    }
}

// -- the owner -------------------------------------------------------------------------

/// What the owner reaches the program for.
pub trait OscFilesHooks: Send + Sync {
    /// `path()`: the module file in OSC's folder (it may not exist yet).
    fn path(&self) -> OscResult<PathBuf>;
    /// `_write_path()`: `path()`, its folder made first (with its `device.json`).
    fn write_path(&self) -> OscResult<PathBuf>;
    /// `trace.osc_on("setup")`.
    fn trace_on(&self) -> OscResult<bool>;
    /// `trace.osc("setup", text, warning=...)`: `None` leaves the keyword out.
    fn trace(&self, text: &str, warning: Option<bool>) -> OscResult<()>;
    /// `new_id()`: a fresh id (a uuid4 in hex).
    fn new_id(&self) -> OscResult<String>;
    /// The engine's `osc_file_changed`: Feedback reads the file again (09 S155). Any thread.
    fn file_changed(&self) {}
}

/// The OSC page's rows as a save needs them (`OscRows`' data, taken by the program).
#[derive(Debug, Clone, Default)]
pub struct SaveRows {
    /// `rows.to_dict()`.
    pub to_dict: Json,
    /// `rows.unreadable`: (index, entry) of what the last load couldn't read.
    pub unreadable: Vec<(usize, Json)>,
    /// `store.normalize_layout(rows.layout)`.
    pub layout: Json,
    /// `rows.names`.
    pub names: Doc,
    /// `rows.names_loaded`.
    pub loaded: Doc,
    /// OSC's whole targets list, when it was changed in memory (an insert's Create, 16 S197, 09 S200; D-Q10 a):
    /// written with the inputs, in the same write. None: the file's targets stay as they are.
    pub targets: Option<Json>,
}

/// The OSC page's rows, for `save_if_dirty` (the program's `OscDevice().rows`).
pub trait RowsSource: Send + Sync {
    /// The rows when they changed since the last save or load.
    fn dirty_rows(&self) -> Option<SaveRows>;
    /// A save went through: the rows are clean and `names` are what the file holds.
    fn rows_saved(&self, names: &Doc);
    /// OSC's targets list as changed in memory and not saved yet; None: the file's list stands. Every reader of the
    /// targets sees it ([`OscFilesOwner::read_targets`]).
    fn pending_targets(&self) -> Option<Vec<Doc>> {
        None
    }
    /// The file's targets were written another way (Module Setup, a Device Pack import, the companion target). That
    /// writer read the list through `read_targets`, the pending one included, so the file holds it now: the pending
    /// list is dropped.
    fn targets_written(&self) {}
}

/// OSC's file owner.
pub struct OscFiles {
    store: Arc<dyn ModuleStoreOwner>,
    hub: Arc<dyn NoticeHub>,
    hooks: Arc<dyn OscFilesHooks>,
    rows: OnceLock<Arc<dyn RowsSource>>,
}

impl OscFiles {
    pub fn new(
        store: Arc<dyn ModuleStoreOwner>,
        hub: Arc<dyn NoticeHub>,
        hooks: Arc<dyn OscFilesHooks>,
    ) -> Self {
        Self {
            store,
            hub,
            hooks,
            rows: OnceLock::new(),
        }
    }

    /// The page's rows, for `save_if_dirty`.
    #[must_use]
    pub fn with_rows(self, rows: Arc<dyn RowsSource>) -> Self {
        self.attach_rows(rows);
        self
    }

    /// The page's rows, given once the file owner stands (the program builds the file owner
    /// with the engine and the rows' owner after it). The first one stays; false when one
    /// was given already.
    pub fn attach_rows(&self, rows: Arc<dyn RowsSource>) -> bool {
        self.rows.set(rows).is_ok()
    }

    fn id(&self) -> impl FnMut() -> OscResult<String> + '_ {
        || self.hooks.new_id()
    }

    fn read(&self) -> OscResult<Doc> {
        let path = self.hooks.path()?;
        Ok(self.store.read_path(&path))
    }

    fn say(&self, topic: Topic) {
        self.hub.send(Notice::Plain(topic), Origin::Rust);
    }

    /// `read_inputs()`: the file's input rows; empty when the file is missing or damaged.
    fn read_inputs_inner(&self) -> OscResult<Vec<Doc>> {
        let doc = self.read()?;
        Ok(clean_inputs(doc.get(KEY))
            .into_iter()
            .filter_map(|r| match r {
                Json::Object(m) => Some(m),
                _ => None,
            })
            .collect())
    }

    /// `read_server()`: the server settings, defaults filled in.
    fn read_server_inner(&self) -> OscResult<Doc> {
        clean_server(self.read()?.get(SERVER_KEY))
    }

    /// `read_targets()`: a file without "targets" gives the one "Default" target. A list changed in memory and not
    /// saved yet is the one read (D-Q10 a).
    fn read_targets_inner(&self) -> OscResult<Vec<Doc>> {
        if let Some(pending) = self.rows.get().and_then(|rows| rows.pending_targets()) {
            return Ok(pending);
        }
        let doc = self.read()?;
        if !doc.contains_key(TARGETS_KEY) {
            return Ok(vec![default_target()]);
        }
        clean_targets(doc.get(TARGETS_KEY), &mut self.id())
    }

    /// `read_feedback()`: the feedback rows; empty when there are none.
    fn read_feedback_inner(&self) -> OscResult<Vec<Doc>> {
        clean_feedback(self.read()?.get(FEEDBACK_KEY), &mut self.id())
    }

    /// `_write_key(key, value, who, signal_name)`.
    fn write_key(&self, key: &str, value: Json, who: &str, topic: Topic) -> OscResult<bool> {
        let path = self.hooks.write_path()?;
        let mut same = false;
        let mut change = |doc: &mut Doc| -> bool {
            if doc.get(key).is_some_and(|held| py_eq(held, &value)) {
                same = true;
                return false;
            }
            put_identity(doc);
            doc.insert(key.to_owned(), value.clone());
            true
        };
        let count = value.as_array().map_or(0, Vec::len);
        let what = format!(
            "{count} {}",
            match key {
                TARGETS_KEY => "targets",
                FEEDBACK_KEY => "feedback rows",
                other => other,
            }
        );
        let written = self
            .store
            .update_path(&path, &mut change, non_empty(who), true)
            .map_err(|e| OscError::Hook(plain_error_reason(&e)))?;
        if !written {
            if same {
                self.hooks.trace(
                    &format!("OSC/module.json not written ({what} unchanged)"),
                    Some(false),
                )?;
            } else {
                self.hooks.trace(
                    "OSC/module.json not saved: the file is damaged (refused)",
                    Some(true),
                )?;
            }
            return Ok(false);
        }
        self.hooks
            .trace(&format!("OSC/module.json saved ({what})"), None)?;
        self.say(topic);
        self.hooks.file_changed();
        Ok(true)
    }

    /// `write_targets(targets, who)`: True when written; False when unchanged or a damaged
    /// file was refused. Says `oscServerSettingsChanged`.
    pub fn write_targets_json(&self, targets: &Json, who: &str) -> OscResult<bool> {
        let clean = clean_targets(Some(targets), &mut self.id())?;
        let written = self.write_key(
            TARGETS_KEY,
            Json::Array(clean.into_iter().map(Json::Object).collect()),
            who,
            Topic::OscServerSettingsChanged,
        )?;
        if written {
            if let Some(rows) = self.rows.get() {
                rows.targets_written();
            }
        }
        Ok(written)
    }

    /// `write_feedback(rows, who)`: says `oscFeedbackChanged`.
    pub fn write_feedback_json(&self, rows: &Json, who: &str) -> OscResult<bool> {
        let clean = clean_feedback(Some(rows), &mut self.id())?;
        self.write_key(
            FEEDBACK_KEY,
            Json::Array(clean.into_iter().map(Json::Object).collect()),
            who,
            Topic::OscFeedbackChanged,
        )
    }

    /// `write_server(settings, who)`: missing keys get defaults, the rest of the file is
    /// kept. Says `oscServerSettingsChanged` so the server applies them at once.
    pub fn write_server_json(&self, settings: &Json, who: &str) -> OscResult<bool> {
        let server = Json::Object(clean_server(Some(settings))?);
        let path = self.hooks.write_path()?;
        let mut same = false;
        let mut change = |doc: &mut Doc| -> bool {
            if doc.get(SERVER_KEY).is_some_and(|held| py_eq(held, &server)) {
                same = true;
                return false;
            }
            put_identity(doc);
            doc.insert(SERVER_KEY.to_owned(), server.clone());
            true
        };
        let written = self
            .store
            .update_path(&path, &mut change, non_empty(who), true)
            .map_err(|e| OscError::Hook(plain_error_reason(&e)))?;
        if !written {
            if same {
                self.hooks.trace(
                    "OSC/module.json not written (server settings unchanged)",
                    Some(false),
                )?;
            } else {
                self.hooks.trace(
                    "OSC/module.json not saved: the file is damaged (refused)",
                    Some(true),
                )?;
            }
            return Ok(false);
        }
        self.hooks
            .trace("OSC/module.json saved (server settings)", None)?;
        self.say(Topic::OscServerSettingsChanged);
        self.hooks.file_changed();
        Ok(true)
    }

    /// `save(rows, who)`: the input rows into the file, keeping its other keys and the
    /// entries the last load couldn't read, in their places. False when a damaged file was
    /// refused. The caller marks its rows saved after a True.
    pub fn save_rows(&self, rows: &SaveRows, who: &str) -> OscResult<bool> {
        let mut inputs = clean_inputs(Some(&rows.to_dict));
        let mut kept: Vec<&(usize, Json)> = rows.unreadable.iter().collect();
        kept.sort_by_key(|pair| pair.0);
        for (index, entry) in kept {
            inputs.insert((*index).min(inputs.len()), entry.clone());
        }
        let count = inputs.len();
        let inputs = Json::Array(inputs);
        let targets = match &rows.targets {
            Some(list) => Some(Json::Array(
                clean_targets(Some(list), &mut self.id())?
                    .into_iter()
                    .map(Json::Object)
                    .collect(),
            )),
            None => None,
        };
        let path = self.hooks.write_path()?;
        let mut change = |doc: &mut Doc| -> bool {
            put_identity(doc);
            doc.insert(KEY.to_owned(), inputs.clone());
            put_layout(doc, &rows.layout, &rows.names, &rows.loaded);
            if let Some(targets) = &targets {
                doc.insert(TARGETS_KEY.to_owned(), targets.clone());
            }
            true
        };
        let written = self
            .store
            .update_path(&path, &mut change, non_empty(who), true)
            .map_err(|e| OscError::Hook(plain_error_reason(&e)))?;
        if !written {
            self.hooks.trace(
                "OSC/module.json not saved: the file is damaged (refused)",
                Some(true),
            )?;
            return Ok(false);
        }
        let what = match targets.as_ref().and_then(Json::as_array) {
            Some(list) => format!("{count} inputs, {} targets", list.len()),
            None => format!("{count} inputs"),
        };
        self.hooks
            .trace(&format!("OSC/module.json saved ({what})"), None)?;
        self.hooks.file_changed();
        Ok(true)
    }

    /// `load()`'s first half: the file as the store reads it, and the "missing" line when
    /// the file is not there.
    pub fn load_doc(&self) -> OscResult<Doc> {
        let path = self.hooks.path()?;
        let doc = self.store.read_path(&path);
        if !path.exists() {
            self.hooks.trace(
                "OSC/module.json missing: defaults used (made on the first save)",
                None,
            )?;
        }
        Ok(doc)
    }

    /// `load()`'s trace lines after the rows read `doc`: each warning logged and traced with
    /// its place, then the cleaned server values and the "loaded" line.
    pub fn loaded_doc(&self, doc: &Doc, places: &[usize], warnings: &[String]) -> OscResult<()> {
        for (n, warning) in warnings.iter().enumerate() {
            log::warn!(target: "system", "{warning}");
            let place = places.get(n).map_or(n + 1, |p| p + 1);
            let why = why_of(warning).unwrap_or(warning);
            self.hooks.trace(
                &format!("row {place} unreadable: {why} (kept in the file)"),
                Some(true),
            )?;
        }
        self.trace_cleaned(doc.get(SERVER_KEY))?;
        self.trace_loaded(doc, places.len())
    }

    /// `ensure_companion_target(who)`: the Companion target, added (127.0.0.1:12321) when
    /// there is none.
    pub fn ensure_companion_target(&self, who: &str) -> OscResult<Doc> {
        let targets = self.read_targets_inner()?;
        if let Some(found) = find_companion_target(&targets) {
            return Ok(found);
        }
        let mut target = Map::new();
        target.insert("id".into(), Json::String(self.hooks.new_id()?));
        target.insert("name".into(), Json::String(COMPANION_TARGET.into()));
        target.insert("host".into(), Json::String(COMPANION_HOST.into()));
        target.insert("port".into(), int_value(COMPANION_PORT));
        let mut all: Vec<Json> = targets.into_iter().map(Json::Object).collect();
        all.push(Json::Object(target.clone()));
        self.write_targets_json(&Json::Array(all), who)?;
        Ok(find_companion_target(&self.read_targets_inner()?).unwrap_or(target))
    }

    /// `_note_cleaned(raw)`: traces each server value the file had that `clean_server`
    /// changed to its default ("port abc cleaned to 8001").
    pub fn trace_cleaned(&self, raw: Option<&Json>) -> OscResult<()> {
        if !self.hooks.trace_on()? {
            return Ok(());
        }
        let Some(Json::Object(given)) = raw else {
            return Ok(());
        };
        let cleaned = clean_server(raw)?;
        let defaults = server_defaults();
        for (key, default) in &defaults {
            let Some(value) = given.get(key) else {
                continue;
            };
            if key == "allow_senders" {
                continue;
            }
            let shown = value_str(value);
            let same_bool = matches!(value, Json::Bool(_)) && py_eq(value, default);
            if cleaned.get(key).is_some_and(|c| py_eq(c, default))
                && pytext::lower(pytext::strip(&shown)) != pytext::lower(&value_str(default))
                && !same_bool
            {
                self.hooks.trace(
                    &format!("{key} {shown} cleaned to {}", value_str(default)),
                    None,
                )?;
            }
        }
        if let Some(Json::Array(items)) = given.get("allow_senders") {
            for item in items {
                let text = if item.is_null() {
                    String::new()
                } else {
                    value_str(item)
                };
                if sender_entry(&text).is_none() {
                    self.hooks.trace(
                        &format!(
                            "allow_senders {} dropped (not an IP address or range)",
                            value_str(item)
                        ),
                        None,
                    )?;
                }
            }
        }
        Ok(())
    }

    /// The "loaded" trace line of `load()`: `places` is how many entries the rows could not
    /// read.
    pub fn trace_loaded(&self, doc: &Doc, unreadable: usize) -> OscResult<()> {
        if !self.hooks.trace_on()? {
            return Ok(());
        }
        let default = Json::Array(vec![Json::Object(default_target())]);
        let targets = if doc.contains_key(TARGETS_KEY) {
            doc.get(TARGETS_KEY).unwrap_or(&Json::Null)
        } else {
            &default
        };
        let skipped = if unreadable > 0 {
            format!(", {unreadable} unreadable")
        } else {
            String::new()
        };
        let inputs = raw_inputs(doc.get(KEY)).len().saturating_sub(unreadable);
        // The old program subtracted without a floor; a count below zero cannot happen (the rows
        // report only entries of this list).
        let text = format!(
            "OSC/module.json loaded ({inputs} inputs, {} targets{skipped})",
            clean_targets(Some(targets), &mut self.id())?.len()
        );
        self.hooks.trace(&text, None)?;
        Ok(())
    }

    /// `store._reload_osc` after the file was replaced and read again: the notification
    /// for the inputs that couldn't be read, then the four notices (screens drop their Undo
    /// steps and redraw; the server applies the settings at once), then the engine.
    pub fn reloaded(&self, warnings: &[String]) {
        if !warnings.is_empty() {
            self.hub.send(
                Notice::ShowNotification {
                    title: "OSC".to_owned(),
                    text: warnings.join("\n"),
                },
                Origin::Rust,
            );
        }
        for topic in [
            Topic::OscDeviceReloaded,
            Topic::OscDeviceModified,
            Topic::OscServerSettingsChanged,
            Topic::OscFeedbackChanged,
        ] {
            self.say(topic);
        }
        self.hooks.file_changed();
    }
}

/// The reason in a skipped-input note ("OSC input N (address /x) skipped: <why>. It is kept in the
/// file as it is."): the text between `" skipped: "` and `" It is kept in the file"`, without
/// the final full stop.
fn why_of(warning: &str) -> Option<&str> {
    const HEAD: &str = " skipped: ";
    const TAIL: &str = " It is kept in the file";
    let start = warning.find(HEAD)? + HEAD.len();
    let end = start + warning[start..].find(TAIL)?;
    let why = &warning[start..end];
    Some(why.strip_suffix('.').unwrap_or(why))
}

fn non_empty(who: &str) -> &str {
    if who.is_empty() {
        WHO
    } else {
        who
    }
}

impl FileOwner for OscFiles {
    fn owner_name(&self) -> &'static str {
        "osc_files"
    }

    fn owned_paths(&self) -> Vec<PathBuf> {
        self.hooks.path().into_iter().collect()
    }

    /// Every write is made when it is asked for: nothing is pending.
    fn flush(&self) {}
}

impl OscFilesOwner for OscFiles {
    fn read_server(&self) -> OscResult<Doc> {
        self.read_server_inner()
    }

    fn read_targets(&self) -> OscResult<Vec<Doc>> {
        self.read_targets_inner()
    }

    fn read_feedback(&self) -> OscResult<Vec<Doc>> {
        self.read_feedback_inner()
    }

    fn read_inputs(&self) -> OscResult<Vec<Doc>> {
        self.read_inputs_inner()
    }

    fn stored_feedback(&self) -> OscResult<Vec<Json>> {
        Ok(match self.read()?.get(FEEDBACK_KEY) {
            Some(Json::Array(rows)) => rows.clone(),
            _ => Vec::new(),
        })
    }

    fn write_server(&self, settings: &Doc, who: &str) -> OscResult<bool> {
        self.write_server_json(&Json::Object(settings.clone()), who)
    }

    fn write_targets(&self, targets: &[Doc], who: &str) -> OscResult<bool> {
        let list = Json::Array(targets.iter().cloned().map(Json::Object).collect());
        self.write_targets_json(&list, who)
    }

    fn write_feedback(&self, rows: &[Doc], who: &str) -> OscResult<bool> {
        let list = Json::Array(rows.iter().cloned().map(Json::Object).collect());
        self.write_feedback_json(&list, who)
    }

    fn save_if_dirty(&self, who: &str) -> OscResult<bool> {
        let Some(source) = self.rows.get() else {
            return Ok(false);
        };
        let Some(rows) = source.dirty_rows() else {
            return Ok(false);
        };
        if self.save_rows(&rows, who)? {
            source.rows_saved(&rows.names);
            return Ok(true);
        }
        Ok(false)
    }

    fn new_id(&self) -> OscResult<String> {
        self.hooks.new_id()
    }

    fn ensure_companion_target(&self, who: &str) -> OscResult<Doc> {
        OscFiles::ensure_companion_target(self, who)
    }

    fn load_doc(&self) -> OscResult<Doc> {
        OscFiles::load_doc(self)
    }

    fn loaded(&self, doc: &Doc, places: &[usize], warnings: &[String]) -> OscResult<()> {
        self.loaded_doc(doc, places, warnings)
    }

    fn save_rows(&self, rows: &SaveRows, who: &str) -> OscResult<bool> {
        OscFiles::save_rows(self, rows, who)
    }

    fn reloaded(&self, warnings: &[String]) {
        OscFiles::reloaded(self, warnings);
    }
}

#[cfg(test)]
mod tests;
