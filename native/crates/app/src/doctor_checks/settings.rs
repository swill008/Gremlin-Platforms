// SPDX-License-Identifier: GPL-3.0-only

//! Doctor, settings (01 S237): a settings file the program could not write back, values out of
//! their range, and the settings not at their defaults. Read through the settings owner
//! (`Config`): its path and its entries (`snapshot`). Nothing is changed.
//!
//! - **Write back.** The program saves by making a temporary file next to the settings file and
//!   swapping it in. So the line is a problem when the settings file is read-only or the folder
//!   will not take a new file.
//! - **Range.** A number entry with a `min` or `max` property outside them (a warning).
//! - **Not at defaults.** The registered settings whose value differs from their default; only
//!   the names are listed, never the values. Written in full only when the settings part is
//!   ticked (`Scope::settings`); otherwise a count ("settings: 3 not at their defaults, not
//!   included"). The range line is gated the same way, since it holds values.
//!
//! The settings owner is handed in once at start ([`install`]).

use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use gremlin_core::config::{Config, Entry, Key, Value};
use gremlin_core::doctor::{CheckResult, DoctorCheck, Outcome, Scope};
use gremlin_core::sync::lock;

use super::access::{folder_writable, row};

#[cfg(test)]
mod tests;

const AREA: &str = "settings";
const SOURCE: &str = "the settings (configuration.json)";
/// Names listed before "and N more".
const LISTED: usize = 30;

static CONFIG: OnceLock<Mutex<Option<Arc<Config>>>> = OnceLock::new();

fn slot() -> &'static Mutex<Option<Arc<Config>>> {
    CONFIG.get_or_init(Mutex::default)
}

/// Gives the checks the program's settings owner (once at start).
pub(crate) fn install(config: Arc<Config>) {
    *lock(slot()) = Some(config);
}

fn key_text(key: &Key) -> String {
    format!("{}/{}/{}", key.0, key.1, key.2)
}

fn plural(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

/// Why the settings file could not be written back, or `Ok`.
pub(super) fn write_back(file: &Path) -> Result<(), String> {
    if let Ok(meta) = std::fs::metadata(file) {
        if meta.permissions().readonly() {
            return Err("the settings file is read-only".to_owned());
        }
    }
    let folder = file
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .ok_or_else(|| "the settings file has no folder".to_owned())?;
    folder_writable(folder).map_err(|why| format!("its folder takes no new file: {why}"))
}

fn write_line(file: &Path) -> CheckResult {
    match write_back(file) {
        Ok(()) => row(
            AREA,
            "settings file can be written back",
            Outcome::Ok,
            file.display().to_string(),
            "",
            SOURCE,
        ),
        Err(why) => row(
            AREA,
            "settings file can be written back",
            Outcome::Problem,
            format!("{}: {why}", file.display()),
            "Make the settings file and its folder writable for your Windows account. Until then changes to settings are lost when the program closes.",
            SOURCE,
        ),
    }
}

/// The settings whose number is outside its `min` or `max`, as text.
pub(super) fn out_of_range(entries: &[(Key, Entry)]) -> Vec<String> {
    let mut found = Vec::new();
    for (key, entry) in entries {
        let number = match &entry.value {
            Value::Int(i) => *i as f64,
            Value::Float(f) => *f,
            _ => continue,
        };
        let min = entry
            .properties
            .get("min")
            .and_then(serde_json::Value::as_f64);
        let max = entry
            .properties
            .get("max")
            .and_then(serde_json::Value::as_f64);
        let low = min.is_some_and(|m| number < m);
        let high = max.is_some_and(|m| number > m);
        if low || high {
            found.push(format!(
                "{} is {} (allowed {} to {})",
                key_text(key),
                entry.value.text(),
                min.map_or_else(|| "no lower limit".to_owned(), |m| m.to_string()),
                max.map_or_else(|| "no upper limit".to_owned(), |m| m.to_string()),
            ));
        }
    }
    found
}

/// The registered settings whose value is not their default (names only).
pub(super) fn not_default(entries: &[(Key, Entry)]) -> Vec<String> {
    entries
        .iter()
        // Internal bookkeeping (the settings version) is not something the user set.
        .filter(|(key, _)| !(key.0 == "global" && key.1 == "internal"))
        .filter(|(_, entry)| {
            entry.registered
                && entry
                    .default
                    .as_ref()
                    .is_some_and(|default| *default != entry.value)
        })
        .map(|(key, _)| key_text(key))
        .collect()
}

fn listed(names: &[String]) -> String {
    let mut text = names
        .iter()
        .take(LISTED)
        .cloned()
        .collect::<Vec<_>>()
        .join("; ");
    if names.len() > LISTED {
        text.push_str(&format!("; and {} more", names.len() - LISTED));
    }
    text
}

fn range_line(entries: &[(Key, Entry)], scope: &Scope) -> CheckResult {
    let found = out_of_range(entries);
    if found.is_empty() {
        return row(
            AREA,
            "values in range",
            Outcome::Ok,
            "Every number is inside its limits.",
            "",
            SOURCE,
        );
    }
    let detail = if scope.settings {
        listed(&found)
    } else {
        format!("settings: {} out of range, not included", found.len())
    };
    row(
        AREA,
        "values in range",
        Outcome::Warning,
        detail,
        "Change the setting in Options to a value inside its limits.",
        SOURCE,
    )
}

fn defaults_line(entries: &[(Key, Entry)], scope: &Scope) -> CheckResult {
    let names = not_default(entries);
    let detail = if names.is_empty() {
        "Every setting is at its default.".to_owned()
    } else if scope.settings {
        format!(
            "{}: {}",
            plural(
                names.len(),
                "setting is not at its default",
                "settings are not at their defaults"
            ),
            listed(&names)
        )
    } else {
        format!(
            "settings: {} not at their defaults, not included",
            names.len()
        )
    };
    row(
        AREA,
        "settings not at their defaults",
        Outcome::Ok,
        detail,
        "",
        SOURCE,
    )
}

fn not_installed(check: &str) -> Vec<CheckResult> {
    vec![row(
        AREA,
        check,
        Outcome::Warning,
        "The program has not told the doctor where its settings are.",
        "Restart the program; if it stays, report it.",
        "the doctor's start-up wiring",
    )]
}

/// The checks this module registers.
pub(crate) fn checks() -> Vec<DoctorCheck> {
    vec![
        DoctorCheck {
            page: "01",
            area: AREA,
            name: "settings-write-back",
            run: Arc::new(|_scope: &Scope| {
                let held = lock(slot()).clone();
                match held {
                    Some(config) => vec![write_line(config.path())],
                    None => not_installed("settings file can be written back"),
                }
            }),
        },
        DoctorCheck {
            page: "01",
            area: AREA,
            name: "settings-range",
            run: Arc::new(|scope: &Scope| {
                let held = lock(slot()).clone();
                match held {
                    Some(config) => vec![range_line(&config.snapshot(), scope)],
                    None => not_installed("values in range"),
                }
            }),
        },
        DoctorCheck {
            page: "01",
            area: AREA,
            name: "settings-not-default",
            run: Arc::new(|scope: &Scope| {
                let held = lock(slot()).clone();
                match held {
                    Some(config) => vec![defaults_line(&config.snapshot(), scope)],
                    None => not_installed("settings not at their defaults"),
                }
            }),
        },
    ]
}
