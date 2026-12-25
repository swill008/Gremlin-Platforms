// SPDX-License-Identifier: GPL-3.0-only

//! The live layer's words (16 S105, S107-S113; 06 S202): each control's own lights
//! ([`Lights`], D-16-LIGHTS-PER-CONTROL), `lights_json` from that control's newest reason record
//! (a press, release, move or one Wait round), each replacing the control's last, but for a quick
//! tap's release (`quick_tap`), whose `joined_lights_json` keeps its press's lights beside its
//! own, and a box's later timer send (`adds_to`), which it adds to them; and `found_json` from
//! press to find. QML fades each control's lights 2 s after its last record, or after its
//! release while it is held, or never with View › Fade Highlights off; a stop of the profile
//! clears them. A lit output box (under the **Map to** heading) is marked `output`, drawn bright
//! as the control's box is. Every word is made here: "×3", "round 3", "stopped here:
//! <words>" (`Reason::words`, the Path row's words, 16 S109), a gate's "not run: <words>", a
//! lit connection's tip ("Tempo → Smart Toggle · 0.02 ms", 16 S111) and the status line ("Last
//! press: Button 3 → vJoy 1 Button 5 in 0.06 ms end to end", "Last press and release: …",
//! 16 S112). The times are the record's own words (`time_text`, the Path row's too); an output
//! is named by the row chips' owner (`binding_summary::action_destination`), its parts joined
//! as S112 writes them.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use gremlin_core::action_registry::{self, Heading, WAIT};
use gremlin_core::binding_summary::{self, LINE_JOINER};
use gremlin_core::event::InputType;
use gremlin_core::flow::FlowGraph;
use gremlin_core::profile_model::normalize_uuid;
use gremlin_core::profile_xml::Element;
use gremlin_core::wiring::path_record::{PathRecord, Reason};
use serde_json::{json, Value};

use super::central_json;
use super::chart::{start_control, Names};
use super::setup::{control_label, parse_control};

/// 16 S107: a release less than this after its own press keeps the press's lights beside its
/// own (a quick tap); a slower one replaces them.
pub const QUICK_TAP: Duration = Duration::from_millis(500);
/// 16 S112: the status line's word for a quick tap.
const TAP_WORD: &str = "Last press and release";
/// 16 S112 (D-16-LIGHTS-PER-CONTROL): an axis move names itself in the status bar only when no
/// press or release came this long before it.
pub const PRESS_KEEPS_THE_LINE: Duration = Duration::from_secs(2);

/// The event's word: an axis moves; a button, key or hat is pressed or released. A hat's raw
/// value is in degrees, its centre -1: any direction, north (0) too, is a press.
pub fn event_word(record: &PathRecord) -> &'static str {
    let kind = parse_control(&record.control).map(|(kind, _)| kind);
    match kind {
        Some(InputType::JoystickAxis) => "move",
        Some(InputType::JoystickHat) if record.raw >= 0.0 => "press",
        Some(InputType::JoystickHat) => "release",
        _ if record.raw.abs() > 0.5 => "press",
        _ => "release",
    }
}

/// A box's later timer send (16 S107, S108): its record begins at the box that sends, which
/// no connection brought (06 S196). No event came through the control and its gates then.
pub fn later_send(record: &PathRecord) -> bool {
    record.steps.first().is_some_and(|s| s.came_in_on.is_none())
}

/// A Wait box's later send: a loop's round, which replaces the lights as any newer event does
/// (16 S108); any other box's later send adds to its tap's (16 S107).
pub fn is_wait_send(record: &PathRecord) -> bool {
    record
        .steps
        .first()
        .is_some_and(|s| s.kind == WAIT && s.came_in_on.is_none())
}

/// `later` is a box's later send (not a Wait box's) of the control and binding that `shown`
/// (the records whose lights are on) came through (16 S107).
pub fn adds_to(shown: &[PathRecord], later: &PathRecord) -> bool {
    later_send(later)
        && !is_wait_send(later)
        && shown.first().is_some_and(|first| {
            normalize_uuid(&first.device) == normalize_uuid(&later.device)
                && first.control.trim() == later.control.trim()
                && first
                    .bindings
                    .iter()
                    .any(|p| later.bindings.iter().any(|r| r.binding == p.binding))
        })
}

