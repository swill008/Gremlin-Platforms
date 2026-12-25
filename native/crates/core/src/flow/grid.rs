// SPDX-License-Identifier: GPL-3.0-only

//! The Binding Flow Editor's grid and ruler guides on the chart's world plane (16 S59, S339,
//! S340; D-16-NO-BANDS), the core part of the Flow Editor's own copy of the Device Mapping
//! Editor's grid, snap and guides (copied by the user's choice, 2026-12-24: not shared).
//!
//! A ruler guide is a line dragged out of the editor's rulers: a vertical one at a world x, a
//! horizontal one at a world y, in chart units. The guides are saved with the profile's layout
//! as places are (answer 16 a): layout entries at the end of `<inputs>`, after the free control
//! boxes, `<place guide="x" x="120"/>` for a vertical line and `<place guide="y" y="300"/>` for
//! a horizontal one, in the order they were made. Being `<place>`s, History, `profile.diff` and
//! every other compare leave them out ([`super::strip_places`]), and a move of one is a Move
//! step of the one Undo list ([`crate::profile_model::ProfileModel::set_guides`]).
//!
//! Two roundings to the grid while Snap to Grid is on (16 S340), on purpose: [`snap_up`] for a
//! first place with no drop point (the next free row, an import's block: rounded UP, so it never
//! meets the row above; `flow_layout` calls it), and [`on_grid`] to the nearest line for a moved
//! or dropped item. Moves and drops snap in QML (`qml/flow_snap.js` `snapWorld`), so [`on_grid`]
//! has no caller in the program: it is the Rust reference of that QML rounding, pinned by this
//! module's tests so the two agree (a half goes up, as `Math.round`).

use super::Place;
use crate::profile_xml::Element;

const PLACE: &str = "place";
const GUIDE: &str = "guide";

/// Which way a guide runs, by the coordinate it holds: `X` a vertical line at a world x (dragged
/// out of the left ruler), `Y` a horizontal line at a world y (out of the top ruler).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Axis {
    X,
    Y,
}

impl Axis {
    /// Its word in the file and in the declared ids: "x" or "y".
    pub fn word(self) -> &'static str {
        match self {
            Axis::X => "x",
            Axis::Y => "y",
        }
    }

    pub fn of_word(word: &str) -> Option<Axis> {
        match word {
            "x" => Some(Axis::X),
            "y" => Some(Axis::Y),
            _ => None,
        }
    }
}

/// The profile's ruler guides, world chart units, each list in the order the guides were made.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, serde::Serialize)]
pub struct Guides {
    /// The vertical guides' x.
    pub xs: Vec<i32>,
    /// The horizontal guides' y.
    pub ys: Vec<i32>,
}

impl Guides {
    pub fn is_empty(&self) -> bool {
        self.xs.is_empty() && self.ys.is_empty()
    }

    /// The guides of one axis.
    pub fn of(&self, axis: Axis) -> &[i32] {
        match axis {
            Axis::X => &self.xs,
            Axis::Y => &self.ys,
        }
    }

    fn of_mut(&mut self, axis: Axis) -> &mut Vec<i32> {
        match axis {
            Axis::X => &mut self.xs,
            Axis::Y => &mut self.ys,
        }
    }

    /// These guides with one more at `at`, last of its axis.
    pub fn added(&self, axis: Axis, at: i32) -> Guides {
        let mut out = self.clone();
        out.of_mut(axis).push(at);
        out
    }

    /// These guides with guide `index` of `axis` at `at`; None when there is no such guide.
    pub fn moved(&self, axis: Axis, index: usize, at: i32) -> Option<Guides> {
        let mut out = self.clone();
        *out.of_mut(axis).get_mut(index)? = at;
        Some(out)
    }

    /// These guides without guide `index` of `axis`; None when there is no such guide.
    pub fn removed(&self, axis: Axis, index: usize) -> Option<Guides> {
        let mut out = self.clone();
        let list = out.of_mut(axis);
        if index >= list.len() {
            return None;
        }
        list.remove(index);
        Some(out)
    }
}

/// The guides of a section's layout entries (`<place guide x>` / `<place guide y>`); any other
/// element, an unknown axis or a coordinate that isn't a whole number is left out.
pub fn guides_of<'a>(nodes: impl Iterator<Item = &'a Element>) -> Guides {
    let mut out = Guides::default();
    for node in nodes.filter(|n| n.tag == PLACE) {
        let Some(axis) = node.attribute(GUIDE).and_then(Axis::of_word) else {
            continue;
        };
        let Some(at) = node
            .attribute(axis.word())
            .and_then(|v| v.trim().parse::<i32>().ok())
        else {
            continue;
        };
        out.of_mut(axis).push(at);
    }
    out
}

/// The layout entries that keep `guides`: the vertical ones, then the horizontal ones.
pub fn guide_elements(guides: &Guides) -> Vec<Element> {
    let one = |axis: Axis, at: i32| {
        let mut node = Element::new(PLACE);
        node.set_attribute(GUIDE, axis.word());
        node.set_attribute(axis.word(), &at.to_string());
        node
    };
    guides
        .xs
        .iter()
        .map(|&at| one(Axis::X, at))
        .chain(guides.ys.iter().map(|&at| one(Axis::Y, at)))
        .collect()
}

/// `place` rounded to the nearest point of a grid of `grid` chart units (16 S340, the Device
/// Mapping Editor's `snapWorld`; a half goes up, as JavaScript's `Math.round` does, so Rust and
/// `flow_snap.js` agree on a negative world point too); unchanged with no grid (Snap to Grid
/// off) or a size under 1.
pub fn on_grid(place: Place, grid: Option<i32>) -> Place {
    match grid {
        Some(g) if g >= 1 => {
            // Whole numbers: floor((v + g/2) / g) * g, which is Math.round(v / g) * g.
            let round = |v: i32| {
                let (v, g) = (i64::from(v), i64::from(g));
                let r = (2 * v + g).div_euclid(2 * g) * g;
                i32::try_from(r).unwrap_or(if r < 0 { i32::MIN } else { i32::MAX })
            };
            Place {
                x: round(place.x),
                y: round(place.y),
            }
        }
        _ => place,
    }
}

/// A first place on `grid` (Snap to Grid on, 16 S340): each coordinate rounded UP to the next
/// grid line (a point already on a line stays), so a new item never lands over the row above
/// it; unchanged with no grid or a size under 1. A drop goes to the nearest line instead
/// ([`on_grid`]). The one owner of grid rounding with [`on_grid`] (the lead: flow::grid).
pub fn snap_up(place: Place, grid: Option<i32>) -> Place {
    match grid {
        Some(g) if g >= 1 => {
            let up = |v: i32| {
                let (v, g) = (i64::from(v), i64::from(g));
                let r = -((-v).div_euclid(g)) * g;
                i32::try_from(r).unwrap_or(if r < 0 { i32::MIN } else { i32::MAX })
            };
            Place {
                x: up(place.x),
                y: up(place.y),
            }
        }
        _ => place,
    }
}

#[cfg(test)]
mod tests;
