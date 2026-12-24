// SPDX-License-Identifier: GPL-3.0-only

//! The live layer's words (16 S105, S107-S113; 06 S202): `lights_json` from the newest reason
//! record (a press, release, move or one Wait round), each replacing the last, and
//! `found_json` from press to find. QML fades the lights 2 s after `at_ms`; a stop of the
//! profile clears them. Every word is made here: "×3", "round 3", "stopped here: <words>"
//! (`Reason::words`, the Path row's words, 16 S109), a gate's "not run: <words>", a lit
//! connection's tip ("Tempo → Smart Toggle · 0.02 ms", 16 S111) and the status line ("Last
//! press: Button 3 → vJoy 1 Button 5 in 0.06 ms end to end", 16 S112).

use std::collections::HashMap;

use gremlin_core::action_registry::WAIT;
use gremlin_core::flow::FlowGraph;
use gremlin_core::profile_model::normalize_uuid;
use gremlin_core::wiring::path_record::{PathRecord, Reason};
use serde_json::{json, Value};

use super::chart::{start_control, Names};
use super::setup::{control_label, parse_control};

/// 16 S105.
pub const FOUND_TEXT: &str = "found: you pressed it";

/// The event's word: an axis moves; a button, key or hat is pressed or released.
pub fn event_word(record: &PathRecord) -> &'static str {
    let kind = parse_control(&record.control).map(|(kind, _)| kind);
    match kind {
        Some(gremlin_core::event::InputType::JoystickAxis) => "move",
        _ if record.raw.abs() > 0.5 => "press",
        _ => "release",
    }
}

/// Milliseconds with two decimals ("0.06"); under 0.01 ms, three ("0.004"), so a quick event
/// never reads "0.00".
fn ms(us: u64) -> String {
    #[allow(
        clippy::cast_precision_loss,
        reason = "a step's microseconds, shown to 0.001 ms"
    )]
    let ms = us as f64 / 1000.0;
    if us > 0 && us < 10 {
        format!("{ms:.3}")
    } else {
        format!("{ms:.2}")
    }
}

fn value_text(value: f64) -> String {
    format!("{value:.2}")
}

/// An output as the row chips write it: "vJoy 1 button 5" is "vJoy 1 Button 5" (16 S112); the
/// record's own words (the Path row's) stay as they are.
fn output_text(output: &str) -> String {
    let mut words: Vec<String> = output.split(' ').map(str::to_owned).collect();
    if words.len() >= 4
        && words[0] == "vJoy"
        && matches!(words[2].as_str(), "button" | "axis" | "hat")
    {
        let mut kind: Vec<char> = words[2].chars().collect();
        kind[0] = kind[0].to_ascii_uppercase();
        words[2] = kind.into_iter().collect();
    }
    words.join(" ")
}

/// The status bar's line for the event (16 S66, S112).
pub fn status_line(record: &PathRecord, names: &Names) -> String {
    let word = match event_word(record) {
        "move" => "Last move",
        "press" => "Last press",
        _ => "Last release",
    };
    let control = match parse_control(&record.control) {
        Some((kind, id)) => control_label(names.facts, &record.device, kind, id),
        None => record.control.clone(),
    };
    // The whole input's time the record measured (16 S112); the boxes' own times only when a
    // record carries no total (they nest, so their sum is not the whole).
    let total: u64 = record
        .steps_us
        .iter()
        .find(|(step, _)| step == "total")
        .map_or_else(|| record.steps.iter().map(|s| s.us).sum(), |(_, us)| *us);
    let to = if record.outputs.is_empty() {
        String::new()
    } else {
        let shown: Vec<String> = record.outputs.iter().map(|o| output_text(o)).collect();
        format!(" → {}", shown.join(", "))
    };
    format!("{word}: {control}{to} in {} ms end to end", ms(total))
}

/// `lights_json` (2.1) of one record. `graph` is the open profile's (the records name the
/// bindings by device, control, mode and place, the chart by start id).
pub fn lights_json(record: &PathRecord, graph: &FlowGraph, names: &Names, at_ms: u64) -> Value {
    let device = normalize_uuid(&record.device);
    let start_of = |mode: &str, n: u32| -> Option<String> {
        graph
            .starts()
            .iter()
            .find(|s| {
                normalize_uuid(&s.device) == device
                    && start_control(s) == record.control.trim()
                    && s.mode == mode
                    && s.n == n
            })
            .map(|s| s.start.clone())
    };
    let mut boxes = Vec::new();
    let mut gates = Vec::new();
    let mut by_binding: HashMap<u32, String> = HashMap::new();
    for reason in &record.bindings {
        let Some(start) = start_of(&reason.binding.mode, reason.binding.n) else {
            continue;
        };
        by_binding.insert(reason.binding.n, start.clone());
        if reason.ran {
            boxes.push(json!({"id": start}));
        } else {
            gates.push(json!({
                "start": start,
                "gate": "mode",
                "text": format!("not run: {}", reason.why.words()),
            }));
        }
    }
    // Which box sent each connection on.
    let mut sent_by: HashMap<&str, &str> = HashMap::new();
    for step in &record.steps {
        for taken in &step.took {
            sent_by.insert(taken.connection.as_str(), step.box_id.as_str());
        }
    }
    let mut connections = Vec::new();
    for step in &record.steps {
        let mut entry = json!({"id": step.box_id});
        if let (Some(round), true) = (record.round, step.kind == WAIT) {
            entry["count"] = json!(format!("round {round}"));
        } else if step.runs > 1 {
            entry["count"] = json!(format!("×{}", step.runs));
        }
        if let Some(v) = step.value_in {
            entry["value_in"] = json!(value_text(v));
        }
        if let Some(v) = step.value_out {
            entry["value_out"] = json!(value_text(v));
        }
        if let Some(stop) = step.stop.as_ref().filter(|r| **r != Reason::Ran) {
            entry["stop"] = json!(format!("stopped here: {}", stop.stop_words()));
        }
        boxes.push(entry);
        if let Some(came) = &step.came_in_on {
            let from = match sent_by.get(came.as_str()) {
                Some(id) => names.name(id),
                None => by_binding
                    .get(&step.binding)
                    .map(|start| names.name(start))
                    .unwrap_or_default(),
            };
            let to = if step.name.is_empty() {
                names.name(&step.box_id)
            } else {
                step.name.clone()
            };
            let mut c = json!({"id": came, "tip": format!("{from} → {to} · {} ms", ms(step.us))});
            if let Some(v) = step.value_in {
                c["value"] = json!(value_text(v));
            }
            connections.push(c);
        }
    }
    let mut out = json!({
        "event": event_word(record),
        "at_ms": at_ms,
        "boxes": boxes,
        "connections": connections,
        "gates": gates,
        "status": status_line(record, names),
    });
    if let Some(round) = record.round {
        out["round"] = json!(round);
    }
    out
}

/// `found_json` (16 S105).
pub fn found_json(device: &str, control: &str) -> Value {
    json!({"device": device, "control": control, "text": FOUND_TEXT})
}
