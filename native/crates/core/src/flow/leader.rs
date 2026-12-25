// SPDX-License-Identifier: GPL-3.0-only

//! Leaders (to-do 272, 16 S1, S2, S3, S68): the drawn line of the Binding Flow Editor. A leader
//! with both ends on points is a connection (`<connect>`, the Run follows it) and keeps its look
//! in a `<look>` child; a leader with a free end is loose: layout only, saved in the profile's
//! `<leaders>` section, never seen by the graph, the Run, the fit checks or `bindings.*` (L6).
//! One id per leader, from the connection ids' generator.
//!
//! The one owner of a leader's look and its XML: `<look shape weight color outline head-start
//! head-end><spine x y shape/>…</look>` with only what differs from the default, and
//! `<leaders><leader id from point to out-x out-y in-x in-y><look/></leader></leaders>`. Both are
//! layout: [`super::strip_places`] takes them out before anything compares (16 S97).

use super::{BoxId, ConnectionId, Place};
use crate::profile_xml::{Element, Node};

/// The profile's section of loose leaders (a child of `<profile>`, after `<frames>`).
pub const SECTION: &str = "leaders";
/// A leader's look, inside its `<connect>` or `<leader>`.
pub const LOOK: &str = "look";
const LEADER: &str = "leader";
const SPINE: &str = "spine";

/// A leader's look, every segment drawn the same way until a spine says otherwise (L4).
pub const DEFAULT_WEIGHT: u8 = 15;
/// The weights a leader may have, in tenths (the Mapping Editor's Weight list).
pub const WEIGHTS: [u8; 7] = [8, 11, 15, 20, 25, 30, 40];

/// The shape of one segment of a leader (L4: right-angle is the default).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Shape {
    #[default]
    RightAngle,
    Straight,
    Curved,
}

/// A leader's line: solid, dashed or dotted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Outline {
    #[default]
    Solid,
    Dashed,
    Dotted,
}

/// An arrowhead at one end of a leader.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Head {
    #[default]
    None,
    Solid,
    Hollow,
}

macro_rules! named {
    ($kind:ty { $($value:ident = $name:literal),+ }) => {
        impl $kind {
            /// The name the file and chart_json use.
            pub fn name(self) -> &'static str {
                match self { $(Self::$value => $name),+ }
            }
            /// The value of a name; None for any other text.
            pub fn named(name: &str) -> Option<Self> {
                match name.trim() { $($name => Some(Self::$value),)+ _ => None }
            }
        }
    };
}
named!(Shape { RightAngle = "right-angle", Straight = "straight", Curved = "curved" });
named!(Outline { Solid = "solid", Dashed = "dashed", Dotted = "dotted" });
named!(Head { None = "none", Solid = "solid", Hollow = "hollow" });

/// A bend point of a leader, a point on the chart's world plane; `shape` is the segment that
/// leaves it toward the input end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize)]
pub struct Spine {
    pub x: i32,
    pub y: i32,
    pub shape: Shape,
}

/// How a leader is drawn. Segment 0 leaves the output end (`first`), segment k leaves spine
/// k-1: a leader has `spines.len() + 1` segments.
#[derive(Clone, Debug, PartialEq, Eq, Hash, serde::Serialize)]
pub struct LeaderLook {
    pub first: Shape,
    pub spines: Vec<Spine>,
    /// Tenths, one of [`WEIGHTS`].
    pub weight: u8,
    /// "" is the theme's line colour; else "#rrggbb".
    pub color: String,
    pub outline: Outline,
    /// At the output end.
    pub head_start: Head,
    /// At the input end.
    pub head_end: Head,
}

impl Default for LeaderLook {
    fn default() -> Self {
        Self {
            first: Shape::RightAngle,
            spines: Vec::new(),
            weight: DEFAULT_WEIGHT,
            color: String::new(),
            outline: Outline::Solid,
            head_start: Head::None,
            head_end: Head::None,
        }
    }
}

impl LeaderLook {
    /// How many segments the leader has.
    pub fn segments(&self) -> usize {
        self.spines.len() + 1
    }

