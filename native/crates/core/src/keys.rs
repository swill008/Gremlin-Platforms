// SPDX-License-Identifier: GPL-3.0-only

//! The keyboard key tables and lookups (`Key`, `key_from_code`,
//! `key_from_name`, `modifier_keys`, and the keyboard functions of the script API).
//!
//! The three layout-dependent Windows calls (`MapVirtualKeyExW`, `ToUnicodeEx`,
//! `VkKeyScanExW`, all on the current keyboard layout) sit behind [`KeyLayout`]; core has no
//! Windows calls, so os_win implements the trait and tests use a fake. Sending keys
//! (`send_key_down`, the key sender thread) is not here: it belongs to os_win.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use crate::{GremlinError, Result};

/// The layout-dependent Windows calls the lookups need (all on the current keyboard layout).
pub trait KeyLayout {
    /// `MapVirtualKeyExW(value, MAPVK_VSC_TO_VK_EX = 3)`. `value` is the scan code, or
    /// `0xE0 << 8 | scan_code` for an extended key. 0 means no key.
    fn scan_to_virtual(&self, value: u32) -> u32;
    /// `MapVirtualKeyExW(vk, MAPVK_VK_TO_VSC_EX = 4)`.
    fn virtual_to_scan(&self, virtual_code: u32) -> u32;
    /// `VkKeyScanExW(character, layout)`: the virtual key in the low byte, shift state above;
    /// -1 when the layout has no key for it.
    fn vk_key_scan(&self, character: char) -> i16;
    /// `ToUnicodeEx(vk, 0, no keys down, .., flags 0)`; `None` when it gives no text. It is
    /// called three times (dead keys); the implementation must do the same.
    fn to_unicode(&self, virtual_code: u32) -> Option<String>;
}

/// A single key on the keyboard.
#[derive(Debug, Clone)]
pub struct Key {
    name: String,
    scan_code: u32,
    is_extended: bool,
    virtual_code: u32,
    lookup_name: Option<String>,
}

impl Key {
    /// A key with no lookup name yet.
    pub fn new(name: &str, scan_code: u32, is_extended: bool, virtual_code: u32) -> Self {
        Self {
            name: name.to_string(),
            scan_code,
            is_extended,
            virtual_code,
            lookup_name: None,
        }
    }

    /// The name used to show the key.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The scan code set value.
    pub fn scan_code(&self) -> u32 {
        self.scan_code
    }

    /// Whether the scan code is extended.
    pub fn is_extended(&self) -> bool {
        self.is_extended
    }

    /// The virtual key code Windows assigns.
    pub fn virtual_code(&self) -> u32 {
        self.virtual_code
    }

    /// The lookup name if set, else the name.
    pub fn lookup_name(&self) -> &str {
        self.lookup_name.as_deref().unwrap_or(&self.name)
    }

    /// Sets the lookup name; once only (a second set is an error).
    #[cfg(test)]
    pub fn set_lookup_name(&mut self, name: &str) -> Result<()> {
        if self.lookup_name.is_some() {
            return Err(GremlinError::keyboard(
                "Setting lookup name repeatedly".to_string(),
            ));
        }
        self.lookup_name = Some(name.to_string());
        Ok(())
    }

    /// The hash of the key, which is also what its `==` compares: the scan code, plus
    /// `0x0E << 8` when extended (so a scan code above 0xFF can collide; kept as is).
    pub fn key_hash(&self) -> u32 {
        if self.is_extended {
            (0x0E << 8) + self.scan_code
        } else {
            self.scan_code
        }
    }
}

impl PartialEq for Key {
    fn eq(&self, other: &Self) -> bool {
        self.key_hash() == other.key_hash()
    }
}

impl Eq for Key {}

impl Hash for Key {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.key_hash().hash(state);
    }
}

