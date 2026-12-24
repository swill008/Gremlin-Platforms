// SPDX-License-Identifier: GPL-3.0-only

//! The one reader and writer of a box's three non-setting children: `<place x y>`,
//! `<connect id point to>` and `<lane mode binding?>`. They come after the settings, in that
//! order; a start's gate places (`<place gate x y>`) come after its own place. Every function works on a start (`<binding>`) as well as on a box (`<action>`): a
//! start has one point, [`OUT`], so its `<connect>` has no `point` attribute.
//!
//! The order of the connections on one point is their order in the file (16 S19, S20): the
//! connections are kept grouped by point in the kind's point order, so their numbers need no
//! attribute and close up when one is removed.

use std::collections::HashMap;

use super::{BoxConnection, FreeControl, Gate, GatePlaces, Lane, Place, OUT};
use crate::action_registry;
use crate::profile_xml::{Element, Node};

const PLACE: &str = "place";
/// The attribute that makes a start's `<place>` one of its gates'.
const GATE: &str = "gate";
const CONNECT: &str = "connect";
const LANE: &str = "lane";
const START: &str = "binding";
const ACTION: &str = "action";

/// The connections leaving this box or start, in file order, each numbered on its point from 1.
/// `from` is the element's `id`; a `<connect>` with no `point` leaves from [`OUT`].
pub fn connections_of(action: &Element) -> Vec<BoxConnection> {
    let from = action.attribute("id").unwrap_or_default();
    let mut counts: HashMap<String, u32> = HashMap::new();
    connects(action)
        .map(|connect| {
            let point = point_of(action, connect).to_owned();
            let order = counts.entry(point.clone()).or_insert(0);
            *order += 1;
            BoxConnection {
                id: connect.attribute("id").unwrap_or_default().to_owned(),
                from: from.to_owned(),
                point,
                to: connect.attribute("to").unwrap_or_default().to_owned(),
                order: *order,
            }
        })
        .collect()
}

/// The saved place of a box or start; None when it has none or it isn't two whole numbers (the
/// box is then laid out automatically, 16 S96). A start's gate places (`<place gate>`) are not
/// its own.
pub fn place_of(element: &Element) -> Option<Place> {
    let place = element
        .elements()
        .find(|e| e.tag == PLACE && e.attribute(GATE).is_none())?;
    read_place(place)
}

/// Sets the saved place (None removes it). It goes after the settings, before the gate places
/// and the connections.
pub fn set_place(element: &mut Element, place: Option<Place>) {
    element.children.retain(|node| !is_place(node, false));
    if let Some(place) = place {
        let at = element
            .children
            .iter()
            .position(|child| {
                is_child(child, PLACE) || is_child(child, CONNECT) || is_child(child, LANE)
            })
            .unwrap_or(element.children.len());
        element
            .children
            .insert(at, Node::Element(place_element(place, None)));
    }
}

/// A start's gate places (16 S96, D-16-MOVE-ANY): `<place gate="mode" x y>` and
/// `<place gate="claim" x y>`, each measured from the start's place; a gate with none is drawn in
/// its column after the start.
pub fn gate_places_of(start: &Element) -> GatePlaces {
    let mut places = GatePlaces::default();
    for place in start.elements().filter(|e| e.tag == PLACE) {
        if let Some(gate) = place.attribute(GATE).and_then(Gate::named) {
            if places.get(gate).is_none() {
                places.set(gate, read_place(place));
            }
        }
    }
    places
}

/// Sets a start's gate places: after its own place, before its connections, the Mode gate's
/// first. None writes nothing, so a file whose gates never moved is as before.
pub fn set_gate_places(start: &mut Element, places: GatePlaces) {
    start.children.retain(|node| !is_place(node, true));
    let mut at = start
        .children
        .iter()
        .position(|child| is_child(child, CONNECT) || is_child(child, LANE))
        .unwrap_or(start.children.len());
    for gate in Gate::ALL {
        if let Some(place) = places.get(gate) {
            start
                .children
                .insert(at, Node::Element(place_element(place, Some(gate))));
            at += 1;
        }
    }
}

/// A `<place>`: a gate's (`gate`) or the item's own.
fn is_place(node: &Node, gate: bool) -> bool {
    matches!(node, Node::Element(e) if e.tag == PLACE && e.attribute(GATE).is_some() == gate)
}

/// `<place x y>`, or `<place gate x y>` for a gate.
fn place_element(place: Place, gate: Option<Gate>) -> Element {
    let mut node = Element::new(PLACE);
    if let Some(gate) = gate {
        node.set_attribute(GATE, gate.name());
    }
    node.set_attribute("x", &place.x.to_string());
    node.set_attribute("y", &place.y.to_string());
    node
}

/// A mode lane's inherited chip place in the mode list: `<place mode x y>` (D-16-MOVE-ANY).
pub(crate) fn lane_place_element(mode: &str, place: Place) -> Element {
    let mut node = Element::new(PLACE);
    node.set_attribute("mode", mode);
    node.set_attribute("x", &place.x.to_string());
    node.set_attribute("y", &place.y.to_string());
    node
}

