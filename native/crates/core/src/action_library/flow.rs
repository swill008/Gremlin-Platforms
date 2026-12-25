// SPDX-License-Identifier: GPL-3.0-only

//! The flow as the Library keeps it (16 S180-S182, S184): its boxes with their settings and
//! saved places, the connections between them, its open ends in number order, and (built-ins
//! only) its texts. [`SavedFlow::normalized`] makes any flow fit to keep, so no file breaks the
//! rules of S180-S182 and S184; [`SavedFlow::check`] holds the rules a kept flow obeys.

use std::collections::{HashMap, HashSet};

use crate::action_registry;
use crate::action_write::{first_property, py_uuid};
use crate::device_class;
use crate::event::InputType;
use crate::file_refs::Places;
use crate::flow::Place;
use crate::flow::{
    connections_of, place_of, remap_ids, set_place, BoxConnection, BoxId, FlowGraph,
};
use crate::naming::clean;
use crate::pack_refs::{refs_of, rewrite, FileMoves, PackRef, RefMoves};
use crate::profile_model::actions::et_tostring;
use crate::profile_xml::{parse_element, Element, Node};

use super::names::item_name;

/// A box's mode lane (it names a mode of the source profile, S184).
const LANE: &str = "lane";
/// G's ignored-hint child (stage 3, G 3.2): a copy never carries one. Dropped by name.
const IGNORE_HINT: &str = "ignore-hint";
const CONNECT: &str = "connect";
/// The Send OSC kind, and its `target` that answers the sender (names no target).
const SEND_OSC: &str = "send-osc";
const REPLY: &str = "reply";

/// Simple or Advanced (16 S168): a tag that only filters the list. Save starts at Advanced (16 S178).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FlowLevel {
    Simple,
    Advanced,
}

impl FlowLevel {
    /// The word a file holds (`simple`, `advanced`).
    pub fn word(self) -> &'static str {
        match self {
            FlowLevel::Simple => "simple",
            FlowLevel::Advanced => "advanced",
        }
    }

    /// The level a file's word names; None for any other word.
    pub fn of_word(word: &str) -> Option<FlowLevel> {
        match word {
            "simple" => Some(FlowLevel::Simple),
            "advanced" => Some(FlowLevel::Advanced),
            _ => None,
        }
    }
}

/// One open end (16 S180, glossary "open end"): where a connection came into box `to` from
/// outside the flow. Two outside connections into one box are two open ends with the same `to`.
/// `n` runs 1..=k with no gaps.
#[derive(Clone, Debug, PartialEq, Eq, Hash, serde::Serialize)]
pub struct OpenEnd {
    pub n: u32,
    pub to: BoxId,
}

/// What a numbered note of How it flows explains (16 S163, S165).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "kind", content = "at", rename_all = "camelCase")]
pub enum NoteTarget {
    OpenEnd(u32),
    Box(BoxId),
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct FlowNote {
    pub target: NoteTarget,
    pub text: String,
}

/// A built-in's texts beside its description (16 S165). What it does is `SavedFlow::description`.
/// The badge numbers of S163 are the notes' places in `how_it_flows`, from 1.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct FlowTexts {
    pub where_to_use: String,
    pub how_it_flows: Vec<FlowNote>,
    pub settings_to_change: String,
}

/// An OSC target a flow's Send OSC box names, as OSC's file holds it (id, name, host, port).
/// Kept so an insert can Create the target when the profile lacks it (D-Q9 a; 09 S200). `id` is
/// the id the boxes' `target` setting holds. `host` may be empty (a row read with none,
/// the lead 2026-12-24); `port` is OSC's, default 8001.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlowOscTarget {
    pub id: String,
    pub name: String,
    pub host: String,
    pub port: u16,
}

/// A flow as the Library keeps it (16 S180-S182, S184).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedFlow {
    /// One line, at most 40 characters (16 S172, S178; `library::NAME_LIMIT`).
    pub name: String,
    /// Any length; shown as What it does (16 S165, S178).
    pub description: String,
    pub level: FlowLevel,
    /// `<action id type>` elements as in a version 17 profile: settings, a `<place>` only where the
    /// box was moved (saved place), and `<connect>`s only to boxes of this flow. Never a `<lane>`
    /// or an `<ignore-hint>` (G's, stage 3).
    pub boxes: Vec<Element>,
    /// Numbered 1..=k, in that order.
    pub open_ends: Vec<OpenEnd>,
    /// The stick of open end 1's control, as a device id (lower case with dashes,
    /// `action_write::py_uuid`); None when the flow names none (the user's Q3 a, A-Q10 d). On
    /// insert, D changes a box that tests this stick to test the stick the flow is dropped on;
    /// any other stick keeps its id (08 S120's rule).
    pub stick: Option<String>,
    /// D-Q9 a: one row for each OSC target a `send-osc` box of the flow names (its `target`
    /// setting; "reply" names none), with what an insert needs to Create it. Empty for a flow with
    /// no Send OSC box. Id order = first use in `boxes`.
    pub osc_targets: Vec<FlowOscTarget>,
    /// One row for each OSC input a box of the flow names (a reference by its uid, else by type
    /// and number), as OSC's file holds it (`OscRow::to_json`: uid, type, id, label, address and
    /// the settings) and a Device Pack's `osc` rows do, so an insert can Create a missing one with
    /// its address (the lead, 2026-12-24, as Q4 a for targets). Empty when no box names one.
    /// Order = first use in `boxes`.
    pub osc_inputs: Vec<OscInputRow>,
    /// Built-ins only (16 S165); None for Mine and Imported, and never written by Export.
    pub texts: Option<FlowTexts>,
}

