// SPDX-License-Identifier: GPL-3.0-only

//! Places for the boxes of the Binding Flow Editor's chart (16 S99-S104, S121): one lane per
//! mode, in Manage Modes' order (16 S69); in each lane every binding's start (the control's box)
//! at the left, its Mode and Claim gates beside it (16 S70, S71), then each box by its depth
//! from the control, left to right (16 S99). Same input, same output: nothing here reads a
//! clock, a random number or the order of a hash map.
//!
//! A saved place (16 S96) is measured from the top of its binding's band (the rows of one
//! binding in its lane), so a box keeps its place when a binding above it grows, when a lane
//! above it grows, and when a view that draws fewer bindings (one control, a row's hover
//! picture) puts its binding higher up. [`Laid::saved_place`] turns a drawn place into the
//! saved one; [`tidy`] answers saved places.
//!
//! Parts: `lanes` which lanes and bindings a view draws and what a lane inherits, `order`
//! which band each box is drawn in, how deep it sits and which connections lead back round a
//! loop (the chart's and History's loop mark, 16 S79), `arrange` the rows of a band, Align and
//! Distribute.

mod arrange;
pub mod central;
mod lanes;
mod order;

pub use central::{CentralGate, CentralRow, GateKind, GateRow};

use std::collections::{HashMap, HashSet};

use crate::flow::{self, BoxId, ConnectionId, FlowGraph, Lane, Place, StartRef};
use crate::profile_xml::{Mode, Profile};

pub use arrange::{align, distribute};

/// A size in chart units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub w: i32,
    pub h: i32,
}

/// The Device Mapping Editor's Align choices (`deviceMap.align.*`, 16 S101): to the left, right,
/// top or bottom edge of the selection, or to its middle across (`Center`) or down (`Middle`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Right,
    Top,
    Bottom,
    Center,
    Middle,
}

/// The Device Mapping Editor's Distribute choices (16 S101): equal gaps across or down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Distribute {
    Horizontal,
    Vertical,
}

/// What a layout is made from.
pub struct LayoutInput<'a> {
    pub graph: &'a FlowGraph,
    /// The modes in Manage Modes' order (the profile's saved order: each parent before its
    /// children, `ProfileModel::mode_list`).
    pub modes: &'a [Mode],
    pub shown: Shown,
    /// The saved places of boxes and starts (16 S96), as [`places_of`] reads them.
    pub placed: &'a HashMap<BoxId, Place>,
    /// The `<lane>` of every box that has one (04 S14), as [`lanes_of`] reads them: the lane a
    /// lane box (one with a `<lane>`, reached by a connection or not) is drawn in (16 S69) and
    /// the binding it belongs to.
    pub lanes: &'a HashMap<BoxId, Lane>,
    /// The height a box is drawn at when it is taller than [`BOX`] (16 S324: a box shows up to
    /// three value lines; the control box its own value lines), by box or start id. A box it
    /// doesn't name is `BOX.h`. A band's row step is its tallest box plus the gap between rows
    /// (`ROW - BOX.h`), so a taller box moves the rows below it down; every box keeps the top of
    /// its row, so its way in stays at `BOX.h / 2` from its top.
    pub heights: &'a HashMap<BoxId, i32>,
}

/// What the chart shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shown {
    /// Every binding and box, in every mode's lane.
    Everything,
    /// One control's bindings, in every mode's lane (16 S63). `control` is the control as the
    /// `BindingId` writes it, "<input type> <input id>" from the file ("button 3", "axis 1",
    /// "key 285"); "" shows every control of the device ("Showing: T.16000M (4 controls)").
    Control { device: String, control: String },
    /// One binding, in its own mode's lane only: a row's hover picture (16 S121).
    Binding { start: BoxId },
}

