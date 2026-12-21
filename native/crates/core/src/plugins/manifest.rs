// SPDX-License-Identifier: GPL-3.0-only

//! `plugin.json`, the manifest every plugin folder holds (15 S1; CONTRACT.md section 3).
//!
//! Read strictly: a file that is too big, a wrong type, a bad id or a path that leaves the
//! plugin's folder is refused with a plain sentence the Plugins window shows. A manifest is
//! only data; nothing in it is run.

use std::path::Path;

use serde_json::Value;

/// The manifest's file name.
pub const MANIFEST_FILE: &str = "plugin.json";
/// A bigger manifest is refused.
pub const MAX_MANIFEST_BYTES: u64 = 64 * 1024;
/// What a call may take when the manifest says nothing.
pub const DEFAULT_TIMEOUT_MS: u64 = 2000;
/// The longest a plugin may ask for per call; more is cut to this.
pub const MAX_TIMEOUT_MS: u64 = 30_000;
/// The shortest background call period a manifest may ask for (`tickSeconds`).
pub const MIN_TICK_SECONDS: u64 = 2;
/// The longest background call period; more is cut to this.
pub const MAX_TICK_SECONDS: u64 = 3600;
/// The program events a plugin may ask to hear (`events`).
pub const EVENT_KINDS: [&str; 3] = ["running", "devices", "profile"];

const MAX_ID: usize = 40;
const MAX_NAME: usize = 80;
const MAX_VERSION: usize = 40;
const MAX_MAKER: usize = 120;
const MAX_DESCRIPTION: usize = 2000;
const MAX_LIST: usize = 30;
const MAX_LINE: usize = 400;
const MAX_FILE: usize = 200;

/// A plugin's manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    /// The C interface version the plugin was made for.
    pub interface: u32,
    /// `[a-z0-9-]{1,40}`.
    pub id: String,
    pub name: String,
    pub version: String,
    pub maker: String,
    pub description: String,
    /// What it can do, one sentence each.
    pub can: Vec<String>,
    /// Files and folders it reads, `%VARS%` allowed.
    pub reads: Vec<String>,
    /// Folders outside Gremlin's own whose files it may change through the host's file
    /// writer (15 S27; `app/src/plugin_host/files.rs`): absolute, `%VARS%` allowed, no `..`
    /// and no wildcards. Only files directly in one of them are written.
    pub writes: Vec<String>,
    /// A folder the user types into the plugin's own settings and then allows it to write
    /// (15 S14, S27: Elite's Bindings folder): `(folder key, allow key)`, the names of two
    /// keys of the plugin's `settings.json`. The host writes there only while the allow key is
    /// `true` and the folder key holds that folder. Files directly in it, as `writes`.
    pub writes_typed: Option<(String, String)>,
    /// The DLL's file name in the plugin folder.
    pub dll: String,
    /// The window's QML file, relative to the plugin folder.
    pub qml: String,
    /// Per call, milliseconds: 2000 when the manifest has none, at most 30000.
    pub timeout_ms: u64,
    /// Folders the host watches while the plugin is on (15, gripe list 2 item 15): the
    /// plugin gets `files_changed {paths}` when a file directly in one changes. Absolute,
    /// `%VARS%` allowed, no `..` and no wildcards (as `writes`).
    pub watch: Vec<String>,
    /// The background call `tick {}` every this many seconds while the plugin is on (item 9);
    /// 0: none. Between [`MIN_TICK_SECONDS`] and [`MAX_TICK_SECONDS`].
    pub tick_seconds: u64,
    /// The program events the plugin hears as `event {kind, ...}` (item 16): any of
    /// [`EVENT_KINDS`], each once.
    pub events: Vec<String>,
}

/// True for `[a-z0-9-]{1,40}`.
pub fn valid_plugin_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ID
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Reads `<folder>/plugin.json`. The error is a sentence for the user.
pub fn read_manifest(folder: &Path) -> Result<Manifest, String> {
    let text = read_text(folder)?;
    parse_manifest(&text)
}

