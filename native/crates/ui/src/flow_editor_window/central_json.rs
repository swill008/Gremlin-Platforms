// SPDX-License-Identifier: GPL-3.0-only

//! The gates drawn once of the chart (16 S70-S73, S75, S107, S109; the central box, D-6): a
//! lane's `central` list and a binding's `through` list in `chart_json`. Only a gate the person
//! joined is drawn once (the user, 2026-12-24: "make a central box only when I choose it"; the
//! profile's `<flow-layout>`, `flow_layout::joined`); a binding's `joinable` names its own gates
//! that Make a Central Box can join. LAYOUT places them (`flow_layout::central::gather`, which
//! also draws every action box one column further right while paused, 16 S75), SUMMARY gives
//! the words (`central_words` over each path's own `gates_in`), and this joins them. Every word
//! is made here, QML only lays them out, as `chart.rs` does. The numbers are drawn, never saved
//! (16 S72); the person's choice and the box's place are.
//!
//! A path's line is drawn in pieces that each end at a point, so no line passes through a gate
//! drawn once; QML draws the pieces from `through` and starts the connection at the last gate's
//! right point. The tips are draft words for the words round.

use std::collections::HashMap;

use gremlin_core::binding_summary::{self, central_words, gates_in, CentralWords, GateText, Gates};
use gremlin_core::flow::{FlowGraph, StartRef};
use gremlin_core::flow_layout::joined::{joined_of, world_origin};
use gremlin_core::flow_layout::{self, CentralGate, GateKind, GateRow, Laid};
use gremlin_core::profile_model::{normalize_uuid, ProfileModel};
use gremlin_core::wiring::path_record::Reason;
use serde_json::{json, Map, Value};

use super::chart::{place_json, Known, Names};
use super::setup::{device_name, held_name};

/// The gates drawn once of one chart, made with it (`chart::build_with`).
pub struct CentralJson {
    /// Each lane's gates as `chart_json` writes them, by the lane's index; a lane with none is
    /// left out.
    lanes: HashMap<usize, Vec<Value>>,
    /// The gates each start passes once, in drawing order (Mode, Claim, Pause).
    through: HashMap<String, Vec<(GateKind, Value)>>,
    /// The Pause gate place of a path in no Claim gate drawn once, while paused: it keeps a gate
    /// of its own.
    pause: HashMap<String, Value>,
    /// The kinds of each start's own gates that Make a Central Box can join: another drawn path
    /// of its lane passes the same gate, and that gate isn't drawn once.
    joinable: HashMap<String, Vec<&'static str>>,
}

impl CentralJson {
    /// The lane's `central` list; None when the lane draws no gate once.
    pub fn lane(&self, lane: usize) -> Option<Value> {
        self.lanes
            .get(&lane)
            .map(|gates| Value::Array(gates.clone()))
    }

    /// Takes the kinds `start` passes once out of its `gate_places`, gives a device's one path
    /// its own Pause gate place while paused, and answers the path's `through` (None: it passes
    /// no gate drawn once).
    pub fn binding(&self, start: &str, gate_places: &mut Map<String, Value>) -> Option<Value> {
        if let Some(place) = self.pause.get(start) {
            gate_places.insert("pause".to_owned(), place.clone());
        }
        let passed = self.through.get(start)?;
        for (kind, _) in passed {
            gate_places.remove(kind_word(*kind));
        }
        Some(Value::Array(
            passed.iter().map(|(_, entry)| entry.clone()).collect(),
        ))
    }

    /// The binding's `joinable`: its own gates ("mode", "claim") Make a Central Box can join;
    /// None when there is none.
    pub fn joinable(&self, start: &str) -> Option<Value> {
        self.joinable.get(start).map(|kinds| json!(kinds))
    }
}

/// Each drawn path of `laid` (a binding's start drawn in its own lane) with its own gates
/// (`gates_in`, as the chart's `gates_json` does), in each lane's drawing order (by band top).
pub fn paths_of<'a>(
    model: &ProfileModel,
    graph: &'a FlowGraph,
    laid: &Laid,
    known: &Known,
) -> Vec<(&'a StartRef, Gates)> {
    let doc = model.document();
    let run = &known.run;
    let mut drawn: Vec<&StartRef> = graph
        .starts()
        .iter()
        .filter(|s| band_of(laid, &s.start).is_some())
        .collect();
    // A stable sort: two starts of one band top keep the profile's order.
    drawn.sort_by_key(|s| band_of(laid, &s.start));
    drawn
        .into_iter()
        .map(|s| {
            (
                s,
                gates_in(graph, doc, s, known.facts(), &run.mode, run.paused),
            )
        })
        .collect()
}

/// What LAYOUT needs of each drawn path ([`paths_of`]).
pub fn rows_of(paths: &[(&StartRef, Gates)]) -> Vec<GateRow> {
    paths
        .iter()
        .map(|(s, gates)| GateRow {
            start: s.start.clone(),
            device: normalize_uuid(&s.device),
            claim: gates.claim.is_some(),
        })
        .collect()
}

