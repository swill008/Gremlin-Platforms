// SPDX-License-Identifier: GPL-3.0-only

//! Places for the boxes of the Binding Flow Editor's chart (16 S69, S96, S99-S103, S121): the
//! canvas is one world plane, as in the Device Mapping Editor (D-16-WORLD-CANVAS), its origin the
//! top left of the first mode's band. Each mode has a titled starting band, in Manage Modes'
//! order (16 S69); in each band every binding's start (the control's box) at the left, its Mode
//! and Claim gates beside it (16 S70, S71), then each box by its depth from the control, left to
//! right (16 S99). Same input, same output: nothing here reads a clock, a random number or the
//! order of a hash map.
//!
//! A saved place (16 S96) is a point on the world plane: an item with one is drawn there,
//! wherever that is, in its own band, another band or outside every band, and nothing else
//! moves it. The bands are where the items are laid out when none has a place (Tidy's layout):
//! a band is its title row, its inherited chip's row and those rows, so a move never changes a
//! band. An item with no place is laid out once in its band (16 S99), never over an item that
//! has one. The view of one control and a row's hover picture are the view of everything with
//! the rest left out: the same bands ([`Bands`]), the same places, one world. A gate's saved
//! place is measured from its start's drawn place, so the
//! gates follow their control box (D-16-MOVE-ANY); [`Laid::saved_place`] turns a drawn place
//! into the saved one (the same point for every other item); [`tidy`] answers saved places.
//!
//! Items that come from another profile ([`arrival_shifts`]) keep their shape and move as one
//! block onto the first free row of their mode's band.
//!
//! Parts: `lanes` which lanes and bindings a view draws and what a lane inherits, `order`
//! which band each box is drawn in, how deep it sits and which connections lead back round a
//! loop (the chart's and History's loop mark, 16 S79), `arrange` the rows of a band, Align and
//! Distribute.

mod arrange;
mod arrival;
pub mod central;
pub mod joined;
mod lanes;
mod order;

pub use central::{CentralGate, CentralRow, GateKind, GateRow};
pub use joined::Joined;

use std::collections::{HashMap, HashSet};

use crate::flow::{self, BoxId, ConnectionId, FlowGraph, Gate, Item, Lane, Place, StartRef};
use crate::profile_xml::{Mode, Profile};

pub use arrange::{align, distribute};
pub use arrival::{arrival_shifts, Arriving};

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
    /// The saved places of boxes, starts, gates and inherited chips (16 S96), by item id
    /// ([`flow::items`]), as [`places_of`] reads them.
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
    /// One binding, in its own mode's lane only, where the view of everything has that lane: a
    /// row's hover picture (16 S121).
    Binding { start: BoxId },
}

/// A laid-out chart.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Laid {
    /// The lanes, top to bottom.
    pub lanes: Vec<LaneBox>,
    /// The drawn place (top left) of every shown box and start: a point on the world plane.
    pub places: HashMap<BoxId, Place>,
    /// Each shown start's Mode gate and Claim gate (16 S70, S71): their drawn places, each its
    /// saved place from the start's, else in the two columns after it. They follow the start
    /// when it is moved; a path with no Claim gate (16 S71) leaves the second place undrawn.
    pub gates: HashMap<BoxId /* start */, (Place, Place)>,
    /// The band every shown box and start lives in: its lane and its binding.
    pub members: HashMap<BoxId, Member>,
    /// The drawn place of every shown free control box (16 S63, D-16-FREE-CONTROL), by its id:
    /// its saved place.
    pub free: HashMap<String, Place>,
    /// The connections drawn going back round a loop (16 S79: dashed with a loop mark): each
    /// connection this view's walk meets that leads into a box on the way it came, when that
    /// stretch of the way has a Wait box in it. So the mark is on the connection the view draws
    /// right to left, whichever box the shown bindings enter a loop at; a loop without a Wait
    /// box has none (Health and the Run name it).
    pub loop_backs: HashSet<ConnectionId>,
    /// The gates drawn once (the ones the person joined, `joined`), lane by lane: Mode, then
    /// Claim, then Pause.
    pub central: Vec<CentralGate>,
    /// The Pause gate of each path not in a Claim gate drawn once, while paused.
    pub pause_gates: HashMap<BoxId /* start */, Place>,
    /// A box's drawn x less its laid-out x (COLUMN while paused, else absent).
    pub shift_x: HashMap<BoxId, i32>,
}

