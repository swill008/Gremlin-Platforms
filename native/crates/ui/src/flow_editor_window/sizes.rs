// SPDX-License-Identifier: GPL-3.0-only

//! The sizes of the chart's items (gates design pass: LG3 29 a-33 a; 16 S96, S99-S102, S324,
//! S371): the size the person gave an item by dragging a handle is saved with its place
//! (`flow::SavedSize`, `ProfileModel::resize_item`); every item is drawn at its saved sides, else
//! the automatic ones (`Laid::sizes`). This file makes the chart's `size` objects, the heights a
//! gate or a central box's head takes from the rows its text wraps to, and the three calls
//! `flowEditor.box.resize`, `flowEditor.box.resetSize` and `flowEditor.size.resetAll`, each one
//! named Move step on the one Undo list: they change the layout only, so they run while the
//! profile runs (16 S93). A resize of a selected item resizes the selected items of its kind
//! with it (LG10 60 a, 61 a), and Options › Auto-Adjust Items While Resizing moves what the
//! grown items would overlap, in the same step (LG8 56 a-59 a, LG7; `flow_layout::make_room`).

use std::collections::{HashMap, HashSet};

use gremlin_core::flow::{self, FlowGraph, Gate, Place, SavedSize, MIN_SIZE};
use gremlin_core::flow_layout::make_room::{make_room, size_kind, trunk_bands};
use gremlin_core::flow_layout::{self, central, joined::joined_of, Size, BOX, FAR};
use gremlin_core::profile_model::StepKind;
use gremlin_core::profile_xml::Profile;
use serde_json::{json, Map, Value};

use super::box_lines::rows_of;
use super::chart::Chart;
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

/// Options › Auto-Adjust Items While Resizing (LG8 58 a, 59 a): on by default.
pub const AUTO_ADJUST: &str = "flow-editor-auto-adjust";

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

/// What one resize writes in its one step: each item resized, with its saved place, and each
/// item moved out of the way, with its saved place.
struct ResizePlan {
    sized: Vec<(String, Place)>,
    moved: Vec<(String, Place)>,
}

/// The resize of `id` to the sides of `size` at drawn place `at`: it, and when it is in
/// `selected` the selected items of its kind with the same sides (LG10 60 a, 61 a; each kept
/// within `MIN_SIZE`; a drag of the left or top side grows them left or up too), and with
/// `adjust` what they would overlap moved out of their way (LG8; `make_room`). None when the
/// chart doesn't draw `id`.
fn resize_plan(
    chart: &Chart,
    id: &str,
    at: Place,
    size: SavedSize,
    selected: &[String],
    adjust: bool,
) -> Option<ResizePlan> {
    if !chart.drawn.contains(id) {
        return None;
    }
    let drawn = |id: &str| {
        chart
            .items
            .iter()
            .find(|(item, _, _)| item == id)
            .map(|(_, at, size)| (*at, *size))
    };
    let (was_at, was) = drawn(id)?;
    let sides = |was: Size| Size {
        w: size.w.map_or(was.w, |w| w.clamp(MIN_SIZE.w, FAR)),
        h: size.h.map_or(was.h, |h| h.clamp(MIN_SIZE.h, FAR)),
    };
    let mut grown = vec![(id.to_owned(), at, sides(was))];
    let kind = size_kind(&chart.laid, id);
    if kind.is_some() && selected.iter().any(|s| s == id) {
        let (from_right, from_bottom) = (at.x != was_at.x, at.y != was_at.y);
        for other in selected {
            if other == id || size_kind(&chart.laid, other) != kind {
                continue;
            }
            let Some((p, s)) = drawn(other) else {
                continue;
            };
            let new = sides(s);
            let keep = |near: i32, was: i32, now: i32, far: bool| {
                if far {
                    near.saturating_add(was).saturating_sub(now)
                } else {
                    near
                }
            };
            let place = Place {
                x: keep(p.x, s.w, new.w, from_right),
                y: keep(p.y, s.h, new.h, from_bottom),
            };
            grown.push((other.clone(), place, new));
        }
    }
    let moved = if adjust {
        make_room(&chart.items, &trunk_bands(&chart.laid), &grown)
    } else {
        Vec::new()
    };
    let resized: HashSet<&str> = grown.iter().map(|(id, _, _)| id.as_str()).collect();
    let mut places: Vec<(String, Place)> = grown
        .iter()
        .map(|(id, at, _)| {
            let at = moved
                .iter()
                .find(|(m, _)| m == id)
                .map_or(*at, |(_, now)| *now);
            (id.clone(), at)
        })
        .collect();
    places.extend(
        moved
            .into_iter()
            .filter(|(id, _)| !resized.contains(id.as_str())),
    );
    let (sized, moved): (Vec<_>, Vec<_>) = chart
        .laid
        .saved_places(&places)
        .into_iter()
        .partition(|(id, _)| resized.contains(id.as_str()));
    sized
        .iter()
        .any(|(s, _)| s == id)
        .then_some(ResizePlan { sized, moved })
}