    /// The shape of segment `segment`; None past the last.
    pub fn shape_of(&self, segment: usize) -> Option<Shape> {
        match segment {
            0 => Some(self.first),
            k => self.spines.get(k - 1).map(|s| s.shape),
        }
    }

    /// Sets segment `segment`'s shape (None: every segment). False when there is no such segment.
    pub fn set_shape(&mut self, segment: Option<usize>, shape: Shape) -> bool {
        match segment {
            None => {
                self.first = shape;
                self.spines.iter_mut().for_each(|s| s.shape = shape);
            }
            Some(0) => self.first = shape,
            Some(k) => match self.spines.get_mut(k - 1) {
                Some(spine) => spine.shape = shape,
                None => return false,
            },
        }
        true
    }

    /// Splits segment `segment` with a spine at `at`; both halves get `shape`. The new spine's
    /// index, or None when there is no such segment.
    pub fn add_spine(&mut self, segment: usize, at: Place, shape: Shape) -> Option<usize> {
        if segment >= self.segments() {
            return None;
        }
        self.set_shape(Some(segment), shape);
        self.spines.insert(
            segment,
            Spine {
                x: at.x,
                y: at.y,
                shape,
            },
        );
        Some(segment)
    }

    /// Moves every spine by `dx`, `dy` (the boxes it joins moved with it).
    pub fn shift(&mut self, dx: i32, dy: i32) {
        for spine in &mut self.spines {
            spine.x = spine.x.saturating_add(dx);
            spine.y = spine.y.saturating_add(dy);
        }
    }
}

/// One end of a leader.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum End {
    Output,
    Input,
}

/// A leader's output end: on a point of a box or start (`point` is [`super::OUT`] on a start),
/// or free on the chart.
#[derive(Clone, Debug, PartialEq, Eq, Hash, serde::Serialize)]
pub enum OutEnd {
    Point { from: BoxId, point: String },
    Free(Place),
}

/// A leader's input end: on a box, or free on the chart.
#[derive(Clone, Debug, PartialEq, Eq, Hash, serde::Serialize)]
pub enum InEnd {
    Box(BoxId),
    Free(Place),
}

/// A leader with at least one free end: layout only (L6).
#[derive(Clone, Debug, PartialEq, Eq, Hash, serde::Serialize)]
pub struct LooseLeader {
    pub id: ConnectionId,
    pub out: OutEnd,
    pub into: InEnd,
    pub look: LeaderLook,
}

impl LooseLeader {
    /// The box or start an end of it is on, if either is `id`.
    pub fn touches(&self, id: &str) -> bool {
        matches!(&self.out, OutEnd::Point { from, .. } if from == id)
            || matches!(&self.into, InEnd::Box(to) if to == id)
    }

    /// Moves its free ends and spines by `dx`, `dy`.
    pub fn shift(&mut self, dx: i32, dy: i32) {
        let by = |p: &mut Place| {
            p.x = p.x.saturating_add(dx);
            p.y = p.y.saturating_add(dy);
        };
        if let OutEnd::Free(p) = &mut self.out {
            by(p);
        }
        if let InEnd::Free(p) = &mut self.into {
            by(p);
        }
        self.look.shift(dx, dy);
    }
}

/// A change to the look of one or more leaders; None leaves that part as it is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LookChange {
    pub weight: Option<u8>,
    pub color: Option<String>,
    pub outline: Option<Outline>,
    pub head_start: Option<Head>,
    pub head_end: Option<Head>,
    pub swap_heads: bool,
    /// (Some(segment) or None for every segment, the shape).
    pub shape: Option<(Option<usize>, Shape)>,
}