/// One mode's band (16 S69): its title row, the row of its inherited chip, and the rows its
/// items are laid out in when none has a place, all of its bindings (16 S104 removed). Its
/// extent on the world plane is from `top` down `height`; an item with a place may be drawn
/// anywhere, inside it or not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaneBox {
    pub mode: String,
    pub top: i32,
    pub height: i32,
    /// The bindings of its parent modes the lane runs, for the controls it has no bindings of
    /// its own for (16 S73, S74), in the profile's order; empty in a row's hover picture.
    pub inherited: Vec<StartRef>,
    /// The top of the row of the dashed chip that names them (16 S74); None when there are none.
    pub inherited_top: Option<i32>,
    /// Where that chip is drawn: its saved place, else at [`LEFT`] on its row (D-16-MOVE-ANY);
    /// None when there are none.
    pub inherited_place: Option<Place>,
    /// The top of the rows below the bindings, which hold the boxes no shown binding reaches
    /// and that belong to none (04 S14).
    pub rest_top: i32,
}

/// The band a shown box or start lives in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    /// Its lane: an index into [`Laid::lanes`].
    pub lane: usize,
    /// The start whose band it is in (a start is in its own); None: the lane's rows of boxes
    /// that belong to no shown binding.
    pub binding: Option<BoxId>,
    /// The top of that band's rows on the world plane (where its items are laid out when none
    /// has a place): a point dropped below it, above the next band's, is in that band (04 S14).
    pub band_top: i32,
}

impl Laid {
    /// The saved place (16 S96) of a shown item drawn at `drawn`: a gate's from its start's drawn
    /// place, every other item's the drawn point itself (the world plane, D-16-WORLD-CANVAS).
    /// None for an id this chart doesn't draw.
    pub fn saved_place(&self, id: &str, drawn: Place) -> Option<Place> {
        self.saved_place_beside(id, drawn, &HashMap::new())
    }

    /// [`saved_place`](Self::saved_place) of items moved together: `moved` holds the new drawn
    /// places of the others, so a gate whose start moves with it keeps its place from the start.
    pub fn saved_place_beside(
        &self,
        id: &str,
        drawn: Place,
        moved: &HashMap<String, Place>,
    ) -> Option<Place> {
        match flow::item_of(id) {
            // A box drawn one column right while paused (`shift_x`) keeps its place.
            Item::Box(id) => self.members.contains_key(id).then(|| Place {
                x: drawn.x - self.shift_x.get(id).copied().unwrap_or(0),
                y: drawn.y,
            }),
            Item::Gate { start, .. } => {
                self.gates.get(start)?;
                let from = moved
                    .get(start)
                    .or_else(|| self.places.get(start))
                    .copied()?;
                Some(Place {
                    x: drawn.x.saturating_sub(from.x),
                    y: drawn.y.saturating_sub(from.y),
                })
            }
            Item::Chip { mode } => self
                .lanes
                .iter()
                .any(|lane| lane.mode == mode && lane.inherited_top.is_some())
                .then_some(drawn),
            Item::Free { .. } => self.free.contains_key(id).then_some(drawn),
        }
    }

    /// The saved places of items drawn at new places, moved together (a drag of several, Align,
    /// Distribute): each by [`saved_place_beside`](Self::saved_place_beside) with the others.
    pub fn saved_places(&self, drawn: &[(String, Place)]) -> Vec<(String, Place)> {
        let moved: HashMap<String, Place> = drawn.iter().cloned().collect();
        drawn
            .iter()
            .filter_map(|(id, at)| Some((id.clone(), self.saved_place_beside(id, *at, &moved)?)))
            .collect()
    }

    /// Where a shown item is drawn: a box or start, a gate, a lane's inherited chip.
    pub fn drawn_place(&self, id: &str) -> Option<Place> {
        match flow::item_of(id) {
            Item::Box(id) => self.places.get(id).copied(),
            Item::Gate { start, gate } => {
                let (mode, claim) = self.gates.get(start)?;
                Some(match gate {
                    Gate::Mode => *mode,
                    Gate::Claim => *claim,
                })
            }
            Item::Chip { mode } => {
                self.lanes
                    .iter()
                    .find(|lane| lane.mode == mode)?
                    .inherited_place
            }
            Item::Free { .. } => self.free.get(id).copied(),
        }
    }
}

