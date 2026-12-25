// SPDX-License-Identifier: GPL-3.0-only

//! The cut (16 S177, S179-S181): the editor's selected boxes turned into a [`SavedFlow`].
//!
//! The Save as Flow box (C-UI) calls [`cut`] with the open profile, its graph, the editor's
//! selection (`Selection.boxes` in `ui/flow_editor_window.rs`) and where each shown box is
//! drawn. The cut only reads: it takes `&Profile` and the OSC target list, never writes either
//! (16 S179). `SavedFlow::normalized` (run by `save_to_mine`) gives the local ids and the places
//! from 0 afterwards, so the flow here still holds the profile's own ids.

use std::collections::{HashMap, HashSet, VecDeque};

use crate::flow::{
    add_connection, connections_of, place_of, set_look, set_place, set_size, settings_of, size_of,
    BoxConnection, BoxId, FlowGraph, Place, StartRef,
};
use crate::profile_model::normalize_uuid;
use crate::profile_xml::{Element, Profile};

use super::flow::{
    is_stick, number_open_ends, osc_inputs_named, osc_targets_named, stick_id, FlowLevel,
    FlowOscTarget, OpenEnd, OscInputRow, SavedFlow,
};

/// What the cut reads: the open profile, its graph, the editor's selection and where each shown
/// box is drawn.
pub struct CutInput<'a> {
    pub profile: &'a Profile,
    /// `FlowGraph::of(profile)`: the whole profile, so a connection from a binding the view
    /// doesn't draw counts too.
    pub graph: &'a FlowGraph,
    /// `Selection.boxes`: boxes and control boxes (starts), as selected.
    pub selected: &'a [BoxId],
    /// `Laid::places`: the drawn top left of every shown box and start.
    pub drawn: &'a HashMap<BoxId, Place>,
    /// The program's OSC targets as OSC's file holds them (id, name, host, port), read by the
    /// caller before the cut (D-Q9 a). Only read.
    pub osc_targets: &'a [FlowOscTarget],
    /// The program's OSC input rows as OSC's file holds them (`OscRow::to_json`, the same as
    /// `osc_rows().to_dict()["inputs"]`), read by the caller before the cut. Only read.
    pub osc_inputs: &'a [OscInputRow],
}

/// Where an outside connection came from (16 S180: a control or an unselected box).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outside {
    Start(BoxId),
    Box { id: BoxId, point: String },
}

/// One open end with its source, for the note's words; `n` is the number `number_open_ends`
/// gave.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CutEnd {
    pub n: u32,
    pub to: BoxId,
    pub from: Outside,
}

/// The result of a cut.
pub struct Cut {
    /// Name "", description "", level Advanced (16 S178), texts None; the ids are still the
    /// profile's.
    pub flow: SavedFlow,
    /// The open ends in number order, each with where it came from.
    pub ends: Vec<CutEnd>,
    /// Connections from a selected box to a box not selected (16 S181), left out.
    pub dropped: u32,
    /// Selected control boxes, never part of a flow (16 S177).
    pub left_out: Vec<BoxId>,
}

/// 16 S177: nothing but control boxes (or nothing) is selected.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("Select boxes first.")]
pub struct NoBoxes;

