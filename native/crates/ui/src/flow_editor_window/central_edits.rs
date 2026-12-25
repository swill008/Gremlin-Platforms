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
//! A new central box is saved where the central concept puts it (29 a, G1; `central::arrange_join`:
//! compact, trunks, even points, side by side), as a world point, and the items in its way move
//! right in the same step; it stays there until it is moved.

use gremlin_core::flow::{FlowGraph, Place, SavedSize};
use gremlin_core::flow_layout::joined::{joined_of, Joined};
use gremlin_core::flow_layout::{self, GateKind, LayoutInput};
use gremlin_core::profile_model::{normalize_uuid, StepKind};
use serde_json::json;

use super::chart;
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
            Some((joinable, mode, device, chart.heights.clone()))
        });
        let Some(Some((joinable, mode, device, heights))) = found else {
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
        // Where the central concept puts it now (29 a, G1): compact, trunks, even points, side by
        // side; the items in its way move right, all in this one step.
        let asked = Joined {
            id: ASKED.to_owned(),
            mode: mode.clone(),
            kind,
            device: device.clone(),
            place: None,
            size: SavedSize::default(),
        };
        let view = self.view.clone();
        let planned = self.read(|m| {
            let doc = m.document();
            let graph = FlowGraph::of(doc);
            let placed = chart::kept_places(m);
            let lanes = flow_layout::lanes_of(doc);
            let central = flow_layout::central::joined_rects(&graph, doc);
            let sizes = flow_layout::sizes_of(doc);
            let input = LayoutInput {
                graph: &graph,
                modes: m.mode_list(),
                shown: chart::shown_of(doc, &view),
                placed: &placed,
                lanes: &lanes,
                heights: &heights,
                sizes: &sizes,
                central: &central,
                grid: m.new_item_grid(),
            };
            let mut joined = joined_of(doc);
            joined.push(asked);
            let plan = flow_layout::central::arrange_join(&input, &joined, ASKED);
            let place = plan
                .central
                .iter()
                .find(|(id, _, _)| id == ASKED)
                .map(|(_, place, _)| *place)?;
            Some((place, plan.moved))
        });
        let Some(Some((place, moved))) = planned else {
            return self.refuse("No other path in this mode passes this gate.".to_owned());
        };
        match self.edit(StepKind::Move, "Make a Central Box", |m| {
            let id = m.join_gate(&mode, kind, device.as_deref(), place)?;
            if !moved.is_empty() {
                let refs: Vec<(&str, Place)> =
                    moved.iter().map(|(id, at)| (id.as_str(), *at)).collect();
                m.move_boxes(&refs)?;
            }
            Ok(id)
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