/// An OSC input's row, as OSC's file holds it (see [`SavedFlow::osc_inputs`]).
pub type OscInputRow = serde_json::Map<String, serde_json::Value>;

/// Why a flow breaks the rules of a kept flow (contract A 3.4).
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum FlowFault {
    #[error("it has no name")]
    NoName,
    #[error("it names an action this program doesn't have ({0})")]
    UnknownAction(String),
    #[error("a box has no id")]
    NoId,
    #[error("two boxes have the id {0}")]
    SameId(String),
    #[error("a connection goes to a box the flow doesn't hold ({0})")]
    Dangling(String),
    #[error("an open end leads into a box the flow doesn't hold ({0})")]
    OpenEndDangling(String),
    #[error("its open ends aren't numbered 1, 2, ...")]
    OpenEndNumbers,
    #[error("it has a loop without a Wait box")]
    LoopWithoutWait,
    #[error("an OSC target has no id")]
    OscTargetNoId,
    #[error("two OSC targets have the id {0}")]
    SameOscTarget(String),
    /// Open end 1's stick isn't a device id ([`stick_id`]'s rule): the reader's own words.
    #[error("its stick id isn't a device id")]
    Stick,
}

/// The inputs a control can be, in the facts line's order (16 S167).
const CONTROL_INPUTS: [InputType; 3] = [
    InputType::JoystickButton,
    InputType::JoystickAxis,
    InputType::JoystickHat,
];

impl SavedFlow {
    /// The connections between its boxes, each numbered on its point (`flow::connections_of`).
    pub fn connections(&self) -> Vec<BoxConnection> {
        self.boxes.iter().flat_map(connections_of).collect()
    }

    /// Its graph with no starts (`FlowGraph::from_parts(vec![], &self.boxes)`): How it flows (B),
    /// the loop check.
    pub fn graph(&self) -> FlowGraph {
        FlowGraph::from_parts(vec![], &self.boxes)
    }

    /// 16 S167: true when every box an open end leads into accepts `input`
    /// (`action_registry::accepts`); a flow with no open end fits any input. An open end into a
    /// box the flow doesn't hold fits nothing.
    pub fn fits(&self, input: InputType) -> bool {
        self.open_ends.iter().all(|end| {
            self.box_of(&end.to).is_some_and(|b| {
                action_registry::accepts(b.attribute("type").unwrap_or_default(), input)
            })
        })
    }

    /// The inputs of the three a control can be (button, axis, hat) that it fits, in that order
    /// (the facts line).
    pub fn fits_inputs(&self) -> Vec<InputType> {
        CONTROL_INPUTS
            .into_iter()
            .filter(|input| self.fits(*input))
            .collect()
    }