/// 16 S177, S179-S181: the selected boxes as a flow. Rules, in order:
/// 1. The boxes are the selected ids that are `<action>`s of the library, in the library's
///    order; ids compare as the graph compares them. Selected starts go to `left_out`. None
///    left is [`NoBoxes`].
/// 2. Each box is rebuilt from `settings_of`, its place (3) and the `<connect>`s whose `to` is a
///    selected box, in file order; a `<lane>` and every other non-setting child are never
///    copied. The connections not kept are counted in `dropped`.
/// 3. A box with a saved place gets its drawn place (a saved place counts from the top of its
///    binding's band, so two bands' saved places can't be compared); a box with none gets none.
/// 4. Each connection into a kept box from a box that is not kept is one open end, spotted
///    where the box is drawn (C-Q1 a); ends into one box go top down by where their source is
///    drawn. The spots are numbered by [`number_open_ends`].
/// 5. A kept Send OSC box naming a target of `osc_targets` (not "reply") brings its row; each
///    OSC input a kept box names brings its row of `osc_inputs` (`flow::osc_inputs_named`).
pub fn cut(input: &CutInput) -> Result<Cut, NoBoxes> {
    let selected: HashSet<String> = input.selected.iter().map(|id| key(id)).collect();
    let drawn: HashMap<String, Place> = input
        .drawn
        .iter()
        .map(|(id, place)| (key(id), *place))
        .collect();
    let chosen: Vec<&Element> = input
        .profile
        .library
        .iter()
        .filter(|b| {
            b.attribute("id")
                .is_some_and(|id| selected.contains(&key(id)))
        })
        .collect();
    let kept: HashSet<String> = chosen
        .iter()
        .filter_map(|b| b.attribute("id"))
        .map(key)
        .collect();
    let mut left_out: Vec<BoxId> = Vec::new();
    for id in input.selected {
        let is_start = input
            .graph
            .starts()
            .iter()
            .any(|s| key(&s.start) == key(id));
        if is_start && !kept.contains(&key(id)) && !left_out.iter().any(|o| key(o) == key(id)) {
            left_out.push(id.clone());
        }
    }
    if chosen.is_empty() {
        return Err(NoBoxes);
    }
    let mut dropped = 0;
    let boxes: Vec<Element> = chosen
        .iter()
        .map(|b| rebuilt(b, &kept, &drawn, &mut dropped))
        .collect();
    let (open_ends, ends) = open_ends(input, &chosen, &kept, &drawn);
    let osc_targets = osc_rows(&boxes, input.osc_targets);
    let stick = first_end_stick(input.profile, input.graph, &ends);
    Ok(Cut {
        flow: SavedFlow {
            name: String::new(),
            description: String::new(),
            level: FlowLevel::Advanced,
            osc_targets,
            osc_inputs: osc_inputs_named(&boxes, input.osc_inputs),
            boxes,
            open_ends,
            stick,
            texts: None,
        },
        ends,
        dropped,
        left_out,
    })
}

/// Rule 2 and 3: the box from its whitelist, its drawn place and the connections inside the cut.
fn rebuilt(
    b: &Element,
    kept: &HashSet<String>,
    drawn: &HashMap<String, Place>,
    dropped: &mut u32,
) -> Element {
    let mut out = settings_of(b);
    if let Some(saved) = place_of(b) {
        let id = b.attribute("id").unwrap_or_default();
        set_place(
            &mut out,
            Some(drawn.get(&key(id)).copied().unwrap_or(saved)),
        );
        // A size the person gave it rides on its place (gates pass 2.2).
        set_size(&mut out, size_of(b));
    }
    for c in connections_of(b) {
        if kept.contains(&key(&c.to)) {
            add_connection(&mut out, &c.id, &c.point, &c.to, None);
            // Leaders (to-do 272, 16 S181): a flow keeps its leaders' looks.
            set_look(&mut out, &c.id, &c.look);
        } else {
            *dropped += 1;
        }
    }
    out
}