impl LookChange {
    /// The change applied to `look`; Err with the refusal's words when a value isn't one a
    /// leader can have. A weight is taken to the nearest of [`WEIGHTS`].
    pub fn apply(&self, look: &mut LeaderLook) -> Result<(), String> {
        if let Some((Some(segment), _)) = self.shape {
            if segment >= look.segments() {
                return Err(format!("That leader has no segment {segment}."));
            }
        }
        if let Some(color) = &self.color {
            if !color.is_empty() && !is_color(color) {
                return Err(format!("{color} is not a colour (#rrggbb)."));
            }
        }
        if let Some(weight) = self.weight {
            look.weight = nearest_weight(weight);
        }
        if let Some(color) = &self.color {
            look.color = color.to_ascii_lowercase();
        }
        if let Some(outline) = self.outline {
            look.outline = outline;
        }
        if let Some(head) = self.head_start {
            look.head_start = head;
        }
        if let Some(head) = self.head_end {
            look.head_end = head;
        }
        if self.swap_heads {
            std::mem::swap(&mut look.head_start, &mut look.head_end);
        }
        if let Some((segment, shape)) = self.shape {
            look.set_shape(segment, shape);
        }
        Ok(())
    }
}

/// The nearest of [`WEIGHTS`] (the lighter on a tie).
pub fn nearest_weight(weight: u8) -> u8 {
    WEIGHTS
        .iter()
        .copied()
        .min_by_key(|w| (i16::from(*w) - i16::from(weight)).abs())
        .unwrap_or(DEFAULT_WEIGHT)
}

