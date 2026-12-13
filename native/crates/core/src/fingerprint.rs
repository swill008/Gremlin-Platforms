// SPDX-License-Identifier: GPL-3.0-only

//! The exact fingerprint recipes saved files depend on (user decision 3a in
//! `claude/plans/rust-port.md`: same meaning plus exact fingerprints).
//!
//! Each function mirrors one Python recipe, input normalisation, hash,
//! truncation and prefix included, so a name or key made here equals the one
//! today's program saved. The values are pinned by
//! `test/unit/test_golden_stores.py` (section "FINGERPRINTS").

use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

use serde_json::Value;
use sha1::{Digest, Sha1};

/// Lower-case hex of the SHA-1 of `data`, cut to the first `len` characters.
pub fn sha1_hex(data: &[u8], len: usize) -> String {
    let digest = Sha1::digest(data);
    let mut text = hex::encode(digest);
    text.truncate(len);
    text
}

/// A device GUID in the form the module store and per-device settings use as
/// keys: upper case, no braces, no dashes. Mirrors `stored_guid_key` in
/// `gremlin/modules/ids.py`.
pub fn stored_guid_key(value: &str) -> String {
    value
        .to_uppercase()
        .replace(['{', '}'], "")
        .replace('-', "")
}

/// Whitespace collapsed to single spaces, trimmed, lower-cased. Mirrors
/// `_collapsed` in `gremlin/device_library.py` (`str.split()` splits on
/// Unicode white space, as `char::is_whitespace` does).
fn collapsed(value: &str) -> String {
    value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// The Device Library key of a device the list does not hold yet:
/// `dev-` plus the first 8 hex characters of the SHA-1 of the basis, where
/// the basis is the stored GUID key when the GUID is not empty, else
/// `name:` plus the collapsed, lower-cased name. Mirrors `_derived_key` in
/// `gremlin/device_library.py`.
pub fn library_device_key(name: &str, guid: &str) -> String {
    let stored = stored_guid_key(guid);
    let basis = if stored.is_empty() {
        format!("name:{}", collapsed(name))
    } else {
        stored
    };
    format!("dev-{}", sha1_hex(basis.as_bytes(), 8))
}

/// The suffix `pathlib.Path(...).suffix` gives for a Windows path: from the
/// last dot of the final component, none for a leading or trailing dot.
fn windows_suffix(path: &str) -> &str {
    let name = path.rsplit(['\\', '/']).next().unwrap_or("");
    match name.rfind('.') {
        Some(i) if i > 0 && i + 1 < name.len() => &name[i..],
        _ => "",
    }
}

/// The name a History picture is kept under: the 40 hex characters of the
/// SHA-1 over the file's bytes plus the file's extension lower-cased (none
/// for a file without one). Mirrors `keep_file` in `gremlin/history.py`.
pub fn history_picture_name(content: &[u8], file_name: &str) -> String {
    format!(
        "{}{}",
        sha1_hex(content, 40),
        windows_suffix(file_name).to_lowercase()
    )
}

/// `os.path.abspath` plus `os.path.normcase` on Windows, as a pure function:
/// `cwd` stands in for the working directory when `path` is relative.
/// Slashes become backslashes, `.` and `..` are resolved, empty parts and
/// trailing dots and spaces of a part are dropped (as Windows'
/// GetFullPathName does), and the result is lower-cased the way
/// `ntpath.normcase` does it ([`windows_lower`]).
pub fn windows_abspath_normcase(path: &str, cwd: &str) -> String {
    let unified = path.replace('/', "\\");
    let cwd_unified = cwd.replace('/', "\\");
    let (root, rest) = split_root(&unified);
    let (root, rest) =
        if root.is_empty() || (root.len() == 1 && root == "\\") || is_drive_only(&root) {
            // Relative, rooted without a drive, or drive-relative: take the
            // missing parts from the working directory.
            let (cwd_root, cwd_rest) = split_root(&cwd_unified);
            if root.is_empty() {
                (cwd_root, format!("{cwd_rest}\\{rest}"))
            } else if root == "\\" {
                (cwd_root, rest)
            } else {
                (root, rest)
            }
        } else {
            (root, rest)
        };
    // Resolve "." and ".."; trailing dots and spaces of a part are dropped.
    let mut stack: Vec<String> = Vec::new();
    for raw in rest.split('\\') {
        match raw {
            "" | "." => {}
            ".." => {
                stack.pop();
            }
            other => {
                let trimmed = other.trim_end_matches(['.', ' ']);
                if !trimmed.is_empty() {
                    stack.push(trimmed.to_string());
                }
            }
        }
    }
    let joined = stack.join("\\");
    let full = if root.ends_with('\\') {
        format!("{root}{joined}")
    } else if joined.is_empty() {
        root
    } else {
        format!("{root}\\{joined}")
    };
    windows_lower(&full)
}

// ------------------------------------------------------------ character tables

const WINDOWS_LOWER: &str = include_str!("fingerprint/windows_lower.txt");

fn hex_char(text: &str) -> char {
    u32::from_str_radix(text, 16)
        .ok()
        .and_then(char::from_u32)
        .unwrap_or('\u{fffd}')
}

fn windows_lower_table() -> &'static HashMap<char, char> {
    static TABLE: OnceLock<HashMap<char, char>> = OnceLock::new();
    TABLE.get_or_init(|| {
        WINDOWS_LOWER
            .lines()
            .filter_map(|line| line.split_once(' '))
            .map(|(from, to)| (hex_char(from), hex_char(to)))
            .collect()
    })
}