/// A gate's saved place when it is in its column after the start (16 S99): what a gate with no
/// place is drawn at, and what Tidy puts it back to (stored as none).
pub fn gate_home(gate: Gate) -> Place {
    Place {
        x: gate.column() * COLUMN,
        y: 0,
    }
}

/// Every box, start and gate is drawn this size or, when [`LayoutInput::heights`] names it,
/// that height (a long name is elided, and a chip drawn below [`CHIP_BELOW_ZOOM`] sits inside
/// the same footprint), so the layout needs no text sizes.
pub const BOX: Size = Size { w: 160, h: 56 };
/// A child mode's inherited chip: three boxes wide (16 S74; `qml/FlowInheritedChip.qml`, drawn
/// by `qml/FlowItems.qml`).
pub const CHIP: Size = Size {
    w: 3 * BOX.w,
    h: BOX.h,
};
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
/// A band's title, above its first row.
pub const LANE_HEAD: i32 = 40;
/// Below a lane's last row.
pub const LANE_FOOT: i32 = 16;
/// Between two lanes.
pub const LANE_GAP: i32 = 24;

/// The chart of `input` (16 S99): every item with a saved place is drawn at it; every other box
/// goes in its binding's band, by its depth from the control, a box's first way out on the row it
/// came from and every other on a new row below, never over an item that has a place.
pub fn lay_out(input: &LayoutInput) -> Laid {
    lay_out_in_order(input, None).0
}

/// [`lay_out`] in `bands` made before from the same profile ([`Bands::of`]): many layouts of one
/// profile (a page's hover pictures, 16 S121) share one making of its bands.
pub fn lay_out_in(input: &LayoutInput, bands: &Bands) -> Laid {
    lay_out_in_order(input, Some(bands)).0
}

/// The bands of a profile's chart (16 S69, D-16-WORLD-CANVAS): the view of everything laid out
/// with no places. Every view draws its lanes where these have them, so every view is one world.
pub struct Bands(Laid);

impl Bands {
    /// The bands of the profile whose graph, modes and `<lane>`s these are, each box as tall as
    /// `heights` says ([`LayoutInput::heights`]).
    pub fn of(
        graph: &FlowGraph,
        modes: &[Mode],
        lanes: &HashMap<BoxId, Lane>,
        heights: &HashMap<BoxId, i32>,
    ) -> Self {
        let none = HashMap::new();
        let bare = LayoutInput {
            graph,
            modes,
            shown: Shown::Everything,
            placed: &none,
            lanes,
            heights,
        };
        let shown = lanes::shown_lanes(&bare);
        let plan = order::plan(&bare, &shown);
        Bands(arrange::place(&bare, &shown, &plan, None).0)
    }
}