/// The text of the manifest file, size checked before it is read.
pub(crate) fn read_text(folder: &Path) -> Result<String, String> {
    let path = folder.join(MANIFEST_FILE);
    let meta = std::fs::metadata(&path)
        .map_err(|_| format!("There is no {MANIFEST_FILE} in this plugin's folder."))?;
    if !meta.is_file() {
        return Err(format!("{MANIFEST_FILE} is not a file."));
    }
    if meta.len() > MAX_MANIFEST_BYTES {
        return Err(format!("{MANIFEST_FILE} is too big to be a manifest."));
    }
    let bytes = std::fs::read(&path).map_err(|e| format!("{MANIFEST_FILE} can't be read: {e}."))?;
    String::from_utf8(bytes).map_err(|_| format!("{MANIFEST_FILE} is not UTF-8 text."))
}

/// Just the `interface` number of a manifest text, when the rest may not be readable (a plugin
/// made for another interface may have another manifest shape).
pub(crate) fn peek_interface(text: &str) -> Option<u32> {
    let value: Value = serde_json::from_str(text).ok()?;
    let n = value.get("interface")?.as_u64()?;
    u32::try_from(n).ok()
}

/// Parses manifest text (see [`read_manifest`]).
pub fn parse_manifest(text: &str) -> Result<Manifest, String> {
    if text.len() as u64 > MAX_MANIFEST_BYTES {
        return Err(format!("{MANIFEST_FILE} is too big to be a manifest."));
    }
    let value: Value = serde_json::from_str(text)
        .map_err(|e| format!("{MANIFEST_FILE} is not valid JSON: {e}."))?;
    let Some(obj) = value.as_object() else {
        return Err(format!("{MANIFEST_FILE} must hold one JSON object."));
    };
    let interface = match obj.get("interface") {
        None => return Err("The manifest has no \"interface\".".to_string()),
        Some(v) => v
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .ok_or("\"interface\" must be a whole number.")?,
    };
    let id = required_text(obj, "id", MAX_ID)?;
    if !valid_plugin_id(&id) {
        return Err(
            "\"id\" may only hold lower-case letters, digits and hyphens (1 to 40 characters)."
                .to_string(),
        );
    }
    let name = required_text(obj, "name", MAX_NAME)?;
    let version = required_text(obj, "version", MAX_VERSION)?;
    let maker = optional_text(obj, "maker", MAX_MAKER)?;
    let description = optional_text(obj, "description", MAX_DESCRIPTION)?;
    let can = text_list(obj, "can")?;
    let reads = text_list(obj, "reads")?;
    let writes = text_list(obj, "writes")?;
    for folder in &writes {
        check_folder(folder, "writes")?;
    }
    let writes_typed = typed_writes(obj)?;
    let watch = text_list(obj, "watch")?;
    for folder in &watch {
        check_folder(folder, "watch")?;
    }
    let tick_seconds = match obj.get("tickSeconds") {
        None | Some(Value::Null) => 0,
        Some(v) => match v.as_u64() {
            Some(0) => 0,
            Some(n) if n < MIN_TICK_SECONDS => {
                return Err(format!(
                    "\"tickSeconds\" must be at least {MIN_TICK_SECONDS} (or 0 for none)."
                ))
            }
            Some(n) => n.min(MAX_TICK_SECONDS),
            None => return Err("\"tickSeconds\" must be a whole number.".to_string()),
        },
    };
    let events = text_list(obj, "events")?;
    for (at, kind) in events.iter().enumerate() {
        if !EVENT_KINDS.contains(&kind.as_str()) {
            return Err(format!(
                "\"events\" may only name {}: {kind}",
                EVENT_KINDS.join(", ")
            ));
        }
        if events[..at].contains(kind) {
            return Err(format!("\"events\" names {kind} twice."));
        }
    }
    let dll = required_text(obj, "dll", MAX_FILE)?;
    check_relative(&dll, "dll", ".dll")?;
    if dll.contains('/') || dll.contains('\\') {
        return Err("\"dll\" is a file name in the plugin's folder, no path.".to_string());
    }
    let qml = required_text(obj, "qml", MAX_FILE)?;
    check_relative(&qml, "qml", ".qml")?;
    let timeout_ms = match obj.get("timeoutMs") {
        None | Some(Value::Null) => DEFAULT_TIMEOUT_MS,
        Some(v) => match v.as_u64() {
            Some(0) => DEFAULT_TIMEOUT_MS,
            Some(n) => n.min(MAX_TIMEOUT_MS),
            None => return Err("\"timeoutMs\" must be a whole number.".to_string()),
        },
    };
    Ok(Manifest {
        interface,
        id,
        name,
        version,
        maker,
        description,
        can,
        reads,
        writes,
        writes_typed,
        dll,
        qml,
        timeout_ms,
        watch,
        tick_seconds,
        events,
    })
}

