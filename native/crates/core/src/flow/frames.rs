// SPDX-License-Identifier: GPL-3.0-only

//! Labelled frames on the Binding Flow Editor's chart (16 S341-S345, D-16-FRAMES): a rectangle
//! on the chart's world plane with a label, drawn behind the boxes. A frame belongs to no mode
//! and holds nothing: what it carries is worked out from places when it is dragged
//! ([`Frame::holds`]), so nothing is ever forced into one. It is layout, saved with the
//! profile's places in its own section, `<frames><frame id x y width height>label</frame>
//! </frames>`, written only when the profile has a frame; like a place it is no part of what is
//! compared ([`super::strip_places`] takes the section out, 16 S97, S98).
//!
//! The one owner of a frame's shape: its smallest size, its first label, what "fully inside"
//! means, and its XML.

use super::Place;
use crate::flow_layout::{BandKind, Size, BOX};
use crate::profile_xml::{Element, Node};

/// The profile's section of frames (a child of `<profile>`).
pub const SECTION: &str = "frames";
const FRAME: &str = "frame";
/// A new frame's label; a second one is "Frame 2", and so on.
pub const LABEL: &str = "Frame";
/// A frame is never smaller than one box: a click or a short drag draws one this size.
pub const MIN: Size = BOX;

/// One labelled frame: its id (a uuid), its label and its rectangle, a point on the chart's
/// world plane and a size, in chart units.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub id: String,
    pub label: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    /// Made by Layout › Bands by Mode or Bands by Device (63 a): a later layout or Reset Layout
    /// of the same scope replaces it; a frame the person drew is None.
    pub band: Option<BandKind>,
}

impl Frame {
    /// The rectangle from two corners given in any order (a drag up or left), at least [`MIN`].
    pub fn rect(x: i32, y: i32, width: i32, height: i32) -> (i32, i32, i32, i32) {
        let (left, w) = if width < 0 {
            (x.saturating_add(width), -width)
        } else {
            (x, width)
        };
        let (top, h) = if height < 0 {
            (y.saturating_add(height), -height)
        } else {
            (y, height)
        };
        (left, top, w.max(MIN.w), h.max(MIN.h))
    }

    /// The item drawn at `at` with `size` sits fully inside the frame (its edges may touch the
    /// frame's): what a drag of the frame carries.
    pub fn holds(&self, at: Place, size: Size) -> bool {
        at.x >= self.x
            && at.y >= self.y
            && at.x.saturating_add(size.w) <= self.x.saturating_add(self.width)
            && at.y.saturating_add(size.h) <= self.y.saturating_add(self.height)
    }

    /// Another frame sits fully inside this one (it is carried with it).
    pub fn holds_frame(&self, other: &Frame) -> bool {
        other.id != self.id
            && self.holds(
                Place {
                    x: other.x,
                    y: other.y,
                },
                Size {
                    w: other.width,
                    h: other.height,
                },
            )
    }
}

/// A new frame's label: "Frame", or "Frame 2", "Frame 3"… the first one no frame has.
pub fn next_label(frames: &[Frame]) -> String {
    let taken = |label: &str| frames.iter().any(|f| f.label == label);
    if !taken(LABEL) {
        return LABEL.to_owned();
    }
    (2..)
        .map(|n| format!("{LABEL} {n}"))
        .find(|label| !taken(label))
        .unwrap_or_else(|| LABEL.to_owned())
}

/// The `<frames>` section of `frames`; None when there is none (a profile with no frame is
/// written as it was).
pub(crate) fn frames_element(frames: &[Frame]) -> Option<Element> {
    if frames.is_empty() {
        return None;
    }
    let mut section = Element::new(SECTION);
    for frame in frames {
        let mut node = Element::with_text(FRAME, &frame.label);
        node.set_attribute("id", &frame.id);
        for (name, value) in [
            ("x", frame.x),
            ("y", frame.y),
            ("width", frame.width),
            ("height", frame.height),
        ] {
            node.set_attribute(name, &value.to_string());
        }
        if let Some(band) = frame.band {
            node.set_attribute("band", band.key());
        }
        section.children.push(Node::Element(node));
    }
    Some(section)
}

/// The frames of the profile's `<frames>` sections, in file order: a `<frame>` with no id or
/// whose rectangle isn't four whole numbers is left out, an id met twice is kept once (the
/// first), a rectangle smaller than [`MIN`] is read at [`MIN`], and a frame with no label gets
/// [`LABEL`].
pub(crate) fn frames_of<'a>(sections: impl Iterator<Item = &'a Element>) -> Vec<Frame> {
    let mut out: Vec<Frame> = Vec::new();
    for node in sections
        .flat_map(|section| section.elements())
        .filter(|e| e.tag == FRAME)
    {
        let number = |name: &str| node.attribute(name)?.trim().parse::<i32>().ok();
        let (Some(id), Some(x), Some(y), Some(width), Some(height)) = (
            node.attribute("id")
                .map(str::trim)
                .filter(|id| !id.is_empty()),
            number("x"),
            number("y"),
            number("width"),
            number("height"),
        ) else {
            continue;
        };
        if out.iter().any(|f| f.id == id) {
            continue;
        }
        let (x, y, width, height) = Frame::rect(x, y, width, height);
        let label = node.text().unwrap_or_default();
        out.push(Frame {
            id: id.to_owned(),
            label: if label.trim().is_empty() {
                LABEL.to_owned()
            } else {
                label
            },
            x,
            y,
            width,
            height,
            band: node.attribute("band").and_then(BandKind::of_key),
        });
    }
    out
}