    /// The same flow made fit to keep (contract A 3.3), in this order: no `<lane>`, no
    /// `<ignore-hint>` and no connection to a box outside the flow (the kept ones on a point
    /// close up); local ids (boxes `b1..` in `boxes` order, connections `c1..` in file order,
    /// the open ends following); saved places moved so the smallest saved x and y are 0; every
    /// program and profile path unlinked and with nothing of the user in it
    /// (`pack_refs::rewrite`, S182); the name cleaned to one line of at most 40 characters; only
    /// the OSC target rows a Send OSC box names, once each, in the order the boxes first name
    /// them (contract A 3.3 rule 6). Idempotent.
    pub fn normalized(&self, places: &Places) -> SavedFlow {
        let inside: HashSet<String> = self
            .boxes
            .iter()
            .filter_map(|b| b.attribute("id"))
            .map(id_key)
            .collect();
        // 1. Lanes, ignored hints and outside connections go.
        let mut boxes: Vec<Element> = self
            .boxes
            .iter()
            .map(|b| {
                let mut b = without_children(b, &[LANE, IGNORE_HINT]);
                b.children.retain(|node| match node {
                    Node::Element(e) if e.tag == CONNECT => e
                        .attribute("to")
                        .is_some_and(|to| inside.contains(&id_key(to))),
                    _ => true,
                });
                b
            })
            .collect();
        // 2. Local ids.
        let mut map: HashMap<String, String> = HashMap::new();
        for (i, b) in boxes.iter().enumerate() {
            if let Some(id) = b.attribute("id") {
                map.entry(id.to_owned())
                    .or_insert_with(|| format!("b{}", i + 1));
            }
        }
        let mut connection = 0;
        for (i, b) in boxes.iter_mut().enumerate() {
            remap_ids(b, &map);
            b.set_attribute("id", &format!("b{}", i + 1));
            for node in &mut b.children {
                if let Node::Element(e) = node {
                    if e.tag == CONNECT {
                        connection += 1;
                        e.set_attribute("id", &format!("c{connection}"));
                    }
                }
            }
        }
        let open_ends = self
            .open_ends
            .iter()
            .map(|end| OpenEnd {
                n: end.n,
                to: map.get(&end.to).cloned().unwrap_or_else(|| end.to.clone()),
            })
            .collect();
        // 3. Saved places from 0.
        let placed: Vec<Place> = boxes.iter().filter_map(place_of).collect();
        if let (Some(min_x), Some(min_y)) = (
            placed.iter().map(|p| p.x).min(),
            placed.iter().map(|p| p.y).min(),
        ) {
            for b in &mut boxes {
                if let Some(p) = place_of(b) {
                    set_place(
                        b,
                        Some(Place {
                            x: p.x - min_x,
                            y: p.y - min_y,
                        }),
                    );
                }
                // Leaders (to-do 272): the spines keep their places among the boxes.
                crate::flow::shift_spines(b, -min_x, -min_y);
            }
        }
        // 4. Programs and profiles wait to be linked, with nothing of the user in them.
        let moves = RefMoves {
            files: FileMoves {
                hide: Some(places.clone()),
                unlink: true,
                ..FileMoves::default()
            },
            ..RefMoves::default()
        };
        let boxes: Vec<Element> = boxes
            .into_iter()
            .map(|b| rewrite_element(b, &moves))
            .collect();
        // 6. Only the OSC targets a box names, once each.
        let osc_targets = osc_targets_named(&boxes)
            .iter()
            .filter_map(|id| self.osc_targets.iter().find(|t| &t.id == id).cloned())
            .collect();
        // 6 b. Only the OSC input rows a box names, once each (the lead, 2026-12-24).
        let osc_inputs = osc_inputs_named(&boxes, &self.osc_inputs);
        SavedFlow {
            name: item_name(&self.name),
            description: self.description.clone(),
            level: self.level,
            boxes,
            open_ends,
            stick: self.stick.as_deref().map(stick_id),
            osc_targets,
            osc_inputs,
            texts: self.texts.clone(),
        }
    }

    /// The rules a kept flow obeys (contract A 3.4); the reader and every store write run it.
    pub fn check(&self) -> Result<(), FlowFault> {
        if clean(&self.name).is_empty() {
            return Err(FlowFault::NoName);
        }
        for b in &self.boxes {
            let kind = b.attribute("type").unwrap_or_default();
            if action_registry::get(kind).is_none() {
                return Err(FlowFault::UnknownAction(kind.to_owned()));
            }
        }
        let mut ids: HashSet<String> = HashSet::new();
        for b in &self.boxes {
            let id = b.attribute("id").unwrap_or_default();
            if id.trim().is_empty() {
                return Err(FlowFault::NoId);
            }
            if !ids.insert(id_key(id)) {
                return Err(FlowFault::SameId(id.to_owned()));
            }
        }
        for connection in self.connections() {
            if !ids.contains(&id_key(&connection.to)) {
                return Err(FlowFault::Dangling(connection.to));
            }
        }
        for (i, end) in self.open_ends.iter().enumerate() {
            if usize::try_from(end.n).ok() != Some(i + 1) {
                return Err(FlowFault::OpenEndNumbers);
            }
            if !ids.contains(&id_key(&end.to)) {
                return Err(FlowFault::OpenEndDangling(end.to.clone()));
            }
        }
        if !self.graph().loops_without_wait().is_empty() {
            return Err(FlowFault::LoopWithoutWait);
        }
        // One rule for the reader and every store write (review s2 finding 5).
        if self
            .stick
            .as_deref()
            .is_some_and(|s| py_uuid(s.trim()).is_none())
        {
            return Err(FlowFault::Stick);
        }
        let mut targets: HashSet<&str> = HashSet::new();
        for target in &self.osc_targets {
            if target.id.trim().is_empty() {
                return Err(FlowFault::OscTargetNoId);
            }
            if !targets.insert(target.id.as_str()) {
                return Err(FlowFault::SameOscTarget(target.id.clone()));
            }
        }
        Ok(())
    }

