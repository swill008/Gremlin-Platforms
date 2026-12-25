// SPDX-License-Identifier: GPL-3.0-only

//! The sizes of the chart's items (gates design pass: LG3 29 a-33 a; 16 S96, S99-S102, S324,
//! S371): the size the person gave an item by dragging a handle is saved with its place
//! (`flow::SavedSize`, `ProfileModel::resize_item`); every item is drawn at its saved sides, else
//! the automatic ones (`Laid::sizes`). This file makes the chart's `size` objects, the heights a
//! gate or a central box's head takes from the rows its text wraps to, and the three calls
//! `flowEditor.box.resize`, `flowEditor.box.resetSize` and `flowEditor.size.resetAll`, each one
//! named Move step on the one Undo list: they change the layout only, so they run while the
//! profile runs (16 S93).

use std::collections::HashMap;

use gremlin_core::flow::{self, FlowGraph, Gate, Place, SavedSize};
use gremlin_core::flow_layout::{self, central, joined::joined_of, Size, BOX};
use gremlin_core::profile_model::StepKind;
use gremlin_core::profile_xml::Profile;
use serde_json::{json, Value};

use super::box_lines::rows_of;
use super::text_sizes::TextSizes;
use super::wraps::Wraps;
use super::{answer, FlowEditor};

/// A central box's head is three lines: its title, its state and its count (`central::HEAD`).
pub const HEAD_ROWS: usize = 3;

pub const HAS_NORMAL: &str = "That box already has its normal size.";
pub const ALL_NORMAL: &str = "Every box already has its normal size.";
pub const NO_RESIZE: &str = "That item has no size to change.";
pub const SELECT_BOX: &str = "Select a box first.";
pub const NAME_A_SIDE: &str = "Name a side to resize: w or h.";

/// An item's `size` in chart_json (contract 2.5): its drawn size, and `saved` when the person
/// gave it one (Reset Size is offered).
pub fn size_json(drawn: Size, saved: Option<&SavedSize>) -> Value {
    json!({
        "w": drawn.w,
        "h": drawn.h,
        "saved": saved.is_some_and(|s| !s.is_auto()),
    })
}

/// The rows a gate's line takes: its own one, more once the screen measured it wrapped.
pub fn gate_rows(wraps: &Wraps, start: &str, gate: Gate) -> usize {
    rows_of(1, wraps.get(&flow::gate_id(start, gate)).copied())
}

/// The rows a central box's head takes: its three lines, more once the screen measured them
/// wrapped.
pub fn head_rows(wraps: &Wraps, id: &str) -> usize {
    rows_of(HEAD_ROWS, wraps.get(&flow::central_id(id)).copied())
}

/// The height of a central box's head with `rows` rows: `central::HEAD` for its own rows, a row
/// step more for each row after.
pub fn head_height(rows: usize, text: &TextSizes) -> i32 {
    let more = i32::try_from(rows.saturating_sub(HEAD_ROWS)).unwrap_or(0);
    central::HEAD + more * text.step()
}

/// Adds to `heights` (the layout's input) what a gate or a central box's head is drawn at when it
/// is taller than its own (contract 2.4, L24): a gate's wrapped height, a head's wrapped height.
pub fn add_item_heights(
    heights: &mut HashMap<String, i32>,
    graph: &FlowGraph,
    doc: &Profile,
    wraps: &Wraps,
    text: &TextSizes,
) {
    for start in graph.starts() {
        for gate in Gate::ALL {
            if gate == Gate::Claim && !graph.has_claim_gate(&start.start) {
                continue;
            }
            let h = text.box_h(gate_rows(wraps, &start.start, gate));
            if h > BOX.h {
                heights.insert(flow::gate_id(&start.start, gate), h);
            }
        }
    }
    for joined in joined_of(doc) {
        let h = head_height(head_rows(wraps, &joined.id), text);
        if h > central::HEAD {
            heights.insert(flow::central_id(&joined.id), h);
        }
    }
}