impl FlowEditor {
    /// `flowEditor.box.resize {id, x, y, w?, h?, invert?}` (31 a; `resizeItem`, -1 is a side not
    /// given): the item is drawn at (x, y) (its drawn place on the world plane, a gate's too)
    /// with the sides given, one step "Resize <name>". One drag of a handle is one call (one Undo
    /// step). The model saves the place with the size, so a resize stamps the place (16 S96).
    /// When the item is selected, the selected items of its kind take the same sides in the same
    /// step, "Resize 3 Items" (LG10). With Options › Auto-Adjust Items While Resizing on, and
    /// `invert` off (Alt held turns it on: the opposite for that drag), what the grown items
    /// would overlap moves out of their way in the same step (LG8, LG7).
    pub fn resize_item(
        &mut self,
        id: &str,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        invert: bool,
    ) -> String {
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
        let adjust = self.auto_adjust() != invert;
        let selected = self.selection().boxes.clone();
        let plan = self
            .with_chart(|c| resize_plan(c, id, Place { x, y }, size, &selected, adjust))
            .flatten();
        let Some(plan) = plan else {
            return self.refuse(format!("No box is named {id}."));
        };
        let label = match plan.sized.len() {
            1 => format!(
                "Resize {}",
                self.named(|_, n| n.name(id)).unwrap_or_default()
            ),
            n => format!("Resize {n} Items"),
        };
        answer(self.edit(StepKind::Move, &label, |m| {
            for (id, at) in &plan.sized {
                m.resize_item(id, *at, size)?;
            }
            if plan.moved.is_empty() {
                return Ok(());
            }
            let moved: Vec<(&str, Place)> = plan
                .moved
                .iter()
                .map(|(id, at)| (id.as_str(), *at))
                .collect();
            m.move_boxes(&moved)
        }))
    }

    /// Options › Auto-Adjust Items While Resizing (LG8 58 a, 59 a): the program's option, read at
    /// each resize so it is never a copy; on when it can't be read.
    pub fn auto_adjust(&self) -> bool {
        self.env
            .option(AUTO_ADJUST)
            .and_then(|value| value.as_bool())
            .unwrap_or(true)
    }

    /// `optionsJson`'s `flow-editor-auto-adjust`.
    pub(super) fn resize_options(&self, out: &mut Map<String, Value>) {
        out.insert(AUTO_ADJUST.into(), json!(self.auto_adjust()));
    }

    /// `setOption("flow-editor-auto-adjust", true|false)`: kept for the program, never in the
    /// profile (the `internal` group: no History line).
    pub(super) fn set_auto_adjust(&mut self, value: &Value) -> String {
        let Some(on) = value.as_bool() else {
            return self.refuse(format!("{AUTO_ADJUST} is true or false."));
        };
        self.env.set_option(AUTO_ADJUST, &json!(on));
        String::new()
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