/// Arrange › Tidy Everything (`which` None) and Tidy Selection (16 S100): the saved places that
/// lay out the shown items (or only the ones named) as if they had none, in straight rows in
/// their own mode's band, the others kept as they are (an item the view doesn't show keeps its
/// place, and nothing is laid over it). A start's gates follow it; a gate goes back to its home
/// ([`gate_home`]) and a lane's inherited chip to the left of its row: every shown one with Tidy
/// Everything, the named ones with Tidy Selection (D-16-MOVE-ANY). Free control boxes stay
/// where they are (D-16-FREE-CONTROL), and nothing is laid over them.
pub fn tidy(input: &LayoutInput, which: Option<&[&str]>) -> Vec<(BoxId, Place)> {
    let stays = |id: &str| matches!(flow::item_of(id), Item::Free { .. });
    let kept: HashMap<BoxId, Place> = match which {
        None => {
            let shown = lay_out(input);
            input
                .placed
                .iter()
                .filter(|(id, _)| stays(id.as_str()) || !shows(&shown, id))
                .map(|(id, place)| (id.clone(), *place))
                .collect()
        }
        Some(ids) => input
            .placed
            .iter()
            .filter(|(id, _)| stays(id.as_str()) || !ids.contains(&id.as_str()))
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
    let (laid, order) = lay_out_in_order(&fresh, None);
    let named = |id: &str| which.is_none_or(|ids| ids.contains(&id));
    let mut out: Vec<(BoxId, Place)> = Vec::new();
    for id in order {
        if named(id.as_str()) {
            if let Some(saved) = laid
                .places
                .get(&id)
                .and_then(|drawn| laid.saved_place(&id, *drawn))
            {
                out.push((id.clone(), saved));
            }
        }
        if laid.gates.contains_key(&id) {
            for gate in Gate::ALL {
                let gate_id = flow::gate_id(&id, gate);
                if named(gate_id.as_str()) {
                    out.push((gate_id, gate_home(gate)));
                }
            }
        }
    }
    for lane in &laid.lanes {
        let chip = flow::chip_id(&lane.mode);
        if let (true, Some(home)) = (named(chip.as_str()), lane.inherited_place) {
            out.push((chip, home));
        }
    }
    out
}

/// True when `laid` draws the item `id` (a box, start, gate, inherited chip or free box).
fn shows(laid: &Laid, id: &str) -> bool {
    match flow::item_of(id) {
        Item::Gate { start, .. } => laid.gates.contains_key(start),
        _ => laid.drawn_place(id).is_some(),
    }
}

/// Every saved place of a profile (16 S96), by item id: its starts', their gates', its boxes',
/// its lanes' inherited chips' and its free control boxes' (D-16-FREE-CONTROL).
pub fn places_of(profile: &Profile) -> HashMap<BoxId, Place> {
    let bindings = profile.inputs.iter().flat_map(|input| &input.bindings);
    let starts = bindings
        .clone()
        .filter_map(|binding| Some((binding.id.clone(), binding.place?)));
    let gates = bindings.flat_map(|binding| {
        Gate::ALL.into_iter().filter_map(move |gate| {
            let place = binding.gate_places.get(gate)?;
            Some((flow::gate_id(&binding.id, gate), place))
        })
    });
    let boxes = profile
        .library
        .iter()
        .filter_map(|action| Some((action.attribute("id")?.to_owned(), flow::place_of(action)?)));
    let chips = profile
        .lane_places
        .iter()
        .map(|(mode, place)| (flow::chip_id(mode), *place));
    let free = profile
        .free_controls
        .iter()
        .map(|free| (flow::free_id(free), free.place));
    starts
        .chain(gates)
        .chain(boxes)
        .chain(chips)
        .chain(free)
        .collect()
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

/// The chart, and every shown box and start in the order it was placed. Every view is drawn in
/// the view of everything's [`Bands`] (`bands`, else made here), one world: a box laid out in
/// the view of one control or in a row's hover picture is where the view of everything lays it,
/// beside the items that have places (16 S121: a hover picture's placed and laid-out boxes in one
/// frame).
fn lay_out_in_order(input: &LayoutInput, bands: Option<&Bands>) -> (Laid, Vec<BoxId>) {
    let lanes = lanes::shown_lanes(input);
    let plan = order::plan(input, &lanes);
    let everything = input.shown == Shown::Everything;
    let (mut laid, order) = if everything && input.placed.is_empty() {
        // The view of everything with no places is its bands.
        arrange::place(input, &lanes, &plan, None)
    } else if let Some(bands) = bands {
        arrange::place(input, &lanes, &plan, Some(&bands.0))
    } else if everything {
        // Its bands are its own layout with no places: the same lanes and plan.
        let none = HashMap::new();
        let bare = LayoutInput {
            graph: input.graph,
            modes: input.modes,
            shown: Shown::Everything,
            placed: &none,
            lanes: input.lanes,
            heights: input.heights,
        };
        let bands = arrange::place(&bare, &lanes, &plan, None).0;
        arrange::place(input, &lanes, &plan, Some(&bands))
    } else {
        let bands = Bands::of(input.graph, input.modes, input.lanes, input.heights);
        arrange::place(input, &lanes, &plan, Some(&bands.0))
    };
    laid.loop_backs = plan.loop_backs;
    (laid, order)
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_central;
#[cfg(test)]
mod tests_items;
#[cfg(test)]
mod tests_joined;
#[cfg(test)]
mod tests_loop_backs;
#[cfg(test)]
mod tests_world;