/// A laid-out chart.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Laid {
    /// The lanes, top to bottom.
    pub lanes: Vec<LaneBox>,
    /// The drawn place (top left) of every shown box and start.
    pub places: HashMap<BoxId, Place>,
    /// Each shown start's Mode gate and Claim gate (16 S70, S71), in the two columns after it.
    /// They follow the start when it is moved; a path with no Claim gate (16 S71) leaves the
    /// second place empty.
    pub gates: HashMap<BoxId /* start */, (Place, Place)>,
    /// Where every shown box and start is drawn: its lane, its binding and its band.
    pub members: HashMap<BoxId, Member>,
    /// The connections drawn going back round a loop (16 S79: dashed with a loop mark): each
    /// connection this view's walk meets that leads into a box on the way it came, when that
    /// stretch of the way has a Wait box in it. So the mark is on the connection the view draws
    /// right to left, whichever box the shown bindings enter a loop at; a loop without a Wait
    /// box has none (Health and the Run name it).
    pub loop_backs: HashSet<ConnectionId>,
    /// The gates drawn once, lane by lane: Mode, then Claim and Pause by device.
    pub central: Vec<CentralGate>,
    /// The Pause gate of a device's one path while paused.
    pub pause_gates: HashMap<BoxId /* start */, Place>,
    /// A box's drawn x less its laid-out x (COLUMN while paused, else absent).
    pub shift_x: HashMap<BoxId, i32>,
}

/// One mode's lane.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaneBox {
    pub mode: String,
    pub top: i32,
    pub height: i32,
    /// The shown bindings that live in the lane (16 S104: "12 of 74 bindings shown").
    pub bindings_total: u32,
    /// The bindings of its parent modes the lane runs, for the controls it has no bindings of
    /// its own for (16 S73, S74), in the profile's order; empty in a row's hover picture.
    pub inherited: Vec<StartRef>,
    /// The top of the row of the dashed chip that names them (16 S74); None when there are none.
    pub inherited_top: Option<i32>,
    /// The top of the rows below the bindings, which hold the boxes no shown binding reaches
    /// and that belong to none (04 S14): a box put there is measured from this.
    pub rest_top: i32,
}

/// Where a shown box or start is drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    /// Its lane: an index into [`Laid::lanes`].
    pub lane: usize,
    /// The start whose band it is drawn in (a start is in its own); None: the lane's rows of
    /// boxes that belong to no shown binding.
    pub binding: Option<BoxId>,
    /// The top of that band: a saved place's `y` is the drawn `y` less this.
    pub band_top: i32,
}

impl Laid {
    /// The saved place (16 S96) of a shown box or start drawn at `drawn`. None for an id this
    /// chart doesn't draw.
    pub fn saved_place(&self, id: &str, drawn: Place) -> Option<Place> {
        let member = self.members.get(id)?;
        Some(Place {
            x: drawn.x - self.shift_x.get(id).copied().unwrap_or(0),
            y: drawn.y.saturating_sub(member.band_top),
        })
    }
}

/// Every box, start and gate is drawn this size or, when [`LayoutInput::heights`] names it,
/// that height (a long name is elided, and a chip drawn below [`CHIP_BELOW_ZOOM`] sits inside
/// the same footprint), so the layout needs no text sizes.
pub const BOX: Size = Size { w: 160, h: 56 };
/// Below this zoom a box is drawn as a chip with its title only (16 S102).
pub const CHIP_BELOW_ZOOM: f64 = 0.6;
/// The canvas zooms from 10% to 400% (16 S102).
pub const ZOOM_MIN: f64 = 0.1;
pub const ZOOM_MAX: f64 = 4.0;
/// From one column's left edge to the next: a box and the room for its connections.
pub const COLUMN: i32 = 200;
/// The gap between two rows: the band the canvas draws under a row's boxes, their live words,
/// a found frame's edges and a Wait box's loop line with its caption (16 S79, S105, S109), sized
/// by `qml/flow_cull.js` (`UNDER_ROW`; `test/unit/test_flow_under_row.py` holds the two together).
pub const UNDER_ROW: i32 = 52;
/// From one row's top to the next in a band of boxes of [`BOX`]'s size (a taller box makes its
/// band's rows taller by the difference, [`LayoutInput::heights`]).
pub const ROW: i32 = BOX.h + UNDER_ROW;
/// The left edge of the first column (the controls).
pub const LEFT: i32 = 24;
/// The columns of a start's two gates, between the start and its first box.
pub const GATES: i32 = 2;
/// A lane's title, above its first row.
pub const LANE_HEAD: i32 = 40;
/// Below a lane's last row.
pub const LANE_FOOT: i32 = 16;
/// Between two lanes.
pub const LANE_GAP: i32 = 24;