/// Reads each drawn path's gates (`gates_in`, as the chart's `gates_json` does), hands LAYOUT
/// the paths in each lane's drawing order (by band top) to place the gates drawn once in
/// `laid.central` (while paused also the Pause column and the boxes one column right), and
/// makes their words.
pub fn build(
    model: &ProfileModel,
    graph: &FlowGraph,
    laid: &mut Laid,
    names: &Names,
    known: &Known,
) -> CentralJson {
    let run = &known.run;
    let paths = paths_of(model, graph, laid, known);
    let rows = rows_of(&paths);
    let drawn: Vec<&StartRef> = paths.iter().map(|(s, _)| *s).collect();
    let own: HashMap<&str, Gates> = paths
        .into_iter()
        .map(|(s, gates)| (s.start.as_str(), gates))
        .collect();
    let joined = joined_of(model.document());
    flow_layout::central::gather(laid, &rows, &joined, run.paused);
    let laid: &Laid = laid;
    let joinable = joinable_of(laid, &rows);
    let mode_of = |lane: usize| laid.lanes.get(lane).map_or("", |l| l.mode.as_str());

    // Each gate's top and its paths' words, and what each path says that differs from a top.
    let mut tops = Vec::new();
    let mut differs: HashMap<String, Vec<String>> = HashMap::new();
    for gate in &laid.central {
        let said: Vec<(&str, &GateText)> = gate
            .rows
            .iter()
            .filter_map(|row| {
                let text = own_text(own.get(row.start.as_str())?, gate.kind)?;
                Some((row.start.as_str(), text))
            })
            .collect();
        let (top, words) = central_words(gate.kind, mode_of(gate.lane), &said);
        for word in words.iter().filter(|w| !w.label.is_empty()) {
            differs.entry(word.start.clone()).or_default().push(format!(
                "{}: {}",
                short_title(gate.kind),
                word.label
            ));
        }
        tops.push((top, words));
    }

    let starts: HashMap<&str, &StartRef> = drawn.iter().map(|s| (s.start.as_str(), *s)).collect();
    let mut out = CentralJson {
        lanes: HashMap::new(),
        through: HashMap::new(),
        pause: laid
            .pause_gates
            .iter()
            .map(|(start, place)| (start.clone(), place_json(*place)))
            .collect(),
        joinable,
    };
    let origin = place_json(world_origin(laid));
    for (gate, (top, words)) in laid.central.iter().zip(tops) {
        let index = out.lanes.get(&gate.lane).map_or(0, Vec::len);
        let words: HashMap<&str, &CentralWords> =
            words.iter().map(|w| (w.start.as_str(), w)).collect();
        let mut rows = Vec::new();
        for row in &gate.rows {
            let said = words.get(row.start.as_str());
            let label = said
                .filter(|w| !w.label.is_empty())
                .map_or_else(String::new, |w| format!("{} · {}", row.number, w.label));
            let tip = match (starts.get(row.start.as_str()), own.get(row.start.as_str())) {
                (Some(start), Some(gates)) => path_tip(
                    names,
                    graph,
                    start,
                    gates,
                    mode_of(gate.lane),
                    differs.get(&row.start).map(Vec::as_slice),
                ),
                _ => String::new(),
            };
            rows.push(json!({
                "start": row.start,
                "number": row.number,
                "left": place_json(row.left),
                "right": place_json(row.right),
                "state": said.map_or("", |w| w.state.state.as_str()),
                "label": label,
                "tip": tip,
            }));
            out.through.entry(row.start.clone()).or_default().push((
                gate.kind,
                json!({
                    "kind": kind_word(gate.kind),
                    "gate": index,
                    "number": row.number,
                    "left": place_json(row.left),
                    "right": place_json(row.right),
                }),
            ));
        }
        out.lanes
            .entry(gate.lane)
            .or_default()
            .push(gate_json(gate, index, &top, rows, &origin));
    }
    for passed in out.through.values_mut() {
        passed.sort_by_key(|(kind, _)| rank(*kind));
    }
    out
}

/// One gate drawn once as `chart_json` writes it (3.3): its id (the joined gate's, which Split
/// into Gates and a move name), kind, device and index in the lane's list, its place and size,
/// its `origin` (the world's origin as a drawn place: a move sends its drawn place less it, a
/// world point), its top on three lines (D-7) and its paths.
fn gate_json(
    gate: &CentralGate,
    index: usize,
    top: &binding_summary::CentralTop,
    rows: Vec<Value>,
    origin: &Value,
) -> Value {
    json!({
        "id": gate.id,
        "origin": origin,
        "kind": kind_word(gate.kind),
        "device": gate.device,
        "gate": index,
        "place": place_json(gate.place),
        "size": {"w": gate.size.w, "h": gate.size.h},
        "title": top.title,
        "state": {"text": top.state.text, "state": top.state.state},
        "count": top.count,
        "tip": top.tip,
        "rows": rows,
    })
}