/// `-1` is a side not given.
fn side(value: i32) -> Option<i32> {
    (value >= 0).then_some(value)
}

impl FlowEditor {
    /// `flowEditor.box.resize {id, x, y, w?, h?}` (31 a; `resizeItem`, -1 is a side not given): the
    /// item is drawn at (x, y) with the sides given, one step "Resize <name>". One drag of a
    /// handle is one call (one Undo step). The place is the drawn one as a move sends it; the
    /// model saves it with the size, so a resize stamps the place (16 S96).
    pub fn resize_item(&mut self, id: &str, x: i32, y: i32, w: i32, h: i32) -> String {
        let size = SavedSize {
            w: side(w),
            h: side(h),
        };
        if size.is_auto() {
            return self.refuse(NAME_A_SIDE.to_owned());
        }
        if matches!(flow::item_of(id), flow::Item::Chip { .. }) {
            return self.refuse(NO_RESIZE.to_owned());
        }
        if self.joined_gate(id) {
            return self.refuse("That gate is part of a central box.".to_owned());
        }
        let drawn = self.with_chart(|c| c.drawn.contains(id)).unwrap_or(false);
        if !drawn {
            return self.refuse(format!("No box is named {id}."));
        }
        let at = self.saved_places(&[(id.to_owned(), Place { x, y })]);
        let Some((_, at)) = at.into_iter().next() else {
            return self.refuse(format!("No box is named {id}."));
        };
        let name = self.named(|_, n| n.name(id)).unwrap_or_default();
        answer(self.edit(StepKind::Move, &format!("Resize {name}"), |m| {
            m.resize_item(id, at, size)
        }))
    }

    /// The ids of the items named in `text` (a comma string, or a JSON list as text; leaders
    /// contract Addendum A); "" is the selection.
    fn sized_ids(&self, text: &str) -> Vec<String> {
        let text = text.trim();
        if text.is_empty() {
            return self.selection().boxes.clone();
        }
        if text.starts_with('[') {
            if let Ok(list) = serde_json::from_str::<Vec<String>>(text) {
                return list;
            }
        }
        text.split(',')
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .map(str::to_owned)
            .collect()
    }

    /// `flowEditor.box.resetSize {ids?}` (Reset Size; `resetSizes`): both sides of each item back
    /// to automatic, its place kept. "Reset Size", or "Reset 3 Sizes".
    pub fn reset_sizes(&mut self, ids: &str) -> String {
        let ids = self.sized_ids(ids);
        if ids.is_empty() {
            return self.refuse(SELECT_BOX.to_owned());
        }
        let saved = self
            .read(|m| flow_layout::sizes_of(m.document()))
            .unwrap_or_default();
        let sized = |id: &String| saved.get(id.as_str()).is_some_and(|s| !s.is_auto());
        if !ids.iter().any(sized) {
            return self.refuse(HAS_NORMAL.to_owned());
        }
        let label = match ids.len() {
            1 => "Reset Size".to_owned(),
            n => format!("Reset {n} Sizes"),
        };
        answer(self.edit(StepKind::Move, &label, |m| {
            let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
            m.reset_sizes(&refs).map(|_| ())
        }))
    }

    /// `flowEditor.size.resetAll {}` (Arrange › Reset All Sizes; `resetAllSizes`): every sized item
    /// of the profile.
    pub fn reset_all_sizes(&mut self) -> String {
        let any = self
            .read(|m| {
                flow_layout::sizes_of(m.document())
                    .values()
                    .any(|s| !s.is_auto())
            })
            .unwrap_or(false);
        if !any {
            return self.refuse(ALL_NORMAL.to_owned());
        }
        answer(self.edit(StepKind::Move, "Reset All Sizes", |m| {
            m.reset_all_sizes();
            Ok(())
        }))
    }
}