    fn box_of(&self, id: &str) -> Option<&Element> {
        let key = id_key(id);
        self.boxes
            .iter()
            .find(|b| b.attribute("id").is_some_and(|own| id_key(own) == key))
    }
}

/// 16 S180: `spots` is one entry per open end, the box it leads into and where the open end is
/// drawn (the caller's chart place: saved, or laid out when the box has none; C decides, its
/// question 1). Sorted by x, then y for ones level with each other; a tie keeps the given
/// order. Numbered from 1.
pub fn number_open_ends(spots: Vec<(BoxId, Place)>) -> Vec<OpenEnd> {
    let mut spots = spots;
    spots.sort_by_key(|(_, place)| (place.x, place.y));
    spots
        .into_iter()
        .zip(1..)
        .map(|((to, _), n)| OpenEnd { n, to })
        .collect()
}

/// The one owner of which OSC input rows the boxes name (the lead, 2026-12-24): each OSC
/// reference a box holds (`pack_refs`, `PackRef::Osc`) matched to a row of `rows` by its uid,
/// else, when it has no uid, by type and number; each row once, in the order the boxes first
/// name them. A reference no row matches names none. `normalized` and the cut call it.
pub(crate) fn osc_inputs_named(boxes: &[Element], rows: &[OscInputRow]) -> Vec<OscInputRow> {
    let text = |row: &OscInputRow, key: &str| {
        row.get(key)
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_lowercase()
    };
    let mut named: Vec<OscInputRow> = Vec::new();
    for found in boxes.iter().flat_map(|b| refs_of(&et_tostring(b))) {
        let PackRef::Osc { uid, kind, number } = found else {
            continue;
        };
        let row = rows.iter().find(|row| {
            if uid.is_empty() {
                number != 0
                    && text(row, "type") == kind
                    && row.get("id").and_then(serde_json::Value::as_i64) == Some(number)
            } else {
                text(row, "uid") == uid
            }
        });
        if let Some(row) = row.filter(|row| !named.contains(row)) {
            named.push(row.clone());
        }
    }
    named
}

/// The OSC target ids the boxes' Send OSC `target` settings name, in the order the boxes first
/// name them, each once; "reply" (answer the sender) and an empty one name none. Save as Flow
/// (`ui/flow_editor_window/make_flow.rs`) reads it too: an unread OSC file loses only these.
pub fn osc_targets_named(boxes: &[Element]) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for b in boxes
        .iter()
        .filter(|b| b.attribute("type") == Some(SEND_OSC))
    {
        let id = first_property(b, "target")
            .and_then(|p| p.child("value"))
            .and_then(Element::text)
            .unwrap_or_default();
        let id = id.trim();
        if !id.is_empty() && id != REPLY && !ids.iter().any(|known| known == id) {
            ids.push(id.to_owned());
        }
    }
    ids
}

/// A stick id in its one form, lower case with dashes (`py_uuid`); text that isn't a device id
/// stays as it is (the reader refuses it).
pub(crate) fn stick_id(text: &str) -> String {
    py_uuid(text.trim()).unwrap_or_else(|| text.to_owned())
}

/// 16 S191, the user's Q3 a; the lead's one "is a stick" rule (review s2 finding 1), for the
/// cut, the copy and the plan: a device the program doesn't build in, and not a vJoy.
/// `device_name` is the profile's name for it (its `<device>` list; "" when it has none): a vJoy
/// has no fixed id and is known by its name, as `device_class::device_kind` knows it. The
/// Keyboard, OSC, the Logical Device (and the Xbox pad) are known by their fixed ids.
pub fn is_stick(device_id: &str, device_name: &str) -> bool {
    !device_id.trim().is_empty()
        && device_class::device_kind(
            device_id,
            device_name,
            &|_| false,
            &device_class::output_kind,
        )
        .is_none()
}

/// How ids are compared, as the graph compares them.
fn id_key(id: &str) -> String {
    crate::profile_model::normalize_uuid(id)
}

/// The element without its direct children named `tags`.
fn without_children(element: &Element, tags: &[&str]) -> Element {
    let mut out = element.clone();
    out.children
        .retain(|node| !matches!(node, Node::Element(e) if tags.contains(&e.tag.as_str())));
    out
}

/// A box (`<action>` element) put through `pack_refs::rewrite`, which takes a box's text
/// (crosscheck 1.7: a write and read round trip, so the one list of which settings name things
/// stays `pack_refs`'s). Answers the box unchanged when nothing moved. `normalized` calls it with
/// the unlink-and-hide moves of S182; D's insert copy reuses it with its own moves.
pub(crate) fn rewrite_element(element: Element, moves: &RefMoves) -> Element {
    let text = et_tostring(&element);
    let moved = rewrite(&text, moves);
    if moved == text {
        return element;
    }
    parse_element(&moved).unwrap_or(element)
}
