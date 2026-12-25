// SPDX-License-Identifier: GPL-3.0-only

//! How it flows (16 S163, S165; B-Q2 a): a flow's boxes and connections in the Binding Flow
//! Editor's look, for looking only, as JSON for `LibraryFlowChart.qml`. Laid out by the one
//! layout rule (`flow_layout::lay_out`, 16 S99): one made-up start per open end, connected to
//! its box, in one mode, with every box shown, its rows from the top left (`lay_out_at`); an open end is drawn where its start lands. A
//! box keeps its saved place (relative, from A's `normalized`): the saved places move as one,
//! so the leftmost sits in the first box column after an open end and its two gate columns, and
//! their shape is kept. A built-in's notes give the number badges (their places in
//! `FlowTexts::how_it_flows`, from 1); a flow of Mine or Imported numbers its open ends and has
//! no list (S165).

use std::collections::HashMap;

use gremlin_actions::condition::mode_test;
use gremlin_core::action_library::{NoteTarget, SavedFlow};
use gremlin_core::action_registry;
use gremlin_core::flow::{place_of, BoxConnection, BoxId, FlowGraph, Place, StartRef};
use gremlin_core::flow_layout::{self, LayoutInput, Shown, BOX, COLUMN, GATES, LEFT, TOP};
use gremlin_core::profile_model::box_name;
use gremlin_core::usages::UsageFacts;
use serde_json::{json, Value};

use crate::flow_editor_window::chart::lone_box_line;

/// The one mode (any name that is not empty makes a mode of its own).
const MODE: &str = "flow";
/// Where the leftmost saved box goes: the first box column after an open end's two gates.
const FIRST_BOX_X: i32 = LEFT + (1 + GATES) * COLUMN;
/// Where the topmost saved box goes: the first row (a saved place is a point on the layout's
/// world plane, D-16-WORLD-CANVAS, D-16-NO-BANDS).
const FIRST_BOX_Y: i32 = TOP;

/// The made-up start of open end `n`: an id no box of a kept flow has (A's ids are `b1..`).
pub fn open_end_id(n: u32) -> String {
    format!("open-end-{n}")
}