/// The chart of `input` (16 S99): every box with a saved place keeps it; every other box goes in
/// its binding's band, by its depth from the control, a box's first way out on the row it came
/// from and every other on a new row below.
pub fn lay_out(input: &LayoutInput) -> Laid {
    lay_out_in_order(input).0
}

/// Arrange › Tidy Everything (`which` None) and Tidy Selection (16 S100): the saved places that
/// lay out the shown boxes (or only the ones named) as if they had none, the others kept as
/// they are. Starts are boxes here: a start's gates follow it.
pub fn tidy(input: &LayoutInput, which: Option<&[&str]>) -> Vec<(BoxId, Place)> {
    let kept: HashMap<BoxId, Place> = match which {
        None => HashMap::new(),
        Some(ids) => input
            .placed
            .iter()
            .filter(|(id, _)| !ids.contains(&id.as_str()))
            .map(|(id, place)| (id.clone(), *place))
            .collect(),
    };
    let fresh = LayoutInput {
        graph: input.graph,
        modes: input.modes,
        shown: input.shown.clone(),
        placed: &kept,
        lanes: input.lanes,
        heights: input.heights,
    };
    let (laid, order) = lay_out_in_order(&fresh);
    order
        .into_iter()
        .filter(|id| which.is_none_or(|ids| ids.contains(&id.as_str())))
        .filter_map(|id| {
            let drawn = *laid.places.get(&id)?;
            let saved = laid.saved_place(&id, drawn)?;
            Some((id, saved))
        })
        .collect()
}

/// Every saved place of a profile (16 S96): its starts' and its boxes'.
pub fn places_of(profile: &Profile) -> HashMap<BoxId, Place> {
    let starts = profile
        .inputs
        .iter()
        .flat_map(|input| &input.bindings)
        .filter_map(|binding| Some((binding.id.clone(), binding.place?)));
    let boxes = profile
        .library
        .iter()
        .filter_map(|action| Some((action.attribute("id")?.to_owned(), flow::place_of(action)?)));
    starts.chain(boxes).collect()
}

/// The `<lane>` of every box of a profile that has one (04 S14).
pub fn lanes_of(profile: &Profile) -> HashMap<BoxId, Lane> {
    profile
        .library
        .iter()
        .filter_map(|action| Some((action.attribute("id")?.to_owned(), flow::lane_of(action)?)))
        .collect()
}

/// The loop marks (16 S79, [`Laid::loop_backs`]) of a graph drawn with no modes: History's one
/// input, whose starts are walked in their order as one lane, then the lane boxes, then the
/// rest, as the view of everything walks them.
pub fn loop_backs_of(graph: &FlowGraph) -> HashSet<ConnectionId> {
    let lanes: HashMap<BoxId, Lane> = graph
        .boxes()
        .iter()
        .filter_map(|id| Some((id.clone(), graph.lane(id)?.clone())))
        .collect();
    let placed = HashMap::new();
    let heights = HashMap::new();
    let input = LayoutInput {
        graph,
        modes: &[],
        shown: Shown::Everything,
        placed: &placed,
        lanes: &lanes,
        heights: &heights,
    };
    let lane = lanes::ShownLane {
        mode: String::new(),
        starts: graph.starts().to_vec(),
        inherited: Vec::new(),
    };
    order::plan(&input, &[lane]).loop_backs
}

/// The chart, and every shown box and start in the order it was placed.
fn lay_out_in_order(input: &LayoutInput) -> (Laid, Vec<BoxId>) {
    let lanes = lanes::shown_lanes(input);
    let plan = order::plan(input, &lanes);
    let (mut laid, order) = arrange::place(input, &lanes, &plan);
    laid.loop_backs = plan.loop_backs;
    (laid, order)
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_central;
#[cfg(test)]
mod tests_loop_backs;