/// What `ntpath.normcase` does to case on Windows: each character through
/// `LCMapStringEx(LOCALE_NAME_INVARIANT, LCMAP_LOWERCASE)`, one character to
/// one character with no special cases (Rust's `to_lowercase` follows
/// Unicode, which Windows does not: it leaves U+01C5 and the Georgian and
/// Cherokee capitals it has no mapping for alone, and has no final sigma).
/// The table is Windows' own, written by
/// `test/golden_files/make_fingerprint_tables.py`.
pub fn windows_lower(text: &str) -> String {
    let table = windows_lower_table();
    text.chars()
        .map(|c| table.get(&c).copied().unwrap_or(c))
        .collect()
}

// ------------------------------------------------------------------ device keys

/// The fixed ids of the built-in devices (`gremlin.modules.ids`).
const ID_KEYBOARD: &str = "6f1d2b61-d5a0-11cf-bfc7-444553540000";
const ID_OSC: &str = "a7c3e91b-4d2f-4e18-9b06-2f8c1d5a6e70";
const ID_LOGICAL_DEVICE: &str = "f0af472f-8e17-493b-a1eb-7333ee8543f2";
const ID_XBOX: &str = "c8e4b6a1-3d92-4f17-9a50-7b2c4e8f1d60";

/// Python `ids.guid_key`: trimmed, braces and dashes removed, lower case.
/// For comparing two ids, never saved.
pub fn guid_key(value: &str) -> String {
    value
        .trim()
        .trim_matches(['{', '}'])
        .replace('-', "")
        .to_lowercase()
}

