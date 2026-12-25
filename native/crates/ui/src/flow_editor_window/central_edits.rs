// SPDX-License-Identifier: GPL-3.0-only

//! The person's central boxes (16 S70; the user, 2026-12-24: "Right-clicking a Mode or Claim
//! gate offers Make a Central Box, which joins every path in that lane that passes the same
//! gate." The lane is now the mode, D-16-NO-BANDS: every drawn path of that mode, LEAD ADDENDUM
//! 3 answer 4 a. Right-clicking the central box offers Split into Gates, which puts them back. Your
//! choice is saved with the profile's layout, and nothing combines on its own."):
//! `flowEditor.gate.joinCentral {start, gate}`, `flowEditor.central.split {central}` and
//! `flowEditor.central.move {central, x, y}`, each one named step on the one Undo list. They
//! change the layout only, so like a box's move they run while the profile runs (04 S49).
//!
//! A new central box is saved where the gates' own rules draw it then (the Mode gate centred on
//! its paths, a Claim gate at the Mode gate's points), as a world point; it stays there until
//! it is moved.

use gremlin_core::flow::{FlowGraph, Place};
use gremlin_core::flow_layout::joined::{joined_of, Joined};
use gremlin_core::flow_layout::{self, GateKind};
use gremlin_core::profile_model::{normalize_uuid, StepKind};
use serde_json::json;

use super::central_json;
use super::FlowEditor;

/// The id the place is asked for before the gate has its own.
const ASKED: &str = "\u{0}new";

impl FlowEditor {
    /// Make a Central Box on the Mode or Claim gate of the path `start` (`gate`: "mode",
    /// "claim"): every drawn path of its mode that passes the same gate is drawn through one box.
    /// Answers `{central}` (its id), else the sentence.
    pub fn join_central(&mut self, start: &str, gate: &str) -> String {
        let kind = match gate {
            "mode" => GateKind::Mode,
            "claim" => GateKind::Claim,
            _ => return self.refuse(format!("No {gate} gate makes a central box.")),
        };
        let found = self.with_chart(|chart| {
            let binding = chart.json["bindings"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|b| b["start"] == start)?;
            let joinable = binding["joinable"]
                .as_array()
                .is_some_and(|kinds| kinds.iter().any(|k| k == gate));
            let mode = chart.laid.members.get(start)?.mode;
            let mode = chart.laid.modes.get(mode)?.mode.clone();
            let device = binding["control"]["device"].as_str().map(normalize_uuid);
            Some((joinable, mode, device, chart.laid.clone()))
        });
        let Some(Some((joinable, mode, device, mut laid))) = found else {
            return self.refuse(format!("No {gate} gate is drawn on {start}."));
        };
        if !joinable {
            return self.refuse("No other path in this mode passes this gate.".to_owned());
        }
        let device = if kind == GateKind::Claim {
            device
        } else {
            None
        };
        // Where the gates' rules draw it now, as a world point.
        let known = self.known();
        let asked = Joined {
            id: ASKED.to_owned(),
            mode: mode.clone(),
            kind,
            device: device.clone(),
            place: None,
            size: gremlin_core::flow::SavedSize::default(),
        };
        let place = self.read(|m| {
            let graph = FlowGraph::of(m.document());
            let paths = central_json::paths_of(m, &graph, &laid, &known);
            let rows = central_json::rows_of(&paths);
            let mut joined = joined_of(m.document());
            joined.push(asked);
            flow_layout::central::gather(&mut laid, &rows, &joined, known.run.paused);
            let gate = laid.central.iter().find(|g| g.id == ASKED)?;
            Some(gate.place)
        });
        let Some(Some(place)) = place else {
            return self.refuse("No other path in this mode passes this gate.".to_owned());
        };
        match self.edit(StepKind::Move, "Make a Central Box", |m| {
            m.join_gate(&mode, kind, device.as_deref(), place)
        }) {
            Ok(id) => json!({ "central": id }).to_string(),
            Err(refusal) => refusal.0,
        }
    }

    /// Split into Gates: the central box `central` goes, and its paths draw their own gates.
    pub fn split_central(&mut self, central: &str) -> String {
        super::answer(self.edit(StepKind::Move, "Split into Gates", |m| {
            m.split_gate(central)
        }))
    }

    /// `flowEditor.central.move {central, x, y}`: the central box goes to the world point
    /// (x, y), its drawn place (one world plane, D-16-WORLD-CANVAS), as a box's move sends it.
    pub fn move_central(&mut self, central: &str, x: i32, y: i32) -> String {
        super::answer(self.edit(StepKind::Move, "Move Central Box", |m| {
            m.move_joined(central, Place { x, y })
        }))
    }
}