/// The chart of `flow` (contract B 3.4 `how_it_flows`).
pub fn how_it_flows(flow: &SavedFlow, facts: &dyn UsageFacts) -> Value {
    let starts: Vec<(StartRef, Vec<BoxConnection>)> = flow
        .open_ends
        .iter()
        .map(|end| {
            let id = open_end_id(end.n);
            let start = StartRef {
                device: String::new(),
                input_type: "button".to_owned(),
                input_id: end.n.to_string(),
                mode: MODE.to_owned(),
                start: id.clone(),
                n: end.n,
            };
            let connection = BoxConnection {
                id: format!("{id}-in"),
                from: id,
                point: "out".to_owned(),
                to: end.to.clone(),
                order: 1,
                look: gremlin_core::flow::LeaderLook::default(),
            };
            (start, vec![connection])
        })
        .collect();
    let graph = FlowGraph::from_parts(starts, &flow.boxes);
    let placed = saved_places(flow);
    let lanes = HashMap::new();
    let laid = flow_layout::lay_out_at(
        &LayoutInput {
            graph: &graph,
            modes: &[],
            shown: Shown::Everything,
            placed: &placed,
            lanes: &lanes,
            heights: &Default::default(),
            sizes: &Default::default(),
            central: &[],
            grid: None,
            preset: gremlin_core::flow_layout::Preset::LeftToRight,
            unbound: false,
        },
        Place { x: LEFT, y: TOP },
    );

    let (box_badges, end_badges, notes) = badges(flow);
    let mut boxes = Vec::new();
    for id in graph.boxes() {
        let (Some(place), Some(action)) = (
            laid.places.get(id),
            flow.boxes
                .iter()
                .find(|b| b.attribute("id") == Some(id.as_str())),
        ) else {
            continue;
        };
        let kind = action.attribute("type").unwrap_or_default();
        let names = action_registry::point_names(kind, action);
        let one = names.len() == 1;
        let points: Vec<Value> = names
            .iter()
            .map(|name| {
                let on_point = graph.out(id, name).len();
                let label = if one {
                    String::new()
                } else {
                    mode_test::point_label(action, name).unwrap_or_else(|| name.clone())
                };
                json!({"name": name, "label": label, "number_shown": on_point >= 2})
            })
            .collect();
        let mut entry = json!({
            "id": id,
            "kind": "box",
            "box": {
                "kind": kind,
                "name": box_name(action),
                "line": lone_box_line(facts, action),
                "points": points,
            },
            "x": place.x,
            "y": place.y,
        });
        if let Some(badge) = box_badges.get(id) {
            entry["badge"] = json!(badge);
        }
        boxes.push(entry);
    }

    let mut connections = Vec::new();
    for from in graph.boxes() {
        let outs = graph.outs(from);
        for c in &outs {
            if !laid.places.contains_key(&c.to) {
                continue;
            }
            let on_point = outs.iter().filter(|o| o.point == c.point).count();
            let mut entry = json!({
                "id": c.id,
                "from": c.from,
                "point": c.point,
                "to": c.to,
                "loop_back": laid.loop_backs.contains(&c.id),
            });
            if on_point >= 2 {
                entry["number"] = json!(c.order);
            }
            connections.push(entry);
        }
    }

    let open_ends: Vec<Value> = flow
        .open_ends
        .iter()
        .filter_map(|end| {
            let place = laid.places.get(&open_end_id(end.n))?;
            let mut entry = json!({"n": end.n, "to": end.to, "x": place.x, "y": place.y});
            if let Some(badge) = end_badges.get(&end.n) {
                entry["badge"] = json!(badge);
            }
            Some(entry)
        })
        .collect();

    let (mut w, mut h) = (0, 0);
    for place in laid.places.values() {
        w = w.max(place.x + BOX.w);
        h = h.max(place.y + BOX.h);
    }
    json!({
        "layout": {"box": {"w": BOX.w, "h": BOX.h}},
        "size": {"w": w, "h": h},
        "boxes": boxes,
        "connections": connections,
        "openEnds": open_ends,
        "notes": notes,
    })
}

/// The boxes' saved places, moved as one so the leftmost is at [`FIRST_BOX_X`] and the topmost
/// at [`FIRST_BOX_Y`] (their shape kept).
fn saved_places(flow: &SavedFlow) -> HashMap<BoxId, Place> {
    let saved: Vec<(BoxId, Place)> = flow
        .boxes
        .iter()
        .filter_map(|b| Some((b.attribute("id")?.to_owned(), place_of(b)?)))
        .collect();
    let (Some(min_x), Some(min_y)) = (
        saved.iter().map(|(_, p)| p.x).min(),
        saved.iter().map(|(_, p)| p.y).min(),
    ) else {
        return HashMap::new();
    };
    saved
        .into_iter()
        .map(|(id, p)| {
            (
                id,
                Place {
                    x: p.x.saturating_sub(min_x).saturating_add(FIRST_BOX_X),
                    y: p.y.saturating_sub(min_y).saturating_add(FIRST_BOX_Y),
                },
            )
        })
        .collect()
}

/// The badges of boxes and open ends and the numbered list (16 S163). A built-in: each note's
/// place in its texts, from 1. A flow with no texts: each open end its own number, no list.
type Badges = (HashMap<BoxId, usize>, HashMap<u32, usize>, Vec<Value>);

fn badges(flow: &SavedFlow) -> Badges {
    let mut boxes = HashMap::new();
    let mut ends = HashMap::new();
    let mut notes = Vec::new();
    match &flow.texts {
        Some(texts) => {
            for (i, note) in texts.how_it_flows.iter().enumerate() {
                let badge = i + 1;
                match &note.target {
                    NoteTarget::OpenEnd(n) => {
                        ends.entry(*n).or_insert(badge);
                    }
                    NoteTarget::Box(id) => {
                        boxes.entry(id.clone()).or_insert(badge);
                    }
                }
                notes.push(json!({"badge": badge, "text": note.text}));
            }
        }
        None => {
            for end in &flow.open_ends {
                ends.insert(end.n, usize::try_from(end.n).unwrap_or(usize::MAX));
            }
        }
    }
    (boxes, ends, notes)
}
