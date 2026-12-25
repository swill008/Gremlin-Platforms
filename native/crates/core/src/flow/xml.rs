// SPDX-License-Identifier: GPL-3.0-only

//! The one reader and writer of a box's three non-setting children: `<place x y>`,
//! `<connect id point to>` and `<lane mode binding?>`. They come after the settings, in that
//! order; a start's gate places (`<place gate x y>`) come after its own place. A size the
//! person gave an item rides on its place as `w` and/or `h` (gates pass 31 a), each only when
//! given, and is dropped with it. Every function works on a start (`<binding>`) as well as on a box (`<action>`): a
//! start has one point, [`OUT`], so its `<connect>` has no `point` attribute.
//!
//! The order of the connections on one point is their order in the file (16 S19, S20): the
//! connections are kept grouped by point in the kind's point order, so their numbers need no
//! attribute and close up when one is removed.

use std::collections::{HashMap, HashSet};

use super::{
    BoxConnection, FreeControl, Gate, GatePlaces, GateSizes, Lane, Place, SavedSize, MIN_SIZE, OUT,
};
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
                look: super::leader::look_of(connect),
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

/// Sets the saved place (None removes it, and the size with it). It goes after the settings,
/// before the gate places and the connections; a size it had is kept.
pub fn set_place(element: &mut Element, place: Option<Place>) {
    let size = size_of(element);
    element.children.retain(|node| !is_place(node, false));
    if let Some(place) = place {
        let at = element
            .children
            .iter()
            .position(|child| {
                is_child(child, PLACE) || is_child(child, CONNECT) || is_child(child, LANE)
            })
            .unwrap_or(element.children.len());
        let mut node = place_element(place, None);
        write_size(&mut node, size);
        element.children.insert(at, Node::Element(node));
    }
}

/// The size the person gave a box or start, from its own `<place>` (gates pass 31 a);
/// automatic when it has none.
pub fn size_of(element: &Element) -> SavedSize {
    element
        .elements()
        .find(|e| e.tag == PLACE && e.attribute(GATE).is_none())
        .map_or_else(SavedSize::default, read_size)
}

/// Gives a box or start the size `size` on its own `<place>`; false when it has no place (no
/// size without a place: a resize saves the drawn place first).
pub fn set_size(element: &mut Element, size: SavedSize) -> bool {
    let place = element.children.iter_mut().find_map(|node| match node {
        Node::Element(e) if e.tag == PLACE && e.attribute(GATE).is_none() => Some(e),
        _ => None,
    });
    match place {
        Some(place) => {
            write_size(place, size);
            true
        }
        None => size.is_auto(),
    }
}

/// The sizes of a start's gates, from their `<place gate>` (the first for a gate wins).
pub fn gate_sizes_of(start: &Element) -> GateSizes {
    let mut sizes = GateSizes::default();
    let mut seen = [false; 2];
    for place in start.elements().filter(|e| e.tag == PLACE) {
        if let Some(gate) = place.attribute(GATE).and_then(Gate::named) {
            if !std::mem::replace(&mut seen[gate.column() as usize - 1], true) {
                sizes.set(gate, read_size(place));
            }
        }
    }
    sizes
}

/// Puts a start's gate sizes on their `<place gate>`. A gate with no saved place keeps no size
/// (it is dropped with its place, as a box's is).
pub fn set_gate_sizes(start: &mut Element, sizes: GateSizes) {
    for node in &mut start.children {
        if let Node::Element(place) = node {
            if place.tag == PLACE {
                if let Some(gate) = place.attribute(GATE).and_then(Gate::named) {
                    write_size(place, sizes.get(gate));
                }
            }
        }
    }
}

/// A `<place>`'s `w` and `h`: each a whole number, at least [`MIN_SIZE`]'s; one that isn't a
/// number is automatic.
fn read_size(place: &Element) -> SavedSize {
    let number = |name: &str| place.attribute(name)?.trim().parse::<i32>().ok();
    SavedSize {
        w: number("w").map(|w| w.max(MIN_SIZE.w)),
        h: number("h").map(|h| h.max(MIN_SIZE.h)),
    }
}

