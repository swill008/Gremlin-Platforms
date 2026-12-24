// SPDX-License-Identifier: GPL-3.0-only

//! The central boxes the person made (16 S70; the user, 2026-12-24: "make a central box only
//! when I choose it"): a Mode or Claim gate is drawn once for the paths of a lane only after
//! Make a Central Box, and Split into Gates puts the paths' own gates back. Nothing combines on
//! its own.
//!
//! The choice is saved with the profile's layout, in `<flow-layout>` after `<devices>`
//! ([`Profile::flow_layout`]), one `<central-box>` per joined gate:
//!
//! ```xml
//! <flow-layout>
//!     <central-box id="..." mode="Default" gate="mode" x="200" y="-14"/>
//!     <central-box id="..." mode="Default" gate="claim" device="<guid>" x="400" y="-14"/>
//! </flow-layout>
//! ```
//!
//! It names the gate, not its paths, so a path added later that passes the same gate in that
//! lane is drawn into it. `x`, `y` is the box's top left as a world point: one plane for the
//! whole chart, its origin at the top left of the first band ([`world_origin`]); the drawing
//! turns it into a drawn place in one function ([`drawn_of_world`]) and back
//! ([`world_of_drawn`]). An entry this chart can't read (another gate, no device on a Claim
//! box) is kept as read and drawn as nothing; one whose `x`, `y` can't be read is placed by the
//! gates' own rules.

use super::{GateKind, Laid, LANE_HEAD, LEFT};
use crate::flow::Place;
use crate::profile_model::normalize_uuid;
use crate::profile_xml::{Element, Node, Profile, FLOW_LAYOUT};

/// The tag of one joined gate in `<flow-layout>`.
pub const CENTRAL_BOX: &str = "central-box";

/// One gate the person joined (Make a Central Box).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Joined {
    /// Made when it is joined; Split into Gates and a move name it.
    pub id: String,
    /// The lane's mode.
    pub mode: String,
    /// Mode or Claim (16 S70: the person joins only these).
    pub kind: GateKind,
    /// A Claim box's device as `normalize_uuid` writes it; None for Mode.
    pub device: Option<String>,
    /// Its top left as a world point; None: placed by the gates' rules.
    pub place: Option<Place>,
}

/// The joined gates of `profile`, in the file's order.
pub fn joined_of(profile: &Profile) -> Vec<Joined> {
    profile
        .flow_layout
        .iter()
        .flat_map(Element::elements)
        .filter(|e| e.tag == CENTRAL_BOX)
        .filter_map(read_one)
        .collect()
}

fn read_one(element: &Element) -> Option<Joined> {
    let kind = match element.attribute("gate")? {
        "mode" => GateKind::Mode,
        "claim" => GateKind::Claim,
        _ => return None,
    };
    let device = element
        .attribute("device")
        .filter(|d| !d.trim().is_empty())
        .map(normalize_uuid);
    if kind == GateKind::Claim && device.is_none() {
        return None;
    }
    let number = |name: &str| element.attribute(name)?.trim().parse::<i32>().ok();
    let place = match (number("x"), number("y")) {
        (Some(x), Some(y)) => Some(Place { x, y }),
        _ => None,
    };
    Some(Joined {
        id: element.attribute("id")?.to_owned(),
        mode: element.attribute("mode")?.to_owned(),
        kind,
        device: if kind == GateKind::Mode { None } else { device },
        place,
    })
}

/// The element of one joined gate.
fn element_of(joined: &Joined) -> Element {
    let mut element = Element::new(CENTRAL_BOX);
    element.set_attribute("id", &joined.id);
    element.set_attribute("mode", &joined.mode);
    element.set_attribute(
        "gate",
        match joined.kind {
            GateKind::Mode => "mode",
            GateKind::Claim => "claim",
            GateKind::Pause => "pause",
        },
    );
    if let Some(device) = &joined.device {
        element.set_attribute("device", device);
    }
    if let Some(place) = joined.place {
        element.set_attribute("x", &place.x.to_string());
        element.set_attribute("y", &place.y.to_string());
    }
    element
}

