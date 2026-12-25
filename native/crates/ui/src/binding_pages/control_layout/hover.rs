// SPDX-License-Identifier: GPL-3.0-only

//! The rows' `hover` role (16 S121; addendum D5): a small picture of each of the control's
//! bindings, `{"bindings": [{start, gates, gate_leaders: {mode, claim}, boxes: [{id, kind, name,
//! place: {x, y}}], connections: [{id, from, point, to, order}]}]}` (`gate_leaders` "whole" or
//! "detached" per gate, `claim` null without a Claim gate: the picture draws the break, 44 a)
//! in the control's binding order, and
//! `{"bindings": []}` for a row with none. One owner of the shape: the layout profile backend's
//! `ProfileAccess::paths_of` calls [`control_pictures`] under its one lock (one graph, the gates'
//! facts and R8's state taken before it).

use std::collections::HashMap;

use gremlin_core::action_registry;
use gremlin_core::binding_summary::{gates_in, Gates};
use gremlin_core::flow::{BoxId, FlowGraph, Gate, Lane, Place, SavedSize, StartRef};
use gremlin_core::flow_layout::{
    keep_shown, lanes_of, lay_out, places_of, Laid, LayoutInput, Shown,
};
use gremlin_core::health::Facts;
use gremlin_core::profile_model::{box_name, normalize_uuid};
use gremlin_core::profile_xml::{Element, Profile};
use serde_json::{json, Value};

/// What one build reads once for every row's picture.
pub struct PictureSource<'a> {
    pub profile: &'a Profile,
    pub graph: &'a FlowGraph,
    /// The gates' claims and names (`UsageFacts` upcast, addendum 1.1).
    pub facts: &'a dyn Facts,
    /// R8: the Mode gate's "active" mode and the paused fact.
    pub active_mode: &'a str,
    pub paused: bool,
    placed: HashMap<BoxId, Place>,
    lanes: HashMap<BoxId, Lane>,
    /// Every box `BOX.h` high: a picture shows no value lines.
    heights: HashMap<BoxId, i32>,
    /// No saved sizes: a picture draws every box at its normal size.
    sizes: HashMap<BoxId, SavedSize>,
    /// The view of everything, laid out once for every picture: each binding is drawn where it
    /// draws it, its placed and laid-out boxes in one frame (D-16-WORLD-CANVAS, D-16-NO-BANDS).
    everything: Laid,
}

impl<'a> PictureSource<'a> {
    pub fn new(
        profile: &'a Profile,
        graph: &'a FlowGraph,
        facts: &'a dyn Facts,
        active_mode: &'a str,
        paused: bool,
    ) -> Self {
        let lanes = lanes_of(profile);
        let heights = HashMap::new();
        let sizes = HashMap::new();
        let placed = places_of(profile);
        let central = gremlin_core::flow_layout::central::joined_rects(graph, profile);
        let everything = lay_out(&LayoutInput {
            graph,
            modes: &profile.modes,
            shown: Shown::Everything,
            placed: &placed,
            lanes: &lanes,
            heights: &heights,
            sizes: &sizes,
            central: &central,
            grid: None,
            preset: gremlin_core::flow_layout::Preset::LeftToRight,
            unbound: false,
        });
        Self {
            profile,
            graph,
            facts,
            active_mode,
            paused,
            placed,
            everything,
            lanes,
            heights,
            sizes,
        }
    }

    /// The `hover` role of one control: a picture per binding, in `starts`' order (the
    /// control's starts in the shown mode, 16 S118).
    pub fn control_pictures(&self, starts: &[StartRef]) -> Value {
        json!({"bindings": starts.iter().map(|s| self.binding_picture(s)).collect::<Vec<_>>()})
    }

    /// One binding's picture: the view of everything with the rest left out (`Shown::Binding`,
    /// `keep_shown`, no second layout),
    /// its gates (Claim left out on an Xbox-only path, 3.9) and the boxes and connections it
    /// reaches.
    pub fn binding_picture(&self, start: &StartRef) -> Value {
        let input = LayoutInput {
            graph: self.graph,
            modes: &self.profile.modes,
            shown: Shown::Binding {
                start: start.start.clone(),
            },
            placed: &self.placed,
            lanes: &self.lanes,
            heights: &self.heights,
            sizes: &self.sizes,
            central: &[],
            grid: None,
            preset: gremlin_core::flow_layout::Preset::LeftToRight,
            unbound: false,
        };
        let mut laid = self.everything.clone();
        keep_shown(&mut laid, &input);
        let gates = gates_in(
            self.graph,
            self.profile,
            start,
            self.facts,
            self.active_mode,
            self.paused,
        );
        picture(self.profile, self.graph, start, &gates, &laid)
    }
}

/// The `hover` role of a control with no binding.
pub fn control_pictures_of_none() -> Value {
    json!({"bindings": []})
}