/// A free control box's layout entry in the inputs (16 S63, D-16-FREE-CONTROL):
/// `<place device input-type input-id mode x y>`.
pub(crate) fn free_control_element(free: &FreeControl) -> Element {
    let mut node = Element::new(PLACE);
    node.set_attribute("device", &free.device_id);
    node.set_attribute("input-type", &free.input_type);
    node.set_attribute("input-id", &free.input_id);
    node.set_attribute("mode", &free.mode);
    node.set_attribute("x", &free.place.x.to_string());
    node.set_attribute("y", &free.place.y.to_string());
    node
}

/// The free control box of an inputs list's `<place device …>`; None for any other element.
pub(crate) fn free_control_of(node: &Element) -> Option<FreeControl> {
    if node.tag != PLACE {
        return None;
    }
    let text = |name: &str| node.attribute(name).map(str::to_owned);
    Some(FreeControl {
        device_id: text("device")?,
        input_type: text("input-type")?,
        input_id: text("input-id")?,
        mode: text("mode")?,
        place: read_place(node)?,
    })
}

/// The mode and place of a mode list's `<place mode x y>`; None for any other element.
pub(crate) fn lane_place_of(node: &Element) -> Option<(&str, Place)> {
    if node.tag != PLACE {
        return None;
    }
    Some((node.attribute("mode")?, read_place(node)?))
}

/// A `<place>`'s two whole numbers; None when they aren't.
fn read_place(place: &Element) -> Option<Place> {
    let number = |name: &str| place.attribute(name)?.trim().parse::<i32>().ok();
    Some(Place {
        x: number("x")?,
        y: number("y")?,
    })
}

/// The mode lane of a box no connection reaches (04 S14). An empty `binding` counts as none.
pub fn lane_of(action: &Element) -> Option<Lane> {
    let lane = action.child(LANE)?;
    Some(Lane {
        mode: lane.attribute("mode").unwrap_or_default().to_owned(),
        binding: lane
            .attribute("binding")
            .filter(|binding| !binding.is_empty())
            .map(str::to_owned),
    })
}

/// Sets the mode lane (None removes it). It is the last child.
pub fn set_lane(action: &mut Element, lane: Option<Lane>) {
    remove_children(action, LANE);
    if let Some(lane) = lane {
        let mut node = Element::new(LANE);
        node.set_attribute("mode", &lane.mode);
        if let Some(binding) = &lane.binding {
            node.set_attribute("binding", binding);
        }
        action.children.push(Node::Element(node));
    }
}

/// Adds the connection `id` from `point` to the box `to`. `at` is its number on that point, from
/// 1 (the connections from there on move one later); None, or a number past the end, makes it the
/// last (16 S20). A point with no connection yet takes its place in the kind's point order, so
/// the connections stay grouped by point. On a start the point is always [`OUT`] and is not
/// written.
pub fn add_connection(action: &mut Element, id: &str, point: &str, to: &str, at: Option<u32>) {
    let start = is_start(action);
    let point = if start { OUT } else { point };
    let mut connect = Element::new(CONNECT);
    connect.set_attribute("id", id);
    if !start {
        connect.set_attribute("point", point);
    }
    connect.set_attribute("to", to);
    let index = insert_index(action, point, at);
    action.children.insert(index, Node::Element(connect));
}

/// Removes the connection `id`; the later ones on its point close up (16 S20). False when the
/// box has no such connection.
pub fn remove_connection(action: &mut Element, id: &str) -> bool {
    match connect_index(action, id) {
        Some(index) => {
            action.children.remove(index);
            true
        }
        None => false,
    }
}

/// Moves the connection `id` one earlier or one later among the connections of its point
/// (16 S21). False when it is already first (or last), or the box has no such connection.
pub fn move_connection(action: &mut Element, id: &str, earlier: bool) -> bool {
    let Some(index) = connect_index(action, id) else {
        return false;
    };
    let point = match &action.children[index] {
        Node::Element(connect) => point_of(action, connect).to_owned(),
        Node::Text(_) => return false,
    };
    let same = point_indexes(action, &point);
    let Some(k) = same.iter().position(|&i| i == index) else {
        return false;
    };
    let other = if earlier {
        k.checked_sub(1)
    } else {
        Some(k + 1).filter(|&next| next < same.len())
    };
    match other {
        Some(other) => {
            action.children.swap(index, same[other]);
            true
        }
        None => false,
    }
}

/// The element without its `<place>`, `<connect>` and `<lane>`: the box's settings, as a
/// settings dialog sees them.
pub fn settings_of(action: &Element) -> Element {
    Element {
        tag: action.tag.clone(),
        attributes: action.attributes.clone(),
        children: action
            .children
            .iter()
            .filter(|node| !is_flow_child(node))
            .cloned()
            .collect(),
    }
}

