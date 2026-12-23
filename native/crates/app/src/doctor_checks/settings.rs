// SPDX-License-Identifier: GPL-3.0-only

//! Doctor, settings (01 S237): a settings file the program could not write back, values out of
//! their range, and the settings not at their defaults. Read through the settings owner
//! (`Config`): its path and its entries (`snapshot`). Nothing is changed.
//!
//! - **Write back.** A problem when the owner's last save failed (its reason,
//!   `Config::last_save_failure`, until a save works) or the settings file is read-only.
//!   Whether the folder takes a new file is the access check's line (`access.rs`), not this one.
//! - **Range.** A number entry with a `min` or `max` property outside them (a warning).
//! - **Not at defaults.** The registered settings whose value differs from their default; only
//!   the names are listed, never the values. Written in full only when the settings part is
//!   ticked (`Scope::settings`); otherwise a count ("settings: 3 changed settings, not
//!   included", `doctor::counts_only`). The range line is gated the same way, since it holds
//!   values.
//!
//! The settings owner is handed in once at start ([`install`]).

use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use gremlin_core::config::{Config, Entry, Key, Value};
use gremlin_core::doctor::{counts_only, CheckResult, DoctorCheck, Outcome, Scope};
use gremlin_core::sync::lock;

use super::access::row;

#[cfg(test)]
mod tests;

const AREA: &str = "settings";
const SOURCE: &str = "the settings (configuration.json)";
/// The checks are named by what they look at; the result and detail carry the state (01 S236).
pub(super) const SAVING: &str = "Settings file saving";
pub(super) const LIMITS: &str = "Setting limits";
/// Always ok: it lists what the user changed, it is not a fault.
pub(super) const CHANGED: &str = "Changed settings";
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

/// Why the settings file could not be written back, or `Ok`: the last save's failure
/// (`last_failure`, the OS's words), then the file's read-only flag.
fn write_back(file: &Path, last_failure: Option<&str>) -> Result<(), String> {
    let mut why = Vec::new();
    if let Some(reason) = last_failure {
        why.push(format!("the last save failed: {reason}"));
    }
    if std::fs::metadata(file).is_ok_and(|meta| meta.permissions().readonly()) {
        why.push("the settings file is read-only".to_owned());
    }
    if why.is_empty() {
        Ok(())
    } else {
        Err(why.join("; "))
    }
}

/// The write-back line of the settings owner.
fn write_line(config: &Config) -> CheckResult {
    let file = config.path();
    match write_back(file, config.last_save_failure().as_deref()) {
        Ok(()) => row(
            AREA,
            SAVING,
            Outcome::Ok,
            file.display().to_string(),
            "",
            SOURCE,
        ),
        Err(why) => row(
            AREA,
            SAVING,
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
            LIMITS,
            Outcome::Ok,
            "Every number is inside its limits.",
            "",
            SOURCE,
        );
    }
    let detail = if scope.settings {
        listed(&found)
    } else {
        counts_only(AREA, found.len(), "out-of-range value")
    };
    row(
        AREA,
        LIMITS,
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
        counts_only(AREA, names.len(), "changed setting")
    };
    row(
        AREA,
        CHANGED,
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
                    Some(config) => vec![write_line(&config)],
                    None => not_installed(SAVING),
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
                    None => not_installed(LIMITS),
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
                    None => not_installed(CHANGED),
                }
            }),
        },
    ]
}
