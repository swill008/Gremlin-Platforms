// SPDX-License-Identifier: GPL-3.0-only
//! The keybinds store (S22): imported keybinds, kept byte for byte in the plugin's data folder.
//!
//! `<data>/keybinds/index.json` lists them (id, name, from whom, date, note, the file, and the
//! name Make Active last gave it in Elite); each file is `<data>/keybinds/<id>.binds`, exactly the
//! bytes that were imported; the hardware swap of one is `<data>/keybinds/<id>.hardware.json`.
//! The game's own keybinds are not kept here: they are read live from Elite's Bindings folder,
//! and which keybinds are Active is what `StartPreset.4.start` says.

use crate::util::{read_text_limited, write_atomic};
use base64::Engine as _;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

const FOLDER: &str = "keybinds";
const INDEX: &str = "index.json";
/// Most imported keybinds kept.
pub const MAX_ITEMS: usize = 200;
/// Longest name, from-whom or note text.
const MAX_TEXT: usize = 200;

/// One imported keybinds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub from: String,
    pub date: String,
    pub note: String,
    /// The kept file's name inside the store folder.
    pub file: String,
    /// The preset name Make Active wrote it under in Elite ("" = never).
    pub made_active_as: String,
    /// When it was imported, in Unix seconds (0 = not recorded).
    pub imported_at: u64,
}

impl Entry {
    fn to_json(&self) -> Value {
        json!({
            "id": self.id, "name": self.name, "from": self.from, "date": self.date,
            "note": self.note, "file": self.file, "madeActiveAs": self.made_active_as,
            "importedAt": self.imported_at,
        })
    }

    fn from_json(v: &Value) -> Option<Entry> {
        let text = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let id = text("id");
        let file = text("file");
        if !safe_id(&id) || file != format!("{id}.binds") {
            return None;
        }
        Some(Entry {
            id,
            name: text("name"),
            from: text("from"),
            date: text("date"),
            note: text("note"),
            file,
            made_active_as: text("madeActiveAs"),
            imported_at: v.get("importedAt").and_then(Value::as_u64).unwrap_or(0),
        })
    }
}

/// The store of one plugin data folder.
#[derive(Debug, Clone)]
pub struct Store {
    dir: PathBuf,
    pub items: Vec<Entry>,
}

/// An id made by the store: lower-case letters, digits and '-', not empty. Ids are used in file
/// names, so an index entry with any other id is ignored.
pub fn safe_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 80
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// "Alex's Mining layout" -> "alex-s-mining-layout".
fn slug(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
        if out.len() >= 40 {
            break;
        }
    }
    let out = out.trim_end_matches('-').to_string();
    if out.is_empty() {
        "keybinds".to_string()
    } else {
        out
    }
}

/// A text from the user, without control characters, at most `MAX_TEXT` characters, trimmed.
pub fn clean_text(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .take(MAX_TEXT)
        .collect::<String>()
        .trim()
        .to_string()
}

impl Store {
    /// Reads the store of a data folder; none or a damaged index is an empty store.
    pub fn load(data: &Path) -> Store {
        let dir = data.join(FOLDER);
        let items = read_text_limited(&dir.join(INDEX), 1024 * 1024)
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .and_then(|v| v.get("items").and_then(Value::as_array).cloned())
            .map(|list| list.iter().filter_map(Entry::from_json).collect())
            .unwrap_or_default();
        Store { dir, items }
    }

    /// Keeps the index.
    pub fn save(&self) -> Result<(), String> {
        fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        let list: Vec<Value> = self.items.iter().map(Entry::to_json).collect();
        let text =
            serde_json::to_string_pretty(&json!({ "items": list })).map_err(|e| e.to_string())?;
        write_atomic(&self.dir.join(INDEX), &text)
    }

    /// One imported keybinds by id.
    pub fn get(&self, id: &str) -> Option<&Entry> {
        self.items.iter().find(|e| e.id == id)
    }

    /// The store's folder (kept files and index).
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The kept file of an entry.
    pub fn file_path(&self, entry: &Entry) -> PathBuf {
        self.dir.join(&entry.file)
    }

    /// The hardware swap file of an entry.
    pub fn hardware_path(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.hardware.json"))
    }