/// Python `registry.plain_slug`: file-name form of a device name (lower
/// case, runs of other characters become one underscore, a trailing `.json`
/// is dropped).
pub fn plain_slug(device_name: &str) -> String {
    let lower = crate::pytext::lower(device_name.trim());
    let raw = lower.strip_suffix(".json").unwrap_or(&lower);
    let mut out = String::new();
    for c in raw.chars() {
        if crate::pytext::is_alnum(c) {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('_') {
            out.push('_');
        }
    }
    out.trim_matches('_').to_owned()
}

/// Python `registry.is_gremlin_xbox_name`: the name of Gremlin's own Xbox
/// output module (`xbox`, `xbox_360_controller`, `xbox_360_1`..`4`,
/// `xbox_pad_1`..`4` once slugged).
fn is_gremlin_xbox_name(name: &str) -> bool {
    let slug = plain_slug(name);
    let Some(rest) = slug.strip_prefix("xbox") else {
        return false;
    };
    rest.is_empty()
        || rest == "_360_controller"
        || ["_360_", "_pad_"].iter().any(|p| {
            rest.strip_prefix(p)
                .is_some_and(|n| matches!(n, "1" | "2" | "3" | "4"))
        })
}

/// Python `registry.is_output_name`: vJoy and Gremlin's Xbox modules.
fn is_output_name(name: &str) -> bool {
    plain_slug(name).starts_with("vjoy") || is_gremlin_xbox_name(name)
}

/// Python `device_class.device_kind(guid, name)`: `keyboard`, `osc`,
/// `logical_device`, `xbox`, `vjoy` or "" (an external device).
/// `is_live_vjoy(guid_key)` says whether the id is a live virtual vJoy device
/// (the driver's list; `device_class._is_vjoy_id`).
fn device_kind(guid: &str, name: &str, is_live_vjoy: &dyn Fn(&str) -> bool) -> &'static str {
    let key = guid_key(guid);
    for (id, kind) in [
        (ID_KEYBOARD, "keyboard"),
        (ID_OSC, "osc"),
        (ID_LOGICAL_DEVICE, "logical_device"),
        (ID_XBOX, "xbox"),
    ] {
        if guid_key(id) == key {
            return kind;
        }
    }
    if !key.is_empty() && is_live_vjoy(&key) {
        return "vjoy";
    }
    if name.is_empty() {
        return "";
    }
    if key.is_empty() {
        // The fixed names, spaces collapsed, case ignored.
        let plain = name
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        match plain.as_str() {
            "keyboard" => return "keyboard",
            "osc" => return "osc",
            "logical device" => return "logical_device",
            _ => {}
        }
    }
    if is_output_name(name) {
        return if is_gremlin_xbox_name(name) {
            "xbox"
        } else {
            "vjoy"
        };
    }
    ""
}

/// Python `store.id_key`: the key a device's folder is found by (device.json
/// `id`): the device's id; the fixed id of Keyboard, OSC, the Logical Device
/// and the program's Xbox pad; `name:<slug>` for a device known by its name
/// only (vJoy N: `name:vjoy_1`). `is_live_vjoy` as in [`device_kind`].
pub fn id_key(device_name: &str, guid: &str, is_live_vjoy: &dyn Fn(&str) -> bool) -> String {
    let kind = device_kind(guid, device_name, is_live_vjoy);
    let slug = plain_slug(device_name);
    let by_name = || {
        if slug.is_empty() {
            String::new()
        } else {
            format!("name:{slug}")
        }
    };
    let fixed_id = match kind {
        "keyboard" => Some(ID_KEYBOARD),
        "osc" => Some(ID_OSC),
        "logical_device" => Some(ID_LOGICAL_DEVICE),
        "xbox" => Some(ID_XBOX),
        _ => None,
    };
    let is_input_kind = matches!(kind, "keyboard" | "osc" | "logical_device");
    if is_input_kind
        || (kind == "xbox"
            && (guid_key(guid) == guid_key(ID_XBOX)
                || matches!(slug.as_str(), "" | "xbox" | "xbox_360_controller")))
    {
        return fixed_id.map(stored_guid_key).unwrap_or_default();
    }
    if !kind.is_empty() || is_output_name(device_name) {
        return by_name();
    }
    let key = stored_guid_key(guid);
    if key.is_empty() {
        by_name()
    } else {
        key
    }
}

/// True for a bare drive such as `C:` (a drive-relative path).
fn is_drive_only(root: &str) -> bool {
    root.len() == 2 && root.ends_with(':')
}

