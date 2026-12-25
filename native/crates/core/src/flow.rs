// SPDX-License-Identifier: GPL-3.0-only

//! Boxes, connections and places (16 S1, S2): a binding is boxes joined by connections, saved in
//! the profile (format 17), and no box keeps a list of actions. A binding start (`<binding id>`)
//! is the control's box; every other box is an `<action>` of the library.
//!
//! The one owner of each job: [`xml`] reads and writes a box's three non-setting children
//! (`<place>`, `<connect>`, `<lane>`) and a start's gate places, [`graph`] is the one walker of
//! connections, [`places`] takes places out before anything compares two copies (16 S97),
//! [`items`] names the chart's items that are not boxes (the gates, a lane's inherited chip) and
//! [`gate_leader`] keeps the leaders into a start's gates and their `<gate-leader>`.

#[cfg(any(test, feature = "count-graph-builds"))]
pub mod build_count; // ROWS-PERF-2: test-only counts of graph builds
pub mod frames; // FRAMES (pf9/frames, D-16-FRAMES): labelled frames, layout like places
pub mod gate_leader; // gate leaders (16 S68, S70; gates pass 35 a): into the Mode and Claim gates
pub mod graph;
// GRID hook (D-16-NO-BANDS): the Flow Editor's ruler guides and grid rounding.
pub mod grid;
pub mod items;
pub mod leader; // leaders (to-do 272): looks, spines, loose leaders
mod of_profile; // FlowGraph::of, the whole profile's graph (FORMAT, 16 S1, S2)
pub mod places;
#[cfg(test)]
mod tests_views;
pub mod views; // the View pass (16 S55, D-16-VIEWS): the Overview and the opened views, saved
pub mod xml;

pub use frames::Frame;
pub use gate_leader::{gate_leaders_of, set_gate_leaders, GateCut, GateLeader, GateLeaders};
pub use graph::{FlowGraph, Holder};
pub use items::{
    central_id, chip_id, free_id, gate_id, gate_leader_id, gate_leader_of, is_drawn_only, item_of,
    Gate, GatePlaces, GateSizes, Item,
};
pub use leader::{
    shift_spines, End, Head, InEnd, LeaderLook, LookChange, LooseLeader, OutEnd, Outline, Shape,
    Spine,
};
pub use places::{strip_places, strip_places_text};
pub use views::{Hidden, ViewKind, ViewRecord, Views};
pub use xml::{
    add_connection, connections_of, for_each_id, fresh_duplicate_ids, fresh_ids_against,
    fresh_ids_line, fresh_repeated_connection_ids, gate_places_of, gate_sizes_of, lane_of,
    move_connection, place_of, remap_box_names, remap_ids, remove_connection, set_gate_places,
    set_gate_sizes, set_lane, set_look, set_place, set_size, settings_of, size_of, with_settings,
    FreshIds,
};

/// A box's id, or a binding start's id.
pub type BoxId = String;
/// A connection's id.
pub type ConnectionId = String;

/// The point of a start, and of every box with one point.
pub const OUT: &str = "out";

/// One connection leaving the box `from` at its point `point` for the box `to` (16 S2).
/// `order` is its number on that point, from 1 (16 S19, S20). `look` is how its leader is drawn
/// (to-do 272, 16 S68): layout only, never compared.
#[derive(Clone, Debug, PartialEq, Eq, Hash, serde::Serialize)]
pub struct BoxConnection {
    pub id: ConnectionId,
    pub from: BoxId,
    pub point: String,
    pub to: BoxId,
    pub order: u32,
    pub look: LeaderLook,
}

/// A size in chart units: an item's drawn size.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize)]
pub struct Size {
    pub w: i32,
    pub h: i32,
}

/// The size the person gave an item by dragging its handles (gates pass 31 a): each side its
/// own, None = automatic (the box's width, the height its lines need). Saved as `w` and `h` on
/// the item's `<place>` (16 S96), so it goes wherever the place goes and is dropped with it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize)]
pub struct SavedSize {
    pub w: Option<i32>,
    pub h: Option<i32>,
}

impl SavedSize {
    /// Neither side was given.
    pub fn is_auto(&self) -> bool {
        self.w.is_none() && self.h.is_none()
    }
}

/// The smallest size an item may be given (Rust's floor; the chart keeps the title's own).
pub const MIN_SIZE: Size = Size { w: 40, h: 24 };

/// A box's saved place on the chart, in chart units (16 S96).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize)]
pub struct Place {
    pub x: i32,
    pub y: i32,
}

/// A control box put on the chart with no binding yet (16 S63, D-16-FREE-CONTROL): its control as
/// the file spells it, the mode it lives in and its place, a point on the chart's world plane. Saved as a
/// layout entry (`<inputs><place device input-type input-id mode x y>`), never as a binding
/// (04 S68); its first connection makes it a binding there.
#[derive(Clone, Debug, PartialEq, Eq, Hash, serde::Serialize)]
pub struct FreeControl {
    pub device_id: String,
    pub input_type: String,
    pub input_id: String,
    pub mode: String,
    pub place: Place,
    /// The size the person gave it (`w`, `h` on its entry).
    pub size: SavedSize,
}

/// The mode lane of a box no connection reaches (04 S14), and the start it came from when it
/// belonged to a binding.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Lane {
    pub mode: String,
    pub binding: Option<BoxId>,
}

/// One binding start of an input: its control, its mode and its place `n` among the input's
/// starts, from 1 (the `BindingId.n`).
#[derive(Clone, Debug, PartialEq, Eq, Hash, serde::Serialize)]
pub struct StartRef {
    pub device: String,
    pub input_type: String,
    pub input_id: String,
    pub mode: String,
    pub start: BoxId,
    pub n: u32,
}