/// The box `action` with the settings of `settings`: the tag, the attributes (its id and kind),
/// the place, the connections and the lane stay `action`'s, so the OK of a settings dialog
/// writes only settings.
pub fn with_settings(action: &Element, settings: &Element) -> Element {
    let kept = settings.children.iter().filter(|node| !is_flow_child(node));
    let flow = action.children.iter().filter(|node| is_flow_child(node));
    Element {
        tag: action.tag.clone(),
        attributes: action.attributes.clone(),
        children: kept.chain(flow).cloned().collect(),
    }
}

/// The attributes of `tag` that hold an id: a box's or start's own `id`, a `<connect>`'s `id` (a
/// connection) and `to` (a box), a `<lane>`'s `binding` (a start). The one list (RF-5): nothing
/// else in a box or start is an id, so its kind, a lane's mode, a point or a place never change.
fn id_names(tag: &str) -> &'static [&'static str] {
    match tag {
        ACTION | START => &["id"],
        CONNECT => &["id", "to"],
        LANE => &["binding"],
        _ => &[],
    }
}

/// Calls `f` on every id ([`id_names`]) at any depth under `element`, in file order. The one walker
/// of ids: [`crate::profile_xml::canonical_ids`] and [`remap_ids`] go through it.
pub fn for_each_id(element: &mut Element, f: &mut impl FnMut(&mut String)) {
    let names = id_names(&element.tag);
    for (name, value) in &mut element.attributes {
        if names.contains(&name.as_str()) {
            f(value);
        }
    }
    for node in &mut element.children {
        if let Node::Element(child) = node {
            for_each_id(child, f);
        }
    }
}

/// Gives new ids, at any depth under `element` ([`for_each_id`]): box, start and connection ids and
/// the ids that name them. Ids `map` doesn't hold stay; `map` is keyed by the id as written.
pub fn remap_ids(element: &mut Element, map: &HashMap<String, String>) {
    for_each_id(element, &mut |value| {
        if let Some(new) = map.get(value.as_str()) {
            value.clone_from(new);
        }
    });
}

fn is_start(element: &Element) -> bool {
    element.tag == START
}

fn is_child(node: &Node, tag: &str) -> bool {
    matches!(node, Node::Element(element) if element.tag == tag)
}

fn is_flow_child(node: &Node) -> bool {
    is_child(node, PLACE) || is_child(node, CONNECT) || is_child(node, LANE)
}

fn connects(action: &Element) -> impl Iterator<Item = &Element> {
    action.elements().filter(|element| element.tag == CONNECT)
}

/// The point a `<connect>` leaves from: always [`OUT`] on a start, else its `point` ([`OUT`]
/// when it has none).
fn point_of<'a>(action: &Element, connect: &'a Element) -> &'a str {
    if is_start(action) {
        return OUT;
    }
    connect.attribute("point").unwrap_or(OUT)
}

fn remove_children(element: &mut Element, tag: &str) {
    element.children.retain(|node| !is_child(node, tag));
}

fn connect_index(action: &Element, id: &str) -> Option<usize> {
    action.children.iter().position(|node| {
        matches!(node, Node::Element(element)
            if element.tag == CONNECT && element.attribute("id") == Some(id))
    })
}

/// The child indexes of the connections on `point`, in file order.
fn point_indexes(action: &Element, point: &str) -> Vec<usize> {
    action
        .children
        .iter()
        .enumerate()
        .filter_map(|(index, node)| match node {
            Node::Element(connect) if connect.tag == CONNECT => {
                (point_of(action, connect) == point).then_some(index)
            }
            _ => None,
        })
        .collect()
}

/// Where a new connection on `point` goes among the children (see [`add_connection`]).
fn insert_index(action: &Element, point: &str, at: Option<u32>) -> usize {
    let same = point_indexes(action, point);
    if let Some(&last) = same.last() {
        let number = at.unwrap_or(u32::MAX).max(1) as usize;
        return same.get(number - 1).copied().unwrap_or(last + 1);
    }
    let order = point_order(action);
    let rank = |name: &str| {
        order
            .iter()
            .position(|known| known == name)
            .unwrap_or(order.len())
    };
    let new_rank = rank(point);
    let mut after_last = None;
    for (index, node) in action.children.iter().enumerate() {
        if let Node::Element(connect) = node {
            if connect.tag == CONNECT {
                if rank(point_of(action, connect)) > new_rank {
                    return index;
                }
                after_last = Some(index + 1);
            }
        }
    }
    after_last.unwrap_or_else(|| {
        action
            .children
            .iter()
            .position(|node| is_child(node, LANE))
            .unwrap_or(action.children.len())
    })
}

/// The box's points in its kind's order (the registry's; an undeclared kind's are its
/// connections' points in file order).
fn point_order(action: &Element) -> Vec<String> {
    if is_start(action) {
        return vec![OUT.to_owned()];
    }
    let kind = action.attribute("type").unwrap_or_default();
    action_registry::point_names(kind, action)
}

#[cfg(test)]
mod tests;