/// Splits a back-slashed path into its root and the rest. Roots: `\\server\share\`
/// (UNC), `C:\`, `C:` (drive-relative), `\` (rooted), or empty (relative).
fn split_root(path: &str) -> (String, String) {
    if let Some(unc) = path.strip_prefix("\\\\") {
        let mut it = unc.splitn(3, '\\');
        let server = it.next().unwrap_or("");
        let share = it.next().unwrap_or("");
        let rest = it.next().unwrap_or("");
        return (format!("\\\\{server}\\{share}\\"), rest.to_string());
    }
    let bytes = path.as_bytes();
    if bytes.len() >= 2 && bytes[1] == b':' && bytes[0].is_ascii_alphabetic() {
        if bytes.len() >= 3 && bytes[2] == b'\\' {
            return (path[..3].to_string(), path[3..].to_string());
        }
        return (path[..2].to_string(), path[2..].to_string());
    }
    if let Some(rest) = path.strip_prefix('\\') {
        return ("\\".to_string(), rest.to_string());
    }
    (String::new(), path.to_string())
}

/// The key a profile's recovery copy is named by: `profile-untitled` for an
/// empty path or `.`, else `profile-<stem>-<digest>` where the digest is the
/// first 16 hex characters of the SHA-1 of the normalised absolute path
/// (UTF-8) and the stem is the file name without its last extension, any
/// character that is not alphanumeric, `-` or `_` as `_`, 40 characters at
/// most. The copy's file is `<key>.json`. Mirrors `profile_key` in
/// `gremlin/profile_recovery.py` (Windows; `cwd` is the working directory
/// for a relative path).
pub fn profile_recovery_key(path: &str, cwd: &str) -> String {
    if path.is_empty() || path == "." {
        return "profile-untitled".to_string();
    }
    let full = windows_abspath_normcase(path, cwd);
    let digest = sha1_hex(full.as_bytes(), 16);
    let name = full.rsplit('\\').next().unwrap_or("");
    let stem = match name.rfind('.') {
        Some(i) if i > 0 && i + 1 < name.len() => &name[..i],
        _ => name,
    };
    let cleaned: String = stem
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .take(40)
        .collect();
    format!("profile-{cleaned}-{digest}")
}

/// Python's `json.dumps(value, sort_keys=True)` with the default separators
/// `", "` and `": "` and `ensure_ascii=True`.
pub fn python_json_dumps_sorted(value: &Value) -> String {
    let mut out = String::new();
    write_json(value, &mut out);
    out
}

fn write_json(value: &Value, out: &mut String) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(true) => out.push_str("true"),
        Value::Bool(false) => out.push_str("false"),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                out.push_str(&i.to_string());
            } else if let Some(u) = n.as_u64() {
                out.push_str(&u.to_string());
            } else if let Some(f) = n.as_f64() {
                out.push_str(&python_float_repr(f));
            }
        }
        Value::String(s) => write_json_string(s, out),
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                write_json(item, out);
            }
            out.push(']');
        }
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            // Python sorts str keys by code point; UTF-8 byte order is the same.
            keys.sort();
            out.push('{');
            for (i, key) in keys.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                write_json_string(key, out);
                out.push_str(": ");
                if let Some(item) = map.get(key.as_str()) {
                    write_json(item, out);
                }
            }
            out.push('}');
        }
    }
}

fn write_json_string(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (' '..='~').contains(&c) => out.push(c),
            c => {
                let mut units = [0u16; 2];
                for unit in c.encode_utf16(&mut units) {
                    out.push_str(&format!("\\u{unit:04x}"));
                }
            }
        }
    }
    out.push('"');
}

/// Python's `repr(float)` (what `json.dumps` writes for a float).
fn python_float_repr(f: f64) -> String {
    if f.is_nan() {
        return "NaN".to_string();
    }
    if f.is_infinite() {
        return if f > 0.0 { "Infinity" } else { "-Infinity" }.to_string();
    }
    let text = format!("{f:?}");
    match text.split_once('e') {
        Some((mantissa, exp)) => {
            let (sign, digits) = match exp.strip_prefix('-') {
                Some(d) => ('-', d),
                None => ('+', exp),
            };
            let mantissa = mantissa.strip_suffix(".0").unwrap_or(mantissa);
            format!("{mantissa}e{sign}{digits:0>2}")
        }
        None => text,
    }
}