/// Each drawn start's own gates that Make a Central Box can join (16 S70): its Mode gate when
/// another path of its lane is drawn and the lane's Mode gate isn't drawn once; its Claim gate
/// when another path of its lane and device has one and that device's isn't drawn once.
fn joinable_of(laid: &Laid, rows: &[GateRow]) -> HashMap<String, Vec<&'static str>> {
    let lane_of = |start: &str| band_of(laid, start).map(|(lane, _)| lane);
    let once = |lane: usize, kind: GateKind, device: Option<&str>| {
        laid.central.iter().any(|g| {
            g.lane == lane
                && g.kind == kind
                && (kind == GateKind::Mode || g.device.as_deref() == device)
        })
    };
    let mut out: HashMap<String, Vec<&'static str>> = HashMap::new();
    for row in rows {
        let Some(lane) = lane_of(&row.start) else {
            continue;
        };
        let others = rows
            .iter()
            .filter(|r| r.start != row.start && lane_of(&r.start) == Some(lane));
        let mut kinds = Vec::new();
        if others.clone().next().is_some() && !once(lane, GateKind::Mode, None) {
            kinds.push("mode");
        }
        let claimed = row.claim
            && others.clone().any(|r| r.claim && r.device == row.device)
            && !once(lane, GateKind::Claim, Some(&row.device));
        if claimed {
            kinds.push("claim");
        }
        if !kinds.is_empty() {
            out.insert(row.start.clone(), kinds);
        }
    }
    out
}

/// A drawn start's lane and band top (its drawing order); None for a start this chart doesn't
/// draw as a path of its own lane (a parent's start under the inherited chip, 16 S74).
fn band_of(laid: &Laid, start: &str) -> Option<(usize, i32)> {
    laid.members
        .get(start)
        .filter(|m| m.binding.as_deref() == Some(start))
        .map(|m| (m.lane, m.band_top))
}

/// A path's own words on a gate of this kind: None when the path has no such gate (an Xbox-only
/// path has no Claim gate, 16 S71; no Pause gate while the profile runs).
fn own_text(gates: &Gates, kind: GateKind) -> Option<&GateText> {
    match kind {
        GateKind::Mode => Some(&gates.mode),
        GateKind::Claim => gates.claim.as_ref(),
        GateKind::Pause => gates.pause.as_ref(),
    }
}

/// The kind as `chart_json` and `gate_places` write it.
fn kind_word(kind: GateKind) -> &'static str {
    match kind {
        GateKind::Mode => "mode",
        GateKind::Claim => "claim",
        GateKind::Pause => "pause",
    }
}

/// The gate's name in a path's tip ("Mode: not active").
fn short_title(kind: GateKind) -> &'static str {
    match kind {
        GateKind::Mode => "Mode",
        GateKind::Claim => "Claim",
        GateKind::Pause => "Pause",
    }
}

/// The drawing order left to right (16 S70, S71, S75).
fn rank(kind: GateKind) -> u8 {
    match kind {
        GateKind::Mode => 0,
        GateKind::Claim => 1,
        GateKind::Pause => 2,
    }
}

/// 16 S109 (new text, lead's call L13): the gate that holds a binding's "not run" reason as
/// `lights_json` writes it, "pause" for paused, else "mode"; the path lights up to that gate
/// (question 4 a).
pub fn held_by(reason: &Reason) -> &'static str {
    kind_word(binding_summary::holding_gate(reason))
}

/// "a", "a and b", "a, b and c".
fn and_list(parts: &[String]) -> String {
    match parts {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// A path's tip on each gate it passes once (draft words, lead's call L12): "Stick · Button 3 →
/// Key A (through Mode: Default and Claim)", the control as its box names it and each box its
/// start connects to by its shown name; while paused "(through Mode: Default, Claim and
/// Pause)". A path that differs from a gate's top adds a line with its words ("Mode: not
/// active").
fn path_tip(
    names: &Names,
    graph: &FlowGraph,
    start: &StartRef,
    own: &Gates,
    mode: &str,
    differs: Option<&[String]>,
) -> String {
    let device = normalize_uuid(&start.device);
    let held = held_name(names.profile, &device);
    let mut tip = format!(
        "{} · {}",
        device_name(names.facts, &device, &held),
        names.name(&start.start)
    );
    let mut to: Vec<String> = Vec::new();
    for connection in graph.outs(&start.start) {
        let name = names.name(&connection.to);
        if !name.is_empty() && !to.contains(&name) {
            to.push(name);
        }
    }
    if !to.is_empty() {
        tip.push_str(" → ");
        tip.push_str(&to.join(", "));
    }
    let mut gates = vec![format!("Mode: {mode}")];
    if own.claim.is_some() {
        gates.push("Claim".to_owned());
    }
    if own.pause.is_some() {
        gates.push("Pause".to_owned());
    }
    tip.push_str(" (through ");
    tip.push_str(&and_list(&gates));
    tip.push(')');
    if let Some(lines) = differs.filter(|lines| !lines.is_empty()) {
        tip.push('\n');
        tip.push_str(&lines.join(" · "));
    }
    tip
}
