// SPDX-License-Identifier: GPL-3.0-only

//! Show Only a Mode (the Show Only a Mode statement, D-16-MODE-DIM; MODEFILTER-CONTRACT 1):
//! the ONE place that decides which chart items are dim, and the only writer of `"dim": true`.
//! A mode is chosen (`focus`, "" = All Modes: nothing is dim); an item that belongs to no binding
//! of that mode is faint and QML neither draws it solid nor hits it. Dim is a view state: it
//! changes no place, no `bounds` and nothing in the profile.

use std::collections::HashSet;

use gremlin_core::flow::{self, FlowGraph, Gate};
use serde_json::{json, Value};

/// Writes `"dim": true` on every entry of `chart` that belongs to no binding of the mode `focus`,
/// and returns the ids of the dim items and dim leaders (what Select All and Select Area
/// skip). A `focus` that is "" or names no mode of the chart dims nothing.
///
/// - a binding (control box, free or pending box): by its mode; one binding's dim covers its own
///   control box, its gates and its lines into them;
/// - a box: normal when a binding of `focus` reaches it (a shared box is normal when `focus` is
///   any mode that reaches it); a box no binding reaches (a loose one): by its own mode;
/// - the inherited chip (`modes[i].inherited`) and a central gate: by their mode;
/// - a leader: dim when the box at either end is dim (a free end is never dim).
///
/// Frames never take part: a frame is not a chart entry of a mode.
pub(super) fn apply(chart: &mut Value, graph: &FlowGraph, focus: &str) -> HashSet<String> {
    let mut dim = HashSet::new();
    let names: Vec<String> = chart["modes"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|m| m["mode"].as_str().unwrap_or_default().to_owned())
        .collect();
    if focus.is_empty() || !names.iter().any(|n| n == focus) {
        return dim;
    }
    // An entry's `mode` (an index into `modes`) is another mode than the chosen one.
    let off = |entry: &Value| {
        entry["mode"]
            .as_u64()
            .and_then(|i| names.get(usize::try_from(i).unwrap_or(usize::MAX)))
            .is_some_and(|name| name != focus)
    };
    for entry in chart["bindings"].as_array_mut().into_iter().flatten() {
        if !off(entry) {
            continue;
        }
        entry["dim"] = json!(true);
        for key in ["start", "free"] {
            if let Some(id) = entry[key].as_str().filter(|id| !id.is_empty()) {
                dim.insert(id.to_owned());
            }
        }
        if let Some(start) = entry["start"].as_str().filter(|s| !s.is_empty()) {
            for (key, gate) in [("mode", Gate::Mode), ("claim", Gate::Claim)] {
                if entry["gate_places"].get(key).is_some() {
                    dim.insert(flow::gate_id(start, gate));
                }
            }
        }
    }
    for (index, mode) in chart["modes"]
        .as_array_mut()
        .into_iter()
        .flatten()
        .enumerate()
    {
        if names[index] == focus {
            continue;
        }
        if let Some(chip) = mode.get_mut("inherited").filter(|c| c.is_object()) {
            chip["dim"] = json!(true);
            if let Some(id) = chip["id"].as_str() {
                dim.insert(id.to_owned());
            }
        }
    }
    for entry in chart["central"].as_array_mut().into_iter().flatten() {
        if off(entry) {
            entry["dim"] = json!(true);
            // By its item id, as the selection names it (`central/<id>`, 16 S72, question 37 a).
            if let Some(id) = entry["id"].as_str() {
                dim.insert(flow::central_id(id));
            }
        }
    }
    for entry in chart["boxes"].as_array_mut().into_iter().flatten() {
        let Some(id) = entry["id"].as_str().map(str::to_owned) else {
            continue;
        };
        let reaching = graph.starts_reaching(&id);
        let faint = if reaching.is_empty() {
            off(entry)
        } else {
            !reaching.iter().any(|s| s.mode == focus)
        };
        if faint {
            entry["dim"] = json!(true);
            dim.insert(id);
        }
    }
    for entry in chart["leaders"].as_array_mut().into_iter().flatten() {
        let end_dim = |key: &str| {
            entry[key]["box"]
                .as_str()
                .is_some_and(|id| dim.contains(id))
        };
        if end_dim("from") || end_dim("to") {
            entry["dim"] = json!(true);
        }
    }
    let lines: Vec<String> = chart["leaders"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| c["dim"] == true)
        .filter_map(|c| c["id"].as_str().map(str::to_owned))
        .collect();
    dim.extend(lines);
    dim
}
