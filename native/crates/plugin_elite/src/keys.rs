// SPDX-License-Identifier: GPL-3.0-only
//! Elite's key names (DirectInput names) to Windows scan codes (S21).
//!
//! Elite's `Key_X` names are places on the keyboard, in DirectInput's code. A DIK value below
//! 0x80 is the plain scan code; 0x80 and above is the extended key with scan code DIK - 0x80.
//! The table is `plugins/elite-dangerous/data/keys.json`, built into the DLL.

use crate::util::spaced;
use serde_json::Value;
use std::sync::OnceLock;

const KEYS_JSON: &str = include_str!("../../../../plugins/elite-dangerous/data/keys.json");

/// One row of the table.
#[derive(Debug, Clone)]
pub struct KeyEntry {
    pub name: String,
    pub dik: Option<u8>,
    /// Set for a name with no counterpart Gremlin can send.
    pub reason: Option<String>,
}

/// A key Gremlin can send: Windows scan code (set 1) and the extended flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Key {
    pub scan: u8,
    pub extended: bool,
}

/// What a name from the game's file turned into.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyLookup {
    Key(Key),
    /// The name is known, no key Gremlin can send; the text says why.
    NoCounterpart(String),
    Unknown,
}

fn parse_table(text: &str) -> Vec<KeyEntry> {
    let mut entries = Vec::new();
    let Ok(root) = serde_json::from_str::<Value>(text) else {
        return entries;
    };
    for field in ["keys", "noCounterpart"] {
        let Some(list) = root.get(field).and_then(Value::as_array) else {
            continue;
        };
        for item in list {
            let Some(name) = item.get("name").and_then(Value::as_str) else {
                continue;
            };
            let dik = item
                .get("dik")
                .and_then(Value::as_u64)
                .and_then(|d| u8::try_from(d).ok());
            let reason = if field == "noCounterpart" {
                Some(
                    item.get("reason")
                        .and_then(Value::as_str)
                        .unwrap_or("No key Gremlin can send.")
                        .to_string(),
                )
            } else {
                None
            };
            entries.push(KeyEntry {
                name: name.to_string(),
                dik,
                reason,
            });
        }
    }
    entries
}

/// Every row of the table (keys first, then the names with no counterpart).
pub fn entries() -> &'static [KeyEntry] {
    static TABLE: OnceLock<Vec<KeyEntry>> = OnceLock::new();
    TABLE.get_or_init(|| parse_table(KEYS_JSON))
}

/// DirectInput's rule: the scan code and extended flag of a DIK value.
pub fn key_from_dik(dik: u8) -> Key {
    if dik >= 0x80 {
        Key {
            scan: dik - 0x80,
            extended: true,
        }
    } else {
        Key {
            scan: dik,
            extended: false,
        }
    }
}

/// Looks up one of Elite's key names.
pub fn lookup(name: &str) -> KeyLookup {
    let Some(entry) = entries().iter().find(|e| e.name.eq_ignore_ascii_case(name)) else {
        return KeyLookup::Unknown;
    };
    match (&entry.reason, entry.dik) {
        (Some(reason), _) => KeyLookup::NoCounterpart(reason.clone()),
        (None, Some(dik)) => KeyLookup::Key(key_from_dik(dik)),
        (None, None) => KeyLookup::Unknown,
    }
}

/// The name shown to the user: "Key_LeftControl" -> "Left Control", "Key_L" -> "L".
pub fn display_name(elite_name: &str) -> String {
    spaced(elite_name.strip_prefix("Key_").unwrap_or(elite_name))
}

/// The shown name of the key with this scan code, for describing bindings Gremlin already holds.
pub fn name_of_scan(scan: u8, extended: bool) -> Option<String> {
    let dik = if extended {
        u16::from(scan) + 0x80
    } else {
        u16::from(scan)
    };
    entries()
        .iter()
        .find(|e| e.reason.is_none() && e.dik.map(u16::from) == Some(dik))
        .map(|e| display_name(&e.name))
}

/// Elite's own name of the key with this scan code ("Key_L"), the reverse of [`lookup`]: what
/// Rebind in Elite writes for a heard key (S27). Names with no counterpart Gremlin can send are
/// never given (the same rule as [`name_of_scan`]).
pub fn elite_name_of_scan(scan: u8, extended: bool) -> Option<&'static str> {
    let dik = if extended {
        u16::from(scan) + 0x80
    } else {
        u16::from(scan)
    };
    entries()
        .iter()
        .find(|e| e.reason.is_none() && e.dik.map(u16::from) == Some(dik))
        .map(|e| e.name.as_str())
}
