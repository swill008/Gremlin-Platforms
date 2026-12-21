// SPDX-License-Identifier: GPL-3.0-only

//! Module files and folder names (`store`): reading a folder, naming a device folder.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use super::calibration::Curve;
use super::claims::{guid_key, stored_guid_key, Claim};
use super::names::{module_direction, plain_slug, Direction};
use super::{ID_FILE, MODULE_FILE, RESERVED};

/// One module file, `<modules>/<folder>/module.json` (`registry.Module`).
#[derive(Clone, Debug, PartialEq)]
pub struct Module {
    /// The folder's name.
    pub slug: String,
    pub dir: PathBuf,
    pub name: String,
    pub bound_guid: String,
    pub direction: Direction,
    pub claim: Claim,
    /// Axis -> curve, the usable ones of the file's `calibration`.
    pub calibration: BTreeMap<u32, Curve>,
    /// The id key the folder holds (`store.dir_id`): device.json's id, else the module's
    /// bound id in the stored form; "" when neither.
    pub folder_id: String,
}

impl Module {
    pub fn is_output(&self) -> bool {
        self.direction == Direction::Dest
    }

    /// The module in `doc`, read from folder `dir` (`registry._read`); `None` without a name.
    pub fn from_doc(dir: &Path, doc: &Map<String, Value>, device_id: &str) -> Option<Self> {
        let slug = dir.file_name()?.to_string_lossy().into_owned();
        let text = |key: &str| {
            doc.get(key)
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_owned()
        };
        let name = [text("device"), text("boundName"), slug.trim().to_owned()]
            .into_iter()
            .find(|n| !n.is_empty())?;
        let bound_guid = text("boundGuidLocal");
        let calibration = doc
            .get("calibration")
            .and_then(Value::as_object)
            .map(|axes| {
                axes.iter()
                    .filter_map(|(axis, curve)| {
                        // The curve is looked up as the axis number in plain digits: "01" or " 1"
                        // never match.
                        let id: u32 = axis.parse().ok()?;
                        (id.to_string() == *axis).then_some(())?;
                        Some((id, Curve::from_value(curve)?))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let folder_id = if device_id.trim().is_empty() {
            stored_guid_key(&bound_guid)
        } else {
            device_id.trim().to_owned()
        };
        Some(Self {
            direction: module_direction(doc, &slug, &name),
            claim: Claim::read(doc),
            dir: dir.to_path_buf(),
            slug,
            name,
            bound_guid,
            calibration,
            folder_id,
        })
    }
}

pub(super) fn read_object(path: &Path) -> Option<Map<String, Value>> {
    let text = fs::read_to_string(path).ok()?;
    match crate::pyjson::parse(text.trim_start_matches('\u{feff}')) {
        Ok(Value::Object(doc)) => Some(doc),
        Ok(_) => None,
        Err(error) => {
            log::warn!(target: "system", "Skipped damaged file {}: {error}", path.display());
            None
        }
    }
}

/// Every device's module file in `folder`, by folder name, the program's own folders left
/// out (`registry.modules`, `store.module_files`). A missing folder has none.
pub fn read_modules(folder: &Path) -> Vec<Module> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_dir())
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| !RESERVED.contains(&n.to_string_lossy().to_lowercase().as_str()))
        })
        .collect();
    dirs.sort_by_key(|p| {
        p.file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .unwrap_or_default()
    });
    dirs.iter()
        .filter_map(|dir| {
            let doc = read_object(&dir.join(MODULE_FILE))?;
            let id = read_object(&dir.join(ID_FILE))
                .and_then(|d| d.get("id").and_then(Value::as_str).map(str::to_owned))
                .unwrap_or_default();
            Module::from_doc(dir, &doc, &id)
        })
        .collect()
}

/// An id key compared (`store._norm`): "name:" keys by slug, ids by [`guid_key`].
pub fn norm_id(key: &str) -> String {
    let text = key.trim();
    if text.is_empty() {
        return String::new();
    }
    match text.get(..5) {
        Some(prefix) if prefix.eq_ignore_ascii_case("name:") => {
            format!("name:{}", plain_slug(&text[5..]))
        }
        _ => guid_key(&stored_guid_key(text)),
    }
}

/// Windows' own device names and this program's folders can't be a device's folder name
/// (`store._WINDOWS_RESERVED`).
pub(super) fn is_windows_reserved(lower: &str) -> bool {
    matches!(lower, "con" | "prn" | "aux" | "nul")
        || ["com", "lpt"].iter().any(|prefix| {
            lower
                .strip_prefix(prefix)
                .is_some_and(|n| matches!(n, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9"))
        })
}

/// `store._fix_end`: a trailing "." or space becomes "_" (Windows drops them).
pub(super) fn fix_end(text: &str) -> String {
    let mut out = text.to_owned();
    if out.ends_with('.') || out.ends_with(' ') {
        out.pop();
        out.push('_');
    }
    out
}

/// A device's folder name from its shown name (`store.folder_name_for`): spaces collapsed,
/// characters a file name can't hold become "_", cut to 80 characters, a reserved name
/// (CON, LPT1, cache, templates ...) gets a trailing "_".
pub fn folder_name_for(shown: &str) -> String {
    let text = collapsed(shown);
    let out: String = text
        .chars()
        .map(|c| {
            if "\\/:*?\"<>|".contains(c) || u32::from(c) < 32 {
                '_'
            } else {
                c
            }
        })
        .take(NAME_LIMIT)
        .collect();
    let out = fix_end(&out);
    if out.is_empty() {
        return "Device".to_owned();
    }
    let lower = out.to_lowercase();
    if is_windows_reserved(&lower) || RESERVED.contains(&lower.as_str()) {
        if out.chars().count() >= NAME_LIMIT {
            let mut cut: String = out.chars().take(NAME_LIMIT - 1).collect();
            cut.push('_');
            return cut;
        }
        return format!("{out}_");
    }
    out
}

/// `store._numbered`: `base (n)`, the base cut so the whole fits in 80 characters.
pub(super) fn numbered(base: &str, number: u32) -> String {
    let suffix = format!(" ({number})");
    let cut: String = base.chars().take(NAME_LIMIT - suffix.len()).collect();
    format!("{}{suffix}", fix_end(&cut))
}

/// The text with runs of spaces collapsed.
pub(super) fn collapsed(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `store._same_name`: spaces collapsed, case ignored.
pub(crate) fn same_name(left: &str, right: &str) -> bool {
    collapsed(left).to_lowercase() == collapsed(right).to_lowercase()
}

/// Folder names are cut to this (`store.NAME_LIMIT`).
pub(super) const NAME_LIMIT: usize = 80;