fn value_text(value: f64) -> String {
    format!("{value:.2}")
}

/// Box `box_id` sends an output: its action is under the **Map to** heading (Map to vJoy,
/// Keyboard, Mouse, Xbox, the Logical Device). The status line names it (16 S112) and its lit box
/// stands out (D-16-LIGHTS-PER-CONTROL).
fn output_action<'p>(box_id: &str, kind: &str, names: &Names<'p>) -> Option<&'p Element> {
    let action = names.profile.action(box_id)?;
    let tag = action.attribute("type").unwrap_or(kind);
    action_registry::get(tag)
        .is_some_and(|d| d.heading == Heading::MapTo)
        .then_some(action)
}

/// Where the event went (16 S112): each box under the **Map to** heading that ran and did not
/// stop, once, in run order, named by the row chips' owner with S112's joiner ("vJoy 1 Button
/// 5", "vJoy 1 X Axis").
fn outputs(record: &PathRecord, names: &Names) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut shown: Vec<String> = Vec::new();
    for step in record.steps.iter().filter(|s| s.stop.is_none()) {
        if !seen.insert(normalize_uuid(&step.box_id)) {
            continue;
        }
        let Some(action) = output_action(&step.box_id, &step.kind, names) else {
            continue;
        };
        let to = binding_summary::action_destination(names.facts, action, LINE_JOINER);
        if !to.is_empty() && !shown.contains(&to) {
            shown.push(to);
        }
    }
    shown
}

/// The status bar's line for the event (16 S66, S112).
pub fn status_line(record: &PathRecord, names: &Names) -> String {
    let word = match event_word(record) {
        "move" => "Last move",
        "press" => "Last press",
        _ => "Last release",
    };
    event_line(word, record, &outputs(record, names), names, record)
}

/// The status line of records that are one tap (16 S107, S112): the press, its release and any
/// later send of a box: where each went, in run order, and the time of the newest record that
/// reached an output, else the last record's. The control is the last record's (the same
/// control, the same device).
pub fn joined_status_line(records: &[&PathRecord], names: &Names) -> String {
    let mut shown: Vec<String> = Vec::new();
    for record in records {
        for to in outputs(record, names) {
            if !shown.contains(&to) {
                shown.push(to);
            }
        }
    }
    let last = records[records.len() - 1];
    let timed = records
        .iter()
        .rev()
        .find(|r| !outputs(r, names).is_empty())
        .copied()
        .unwrap_or(last);
    // A tap with a release says so; a press with only a box's later send is still a press.
    let word = if records.iter().any(|r| event_word(r) == "release") {
        TAP_WORD
    } else {
        "Last press"
    };
    event_line(word, last, &shown, names, timed)
}

/// "<word>: <control> → <outputs> in <timed's time> ms end to end"; the control is `record`'s.
fn event_line(
    word: &str,
    record: &PathRecord,
    shown: &[String],
    names: &Names,
    timed: &PathRecord,
) -> String {
    let control = match parse_control(&record.control) {
        Some((kind, id)) => control_label(names.facts, &record.device, kind, id),
        None => record.control.clone(),
    };
    let to = if shown.is_empty() {
        String::new()
    } else {
        format!(" → {}", shown.join(", "))
    };
    // The whole input's measured time (16 S112), in the Path row's words.
    format!(
        "{word}: {control}{to} in {} ms end to end",
        timed.time_text()
    )
}

