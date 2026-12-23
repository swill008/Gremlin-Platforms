// SPDX-License-Identifier: GPL-3.0-only

//! Doctor, plugins and scripts (01 S236, 15): program plugins that failed to load or run, and
//! profile scripts that failed to load. Read only, through the owners that already know: the
//! program plugins' host (its rows, as the Plugins window lists them) and the profile's script
//! list (its load errors, as the Scripts page shows them). The reader is handed in once at
//! start ([`install`]).
//!
//! - A plugin whose state is `failed`: a problem with the host's note.
//! - `notAnswering` or `needsUpdate`: a warning.
//! - A script with a load error: a problem with the error text.

use std::sync::{Arc, Mutex, OnceLock};

use gremlin_core::doctor::{CheckResult, DoctorCheck, Outcome, Scope};
use gremlin_core::script_list::ScriptView;
use gremlin_core::sync::lock;
use gremlin_ui::plugins_port::PluginRow;

use super::access::row;

#[cfg(test)]
mod tests;

const AREA: &str = "plugins";
const PLUGIN_SOURCE: &str = "the program plugins' host";
const SCRIPT_SOURCE: &str = "the profile's scripts";

/// One plugin as the doctor reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PluginFact {
    pub name: String,
    /// `on`, `off`, `needsUpdate`, `failed` or `notAnswering`.
    pub state: String,
    pub note: String,
}

/// One script of the open profile as the doctor reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ScriptFact {
    pub name: String,
    /// Empty when it loaded (or is still starting).
    pub error: String,
}

/// What the plugin checks read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct PluginFacts {
    pub plugins: Vec<PluginFact>,
    pub scripts: Vec<ScriptFact>,
}

/// The reader of the facts.
pub(crate) type PluginReader = Arc<dyn Fn() -> PluginFacts + Send + Sync>;

static READER: OnceLock<Mutex<Option<PluginReader>>> = OnceLock::new();

fn slot() -> &'static Mutex<Option<PluginReader>> {
    READER.get_or_init(Mutex::default)
}

/// Gives the checks their reader (once at start).
pub(crate) fn install(reader: PluginReader) {
    *lock(slot()) = Some(reader);
}

/// A plugin row of the host as a fact.
pub(crate) fn plugin_fact(row: &PluginRow) -> PluginFact {
    PluginFact {
        name: row.name.clone(),
        state: row.state.clone(),
        note: row.note.clone(),
    }
}

/// A script of the list as a fact.
pub(crate) fn script_fact(view: &ScriptView) -> ScriptFact {
    ScriptFact {
        name: view.name.clone(),
        error: view.load_error.clone(),
    }
}

fn plugin_lines(plugins: &[PluginFact]) -> Vec<CheckResult> {
    let mut lines = Vec::new();
    for plugin in plugins {
        let (result, what, fix) = match plugin.state.as_str() {
            "failed" => (
                Outcome::Problem,
                "failed",
                "Turn it off and on again in the Plugins window; if it fails again, ask its maker for an update.",
            ),
            "notAnswering" => (
                Outcome::Warning,
                "is not answering",
                "Turn it off and on again in the Plugins window.",
            ),
            "needsUpdate" => (
                Outcome::Warning,
                "needs an update",
                "Install a newer version of the plugin.",
            ),
            _ => continue,
        };
        let detail = if plugin.note.is_empty() {
            format!("The plugin {what}.")
        } else {
            format!("The plugin {what}: {}", plugin.note)
        };
        lines.push(row(
            AREA,
            &format!("Plugin {}", plugin.name),
            result,
            detail,
            fix,
            PLUGIN_SOURCE,
        ));
    }
    if lines.is_empty() {
        lines.push(row(
            AREA,
            "Plugin loading",
            Outcome::Ok,
            format!("{} found, none failed.", plugins.len()),
            "",
            PLUGIN_SOURCE,
        ));
    }
    lines
}

fn script_lines(scripts: &[ScriptFact], scope: &Scope) -> Vec<CheckResult> {
    let failed: Vec<&ScriptFact> = scripts.iter().filter(|s| !s.error.is_empty()).collect();
    if !scope.profile {
        // Counts only: names and error text can hold paths and script code.
        let (result, detail, fix) = if failed.is_empty() {
            (
                Outcome::Ok,
                "No script failed to load (profile details not included).".to_string(),
                "",
            )
        } else {
            (
                Outcome::Problem,
                format!("{} failed to load (not included).", failed.len()),
                "Open the Scripts page, fix the script files, and retry them.",
            )
        };
        return vec![row(
            AREA,
            "Script loading",
            result,
            detail,
            fix,
            SCRIPT_SOURCE,
        )];
    }
    let mut lines: Vec<CheckResult> = failed
        .iter()
        .map(|s| {
            row(
                AREA,
                &format!("Script {}", s.name),
                Outcome::Problem,
                format!("The script did not load: {}", s.error),
                "Open the Scripts page, fix the script file, and retry it.",
                SCRIPT_SOURCE,
            )
        })
        .collect();
    if lines.is_empty() {
        lines.push(row(
            AREA,
            "Script loading",
            Outcome::Ok,
            format!("{} in the open profile, none failed.", scripts.len()),
            "",
            SCRIPT_SOURCE,
        ));
    }
    lines
}

fn facts() -> Option<PluginFacts> {
    let reader = lock(slot()).clone();
    reader.map(|read| read())
}

fn not_installed(check: &str, source: &str) -> Vec<CheckResult> {
    vec![row(
        AREA,
        check,
        Outcome::Warning,
        "The program has not told the doctor where its plugins and scripts are.",
        "Restart the program; if it stays, report it.",
        source,
    )]
}

/// The checks this module registers.
pub(crate) fn checks() -> Vec<DoctorCheck> {
    vec![
        DoctorCheck {
            page: "15",
            area: AREA,
            name: "plugin-load-errors",
            run: Arc::new(|_scope: &Scope| match facts() {
                Some(found) => plugin_lines(&found.plugins),
                None => not_installed("Plugin loading", PLUGIN_SOURCE),
            }),
        },
        DoctorCheck {
            page: "15",
            area: AREA,
            name: "script-load-errors",
            run: Arc::new(|scope: &Scope| match facts() {
                Some(found) => script_lines(&found.scripts, scope),
                None => not_installed("Script loading", SCRIPT_SOURCE),
            }),
        },
    ]
}
