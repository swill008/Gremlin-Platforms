// SPDX-License-Identifier: GPL-3.0-only

//! The one owner of every registered setting: the Rust twin of everything the old program registered
//! with `Configuration().register(...)` (the modules' import-time registrations, the action
//! plug-ins', and `joystick_gremlin.register_config_options` with the functions it calls), so
//! Options lists them and a read finds a registered type and default (gaps WIRE5-SETTINGS-REGISTRY
//! and WIRE4-OPTIONS-REGISTER).
//!
//! [`TABLE`] holds each setting in the order the old program first registered it; [`register_all`] adds
//! them to a [`Config`] once at start, before `purge_unused`. `test/golden_files/
//! settings_registry_expected.json` (from saved answers, kept by hand) is the old program's own
//! registry; the test `table_equals_python_golden` keeps the table equal to it.
//!
//! Folder settings are written as the golden writes them: `<PROFILE>` is the Gremlin Platforms
//! folder in the user profile, `<DATA>` the data folder; [`register_with`] fills them in.
//!
//! The subsystems that re-register their own settings with the saved value (the old `ensure_*`
//! functions: trace, HidHide, Screen Saver Mode, the update keys, the Device Mapping Editor's)
//! keep doing so, as the old program did; registering the same option again changes nothing.

use std::path::Path;

use serde_json::{Map, Value as Json};

use crate::config::{Config, PropertyType, Value};
use crate::data_folder::DataFolders;

mod table;
use table::TABLE;

/// A setting's registered default.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Def {
    Bool(bool),
    Int(i64),
    Float(f64),
    /// A string or a selection.
    Text(&'static str),
    /// A folder: `<PROFILE>`, `<DATA>`, or either followed by `/name`; empty for none.
    Path(&'static str),
    /// A list or dict, as JSON text.
    Json(&'static str),
}

/// One registered setting.
#[derive(Clone, Copy, Debug)]
pub struct Spec {
    pub section: &'static str,
    pub group: &'static str,
    pub name: &'static str,
    pub kind: PropertyType,
    pub default: Def,
    pub description: &'static str,
    /// The properties as JSON text (`min`/`max`, `valid_options`, `is_folder`...); empty for none.
    /// Folder tokens (`<DATA>`) stand in them as in `default`.
    pub properties: &'static str,
    pub expose: bool,
}

/// Every setting, in the order the old program registered them.
pub static SPECS: &[Spec] = TABLE;

/// The settings of one section and group, in table order.
pub fn group(section: &str, group: &str) -> impl Iterator<Item = &'static Spec> {
    let (section, group) = (section.to_owned(), group.to_owned());
    SPECS
        .iter()
        .filter(move |s| s.section == section && s.group == group)
}

/// The text with the folder tokens replaced: `<PROFILE>` and `<DATA>`, then `/` as the
/// platform's separator below them.
fn expand(text: &str, data: &str, profile: &str) -> String {
    for (token, root) in [("<PROFILE>", profile), ("<DATA>", data)] {
        if let Some(rest) = text.strip_prefix(token) {
            let mut path = Path::new(root).to_path_buf();
            for part in rest.split('/').filter(|p| !p.is_empty()) {
                path.push(part);
            }
            return path.display().to_string();
        }
    }
    text.to_owned()
}

impl Spec {
    /// The registered properties, folder tokens filled in.
    pub fn properties_map(&self, data: &str, profile: &str) -> Map<String, Json> {
        if self.properties.is_empty() {
            return Map::new();
        }
        let Ok(Json::Object(mut map)) = serde_json::from_str::<Json>(self.properties) else {
            return Map::new();
        };
        for value in map.values_mut() {
            if let Json::String(text) = value {
                *text = expand(text, data, profile);
            }
        }
        map
    }

    /// The registered default value, folder tokens filled in.
    pub fn default_value(&self, data: &str, profile: &str) -> Value {
        match self.default {
            Def::Bool(b) => Value::Bool(b),
            Def::Int(i) => Value::Int(i),
            Def::Float(f) => Value::Float(f),
            Def::Text(t) => Value::Text(t.to_owned()),
            Def::Path(p) => Value::path(&expand(p, data, profile)),
            Def::Json(j) => Value::Json(serde_json::from_str(j).unwrap_or(Json::Null)),
        }
    }
}

/// Registers every setting (the old `register_config_options` and what it called, plus what the
/// modules register when imported). `folders` gives the data folder as chosen in Options and the
/// user-profile folder. Run once at start, before `Config::purge_unused`; the caller makes the
/// data folders (`DataFolders::ensure_data_folders`).
pub fn register_all(config: &Config, folders: &DataFolders) -> crate::Result<()> {
    let profile = folders.userprofile_path().display().to_string();
    let data = folders.data_folder();
    register_with(config, &data, &profile)
}

/// [`register_all`] for a given data folder and profile folder.
pub fn register_with(config: &Config, data: &str, profile: &str) -> crate::Result<()> {
    for spec in SPECS {
        config.register(
            spec.section,
            spec.group,
            spec.name,
            spec.kind,
            spec.default_value(data, profile),
            spec.description,
            spec.properties_map(data, profile),
            spec.expose,
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