/// `"writesTyped": {"folder": "<key>", "allow": "<key>"}`: two settings key names
/// (letters, digits, `_`, at most 40 characters), different from each other.
fn typed_writes(obj: &serde_json::Map<String, Value>) -> Result<Option<(String, String)>, String> {
    let (value, key) = match obj.get("writesTyped") {
        None | Some(Value::Null) => return Ok(None),
        Some(v) => (v, "writesTyped"),
    };
    let Some(map) = value.as_object() else {
        return Err(format!(
            "\"{key}\" must be {{\"folder\": ..., \"allow\": ...}}."
        ));
    };
    let name = |field: &str| -> Result<String, String> {
        let text = required_text(map, field, 40).map_err(|e| format!("\"{key}\": {e}"))?;
        if text.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            Ok(text)
        } else {
            Err(format!(
                "\"{key}\": \"{field}\" is a settings key name (letters, digits, _)."
            ))
        }
    };
    let (folder, allow) = (name("folder")?, name("allow")?);
    if folder == allow {
        return Err(format!("\"{key}\": \"folder\" and \"allow\" must differ."));
    }
    Ok(Some((folder, allow)))
}

fn required_text(
    obj: &serde_json::Map<String, Value>,
    key: &str,
    max: usize,
) -> Result<String, String> {
    match obj.get(key) {
        None => Err(format!("The manifest has no \"{key}\".")),
        Some(Value::String(s)) => {
            let s = s.trim();
            if s.is_empty() {
                Err(format!("\"{key}\" is empty."))
            } else if s.chars().count() > max {
                Err(format!("\"{key}\" is longer than {max} characters."))
            } else if s.chars().any(char::is_control) {
                Err(format!("\"{key}\" holds a control character."))
            } else {
                Ok(s.to_string())
            }
        }
        Some(_) => Err(format!("\"{key}\" must be text.")),
    }
}

fn optional_text(
    obj: &serde_json::Map<String, Value>,
    key: &str,
    max: usize,
) -> Result<String, String> {
    match obj.get(key) {
        None | Some(Value::Null) => Ok(String::new()),
        Some(Value::String(s)) => {
            let s = s.trim();
            if s.chars().count() > max {
                Err(format!("\"{key}\" is longer than {max} characters."))
            } else if s.chars().any(|c| c.is_control() && c != '\n') {
                Err(format!("\"{key}\" holds a control character."))
            } else {
                Ok(s.to_string())
            }
        }
        Some(_) => Err(format!("\"{key}\" must be text.")),
    }
}

fn text_list(obj: &serde_json::Map<String, Value>, key: &str) -> Result<Vec<String>, String> {
    let Some(value) = obj.get(key) else {
        return Ok(Vec::new());
    };
    if value.is_null() {
        return Ok(Vec::new());
    }
    let Some(items) = value.as_array() else {
        return Err(format!("\"{key}\" must be a list of text."));
    };
    if items.len() > MAX_LIST {
        return Err(format!("\"{key}\" has more than {MAX_LIST} entries."));
    }
    let mut out = Vec::new();
    for item in items {
        let Some(s) = item.as_str() else {
            return Err(format!("\"{key}\" must be a list of text."));
        };
        let s = s.trim();
        if s.chars().count() > MAX_LINE {
            return Err(format!(
                "An entry of \"{key}\" is longer than {MAX_LINE} characters."
            ));
        }
        if s.chars().any(char::is_control) {
            return Err(format!("An entry of \"{key}\" holds a control character."));
        }
        if !s.is_empty() {
            out.push(s.to_string());
        }
    }
    Ok(out)
}

