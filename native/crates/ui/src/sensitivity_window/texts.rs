// SPDX-License-Identifier: GPL-3.0-only

//! The Sensitivity window's rules: the fixed numbers, labels, colours and the save-problem
//! sentences.

use super::*;

/// Points of each graph line, x from -1 to 1.
pub const GRAPH_SAMPLES: usize = 101;
/// Window Undo steps kept.
pub const UNDO_LIMIT: usize = 50;
/// The Advanced curve's default deadzone.
pub const DEFAULT_DEADZONE: [f64; 4] = [-1.0, 0.0, 0.0, 1.0];
/// Stick at: parts of the travel the table shows.
pub const STICK_AT: [f64; 4] = [0.25, 0.5, 0.75, 1.0];
/// The slope given to a Bezier handle is capped (`BEZIER_SLOPE_MAX`).
pub const BEZIER_SLOPE_MAX: f64 = 10.0;

/// Quick picks, in the order the old program lists them: name, curvature, output range %.
pub const QUICK_PICKS: [(&str, i64, i64); 4] = [
    ("linear", 0, 100),
    ("gentle", 40, 100),
    ("very gentle", 80, 100),
    ("half speed", 0, 50),
];

pub const NORMAL_LABEL: &str = "Normal";
pub const PRECISION_LABEL: &str = "Precision";
/// The Condition's label (names the trace line "Precision on").
pub const CONDITION_LABEL: &str = "Precision";
pub const NORMAL_COLOR: &str = "#3e65ff";
pub const PRECISION_COLOR: &str = "#ff7f0e";

pub const RUNNING: &str = gremlin_core::profile_model::refusal::PROFILE_RUNNING;
/// The three reasons below name an axis: the window puts "<axis name>: " in front
/// (`axis_problem`; 05 S155, D-SENS-CLEANUP 2a). `RUNNING` is about the profile, not an axis.
pub const NO_BUTTON: &str = "bind a precision button to save.";
pub const PANE_OPEN: &str = "close its action editor first.";
pub const NO_AXIS: &str = "not found.";

/// The whole sentence for the user: "<axis name>: <reason>"; `RUNNING` and "" stay as they are.
pub fn axis_problem(name: &str, reason: &str) -> String {
    if reason.is_empty() || reason == RUNNING {
        reason.to_owned()
    } else {
        format!("{name}: {reason}")
    }
}

/// An axis's name from the axis list's rows (`{key, name, has}`); its key when the list does
/// not hold it.
pub fn axis_name(axes: &[serde_json::Value], key: &str) -> String {
    let field = |row: &serde_json::Value, f: &str| {
        row.get(f)
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    axes.iter()
        .find(|row| field(row, "key") == key)
        .map(|row| field(row, "name"))
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| key.to_owned())
}

/// What stops a kept axis being written, asked only at Save (05 S156, D-SENS-CLEANUP 2a): its
/// axis row is gone, or a settings dialog of the profile has edits (`pane_open`; the sentence
/// still says "action editor", 16 S87). `keys` are the kept axes in write order; the first with
/// a problem is named, "" when none has one.
pub fn kept_write_problem(
    axes: &[serde_json::Value],
    keys: &[String],
    present: &mut dyn FnMut(&str) -> bool,
    pane_open: &mut dyn FnMut(&str) -> bool,
) -> String {
    for key in keys {
        let reason = if !present(key) {
            NO_AXIS
        } else if pane_open(key) {
            PANE_OPEN
        } else {
            continue;
        };
        return axis_problem(&axis_name(axes, key), reason);
    }
    String::new()
}

/// What the bottom bar shows: the live reason, else the one Save stopped on (`refused`, kept
/// until the next edit, axis switch, refresh or successful Save).
pub fn shown_save_problem(live: String, refused: &str) -> String {
    if live.is_empty() {
        refused.to_owned()
    } else {
        live
    }
}

/// Why Save is off for the whole window, as the sentence ("" when it can run): the shown axis's
/// reason (`shown_reason`, from `Rules::problem_live`) comes first, then the kept axes
/// (`kept`) in the axis list's order that have Precision on and no button (05 S155, S156;
/// D-SENS-CLEANUP 2a). A Run going is about the profile, so it has no axis name.
pub fn save_problem_text(
    axes: &[serde_json::Value],
    shown: &str,
    shown_reason: &str,
    kept: &std::collections::BTreeMap<String, Parked>,
) -> String {
    if shown_reason == RUNNING {
        return RUNNING.to_owned();
    }
    if !shown_reason.is_empty() {
        return axis_problem(&axis_name(axes, shown), shown_reason);
    }
    let listed = axes
        .iter()
        .filter_map(|row| row.get("key").and_then(serde_json::Value::as_str));
    let rest = kept.keys().map(String::as_str);
    for key in listed.chain(rest) {
        if kept.get(key).is_some_and(Parked::lacks_button) {
            return axis_problem(&axis_name(axes, key), NO_BUTTON);
        }
    }
    String::new()
}