/// The text a device background key hashes: `<render version>|<nodes as JSON,
/// keys sorted>|<picture sizes as JSON, keys sorted>`. `nodes` is the visible
/// background nodes with the screen-only keys (`srcUrl`, `lookUrl`,
/// `selected`, and any key starting with `_`) already left out; `sizes` maps
/// each picture reference to its byte size, -1 when missing. Mirrors the text
/// built in `background_key` in `gremlin/modules/store.py`.
pub fn background_key_text(
    render_version: u32,
    nodes: &Value,
    sizes: &BTreeMap<String, i64>,
) -> String {
    let size_map: serde_json::Map<String, Value> = sizes
        .iter()
        .map(|(k, v)| (k.clone(), Value::from(*v)))
        .collect();
    format!(
        "{render_version}|{}|{}",
        python_json_dumps_sorted(nodes),
        python_json_dumps_sorted(&Value::Object(size_map))
    )
}

/// The device background key: the first 20 hex characters of the SHA-1 of
/// [`background_key_text`]. Mirrors `background_key` in
/// `gremlin/modules/store.py` (the caller returns `""` itself for a device
/// with no visible background).
pub fn background_key(render_version: u32, nodes: &Value, sizes: &BTreeMap<String, i64>) -> String {
    sha1_hex(
        background_key_text(render_version, nodes, sizes).as_bytes(),
        20,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const GUID: &str = "{6C3D1E20-1111-2222-3333-444455556666}";

    /// The 1x1 PNG of `test/golden_files/stores/make_samples.py`.
    fn png_1x1() -> Vec<u8> {
        hex::decode(
            "89504e470d0a1a0a0000000d49484452000000010000000108060000001f15c4\
             890000000d49444154789c6360f8cfc0f01f0005000201a5f645400000000049454e44ae426082",
        )
        .unwrap_or_default()
    }

    #[test]
    fn stored_guid_forms() {
        assert_eq!(stored_guid_key(GUID), "6C3D1E20111122223333444455556666");
        assert_eq!(stored_guid_key(""), "");
    }

    #[test]
    fn library_key_golden() {
        assert_eq!(library_device_key("anything", GUID), "dev-6d30b8b5");
        for form in [
            GUID.to_lowercase().as_str(),
            GUID.trim_matches(['{', '}']),
            "6c3d1e20111122223333444455556666",
            "{6c3d1e20-1111-2222-3333-444455556666}",
        ] {
            assert_eq!(library_device_key("x", form), "dev-6d30b8b5");
        }
        assert_eq!(library_device_key("  Some   Stick ", ""), "dev-bfa5912d");
        assert_eq!(library_device_key("SOME STICK", ""), "dev-bfa5912d");
    }

    #[test]
    fn library_key_computed_by_python() {
        assert_eq!(library_device_key("Größe 日本", ""), "dev-cf419704");
        assert_eq!(library_device_key("  A\tB  c ", ""), "dev-b4c3690a");
        assert_eq!(library_device_key("", ""), "dev-09278753");
        assert_eq!(library_device_key("e", "{ABCD-ef}"), "dev-97009367");
    }

    #[test]
    fn history_name_golden() {
        let png = png_1x1();
        assert_eq!(png.len(), 71);
        assert_eq!(
            history_picture_name(&png, "Photo.PNG"),
            "3d997c972a5fcae042040e9ef710ee9361659d88.png"
        );
        assert_eq!(
            history_picture_name(b"", "blob"),
            "da39a3ee5e6b4b0d3255bfef95601890afd80709"
        );
    }

    #[test]
    fn history_name_suffix_rules() {
        let empty = "da39a3ee5e6b4b0d3255bfef95601890afd80709";
        assert_eq!(history_picture_name(b"", "a."), empty);
        assert_eq!(history_picture_name(b"", ".png"), empty);
        assert_eq!(
            history_picture_name(b"", "C:\\x\\pic.tar.GZ"),
            format!("{empty}.gz")
        );
    }

    #[test]
    fn recovery_key_golden() {
        let key = "profile-my_profile-b7082928bd7ebe14";
        for path in [
            "C:\\Users\\Test\\Profiles\\My Profile.xml",
            "c:/users/test/profiles/MY PROFILE.XML",
        ] {
            assert_eq!(profile_recovery_key(path, "C:\\Windows"), key);
        }
        for path in ["", "."] {
            assert_eq!(profile_recovery_key(path, "C:\\"), "profile-untitled");
        }
        let long = profile_recovery_key(&format!("C:/p/{}.xml", "a".repeat(60)), "C:\\");
        assert!(long.starts_with(&format!("profile-{}-", "a".repeat(40))));
    }

    #[test]
    fn recovery_key_computed_by_python() {
        let cases = [
            (
                "C:/a/b/../c/Prof.v2.xml",
                "profile-prof_v2-a1780e059f8e2ed4",
            ),
            (
                "C:\\Ünï\\Pro file!.xml",
                "profile-pro_file_-4932673158275891",
            ),
            ("C:\\x\\.hidden", "profile-_hidden-0e81394c23848628"),
            ("C:\\x\\a.", "profile-a-d9285648c0f85419"),
            ("\\\\srv\\share\\dir\\P.xml", "profile-p-768fe86f7d7b8624"),
            ("C:\\a\\\\b\\.\\c.xml", "profile-c-202461e7b1f58ad3"),
            (
                "C:\\a\\日本語プロファイル.xml",
                "profile-日本語プロファイル-007a85ab9ed5756f",
            ),
            (
                "C:\\a\\b\\..\\..\\..\\up.xml",
                "profile-up-65615cd049ec31a6",
            ),
            (
                "c:\\Profiles\\Stick Setup (v2).XML",
                "profile-stick_setup__v2_-31803e8e3d48f931",
            ),
        ];
        for (path, want) in cases {
            assert_eq!(profile_recovery_key(path, "C:\\Windows"), want, "{path}");
        }
        let long = format!("C:\\x\\{}.xml", "é".repeat(50));
        assert_eq!(
            profile_recovery_key(&long, "C:\\Windows"),
            format!("profile-{}-437c17f0e7fa1ed5", "é".repeat(40))
        );
    }

    #[test]
    fn recovery_key_relative_paths_use_cwd() {
        let cwd = "C:\\Windows";
        assert_eq!(
            profile_recovery_key("rel\\p.xml", cwd),
            "profile-p-9ee21a1dedac8691"
        );
        assert_eq!(
            profile_recovery_key("..\\up.xml", cwd),
            "profile-up-65615cd049ec31a6"
        );
        assert_eq!(
            profile_recovery_key("\\rooted.xml", cwd),
            "profile-rooted-3346e26b777c7176"
        );
        assert_eq!(
            profile_recovery_key("plain.xml", cwd),
            "profile-plain-4f53979c93bde9c6"
        );
    }

    #[test]
    fn background_key_golden() {
        let nodes = json!([{
            "kind": "draw",
            "shape": "image",
            "plane": "background",
            "src": "pictures/photo.png"
        }]);
        let sizes = BTreeMap::from([("pictures/photo.png".to_string(), 71_i64)]);
        assert_eq!(
            background_key_text(1, &nodes, &sizes),
            "1|[{\"kind\": \"draw\", \"plane\": \"background\", \"shape\": \"image\", \
             \"src\": \"pictures/photo.png\"}]|{\"pictures/photo.png\": 71}"
        );
        assert_eq!(background_key(1, &nodes, &sizes), "e0006994534f994018d5");
    }

    #[test]
    fn json_dumps_matches_python() {
        let value = json!({"b": [1, 2.5, 1e16, 1e-5, 0.1, -0.0, null, true],
            "a": "é\"\\\n\u{1}日😀", "é": {"z": 1, "y": 2}});
        // From json.dumps(..., sort_keys=True) in Python.
        assert_eq!(
            python_json_dumps_sorted(&value),
            "{\"a\": \"\\u00e9\\\"\\\\\\n\\u0001\\u65e5\\ud83d\\ude00\", \
             \"b\": [1, 2.5, 1e+16, 1e-05, 0.1, -0.0, null, true], \
             \"\\u00e9\": {\"y\": 2, \"z\": 1}}"
        );
    }

    #[test]
    fn background_key_with_python_values() {
        let nodes = json!([{"kind": "draw", "x": 1.5, "src": "pictures/ü.png"},
            {"kind": "text", "text": "日本"}]);
        let sizes = BTreeMap::from([
            ("pictures/ü.png".to_string(), -1_i64),
            ("a.png".to_string(), 12_i64),
        ]);
        assert_eq!(
            background_key_text(2, &nodes, &sizes),
            "2|[{\"kind\": \"draw\", \"src\": \"pictures/\\u00fc.png\", \"x\": 1.5}, \
             {\"kind\": \"text\", \"text\": \"\\u65e5\\u672c\"}]|\
             {\"a.png\": 12, \"pictures/\\u00fc.png\": -1}"
        );
        assert_eq!(background_key(2, &nodes, &sizes), "1a7adbe9809186f3a3f0");
    }

    // ---- Gap fixes: values below come from the Python code (store.id_key with
    // `store.live_devices` faked to one virtual device 1A2B3C4D-5E6F-1A2B-3C4D-5E6F1A2B3C4D,
    // registry.plain_slug, ntpath.normcase), run on this Windows by
    // test/golden_files/make_fingerprint_tables.py's companion probe.

    fn live(key: &str) -> bool {
        key == "1a2b3c4d5e6f1a2b3c4d5e6f1a2b3c4d"
    }

    #[test]
    fn id_key_matches_python() {
        let cases: [(&str, &str, &str); 34] = [
            ("Keyboard", "", "6F1D2B61D5A011CFBFC7444553540000"),
            ("  keyboard  ", "", "6F1D2B61D5A011CFBFC7444553540000"),
            ("KEY BOARD", "", "name:key_board"),
            (
                "Keyboard",
                "6F1D2B61-D5A0-11CF-BFC7-444553540000",
                "6F1D2B61D5A011CFBFC7444553540000",
            ),
            (
                "Whatever",
                "{6f1d2b61-d5a0-11cf-bfc7-444553540000}",
                "6F1D2B61D5A011CFBFC7444553540000",
            ),
            ("OSC", "", "A7C3E91B4D2F4E189B062F8C1D5A6E70"),
            (
                "osc",
                "a7c3e91b-4d2f-4e18-9b06-2f8c1d5a6e70",
                "A7C3E91B4D2F4E189B062F8C1D5A6E70",
            ),
            ("Logical   Device", "", "F0AF472F8E17493BA1EB7333EE8543F2"),
            (
                "Logical Device",
                "F0AF472F-8E17-493B-A1EB-7333EE8543F2",
                "F0AF472F8E17493BA1EB7333EE8543F2",
            ),
            (
                "Xbox 360 Controller",
                "",
                "C8E4B6A13D924F179A507B2C4E8F1D60",
            ),
            (
                "Xbox",
                "c8e4b6a1-3d92-4f17-9a50-7b2c4e8f1d60",
                "C8E4B6A13D924F179A507B2C4E8F1D60",
            ),
            ("Xbox pad 2", "", "name:xbox_pad_2"),
            ("xbox_360_2", "", "name:xbox_360_2"),
            (
                "Xbox Wireless Controller",
                "",
                "name:xbox_wireless_controller",
            ),
            (
                "Xbox 360 Controller",
                "c8e4b6a1-3d92-4f17-9a50-7b2c4e8f1d60",
                "C8E4B6A13D924F179A507B2C4E8F1D60",
            ),
            (
                "Xbox pad 3",
                "c8e4b6a1-3d92-4f17-9a50-7b2c4e8f1d60",
                "C8E4B6A13D924F179A507B2C4E8F1D60",
            ),
            ("vJoy Device 1", "", "name:vjoy_device_1"),
            (
                "vJoy 2",
                "{12345678-1234-1234-1234-123456789ABC}",
                "name:vjoy_2",
            ),
            (
                "Some Stick",
                "{1A2B3C4D-5E6F-1A2B-3C4D-5E6F1A2B3C4D}",
                "name:some_stick",
            ),
            (
                "Warthog",
                "{2a2b3c4d-5e6f-1a2b-3c4d-5e6f1a2b3c4d}",
                "2A2B3C4D5E6F1A2B3C4D5E6F1A2B3C4D",
            ),
            ("Warthog", "", "name:warthog"),
            ("", "", ""),
            ("", "{abcd-ef}", "ABCDEF"),
            ("  ", "", ""),
            ("Stick.json", "", "name:stick"),
            ("Ünï Stick (v2)!", "ab-cd", "ABCD"),
            ("日本語のスティック", "", "name:日本語のスティック"),
            ("A  B..C", "x", "X"),
            ("Throttle", "  {AbC-123}  ", "  ABC123  "),
            ("Keyboard stick", "1234", "1234"),
            ("Stick", "{}", "name:stick"),
            ("ǅ stick", "", "name:ǆ_stick"),
            ("क्षि stick", "", "name:क_ष_stick"),
            ("x²y", "", "name:x²y"),
        ];
        for (name, guid, want) in cases {
            assert_eq!(id_key(name, guid, &live), want, "{name:?} {guid:?}");
        }
    }

    #[test]
    fn plain_slug_matches_python() {
        let cases: [(&str, &str); 16] = [
            ("Stick.JSON", "stick"),
            ("  A b  ", "a_b"),
            ("ǅ x", "ǆ_x"),
            ("क्षि", "क_ष"),
            ("x²y", "x²y"),
            ("Σ", "σ"),
            ("ΑΣ", "ας"),
            ("İstanbul", "i_stanbul"),
            ("ǆ", "ǆ"),
            ("ß", "ß"),
            ("ᾈ", "ᾀ"),
            ("Ⅷ", "ⅷ"),
            ("①②", "①②"),
            ("a-b_c", "a_b_c"),
            ("__a__", "a"),
            ("日本", "日本"),
        ];
        for (name, want) in cases {
            assert_eq!(plain_slug(name), want, "{name:?}");
        }
    }

    #[test]
    fn windows_lower_matches_ntpath_normcase() {
        let cases: [(&str, &str); 9] = [
            ("C:/A/Ǆb/ΑΣ", "c:\\a\\ǆb\\ασ"),
            ("ǅ", "ǅ"),
            ("Ⴧ", "Ⴧ"),
            ("ᎠᎡ", "ᎠᎡ"),
            ("ΑΣ", "ασ"),
            ("İ", "İ"),
            ("K", "k"),
            ("ÀÉÎ", "àéî"),
            ("Ꭰ", "Ꭰ"),
        ];
        for (text, want) in cases {
            // ntpath.normcase also turns "/" into "\\"; windows_abspath_normcase does that first.
            assert_eq!(windows_lower(&text.replace('/', "\\")), want, "{text:?}");
        }
        // Rust's own lower-casing differs here: the gap this fixes.
        assert_ne!("\u{1c5}".to_lowercase(), windows_lower("\u{1c5}"));
        assert_eq!(
            windows_abspath_normcase("C:/A/\u{1c4}b", "C:\\"),
            r"c:\a\ǆb"
        );
    }

    #[test]
    fn every_windows_table_entry_is_applied() {
        for line in WINDOWS_LOWER.lines() {
            let (from, to) = line.split_once(' ').unwrap();
            assert_eq!(
                windows_lower(&hex_char(from).to_string()),
                hex_char(to).to_string(),
                "{from}"
            );
        }
        assert!(WINDOWS_LOWER.lines().count() > 1000);
    }

    #[test]
    fn plain_slug_drops_what_python_does_not_know() {
        // Unassigned for Python 3.13, so not a letter: dropped.
        assert_eq!(plain_slug("\u{10d50}a"), "a");
    }
}

#[cfg(test)]
mod parity_tests;