    /// Keeps the bytes of an imported file as a new entry and returns it.
    pub fn add(
        &mut self,
        bytes: &[u8],
        name: &str,
        from: &str,
        date: &str,
        note: &str,
    ) -> Result<Entry, String> {
        if self.items.len() >= MAX_ITEMS {
            return Err(format!(
                "Gremlin keeps at most {MAX_ITEMS} imported keybinds. Delete one first."
            ));
        }
        let name = clean_text(name);
        let from = clean_text(from);
        let base = slug(&format!("{from} {name}"));
        let mut id = base.clone();
        let mut n = 2;
        while self.get(&id).is_some() || self.dir.join(format!("{id}.binds")).exists() {
            id = format!("{base}-{n}");
            n += 1;
        }
        fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        let entry = Entry {
            file: format!("{id}.binds"),
            id,
            name,
            from,
            date: clean_text(date),
            note: clean_text(note),
            made_active_as: String::new(),
            imported_at: 0,
        };
        // The bytes as they came: no re-encoding, no BOM or line-ending change.
        let tmp = self.dir.join(format!("{}.tmp", entry.id));
        fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
        fs::rename(&tmp, self.file_path(&entry)).map_err(|e| e.to_string())?;
        // The plugin has no clock (see snapshots.rs): the kept copy was written just now, so its
        // modified time is the time of the import.
        let mut entry = entry;
        entry.imported_at = fs::metadata(self.file_path(&entry))
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs());
        self.items.push(entry.clone());
        if let Err(e) = self.save() {
            let _ = fs::remove_file(self.file_path(&entry));
            self.items.retain(|x| x.id != entry.id);
            return Err(e);
        }
        Ok(entry)
    }

    /// Changes the name, from-whom or note of an entry (only the ones given).
    pub fn rename(
        &mut self,
        id: &str,
        name: Option<&str>,
        from: Option<&str>,
        note: Option<&str>,
    ) -> Result<Entry, String> {
        let Some(entry) = self.items.iter_mut().find(|e| e.id == id) else {
            return Err(format!("There are no imported keybinds {id}."));
        };
        if let Some(n) = name {
            let n = clean_text(n);
            if n.is_empty() {
                return Err("The name can't be empty.".to_string());
            }
            entry.name = n;
        }
        if let Some(f) = from {
            entry.from = clean_text(f);
        }
        if let Some(t) = note {
            entry.note = clean_text(t);
        }
        let out = entry.clone();
        self.save()?;
        Ok(out)
    }

    /// Records the preset name Make Active gives the entry in Elite.
    pub fn set_made_active_as(&mut self, id: &str, name: &str) -> Result<(), String> {
        if let Some(entry) = self.items.iter_mut().find(|e| e.id == id) {
            entry.made_active_as = name.to_string();
        }
        self.save()
    }

    /// Removes an entry, its kept file and its hardware swap (only inside the store folder).
    pub fn delete(&mut self, id: &str) -> Result<(), String> {
        let Some(entry) = self.get(id).cloned() else {
            return Err(format!("There are no imported keybinds {id}."));
        };
        self.items.retain(|e| e.id != id);
        self.save()?;
        let _ = fs::remove_file(self.file_path(&entry));
        let _ = fs::remove_file(self.hardware_path(id));
        Ok(())
    }
}

/// Reads a whole file of at most `max_bytes` as bytes (BOM and line endings kept).
pub fn read_bytes_limited(path: &Path, max_bytes: u64) -> Result<Vec<u8>, String> {
    let meta = fs::metadata(path).map_err(|e| e.to_string())?;
    if meta.len() > max_bytes {
        return Err(format!("the file is larger than {} KiB", max_bytes / 1024));
    }
    let file = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    file.take(max_bytes + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > max_bytes {
        return Err(format!("the file is larger than {} KiB", max_bytes / 1024));
    }
    Ok(bytes)
}

/// The text of file bytes: UTF-8, BOM dropped (for reading only; writes work on the bytes).
pub fn text_of(bytes: &[u8]) -> Result<&str, String> {
    let text = std::str::from_utf8(bytes).map_err(|_| "the file is not UTF-8 text".to_string())?;
    Ok(text.trim_start_matches('\u{feff}'))
}

/// SHA-256 of bytes as lower-case hex (the `expectHash` and `newHash` of a file write plan).
pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// Bytes as standard base64 (the `bytes_b64` of a file write plan).
pub fn to_b64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// Standard base64 to bytes.
pub fn from_b64(text: &str) -> Result<Vec<u8>, String> {
    base64::engine::general_purpose::STANDARD
        .decode(text.trim())
        .map_err(|_| "bytes_b64 is not base64.".to_string())
}

/// A file's modified date as yyyy-mm-dd ("" when unknown).
pub fn file_date(path: &Path) -> String {
    let Ok(modified) = fs::metadata(path).and_then(|m| m.modified()) else {
        return String::new();
    };
    let Ok(since) = modified.duration_since(std::time::UNIX_EPOCH) else {
        return String::new();
    };
    let days = i64::try_from(since.as_secs() / 86_400).unwrap_or(0);
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Days since 1970-01-01 to (year, month, day) (H. Hinnant's civil_from_days).
pub(crate) fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = u32::try_from(doy - (153 * mp + 2) / 5 + 1).unwrap_or(1);
    let m = u32::try_from(if mp < 10 { mp + 3 } else { mp - 9 }).unwrap_or(1);
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_to_dates_and_ids() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_806), (2026, 12, 19));
        assert_eq!(slug("Alex's Mining layout"), "alex-s-mining-layout");
        assert_eq!(slug("!!!"), "keybinds");
        assert!(!safe_id("../x"));
    }
}