/// Rule 4: the numbered open ends, and each one's source.
fn open_ends(
    input: &CutInput,
    chosen: &[&Element],
    kept: &HashSet<String>,
    drawn: &HashMap<String, Place>,
) -> (Vec<OpenEnd>, Vec<CutEnd>) {
    // (the box, its spot, where its source comes from) in the order the spots are handed on.
    let mut found: Vec<(BoxId, Place, Outside)> = Vec::new();
    for b in chosen {
        let to = b.attribute("id").unwrap_or_default();
        let spot = drawn
            .get(&key(to))
            .copied()
            .or_else(|| place_of(b))
            .unwrap_or(Place { x: 0, y: 0 });
        let mut sources: Vec<&BoxConnection> = input
            .graph
            .ins(to)
            .iter()
            .filter(|c| !kept.contains(&key(&c.from)))
            .collect();
        // Top down, then left to right; a source that isn't drawn after the drawn ones; the
        // sort is stable, so ties keep the `ins` order.
        sources.sort_by_key(|c| {
            drawn
                .get(&key(&c.from))
                .map_or((1, 0, 0), |p| (0, p.y, p.x))
        });
        for c in sources {
            let from = if input
                .graph
                .starts()
                .iter()
                .any(|s| key(&s.start) == key(&c.from))
            {
                Outside::Start(c.from.clone())
            } else {
                Outside::Box {
                    id: c.from.clone(),
                    point: c.point.clone(),
                }
            };
            found.push((to.to_owned(), spot, from));
        }
    }
    let numbered = number_open_ends(
        found
            .iter()
            .map(|(to, spot, _)| (to.clone(), *spot))
            .collect(),
    );
    // The sort keeps the order of ends level with each other, so the ends into one box come back
    // in the order they went in: hand each box's sources out in turn.
    let mut sources: HashMap<String, VecDeque<Outside>> = HashMap::new();
    for (to, _, from) in found {
        sources.entry(key(&to)).or_default().push_back(from);
    }
    let ends = numbered
        .iter()
        .filter_map(|end| {
            let from = sources.get_mut(&key(&end.to))?.pop_front()?;
            Some(CutEnd {
                n: end.n,
                to: end.to.clone(),
                from,
            })
        })
        .collect();
    (numbered, ends)
}

/// Rule 6 (the user's Q3 a): open end 1's stick, in its one form. From a binding: its device,
/// when that is a stick (`flow::is_stick`, the one rule: not the Keyboard, OSC, the Logical
/// Device or a vJoy). From a box not selected: the lead's words, "Follow open end 1 back through
/// the unselected box to the binding that reaches it, and use its stick if exactly one stick
/// reaches it; else None" (`FlowGraph::starts_reaching`).
fn first_end_stick(profile: &Profile, graph: &FlowGraph, ends: &[CutEnd]) -> Option<String> {
    let starts: Vec<StartRef> = match &ends.iter().find(|e| e.n == 1)?.from {
        Outside::Start(start) => graph
            .starts()
            .iter()
            .filter(|s| key(&s.start) == key(start))
            .cloned()
            .collect(),
        Outside::Box { id, .. } => graph.starts_reaching(id),
    };
    let mut sticks: Vec<String> = Vec::new();
    for start in &starts {
        let id = stick_id(&start.device);
        if is_stick(&start.device, device_name(profile, &start.device)) && !sticks.contains(&id) {
            sticks.push(id);
        }
    }
    match sticks.as_slice() {
        [one] => Some(one.clone()),
        _ => None,
    }
}

/// The profile's own name for a device (its `<device>` list); "" when it names none.
fn device_name<'p>(profile: &'p Profile, device: &str) -> &'p str {
    let id = stick_id(device);
    profile
        .devices
        .iter()
        .find(|d| stick_id(&d.device_id) == id)
        .map_or("", |d| d.device_name.as_str())
}

/// Rule 5: the rows of the targets the kept Send OSC boxes name, once each, in first-use order
/// (`flow::osc_targets_named` is the one reader of which target a box names).
fn osc_rows(boxes: &[Element], targets: &[FlowOscTarget]) -> Vec<FlowOscTarget> {
    osc_targets_named(boxes)
        .iter()
        .filter_map(|id| targets.iter().find(|t| &t.id == id).cloned())
        .collect()
}

/// How ids are compared, as the graph compares them.
fn key(id: &str) -> String {
    normalize_uuid(id)
}

#[cfg(test)]
mod tests;