/// Adds `joined` at the end of `<flow-layout>` (made when there is none).
pub fn add_joined(profile: &mut Profile, joined: &Joined) {
    let layout = profile
        .flow_layout
        .get_or_insert_with(|| Element::new(FLOW_LAYOUT));
    layout.children.push(Node::Element(element_of(joined)));
}

/// Takes the joined gate `id` out; false when there is none. A `<flow-layout>` left empty goes.
pub fn remove_joined(profile: &mut Profile, id: &str) -> bool {
    let Some(layout) = profile.flow_layout.as_mut() else {
        return false;
    };
    let before = layout.children.len();
    layout
        .children
        .retain(|n| !matches!(n, Node::Element(e) if is_box(e, id)));
    let removed = layout.children.len() != before;
    if layout.elements().next().is_none() {
        profile.flow_layout = None;
    }
    removed
}

/// Gives the joined gate `id` its world place; false when there is none or it is already there.
pub fn set_joined_place(profile: &mut Profile, id: &str, place: Place) -> bool {
    let Some(layout) = profile.flow_layout.as_mut() else {
        return false;
    };
    let mut changed = false;
    for node in &mut layout.children {
        if let Node::Element(e) = node {
            if is_box(e, id) {
                let (x, y) = (place.x.to_string(), place.y.to_string());
                if e.attribute("x") != Some(x.as_str()) || e.attribute("y") != Some(y.as_str()) {
                    e.set_attribute("x", &x);
                    e.set_attribute("y", &y);
                    changed = true;
                }
            }
        }
    }
    changed
}

/// The joined gates' mode `old` is now `new` (Manage Modes' rename, 04 S40): true when one changed.
pub fn rename_joined_mode(profile: &mut Profile, old: &str, new: &str) -> bool {
    profile
        .flow_layout
        .as_mut()
        .is_some_and(|layout| rename_mode_in_layout(layout, old, new))
}

/// [`rename_joined_mode`] on a `<flow-layout>` element (a step of the Undo list keeps one).
pub fn rename_mode_in_layout(layout: &mut Element, old: &str, new: &str) -> bool {
    let mut changed = false;
    for node in &mut layout.children {
        if let Node::Element(e) = node {
            if e.tag == CENTRAL_BOX && e.attribute("mode") == Some(old) {
                e.set_attribute("mode", new);
                changed = true;
            }
        }
    }
    changed
}

fn is_box(element: &Element, id: &str) -> bool {
    element.tag == CENTRAL_BOX && element.attribute("id") == Some(id)
}

/// The world's origin as a drawn place: the top left of the whole canvas's first band, the
/// same in every view (one plane for the whole canvas, the lead's ruling): the first lane always
/// starts at the canvas's top, so its first band's top left is (`LEFT`, `LANE_HEAD`). Fixed, not
/// read from the drawn chart, which a filter or the first lane's inherited chip changes. `laid`
/// is kept so WORLD-CORE can swap this one turn at the merge.
pub fn world_origin(_laid: &Laid) -> Place {
    Place {
        x: LEFT,
        y: LANE_HEAD,
    }
}

/// The one turn from a world point to where this chart draws it.
pub fn drawn_of_world(laid: &Laid, world: Place) -> Place {
    let origin = world_origin(laid);
    Place {
        x: world.x.saturating_add(origin.x),
        y: world.y.saturating_add(origin.y),
    }
}

/// The world point of a drawn place of this chart ([`drawn_of_world`] the other way).
pub fn world_of_drawn(laid: &Laid, drawn: Place) -> Place {
    let origin = world_origin(laid);
    Place {
        x: drawn.x.saturating_sub(origin.x),
        y: drawn.y.saturating_sub(origin.y),
    }
}