/// The built-in keys: (table name, name, scan code, extended, virtual code), in the old
/// dictionary order (a later entry with the same scan code and flag wins the code lookup).
const STATIC_KEYS: &[(&str, &str, u32, bool, u32)] = &[
    // Function keys
    ("f1", "F1", 0x3B, false, 0x70),
    ("f2", "F2", 0x3C, false, 0x71),
    ("f3", "F3", 0x3D, false, 0x72),
    ("f4", "F4", 0x3E, false, 0x73),
    ("f5", "F5", 0x3F, false, 0x74),
    ("f6", "F6", 0x40, false, 0x75),
    ("f7", "F7", 0x41, false, 0x76),
    ("f8", "F8", 0x42, false, 0x77),
    ("f9", "F9", 0x43, false, 0x78),
    ("f10", "F10", 0x44, false, 0x79),
    ("f11", "F11", 0x57, false, 0x7A),
    ("f12", "F12", 0x58, false, 0x7B),
    // Control keys
    ("printscreen", "Print Screen", 0x37, true, 0x2A),
    ("scrolllock", "Scroll Lock", 0x46, false, 0x91),
    ("pause", "Pause", 0x45, false, 0x13),
    // 6 control block
    ("insert", "Insert", 0x52, true, 0x2D),
    ("home", "Home", 0x47, true, 0x24),
    ("pageup", "PageUp", 0x49, true, 0x21),
    ("delete", "Delete", 0x53, true, 0x2E),
    ("end", "End", 0x4F, true, 0x23),
    ("pagedown", "PageDown", 0x51, true, 0x22),
    // Arrow keys
    ("up", "Up", 0x48, true, 0x26),
    ("left", "Left", 0x4B, true, 0x25),
    ("down", "Down", 0x50, true, 0x28),
    ("right", "Right", 0x4D, true, 0x27),
    // Numpad
    ("numlock", "NumLock", 0x45, true, 0x90),
    ("npdivide", "Numpad /", 0x35, true, 0x6F),
    ("npmultiply", "Numpad *", 0x37, false, 0x6A),
    ("npminus", "Numpad -", 0x4A, false, 0x6D),
    ("npplus", "Numpad +", 0x4E, false, 0x6B),
    ("npenter", "Numpad Enter", 0x1C, true, 0x0D),
    ("npdelete", "Numpad Delete", 0x53, false, 0x6E),
    ("np0", "Numpad 0", 0x52, false, 0x60),
    ("np1", "Numpad 1", 0x4F, false, 0x61),
    ("np2", "Numpad 2", 0x50, false, 0x62),
    ("np3", "Numpad 3", 0x51, false, 0x63),
    ("np4", "Numpad 4", 0x4B, false, 0x64),
    ("np5", "Numpad 5", 0x4C, false, 0x65),
    ("np6", "Numpad 6", 0x4D, false, 0x66),
    ("np7", "Numpad 7", 0x47, false, 0x67),
    ("np8", "Numpad 8", 0x48, false, 0x68),
    ("np9", "Numpad 9", 0x49, false, 0x69),
    // Misc keys
    ("backspace", "Backspace", 0x0E, false, 0x08),
    ("space", "Space", 0x39, false, 0x20),
    ("tab", "Tab", 0x0F, false, 0x09),
    ("capslock", "CapsLock", 0x3A, false, 0x14),
    ("leftshift", "Left Shift", 0x2A, false, 0xA0),
    ("leftcontrol", "Left Control", 0x1D, false, 0xA2),
    ("leftwin", "Left Win", 0x5B, true, 0x5B),
    ("leftalt", "Left Alt", 0x38, false, 0xA4),
    // Right shift exists in both an extended and a non-extended version.
    ("rightshift", "Right Shift", 0x36, false, 0xA1),
    ("rightshift2", "Right Shift", 0x36, true, 0xA1),
    ("rightcontrol", "Right Control", 0x1D, true, 0xA3),
    ("rightwin", "Right Win", 0x5C, true, 0x5C),
    ("rightalt", "Right Alt", 0x38, true, 0xA5),
    ("apps", "Apps", 0x5D, true, 0x5D),
    ("enter", "Enter", 0x1C, false, 0x0D),
    ("esc", "Esc", 0x01, false, 0x1B),
    // Various odd keys
    ("noname", "Noname", 0xFC, false, 0xFC),
    ("eraseeof", "EraseEof", 0xF9, false, 0xF9),
    ("zoom", "Zoom", 0xFB, false, 0xFB),
    // Expanded function keys: real scan codes, not the virtual key codes
    ("f13", "F13", 0x64, false, 0x7C),
    ("f14", "F14", 0x65, false, 0x7D),
    ("f15", "F15", 0x66, false, 0x7E),
    ("f16", "F16", 0x67, false, 0x7F),
    ("f17", "F17", 0x68, false, 0x80),
    ("f18", "F18", 0x69, false, 0x81),
    ("f19", "F19", 0x6A, false, 0x82),
    ("f20", "F20", 0x6B, false, 0x83),
    ("f21", "F21", 0x6C, false, 0x84),
    ("f22", "F22", 0x6D, false, 0x85),
    ("f23", "F23", 0x6E, false, 0x86),
    ("f24", "F24", 0x76, false, 0x87),
];