/// The start that sends on `connection`, among the starts of the bindings that ran (or ran up
/// to a box that stopped them): two modes' bindings can share a number, so a box reached
/// straight from a start finds it by the connection it came in on (06 S196), the one line
/// through the gates (16 S107).
fn start_sending<'a>(connection: &str, graph: &FlowGraph, ran: &'a [String]) -> Option<&'a str> {
    ran.iter()
        .find(|start| graph.outs(start).iter().any(|c| c.id == connection))
        .map(String::as_str)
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
    let mut ran: Vec<String> = Vec::new();
    // 16 S107: in a Wait box's later send no press happened, so the control and its gates
    // stay grey and say nothing; only the boxes and connections the send took light.
    let through_the_control = if later_send(record) {
        &[][..]
    } else {
        &record.bindings[..]
    };
    for reason in through_the_control {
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
            ran.push(start);
        } else {
            // 16 S109 (new text): the reason is on the gate that holds it, and the path lights
            // up to that gate (question 4 a, D-8); its connections stay grey.
            let held = central_json::held_by(&reason.why);
            boxes.push(json!({"id": start, "held": held}));
            gates.push(json!({
                "start": start,
                "gate": held,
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
        // D-16-LIGHTS-PER-CONTROL: an output box stands out, as the control's box does.
        if output_action(&step.box_id, &step.kind, names).is_some() {
            entry["output"] = json!(true);
        }
        boxes.push(entry);
        // A Wait box that begins a later send came in on nothing: no connection lights.
        if let Some(came) = &step.came_in_on {
            let from = match sent_by.get(came.as_str()) {
                Some(id) => names.name(id),
                None => start_sending(came, graph, &ran)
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

/// A press through the control (not a Wait box's later send), which its release can join.
pub fn is_press(record: &PathRecord) -> bool {
    event_word(record) == "press" && !later_send(record)
}

/// `release` is the release of `press` (the same control, through the same binding) and came
/// less than [`QUICK_TAP`] after it; each time is the program clock's monotonic one (16 S107).
pub fn quick_tap(
    press: &PathRecord,
    pressed_at: Duration,
    release: &PathRecord,
    released_at: Duration,
) -> bool {
    is_press(press)
        && event_word(release) == "release"
        && !later_send(release)
        && normalize_uuid(&press.device) == normalize_uuid(&release.device)
        && press.control.trim() == release.control.trim()
        && press
            .bindings
            .iter()
            .any(|p| release.bindings.iter().any(|r| r.binding == p.binding))
        && released_at.saturating_sub(pressed_at) < QUICK_TAP
}

/// `lights_json` of records that are one tap (16 S107): each record's path kept lit beside the
/// next's, a box's later send (a Tempo's pulse release) included, so the output it reaches
/// lights as part of the tap it belongs to. The newest record's time and event, the tap's
/// status line.
pub fn joined_lights_json(
    records: &[&PathRecord],
    graph: &FlowGraph,
    names: &Names,
    at_ms: u64,
) -> Value {
    let mut out = lights_json(records[0], graph, names, at_ms);
    for next in &records[1..] {
        let kept = out;
        out = lights_json(next, graph, names, at_ms);
        let by_id = |entry: &Value| entry["id"].to_string();
        out["boxes"] = once_each(&kept["boxes"], &out["boxes"], by_id);
        out["connections"] = once_each(&kept["connections"], &out["connections"], by_id);
        out["gates"] = once_each(&kept["gates"], &out["gates"], |gate| {
            format!("{}/{}", gate["start"], gate["gate"])
        });
    }
    out["status"] = json!(joined_status_line(records, names));
    out
}

/// The entries of `press` and then `release`, each key once, in the place it first came: the
/// later entry of a key wins, as QML reads a list (a box reached twice shows its last count),
/// so where both lit it the release's does; but a release's stop note never replaces a press's
/// entry that passed the event on: that box stays green (16 S107). Where both stopped, the
/// release's own entry shows.
fn once_each(press: &Value, release: &Value, key: impl Fn(&Value) -> String) -> Value {
    let mut shown: Vec<(String, Value)> = Vec::new();
    // Each record's own last entry per key first (a box run twice shows its last run, 16 S108).
    let entries = |list: &Value| {
        let mut own: Vec<(String, Value)> = Vec::new();
        for entry in list.as_array().cloned().unwrap_or_default() {
            let k = key(&entry);
            match own.iter_mut().find(|(have, _)| *have == k) {
                Some((_, slot)) => *slot = entry,
                None => own.push((k, entry)),
            }
        }
        own.into_iter().map(|(_, entry)| entry)
    };
    for entry in entries(press).chain(entries(release)) {
        let k = key(&entry);
        match shown.iter_mut().find(|(have, _)| *have == k) {
            Some((_, slot)) => {
                if entry.get("stop").is_none() || slot.get("stop").is_some() {
                    *slot = entry;
                }
            }
            None => shown.push((k, entry)),
        }
    }
    Value::Array(shown.into_iter().map(|(_, entry)| entry).collect())
}

/// `found_json` (16 S105): the found control, outlined; no words go with it (D-16-FOUND-NO-WORDS).
pub fn found_json(device: &str, control: &str) -> Value {
    json!({"device": device, "control": control})
}

/// The key of a record's control, "<device>/<control>": the Setup tree's row id (`setup.rs`), so
/// the tree lights the row of a lit control (D-16-LIGHTS-PER-CONTROL).
pub fn control_key(record: &PathRecord) -> String {
    format!(
        "{}/{}",
        normalize_uuid(&record.device),
        record.control.trim()
    )
}

/// One control's lights: the records they show (a press, a tap's press and release, and a box's
/// later sends added to them, 16 S107), the press its quick release joins, made at its stamp's
/// monotonic time, and their `lights_json`.
struct ControlLights {
    key: String,
    shown: Vec<PathRecord>,
    press: Option<(PathRecord, Duration)>,
    json: Value,
}

/// The status bar's event line (16 S112) and when its record was made.
struct Line {
    text: String,
    at: Duration,
    moved: bool,
}

/// The live layer's state (16 S107, S112, D-16-LIGHTS-PER-CONTROL): each control's own lights,
/// the newest last. A new event on a control replaces that control's lights only (a quick tap's
/// release and a box's later send add to them), so two controls held together both stay lit;
/// QML fades each control's own. The status bar names the newest press or release, and an axis
/// move only when no press or release came in the [`PRESS_KEEPS_THE_LINE`] before it.
#[derive(Default)]
pub struct Lights {
    controls: Vec<ControlLights>,
    /// Counts the events, so QML sees which control's lights are new (`n`).
    count: u64,
    line: Option<Line>,
}

impl Lights {
    /// The records the lights of `record` (made at `at`) show: the press of its control that it
    /// joins as a quick tap's release, or the records of its control it adds to as a box's later
    /// send, then `record` itself.
    pub fn records_with(&self, record: &PathRecord, at: Duration) -> Vec<PathRecord> {
        let key = control_key(record);
        let mut shown = Vec::new();
        if let Some(own) = self.controls.iter().find(|c| c.key == key) {
            if adds_to(&own.shown, record) {
                shown.clone_from(&own.shown);
            } else if let Some((press, _)) = own
                .press
                .as_ref()
                .filter(|(press, pressed_at)| quick_tap(press, *pressed_at, record, at))
            {
                shown.push(press.clone());
            }
        }
        shown.push(record.clone());
        shown
    }

    /// `record`'s control now shows `json`, the lights of `shown` (`records_with`), and the
    /// status bar takes its line by the rule above.
    pub fn put(
        &mut self,
        record: &PathRecord,
        shown: Vec<PathRecord>,
        mut json: Value,
        at: Duration,
    ) {
        let key = control_key(record);
        self.count += 1;
        json["key"] = json!(key);
        json["n"] = json!(self.count);
        let text = json["status"].as_str().unwrap_or_default().to_owned();
        let moved = event_word(record) == "move";
        let kept = moved
            && self
                .line
                .as_ref()
                .is_some_and(|l| !l.moved && at.saturating_sub(l.at) < PRESS_KEEPS_THE_LINE);
        if !kept {
            self.line = Some(Line { text, at, moved });
        }
        let press = is_press(record).then(|| (record.clone(), at));
        self.controls.retain(|c| c.key != key);
        self.controls.push(ControlLights {
            key,
            shown,
            press,
            json,
        });
    }

    /// Clears every light and the line (a stop, 16 S113): true when there was any.
    pub fn clear(&mut self) -> bool {
        let had = !self.controls.is_empty() || self.line.is_some();
        self.controls.clear();
        self.line = None;
        had
    }

    /// The status bar's event line, if any.
    pub fn line(&self) -> Option<&str> {
        self.line.as_ref().map(|l| l.text.as_str())
    }

    /// `lights_json` (2.1): `{}` with nothing lit, else the status bar's line and each control's
    /// lights, the newest last, each with its `key` and `n`.
    pub fn json(&self) -> Value {
        if self.controls.is_empty() && self.line.is_none() {
            return json!({});
        }
        json!({
            "status": self.line().unwrap_or_default(),
            "controls": self.controls.iter().map(|c| c.json.clone()).collect::<Vec<_>>(),
        })
    }
}

#[cfg(test)]
mod tests;