fn is_color(text: &str) -> bool {
    text.len() == 7 && text.starts_with('#') && text[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// The `<look>` of a look; None for the default look (nothing written).
pub fn look_element(look: &LeaderLook) -> Option<Element> {
    if *look == LeaderLook::default() {
        return None;
    }
    let base = LeaderLook::default();
    let mut node = Element::new(LOOK);
    if look.first != base.first {
        node.set_attribute("shape", look.first.name());
    }
    if look.weight != base.weight {
        node.set_attribute("weight", &look.weight.to_string());
    }
    if !look.color.is_empty() {
        node.set_attribute("color", &look.color);
    }
    if look.outline != base.outline {
        node.set_attribute("outline", look.outline.name());
    }
    if look.head_start != base.head_start {
        node.set_attribute("head-start", look.head_start.name());
    }
    if look.head_end != base.head_end {
        node.set_attribute("head-end", look.head_end.name());
    }
    for spine in &look.spines {
        let mut child = Element::new(SPINE);
        child.set_attribute("x", &spine.x.to_string());
        child.set_attribute("y", &spine.y.to_string());
        child.set_attribute("shape", spine.shape.name());
        node.children.push(Node::Element(child));
    }
    Some(node)
}

/// The look of a `<connect>` or `<leader>`: its `<look>` child, the default for any part it
/// lacks or can't read; a spine that isn't two whole numbers is left out.
pub fn look_of(holder: &Element) -> LeaderLook {
    let mut look = LeaderLook::default();
    let Some(node) = holder.child(LOOK) else {
        return look;
    };
    let text = |name: &str| node.attribute(name);
    if let Some(shape) = text("shape").and_then(Shape::named) {
        look.first = shape;
    }
    if let Some(weight) = text("weight").and_then(|w| w.trim().parse::<u8>().ok()) {
        look.weight = nearest_weight(weight);
    }
    if let Some(color) = text("color").map(str::trim).filter(|c| is_color(c)) {
        look.color = color.to_ascii_lowercase();
    }
    if let Some(outline) = text("outline").and_then(Outline::named) {
        look.outline = outline;
    }
    if let Some(head) = text("head-start").and_then(Head::named) {
        look.head_start = head;
    }
    if let Some(head) = text("head-end").and_then(Head::named) {
        look.head_end = head;
    }
    look.spines = node
        .elements()
        .filter(|e| e.tag == SPINE)
        .filter_map(|spine| {
            let number = |name: &str| spine.attribute(name)?.trim().parse::<i32>().ok();
            Some(Spine {
                x: number("x")?,
                y: number("y")?,
                shape: spine
                    .attribute("shape")
                    .and_then(Shape::named)
                    .unwrap_or_default(),
            })
        })
        .collect();
    look
}

/// Puts `look` on `holder` (a `<connect>` or `<leader>`): its `<look>` child is replaced, or
/// removed for the default look.
pub fn put_look(holder: &mut Element, look: &LeaderLook) {
    holder
        .children
        .retain(|node| !matches!(node, Node::Element(e) if e.tag == LOOK));
    if let Some(node) = look_element(look) {
        holder.children.push(Node::Element(node));
    }
}

/// Moves every spine of every `<look>` under `element`, at any depth, by `dx`, `dy` (boxes
/// that arrive, are pasted or inserted move with their leaders' spines).
pub fn shift_spines(element: &mut Element, dx: i32, dy: i32) {
    if dx == 0 && dy == 0 {
        return;
    }
    let look = element.tag == LOOK;
    for node in &mut element.children {
        let Node::Element(child) = node else {
            continue;
        };
        if look && child.tag == SPINE {
            for (name, by) in [("x", dx), ("y", dy)] {
                if let Some(value) = child
                    .attribute(name)
                    .and_then(|v| v.trim().parse::<i32>().ok())
                {
                    child.set_attribute(name, &value.saturating_add(by).to_string());
                }
            }
        } else {
            shift_spines(child, dx, dy);
        }
    }
}

/// The `<leaders>` section of `leaders`; None when there is none (nothing written).
pub(crate) fn leaders_element(leaders: &[LooseLeader]) -> Option<Element> {
    if leaders.is_empty() {
        return None;
    }
    let mut section = Element::new(SECTION);
    for leader in leaders {
        let mut node = Element::new(LEADER);
        node.set_attribute("id", &leader.id);
        match &leader.out {
            OutEnd::Point { from, point } => {
                node.set_attribute("from", from);
                node.set_attribute("point", point);
            }
            OutEnd::Free(p) => {
                node.set_attribute("out-x", &p.x.to_string());
                node.set_attribute("out-y", &p.y.to_string());
            }
        }
        match &leader.into {
            InEnd::Box(to) => node.set_attribute("to", to),
            InEnd::Free(p) => {
                node.set_attribute("in-x", &p.x.to_string());
                node.set_attribute("in-y", &p.y.to_string());
            }
        }
        put_look(&mut node, &leader.look);
        section.children.push(Node::Element(node));
    }
    Some(section)
}

/// The loose leaders of the profile's `<leaders>` sections, in file order. A `<leader>` with no
/// id, an id met before, an end that is neither on a point nor two whole numbers, or both ends
/// on points (that is a `<connect>`, never a loose leader) is left out.
pub(crate) fn leaders_of<'a>(sections: impl Iterator<Item = &'a Element>) -> Vec<LooseLeader> {
    let mut out: Vec<LooseLeader> = Vec::new();
    for node in sections
        .flat_map(|section| section.elements())
        .filter(|e| e.tag == LEADER)
    {
        let Some(id) = node
            .attribute("id")
            .map(str::trim)
            .filter(|id| !id.is_empty())
        else {
            continue;
        };
        if out.iter().any(|l| l.id == id) {
            continue;
        }
        let text = |name: &str| {
            node.attribute(name)
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .map(str::to_owned)
        };
        let place = |x: &str, y: &str| {
            let number = |name: &str| node.attribute(name)?.trim().parse::<i32>().ok();
            Some(Place {
                x: number(x)?,
                y: number(y)?,
            })
        };
        let out_end = match (text("from"), place("out-x", "out-y")) {
            (Some(from), _) => OutEnd::Point {
                from,
                point: text("point").unwrap_or_else(|| super::OUT.to_owned()),
            },
            (None, Some(p)) => OutEnd::Free(p),
            (None, None) => continue,
        };
        let in_end = match (text("to"), place("in-x", "in-y")) {
            (Some(to), _) => InEnd::Box(to),
            (None, Some(p)) => InEnd::Free(p),
            (None, None) => continue,
        };
        if matches!(out_end, OutEnd::Point { .. }) && matches!(in_end, InEnd::Box(_)) {
            continue;
        }
        out.push(LooseLeader {
            id: id.to_owned(),
            out: out_end,
            into: in_end,
            look: look_of(node),
        });
    }
    out
}

#[cfg(test)]
mod tests;