/// The table names `modifier_keys` returns, in the old order.
const MODIFIER_NAMES: [&str; 9] = [
    "leftshift",
    "leftcontrol",
    "leftalt",
    "rightshift",
    "rightshift2",
    "rightcontrol",
    "rightalt",
    "leftwin",
    "rightwin",
];

/// The name and scan code lookups: the built-in keys plus every key found
/// through the layout so far.
#[derive(Debug, Clone)]
pub struct KeyTables {
    by_name: HashMap<String, Key>,
    by_scan: HashMap<(u32, bool), Key>,
}

impl Default for KeyTables {
    fn default() -> Self {
        Self::new()
    }
}

impl KeyTables {
    /// The built-in keys only.
    pub fn new() -> Self {
        let mut by_name = HashMap::new();
        let mut by_scan = HashMap::new();
        for &(table_name, name, scan, ext, vk) in STATIC_KEYS {
            let mut key = Key::new(name, scan, ext, vk);
            key.lookup_name = Some(table_name.to_string());
            by_scan.insert((scan, ext), key.clone());
            by_name.insert(table_name.to_string(), key);
        }
        Self { by_name, by_scan }
    }

    /// The built-in keys in table order (the table name and the key).
    pub fn static_keys(&self) -> impl Iterator<Item = (&'static str, &Key)> + '_ {
        STATIC_KEYS
            .iter()
            .map(|&(table_name, ..)| (table_name, &self.by_name[table_name]))
    }

    /// The shown name of the built-in key on this scan code (none for a key only the layout
    /// knows, which needs `key_from_code`).
    pub fn static_name(&self, scan_code: u32, is_extended: bool) -> Option<&str> {
        STATIC_KEYS
            .iter()
            .find(|&&(_, _, scan, ext, _)| (scan, ext) == (scan_code, is_extended))
            .map(|&(_, name, ..)| name)
    }

    /// The nine modifier keys.
    pub fn modifier_keys(&self) -> Vec<Key> {
        MODIFIER_NAMES
            .iter()
            .map(|name| self.by_name[*name].clone())
            .collect()
    }

    /// The key for a name (case and spaces ignored), else the key a
    /// single character is on in the current layout.
    ///
    /// # Errors
    /// `KeyboardError` ("Invalid key name specified: <name>.") when neither finds a key; also
    /// what `key_from_code` raises for the character's key.
    pub fn key_from_name(&mut self, layout: &dyn KeyLayout, name: &str) -> Result<Key> {
        let key_name = name.to_lowercase().replace(' ', "");
        if let Some(key) = self.by_name.get(&key_name) {
            return Ok(key.clone());
        }
        // Find the key the character is on, then name it as a lookup by code would
        // ("a" -> "A"), so the name never depends on which lookup ran first.
        let Some((scan, ext)) = unicode_to_key(layout, name) else {
            let msg = format!("Invalid key name specified: {name}.");
            ::log::warn!(target: "system", "{msg}");
            return Err(GremlinError::keyboard(msg));
        };
        let key = self.key_from_code(layout, scan, ext)?;
        self.by_name.insert(key_name, key.clone());
        Ok(key)
    }

    /// The key for a scan code and extended flag.
    ///
    /// # Errors
    /// `KeyboardError` ("Invalid scan code specified: (<scan>, <True|False>)") when Windows
    /// has no virtual key for it (0xFF).
    pub fn key_from_code(
        &mut self,
        layout: &dyn KeyLayout,
        scan_code: u32,
        is_extended: bool,
    ) -> Result<Key> {
        if let Some(key) = self.by_scan.get(&(scan_code, is_extended)) {
            return Ok(key.clone());
        }
        let value = if is_extended {
            0xE0 << 8 | scan_code
        } else {
            scan_code
        };
        let virtual_code = layout.scan_to_virtual(value);
        let name = virtual_input_to_unicode(layout, virtual_code);
        if virtual_code == 0xFF {
            let msg = format!(
                "Invalid scan code specified: ({scan_code}, {})",
                if is_extended { "True" } else { "False" }
            );
            ::log::warn!(target: "system", "{msg}");
            return Err(GremlinError::keyboard(msg));
        }
        let key = Key::new(&name, scan_code, is_extended, virtual_code);
        self.by_scan.insert((scan_code, is_extended), key.clone());
        self.by_name.insert(name.to_lowercase(), key.clone());
        Ok(key)
    }
}

/// The upper-case text of the key, or its virtual code
/// as `0x..` (and an error in the log) when the layout gives none.
fn virtual_input_to_unicode(layout: &dyn KeyLayout, virtual_code: u32) -> String {
    match layout.to_unicode(virtual_code) {
        Some(text) => text.to_uppercase(),
        None => {
            ::log::error!(
                target: "system",
                "No translation for key {virtual_code:#x} available"
            );
            format!("{virtual_code:#x}")
        }
    }
}

/// (scan code, extended) of the key a single character is on.
/// Extended is always false, as in the old program: its test `code_value << 8 & 0xE0` looks at bits
/// the shift just cleared.
fn unicode_to_key(layout: &dyn KeyLayout, character: &str) -> Option<(u32, bool)> {
    let mut chars = character.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else {
        return None;
    };
    let virtual_code = (layout.vk_key_scan(c) as u16 & 0x00FF) as u32;
    if virtual_code == 0xFF {
        return None;
    }
    let code_value = layout.virtual_to_scan(virtual_code);
    Some((code_value & 0xFF, false))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    /// The fixed layout stored in the golden file (kept by hand).
    struct FakeLayout {
        scan_to_vk: HashMap<u32, u32>,
        vk_to_scan: HashMap<u32, u32>,
        to_unicode: HashMap<u32, String>,
        char_to_vk: HashMap<char, i16>,
    }

    fn table(doc: &Value, name: &str) -> Vec<(String, Value)> {
        doc["layout"][name]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect()
    }

    impl FakeLayout {
        fn from_golden(doc: &Value) -> Self {
            let ints = |name: &str| {
                table(doc, name)
                    .into_iter()
                    .map(|(k, v)| (k.parse().unwrap(), v.as_u64().unwrap() as u32))
                    .collect::<HashMap<u32, u32>>()
            };
            Self {
                scan_to_vk: ints("scan_to_vk"),
                vk_to_scan: ints("vk_to_scan"),
                to_unicode: table(doc, "to_unicode")
                    .into_iter()
                    .map(|(k, v)| (k.parse().unwrap(), v.as_str().unwrap().to_string()))
                    .collect(),
                char_to_vk: table(doc, "char_to_vk")
                    .into_iter()
                    .map(|(k, v)| (k.chars().next().unwrap(), v.as_i64().unwrap() as i16))
                    .collect(),
            }
        }
    }

    impl KeyLayout for FakeLayout {
        fn scan_to_virtual(&self, value: u32) -> u32 {
            self.scan_to_vk.get(&value).copied().unwrap_or(0)
        }
        fn virtual_to_scan(&self, virtual_code: u32) -> u32 {
            self.vk_to_scan.get(&virtual_code).copied().unwrap_or(0)
        }
        fn vk_key_scan(&self, character: char) -> i16 {
            self.char_to_vk.get(&character).copied().unwrap_or(-1)
        }
        fn to_unicode(&self, virtual_code: u32) -> Option<String> {
            self.to_unicode.get(&virtual_code).cloned()
        }
    }

    fn golden() -> Value {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../test/golden_files/key_tables.json"
        );
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    fn check_key(key: &Key, want: &Value, what: &str) {
        assert_eq!(key.name(), want["name"].as_str().unwrap(), "{what} name");
        assert_eq!(
            u64::from(key.scan_code()),
            want["scan_code"].as_u64().unwrap(),
            "{what} scan"
        );
        assert_eq!(
            key.is_extended(),
            want["is_extended"].as_bool().unwrap(),
            "{what} ext"
        );
        assert_eq!(
            u64::from(key.virtual_code()),
            want["virtual_code"].as_u64().unwrap(),
            "{what} vk"
        );
        assert_eq!(
            key.lookup_name(),
            want["lookup_name"].as_str().unwrap(),
            "{what} lookup"
        );
        assert_eq!(
            u64::from(key.key_hash()),
            want["hash"].as_u64().unwrap(),
            "{what} hash"
        );
    }

    /// Every built-in key's fields, in the old table order.
    #[test]
    fn static_table_matches_python() {
        let doc = golden();
        let tables = KeyTables::new();
        let want = doc["static_keys"].as_array().unwrap();
        let got: Vec<_> = tables.static_keys().collect();
        assert_eq!(got.len(), want.len());
        for ((table_name, key), want) in got.iter().zip(want) {
            assert_eq!(*table_name, want["table_name"].as_str().unwrap());
            check_key(key, want, table_name);
        }
    }

    /// UP-F13-F24 (02): F13-F24 carry their real set-1 scan codes (0x64-0x6E, then 0x76 for
    /// F24), not their virtual key codes (0x7C-0x87), so a sent or recorded F13-F24 is that
    /// key and no other.
    #[test]
    fn f13_to_f24_have_their_real_scan_codes() {
        let tables = KeyTables::new();
        let scans = [
            0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6A, 0x6B, 0x6C, 0x6D, 0x6E, 0x76,
        ];
        for (n, scan) in (13..=24).zip(scans) {
            let table_name = format!("f{n}");
            let key = tables
                .static_keys()
                .find(|(name, _)| *name == table_name)
                .map(|(_, key)| key)
                .unwrap_or_else(|| panic!("{table_name} is in the table"));
            assert_eq!(key.name(), format!("F{n}"));
            assert_eq!(key.scan_code(), scan, "F{n} scan code");
            assert!(!key.is_extended(), "F{n} is not extended");
            assert_eq!(key.virtual_code(), 0x7C + (n - 13), "F{n} virtual key");
        }
    }

    /// `modifier_keys()` after every lookup ran.
    #[test]
    fn modifier_keys_match_python() {
        let doc = golden();
        let tables = KeyTables::new();
        let want: Vec<_> = doc["modifier_keys"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        let got = tables.modifier_keys();
        assert_eq!(got.len(), 9);
        for (key, name) in got.iter().zip(want) {
            assert_eq!(key.lookup_name(), name);
        }
    }

    /// Every ordered lookup (cache state carries between steps), results and error texts.
    #[test]
    fn lookups_match_python_in_order() {
        let doc = golden();
        let layout = FakeLayout::from_golden(&doc);
        let mut tables = KeyTables::new();
        let steps = doc["steps"].as_array().unwrap();
        assert!(steps.len() > 100);
        let (mut ok, mut errors) = (0, 0);
        for (i, step) in steps.iter().enumerate() {
            let result = if step["op"] == "code" {
                tables.key_from_code(
                    &layout,
                    step["scan_code"].as_u64().unwrap() as u32,
                    step["is_extended"].as_bool().unwrap(),
                )
            } else {
                tables.key_from_name(&layout, step["name"].as_str().unwrap())
            };
            let what = format!("step {i} {step}");
            match (result, step.get("error")) {
                (Ok(key), None) => {
                    ok += 1;
                    check_key(&key, &step["key"], &what);
                }
                (Err(GremlinError::Keyboard(msg)), Some(want)) => {
                    errors += 1;
                    assert_eq!(msg, want.as_str().unwrap(), "{what}");
                }
                (other, _) => panic!("{what}: got {other:?}"),
            }
        }
        assert!(ok > 80 && errors >= 8, "ok {ok}, errors {errors}");
    }

    /// Key names do not depend on which lookup ran first.
    #[test]
    fn name_lookup_first_gives_the_code_name() {
        let doc = golden();
        let layout = FakeLayout::from_golden(&doc);
        let mut tables = KeyTables::new();
        assert_eq!(tables.key_from_name(&layout, "a").unwrap().name(), "A");
        assert_eq!(
            tables.key_from_code(&layout, 0x1E, false).unwrap().name(),
            "A"
        );
        assert_eq!(
            tables.key_from_code(&layout, 0x1F, false).unwrap().name(),
            "S"
        );
        assert_eq!(tables.key_from_name(&layout, "s").unwrap().name(), "S");
    }

    #[test]
    fn lookup_name_can_be_set_once() {
        let mut key = Key::new("A", 0x1E, false, 0x41);
        assert_eq!(key.lookup_name(), "A");
        key.set_lookup_name("a").unwrap();
        assert_eq!(key.lookup_name(), "a");
        assert!(matches!(
            key.set_lookup_name("b"),
            Err(GremlinError::Keyboard(m)) if m == "Setting lookup name repeatedly"
        ));
    }

    /// Equality is the hash: same scan code and flag, whatever the name.
    #[test]
    fn equality_is_scan_code_and_flag() {
        assert_eq!(Key::new("x", 0x1C, true, 1), Key::new("y", 0x1C, true, 2));
        assert_ne!(Key::new("x", 0x1C, true, 1), Key::new("x", 0x1C, false, 1));
    }
}