/// Writes `size` on a `<place>`: `w` and `h` after `x` and `y`, each only when given.
fn write_size(place: &mut Element, size: SavedSize) {
    place
        .attributes
        .retain(|(name, _)| name != "w" && name != "h");
    if let Some(w) = size.w {
        place.set_attribute("w", &w.to_string());
    }
    if let Some(h) = size.h {
        place.set_attribute("h", &h.to_string());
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
/// first. None writes nothing, so a file whose gates never moved is as before; a size a gate
/// had is kept with its place.
pub fn set_gate_places(start: &mut Element, places: GatePlaces) {
    let sizes = gate_sizes_of(start);
    start.children.retain(|node| !is_place(node, true));
    let mut at = start
        .children
        .iter()
        .position(|child| is_child(child, CONNECT) || is_child(child, LANE))
        .unwrap_or(start.children.len());
    for gate in Gate::ALL {
        if let Some(place) = places.get(gate) {
            let mut node = place_element(place, Some(gate));
            write_size(&mut node, sizes.get(gate));
            start.children.insert(at, Node::Element(node));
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
/// `<place device input-type input-id mode x y w? h?>`.
pub(crate) fn free_control_element(free: &FreeControl) -> Element {
    let mut node = Element::new(PLACE);
    node.set_attribute("device", &free.device_id);
    node.set_attribute("input-type", &free.input_type);
    node.set_attribute("input-id", &free.input_id);
    node.set_attribute("mode", &free.mode);
    node.set_attribute("x", &free.place.x.to_string());
    node.set_attribute("y", &free.place.y.to_string());
    write_size(&mut node, free.size);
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
        size: read_size(node),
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

/// Sets the look of the connection `id`'s leader (to-do 272): its `<look>` child, none for the
/// default look. False when the box or start has no such connection.
pub fn set_look(action: &mut Element, id: &str, look: &super::LeaderLook) -> bool {
    let Some(index) = connect_index(action, id) else {
        return false;
    };
    if let Node::Element(connect) = &mut action.children[index] {
        super::leader::put_look(connect, look);
    }
    true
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
        // A loose leader (to-do 272): its id and the box or start each attached end is on.
        "leader" => &["id", "from", "to"],
        _ => &[],
    }
}

/// Calls `f` on every id ([`id_names`]) at any depth under `element`, in file order. The one walker
/// of ids: [`crate::profile_xml::canonical_ids`], [`remap_ids`] and [`remap_box_names`] go
/// through it.
pub fn for_each_id(element: &mut Element, f: &mut impl FnMut(&mut String)) {
    for_each_named_id(element, &mut |_, _, value| f(value));
}

/// [`for_each_id`], with the tag and the attribute each id is in (`connect` and `to` for a
/// connection's box).
fn for_each_named_id(element: &mut Element, f: &mut impl FnMut(&str, &str, &mut String)) {
    let names = id_names(&element.tag);
    for (name, value) in &mut element.attributes {
        if names.contains(&name.as_str()) {
            f(&element.tag, name, value);
        }
    }
    for node in &mut element.children {
        if let Node::Element(child) = node {
            for_each_named_id(child, f);
        }
    }
}

/// Gives the boxes `map` names (keyed by the id as written) their new ids where a connection
/// names them (a `<connect>`'s `to`, at any depth under `element`, [`for_each_id`]); nothing
/// else changes: a start's or a box's own id, a connection's id and a lane's binding stay.
pub fn remap_box_names(element: &mut Element, map: &HashMap<String, String>) {
    for_each_named_id(element, &mut |tag, name, value| {
        if tag == CONNECT && name == "to" {
            if let Some(new) = map.get(value.as_str()) {
                value.clone_from(new);
            }
        }
    });
}

/// Gives each `<connect>` of this box or start whose id an earlier `<connect>` of it already has
/// a fresh id (post-C batch 1, F3: one box's connections are told apart by their ids), made by
/// [`repaired_id`] from the id, `place` (where the holder is) and the occurrence, so the same
/// file gives the same ids every time. Returns how many were given one.
pub fn fresh_repeated_connection_ids(action: &mut Element, place: &str) -> usize {
    let mut seen: HashMap<String, u32> = HashMap::new();
    let mut moved = 0;
    for node in &mut action.children {
        let Node::Element(connect) = node else {
            continue;
        };
        if connect.tag != CONNECT {
            continue;
        }
        let id = connect.attribute("id").unwrap_or_default().to_owned();
        let times = seen.entry(id.clone()).or_default();
        *times += 1;
        if *times > 1 {
            let fresh = repaired_id("connection", &id, place, *times);
            connect.set_attribute("id", &fresh);
            moved += 1;
        }
    }
    moved
}

/// The fresh id the duplicate-id repair gives (N3: ids are canonical on every way in, so two
/// opens of one file give the same ids): made from what is mended (`role`), its id as read,
/// where it is in the file (`place`) and which occurrence of that id it is. UUID form
/// (version 8, from SHA-256). Also the Device Pack import's, for a box with a box's id (P1),
/// so one owner gives every way in repeatable ids.
pub(crate) fn repaired_id(role: &str, id: &str, place: &str, occurrence: u32) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    for part in ["repaired id", role, id, place] {
        hasher.update(part.as_bytes());
        hasher.update(b"\n");
    }
    hasher.update(occurrence.to_le_bytes());
    let digest = hasher.finalize();
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    bytes[6] = (bytes[6] & 0x0f) | 0x80;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex = hex::encode(bytes);
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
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

/// What [`fresh_duplicate_ids`] did: how many ids it gave anew, and the holders it touched (a
/// start or box given a fresh id, or holding a connection that was), each by its id afterwards,
/// in file order. The caller names them in its own report ([`fresh_ids_line`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FreshIds {
    /// How many ids were given anew: starts, boxes and connections.
    pub count: usize,
    /// The starts touched.
    pub starts: Vec<String>,
    /// The boxes touched.
    pub boxes: Vec<String>,
}

/// THE one owner of the duplicate-id repair on every way in (post-C batch 1, F1-F3; the lead:
/// "keep both"), on the blocks as read, after their ids are canonical
/// ([`crate::profile_xml::canonical_ids`]): `starts` holds `<input>` elements (their `<binding>`
/// children are the starts) or `<binding>` elements, `boxes` the `<action>` elements, both in
/// file order. In file order the first holder keeps an id and a later one gets a fresh id, made
/// from the id, where the holder is and the occurrence ([`repaired_id`]), so the same file gives
/// the same ids on every open (N3):
/// - a second start with a start's id;
/// - a box with a start's id: every `<connect to>` naming it, in the boxes and the starts,
///   follows it ([`remap_box_names`]; a `to` names only a box), a `<lane binding>` names the
///   start and stays;
/// - a second `<connect>` with the same id inside one box or one start.
///
/// Two boxes with one id are not mended here (not even when a start has it too): every way in
/// refuses them as before.
///
/// The same pass writes each box's Logical Device uids in the canonical (lower) case
/// ([`crate::pack_refs::lower_logical_uids`], C3), so an action finds its input on every way in.
/// That is not an id given anew: it isn't counted or named.
pub fn fresh_duplicate_ids(starts: &mut [Element], boxes: &mut [Element]) -> FreshIds {
    let mut done = FreshIds::default();
    let mut seen: HashMap<String, u32> = HashMap::new();
    for (at, holder) in starts.iter_mut().enumerate() {
        let bindings: Vec<&mut Element> = if is_start(holder) {
            vec![holder]
        } else {
            holder
                .children
                .iter_mut()
                .filter_map(|node| match node {
                    Node::Element(e) if is_start(e) => Some(e),
                    _ => None,
                })
                .collect()
        };
        for (n, binding) in bindings.into_iter().enumerate() {
            let id = binding.attribute("id").unwrap_or_default().to_owned();
            let place = format!("start {at} {n}");
            let mut moved = fresh_repeated_connection_ids(binding, &place);
            let times = seen.entry(id.clone()).or_default();
            *times += 1;
            if *times > 1 {
                binding.set_attribute("id", &repaired_id("start", &id, &place, *times));
                moved += 1;
            }
            if moved > 0 {
                done.count += moved;
                done.starts
                    .push(binding.attribute("id").unwrap_or_default().to_owned());
            }
        }
    }
    // A box id that two boxes have is left as it is, so the way in still refuses it.
    let mut box_ids: HashMap<String, usize> = HashMap::new();
    for id in boxes.iter().filter_map(|a| a.attribute("id")) {
        *box_ids.entry(id.to_owned()).or_default() += 1;
    }
    let mut renamed: HashMap<String, String> = HashMap::new();
    for (at, action) in boxes.iter_mut().enumerate() {
        let place = format!("box {at}");
        crate::pack_refs::lower_logical_uids(action);
        let mut moved = fresh_repeated_connection_ids(action, &place);
        let id = action.attribute("id").map(str::to_owned);
        if let Some(id) = id.filter(|id| seen.contains_key(id) && box_ids.get(id) == Some(&1)) {
            let fresh = repaired_id("box", &id, &place, 1);
            action.set_attribute("id", &fresh);
            renamed.insert(id, fresh);
            moved += 1;
        }
        if moved > 0 {
            done.count += moved;
            done.boxes
                .push(action.attribute("id").unwrap_or_default().to_owned());
        }
    }
    if !renamed.is_empty() {
        for element in boxes.iter_mut().chain(starts.iter_mut()) {
            remap_box_names(element, &renamed);
        }
    }
    done
}

/// The one owner's rule for a kept copy put back into a profile (History's Restore, Undo;
/// post-C batch 2 V3b, rv4-S3; the lead: "The restored copy's ids go through W1's ONE id owner
/// against the whole profile, so another input's id is never reused silently"). Run after
/// [`fresh_duplicate_ids`] has mended the copy inside itself. `starts` holds the copy's
/// `<input>` elements, `boxes` its `<action>` elements; `taken` holds the profile's ids that the
/// copy doesn't put back (other inputs' starts and connections, the boxes the copy doesn't
/// replace and their connections), in lower case. A start id or a connection id of the copy that
/// `taken` holds gets a fresh id ([`repaired_id`], so the same copy gives the same ids), and a
/// `<lane binding>` of the copy naming such a start follows it. Box ids stay: a kept box with a
/// box's id here is that box, restored for every input that holds it (04 S74).
pub fn fresh_ids_against(
    starts: &mut [Element],
    boxes: &mut [Element],
    taken: &HashSet<String>,
) -> FreshIds {
    let mut done = FreshIds::default();
    let mut given: HashSet<String> = HashSet::new();
    let mut fresh = |role: &str, id: &str, place: &str| -> String {
        let mut occurrence = 1;
        loop {
            let new = repaired_id(role, id, place, occurrence);
            let key = new.to_ascii_lowercase();
            if !taken.contains(&key) && given.insert(key) {
                return new;
            }
            occurrence += 1;
        }
    };
    let mut renamed: HashMap<String, String> = HashMap::new();
    for (at, holder) in starts.iter_mut().enumerate() {
        let bindings: Vec<&mut Element> = if is_start(holder) {
            vec![holder]
        } else {
            holder
                .children
                .iter_mut()
                .filter_map(|node| match node {
                    Node::Element(e) if is_start(e) => Some(e),
                    _ => None,
                })
                .collect()
        };
        for (n, binding) in bindings.into_iter().enumerate() {
            let place = format!("kept start {at} {n}");
            let mut moved = fresh_taken_connection_ids(binding, taken, &place, &mut fresh);
            let id = binding.attribute("id").unwrap_or_default().to_owned();
            if taken.contains(&id.to_ascii_lowercase()) {
                let new = fresh("start", &id, &place);
                binding.set_attribute("id", &new);
                renamed.insert(id, new);
                moved += 1;
            }
            if moved > 0 {
                done.count += moved;
                done.starts
                    .push(binding.attribute("id").unwrap_or_default().to_owned());
            }
        }
    }
    for (at, action) in boxes.iter_mut().enumerate() {
        let place = format!("kept box {at}");
        let moved = fresh_taken_connection_ids(action, taken, &place, &mut fresh);
        if moved > 0 {
            done.count += moved;
            done.boxes
                .push(action.attribute("id").unwrap_or_default().to_owned());
        }
        if !renamed.is_empty() {
            for_each_named_id(action, &mut |tag, name, value| {
                if tag == LANE && name == "binding" {
                    if let Some(new) = renamed.get(value.as_str()) {
                        value.clone_from(new);
                    }
                }
            });
        }
    }
    done
}

/// Gives each `<connect>` of this box or start whose id `taken` holds a fresh one (`fresh`).
/// Returns how many.
fn fresh_taken_connection_ids(
    holder: &mut Element,
    taken: &HashSet<String>,
    place: &str,
    fresh: &mut impl FnMut(&str, &str, &str) -> String,
) -> usize {
    let mut moved = 0;
    for node in &mut holder.children {
        let Node::Element(connect) = node else {
            continue;
        };
        if connect.tag != CONNECT {
            continue;
        }
        let id = connect.attribute("id").unwrap_or_default().to_owned();
        if taken.contains(&id.to_ascii_lowercase()) {
            connect.set_attribute("id", &fresh("connection", &id, place));
            moved += 1;
        }
    }
    moved
}

/// The one line that tells what [`fresh_duplicate_ids`] did, the lead's words: "1 box or
/// connection had the same id as another; it was given a new id and kept: Button 2
/// (Default)." / "N boxes or connections had the same id as others; they were given new ids and
/// kept: <names>.". `names` are the caller's (as the load names them: the controls whose
/// bindings hold them, a box no input reaches by its label). None when no id was given anew.
pub fn fresh_ids_line(count: usize, names: &[String]) -> Option<String> {
    let names = names.join(", ");
    match count {
        0 => None,
        1 => Some(format!(
            "1 box or connection had the same id as another; it was given a new id and kept: \
             {names}."
        )),
        n => Some(format!(
            "{n} boxes or connections had the same id as others; they were given new ids and \
             kept: {names}."
        )),
    }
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
