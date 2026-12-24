// SPDX-License-Identifier: GPL-3.0-only

//! The live layer's words (16 S105, S107-S113; 06 S202): `lights_json` from the newest reason
//! record (a press, release, move or one Wait round), each replacing the last, and
//! `found_json` from press to find. QML fades the lights 2 s after `at_ms`; a stop of the
//! profile clears them. Every word is made here: "×3", "round 3", "stopped here: <words>"
//! (`Reason::words`, the Path row's words, 16 S109), a gate's "not run: <words>", a lit
//! connection's tip ("Tempo → Smart Toggle · 0.02 ms", 16 S111) and the status line ("Last
//! press: Button 3 → vJoy 1 Button 5 in 0.06 ms end to end", 16 S112). The times are the
//! record's own words (`time_text`, the Path row's too).

use std::collections::HashMap;

use gremlin_core::action_registry::WAIT;
use gremlin_core::flow::FlowGraph;
use gremlin_core::profile_model::normalize_uuid;
use gremlin_core::wiring::path_record::{PathRecord, PathStep, Reason};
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
    let to = if record.outputs.is_empty() {
        String::new()
    } else {
        let shown: Vec<String> = record.outputs.iter().map(|o| output_text(o)).collect();
        format!(" → {}", shown.join(", "))
    };
    // The whole input's measured time (16 S112), in the Path row's words.
    format!(
        "{word}: {control}{to} in {} ms end to end",
        record.time_text()
    )
}

/// The start a binding of this record ran from (or ran up to a box that stopped it), with its
/// number: two modes' bindings can share a number, so a step finds its start by the
/// connection it came in on, not by the number alone.
struct RanStart {
    n: u32,
    start: String,
}

/// The connection that brought `step` its value: the record's, or, for a box reached straight
/// from the start (the record's form gives that step none, 06 S196), the start's own
/// connection to it (16 S107: the line through the gates), from a start of its binding.
fn came_in_on(step: &PathStep, graph: &FlowGraph, ran: &[RanStart]) -> Option<String> {
    if let Some(came) = &step.came_in_on {
        return Some(came.clone());
    }
    let to = normalize_uuid(&step.box_id);
    ran.iter()
        .filter(|r| r.n == step.binding)
        .flat_map(|r| graph.outs(&r.start))
        .find(|c| normalize_uuid(&c.to) == to)
        .map(|c| c.id.clone())
}

/// The start that sends on `connection`, among the starts that ran.
fn start_sending<'a>(connection: &str, graph: &FlowGraph, ran: &'a [RanStart]) -> Option<&'a str> {
    ran.iter()
        .find(|r| graph.outs(&r.start).iter().any(|c| c.id == connection))
        .map(|r| r.start.as_str())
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
    let mut ran: Vec<RanStart> = Vec::new();
    for reason in &record.bindings {
        let Some(start) = start_of(&reason.binding.mode, reason.binding.n) else {
            continue;
        };
        // 16 S109: a binding that ran up to a box that stopped it did run: its control and
        // gates light and only that box says why (its record's reason is that box's stop, the
        // Path row's "not run"). A binding no box of which ran has its reason on its gate.
        let stopped_at_a_box = !reason.ran
            && record
                .steps
                .iter()
                .any(|s| s.binding == reason.binding.n && s.stop.as_ref() == Some(&reason.why));
        if reason.ran || stopped_at_a_box {
            boxes.push(json!({"id": start}));
            ran.push(RanStart {
                n: reason.binding.n,
                start,
            });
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
        if let Some(came) = came_in_on(step, graph, &ran) {
            let from = match sent_by.get(came.as_str()) {
                Some(id) => names.name(id),
                None => start_sending(&came, graph, &ran)
                    .map(|start| names.name(start))
                    .unwrap_or_default(),
            };
            let to = if step.name.is_empty() {
                names.name(&step.box_id)
            } else {
                step.name.clone()
            };
            let tip = format!("{from} → {to} · {} ms", step.time_text());
            let mut c = json!({"id": came, "tip": tip});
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

#[cfg(test)]
mod tests;