/// One binding's picture from its laid-out chart and its gates.
pub fn picture(
    profile: &Profile,
    graph: &FlowGraph,
    start: &StartRef,
    gates: &Gates,
    laid: &Laid,
) -> Value {
    let reached = graph.reach(&[start.start.as_str()]);
    let boxes: Vec<Value> = reached
        .iter()
        .map(|id| {
            let kind = graph.kind(id).unwrap_or_default().to_owned();
            // One box-name rule (core's): its `action-label` when set, else the kind's shown
            // name (2.1).
            let name = box_element(profile, id)
                .map_or_else(|| action_registry::shown_name(&kind), box_name);
            let place = laid.places.get(id).copied().unwrap_or(Place { x: 0, y: 0 });
            json!({"id": id, "kind": kind, "name": name, "place": {"x": place.x, "y": place.y}})
        })
        .collect();
    let keys: Vec<String> = reached.iter().map(|id| normalize_uuid(id)).collect();
    let connections: Vec<Value> = std::iter::once(start.start.as_str())
        .chain(reached.iter().map(String::as_str))
        .flat_map(|from| graph.outs(from))
        .filter(|c| keys.contains(&normalize_uuid(&c.to)))
        .map(
            |c| json!({"id": c.id, "from": c.from, "point": c.point, "to": c.to, "order": c.order}),
        )
        .collect();
    let broken = gate_leaders(profile, start, gates);
    json!({"start": start.start, "gates": gates, "gate_leaders": broken, "boxes": boxes, "connections": connections})
}

/// The picture draws the break (44 a): each gate's leader as `bindings.get` words it, "whole"
/// or "detached", and null for the Claim gate a path doesn't have.
fn gate_leaders(profile: &Profile, start: &StartRef, gates: &Gates) -> Value {
    let leaders = profile
        .inputs
        .iter()
        .flat_map(|input| &input.bindings)
        .find(|b| b.id == start.start)
        .map(|b| &b.gate_leaders);
    let word = |gate: Gate| match leaders {
        Some(leaders) if !leaders.is_whole(gate) => "detached",
        _ => "whole",
    };
    json!({
        "mode": word(Gate::Mode),
        "claim": gates.claim.as_ref().map(|_| word(Gate::Claim)),
    })
}

fn box_element<'a>(profile: &'a Profile, id: &str) -> Option<&'a Element> {
    let key = normalize_uuid(id);
    profile
        .library
        .iter()
        .find(|a| a.attribute("id").is_some_and(|i| normalize_uuid(i) == key))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backends::device_map_pairing::count_facts::CountingFacts;

    /// D5, 16 S121: the hover holds each binding's start, its gates (Mode, Claim, Pause), the
    /// boxes it reaches with their kind, name and place, and the connections among them. Fails
    /// on today's code: there is no hover role and no builder.
    #[test]
    fn the_hover_role_holds_gates_boxes_and_connections() {
        let text = include_str!("../../../../../../test/golden_files/profile/v17_sample.xml");
        let profile = gremlin_core::profile_xml::read(text.trim_start_matches('\u{feff}')).unwrap();
        let graph = FlowGraph::of(&profile);
        let facts = CountingFacts::new();
        let source = PictureSource::new(&profile, &graph, &facts, "Default", false);
        let start = graph
            .starts()
            .iter()
            .find(|s| s.start == "9f36fc0b-e362-5169-bd56-084a6cf1db8e")
            .unwrap()
            .clone();
        let hover = source.control_pictures(std::slice::from_ref(&start));
        let bindings = hover["bindings"].as_array().unwrap();
        assert_eq!(bindings.len(), 1, "one picture per binding");
        let one = &bindings[0];
        assert_eq!(one["start"], json!(start.start));
        assert!(one["gates"]["mode"]["text"].is_string(), "{one}");
        assert!(one["gates"].get("pause").is_none(), "{one}");
        // The break the picture draws (44 a): a sample binding is whole at its Mode gate.
        assert_eq!(one["gate_leaders"]["mode"], "whole", "{one}");
        let boxes = one["boxes"].as_array().unwrap();
        assert!(boxes
            .iter()
            .any(|b| b["id"] == "1a1ca0b8-0bdc-5c04-ae13-ec5a48c3a112"));
        for b in boxes {
            assert!(b["kind"].is_string() && b["name"].as_str().is_some_and(|n| !n.is_empty()));
            assert!(b["place"]["x"].is_i64() && b["place"]["y"].is_i64(), "{b}");
        }
        let first = &one["connections"][0];
        assert_eq!(first["id"], json!("0c000000-0000-4000-8000-000000000001"));
        assert_eq!(first["from"], json!(start.start));
        assert_eq!(first["to"], json!("1a1ca0b8-0bdc-5c04-ae13-ec5a48c3a112"));
        assert!(first["point"].is_string() && first["order"].is_u64());
        assert_eq!(control_pictures_of_none(), json!({"bindings": []}));
    }
}