/// A `writes` or `watch` folder (`key`): absolute (a drive or a leading `%VAR%`), no `..`,
/// no wildcards.
fn check_folder(folder: &str, key: &str) -> Result<(), String> {
    let bytes = folder.as_bytes();
    let drive = bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && matches!(bytes[2], b'\\' | b'/');
    let var = folder.starts_with('%') && folder[1..].find('%').is_some_and(|end| end > 0);
    if !(drive || var) {
        return Err(format!(
            "\"{key}\" must name whole folders (a drive or %VARIABLE% first): {folder}"
        ));
    }
    if folder.contains(['*', '?']) {
        return Err(format!("\"{key}\" names folders, no wildcards: {folder}"));
    }
    if folder
        .split(['/', '\\'])
        .any(|part| part == ".." || part == ".")
    {
        return Err(format!("\"{key}\" may not use . or ..: {folder}"));
    }
    Ok(())
}

/// A file named by the manifest stays inside the plugin's folder and has the right ending.
fn check_relative(value: &str, key: &str, ending: &str) -> Result<(), String> {
    let lower = value.to_ascii_lowercase();
    if !lower.ends_with(ending) {
        return Err(format!("\"{key}\" must name a {ending} file."));
    }
    if value.contains(':') || value.starts_with('/') || value.starts_with('\\') {
        return Err(format!(
            "\"{key}\" must be relative to the plugin's folder."
        ));
    }
    if value
        .split(['/', '\\'])
        .any(|part| part == ".." || part == "." || part.is_empty())
    {
        return Err(format!("\"{key}\" may not leave the plugin's folder."));
    }
    Ok(())
}

#[cfg(test)]
mod watch_tick_events_tests {
    //! `watch`, `tickSeconds` and `events` (gripe list 2 items 9, 15, 16). Each fails on the
    //! old code: the keys were ignored (no fields, no checks).

    use super::*;
    use serde_json::json;

    fn with(extra: Value) -> Result<Manifest, String> {
        let mut value = json!({
            "interface": 1, "id": "p", "name": "P", "version": "1",
            "dll": "p.dll", "qml": "ui/Main.qml",
        });
        if let (Some(obj), Some(more)) = (value.as_object_mut(), extra.as_object()) {
            for (k, v) in more {
                obj.insert(k.clone(), v.clone());
            }
        }
        parse_manifest(&value.to_string())
    }

    #[test]
    fn the_three_keys_are_read() {
        let m = with(json!({
            "watch": ["%LOCALAPPDATA%\\Game\\Bindings", "D:\\Games\\Binds"],
            "tickSeconds": 30,
            "events": ["running", "devices", "profile"],
        }))
        .unwrap();
        assert_eq!(
            m.watch,
            ["%LOCALAPPDATA%\\Game\\Bindings", "D:\\Games\\Binds"]
        );
        assert_eq!(m.tick_seconds, 30);
        assert_eq!(m.events, ["running", "devices", "profile"]);
    }

    #[test]
    fn missing_keys_mean_none() {
        let m = with(json!({})).unwrap();
        assert!(m.watch.is_empty());
        assert_eq!(m.tick_seconds, 0);
        assert!(m.events.is_empty());
        assert_eq!(with(json!({"tickSeconds": 0})).unwrap().tick_seconds, 0);
    }

    #[test]
    fn a_bad_watch_folder_is_refused() {
        for bad in [
            "Bindings",
            "C:\\Games\\..\\Windows",
            "C:\\Games\\*",
            "relative\\x",
        ] {
            let error = with(json!({"watch": [bad]})).unwrap_err();
            assert!(error.contains("\"watch\""), "{bad}: {error}");
        }
    }

    #[test]
    fn tick_seconds_is_bounded() {
        assert!(with(json!({"tickSeconds": 1})).is_err());
        assert!(with(json!({"tickSeconds": "30"})).is_err());
        assert!(with(json!({"tickSeconds": -5})).is_err());
        assert_eq!(
            with(json!({"tickSeconds": 99_999})).unwrap().tick_seconds,
            MAX_TICK_SECONDS
        );
        assert_eq!(with(json!({"tickSeconds": 2})).unwrap().tick_seconds, 2);
    }

    #[test]
    fn unknown_or_repeated_events_are_refused() {
        assert!(with(json!({"events": ["keys"]}))
            .unwrap_err()
            .contains("\"events\""));
        assert!(with(json!({"events": ["running", "running"]})).is_err());
        assert!(with(json!({"events": "running"})).is_err());
    }
}
