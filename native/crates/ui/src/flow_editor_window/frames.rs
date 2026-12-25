// SPDX-License-Identifier: GPL-3.0-only

//! The chart's labelled frames in the Binding Flow Editor (16 S341-S345, D-16-FRAMES): the
//! chart JSON's `frames`, selecting a frame, and the edits the declared `flowEditor.frame.*`
//! actions run (`qml/flow_frames.js`). A frame is layout, so every edit is a
//! [`StepKind::Move`] step and works while the profile is running (16 S93, S343).
//!
//! A drag of a frame carries what sits fully inside it when the drag starts ([`Frame::holds`]):
//! every box, control box, free control box, inherited chip and frame, on the chart's world
//! plane as the view of everything draws it (so a frame carries the same items in every view);
//! a gate is never carried by itself, it stays measured from its control box. The frame and
//! what it carries move in one step; a move `alone` (Ctrl+drag) and a resize move nothing else.

use gremlin_core::flow::{self, Frame, Item, Place};
use gremlin_core::flow_layout::Size;
use gremlin_core::profile_model::{ProfileModel, Refusal, StepKind};
use serde_json::{json, Value};

use super::chart::{self, Chart};
use super::{answer, FlowEditor, View};

/// The step a new frame makes (Insert › Frame).
pub const INSERT_STEP: &str = "Insert Frame";
/// How far New Frame from Selection keeps clear of the items it goes round (LG17 79 a).
pub const FRAME_MARGIN: i32 = 20;
pub const SELECT_FIRST: &str = "Select boxes first.";

/// The items of `items` (each drawn place and size) a drag of `frame` carries: fully inside it,
/// gates left out (they follow their control box).
fn carried_items<'a>(
    frame: &Frame,
    items: &'a [(String, Place, Size)],
) -> impl Iterator<Item = &'a (String, Place, Size)> + 'a {
    let frame = frame.clone();
    items.iter().filter(move |(id, at, size)| {
        !matches!(flow::item_of(id), Item::Gate { .. }) && frame.holds(*at, *size)
    })
}

/// The frames of `frames` a drag of `frame` carries: fully inside it ([`Frame::holds_frame`]).
fn carried_frames<'a>(frame: &'a Frame, frames: &'a [Frame]) -> impl Iterator<Item = &'a Frame> {
    frames.iter().filter(move |f| frame.holds_frame(f))
}

/// The chart JSON's `frames` (hooked into `chart::build_with`): each frame's `id`, `label`,
/// `rect {x, y, w, h}` (a world rectangle) and `inside`, the ids of the drawn items and the frames
/// a drag would carry now, with the gates of a carried control box (they move with it), for the
/// drag's picture (16 S342, S345). Drawn in this order, behind every box and connection.
pub(super) fn chart_frames(frames: &[Frame], items: &[(String, Place, Size)]) -> Value {
    Value::Array(
        frames
            .iter()
            .map(|frame| {
                let mut inside: Vec<String> = carried_items(frame, items)
                    .map(|(id, _, _)| id.clone())
                    .collect();
                let gates: Vec<String> = items
                    .iter()
                    .filter_map(|(id, _, _)| match flow::item_of(id) {
                        Item::Gate { start, .. } if inside.iter().any(|i| i == start) => {
                            Some(id.clone())
                        }
                        _ => None,
                    })
                    .collect();
                inside.extend(gates);
                inside.extend(carried_frames(frame, frames).map(|f| f.id.clone()));
                inside.sort();
                json!({
                    "id": frame.id,
                    "label": frame.label,
                    "rect": {"x": frame.x, "y": frame.y, "w": frame.width, "h": frame.height},
                    "band": frame.band.map_or("", |b| b.key()),
                    "inside": inside,
                })
            })
            .collect(),
    )
}

/// `bounds` (x, y, w, h) grown to hold every frame: the canvas grows to wherever its frames are
/// too (hooked into `chart::build_with`).
pub(super) fn grow_bounds(bounds: (i32, i32, i32, i32), frames: &[Frame]) -> (i32, i32, i32, i32) {
    let (mut left, mut top) = (bounds.0, bounds.1);
    let (mut right, mut bottom) = (bounds.0 + bounds.2, bounds.1 + bounds.3);
    for f in frames {
        left = left.min(f.x);
        top = top.min(f.y);
        right = right.max(f.x.saturating_add(f.width));
        bottom = bottom.max(f.y.saturating_add(f.height));
    }
    (left, top, right - left, bottom - top)
}

/// The frame of `m`, or the refusal naming it.
fn frame_of(m: &ProfileModel, id: &str) -> Result<Frame, Refusal> {
    m.frame(id)
        .cloned()
        .ok_or_else(|| Refusal(format!("No frame is named {id}.")))
}

impl FlowEditor {
    /// `f` over the chart of everything: the one shown when it is shown, else one made now (a
    /// frame carries the same items in every view).
    fn on_world_chart<T>(&self, f: impl FnOnce(&Chart) -> T) -> Option<T> {
        if self.view == View::Everything {
            return self.with_chart(f);
        }
        let known = self.known();
        self.read(|m| {
            f(&chart::build_with(
                m,
                &known,
                &View::Everything,
                "",
                None,
                "",
                &chart::ViewOptions::default(),
            ))
        })
    }

    /// The frame's label for a step name; "" when there is none.
    fn frame_label(&self, id: &str) -> String {
        self.read(|m| m.frame(id).map(|f| f.label.clone()))
            .flatten()
            .unwrap_or_default()
    }

    /// The selected frames that are still there (hooked into `refresh`).
    pub(super) fn keep_selected_frames(&mut self) {
        if self.selection.frames.is_empty() {
            return;
        }
        let ids: Vec<String> = self
            .read(|m| m.frames().iter().map(|f| f.id.clone()).collect())
            .unwrap_or_default();
        self.selection.frames.retain(|id| ids.contains(id));
    }

    /// `flowEditor.frame.select {frame, add}`: the frame alone is selected (no box or
    /// connection with it); `add` (Ctrl+click) adds it to the selected frames, or takes it out.
    pub fn select_frame(&mut self, id: &str, add: bool) -> String {
        let known = self.read(|m| m.frame(id).is_some()).unwrap_or(false);
        if !known {
            return self.refuse(format!("No frame is named {id}."));
        }
        self.selection.boxes.clear();
        self.selection.leaders.clear();
        self.selection.spine = None;
        if !add {
            self.selection.frames.clear();
        }
        match self.selection.frames.iter().position(|f| f == id) {
            Some(at) if add => {
                self.selection.frames.remove(at);
            }
            Some(_) => {}
            None => self.selection.frames.push(id.to_owned()),
        }
        String::new()
    }

    /// `flowEditor.frame.add {x, y, width, height, label}` (Insert › Frame, 16 S341): a new
    /// frame drawn from its two corners (a world rectangle), labelled `label` or "Frame",
    /// "Frame 2"…; it is selected. Answers `{"frame": id}`.
    pub fn add_frame(&mut self, x: i32, y: i32, width: i32, height: i32, label: &str) -> String {
        let label = Some(label).filter(|l| !l.trim().is_empty());
        match self.edit(StepKind::Move, INSERT_STEP, |m| {
            m.add_frame(x, y, width, height, label, None)
        }) {
            Ok(id) => {
                self.selection = super::Selection {
                    frames: vec![id.clone()],
                    ..super::Selection::default()
                };
                json!({"frame": id}).to_string()
            }
            Err(refusal) => refusal.0,
        }
    }

    /// New Frame from Selection (LG17 79 a): a frame round the selected items as drawn (a
    /// selected control box's gates with it), `FRAME_MARGIN` clear of them on every side, so a
    /// drag of it carries them all (16 S342); one step "Insert Frame". Answers `{"frame": id}`.
    pub fn frame_from_selection(&mut self) -> String {
        let picked = self.selection().boxes.clone();
        let held = |id: &str| match flow::item_of(id) {
            Item::Gate { start, .. } => picked.iter().any(|p| p == start || p == id),
            _ => picked.iter().any(|p| p == id),
        };
        let rect = self
            .with_chart(|c| {
                let inside: Vec<_> = c.items.iter().filter(|(id, _, _)| held(id)).collect();
                let left = inside.iter().map(|(_, at, _)| at.x).min()?;
                let top = inside.iter().map(|(_, at, _)| at.y).min()?;
                let right = inside.iter().map(|(_, at, s)| at.x + s.w).max()?;
                let bottom = inside.iter().map(|(_, at, s)| at.y + s.h).max()?;
                Some((left, top, right, bottom))
            })
            .flatten();
        let Some((left, top, right, bottom)) = rect else {
            return self.refuse(SELECT_FIRST.to_owned());
        };
        self.add_frame(
            left - FRAME_MARGIN,
            top - FRAME_MARGIN,
            right - left + 2 * FRAME_MARGIN,
            bottom - top + 2 * FRAME_MARGIN,
            "",
        )
    }

    /// `flowEditor.frame.move {frame, x, y, alone}` (16 S342): the frame's top left goes to the
    /// world point (x, y) and, unless `alone` (Ctrl+drag), everything fully inside it before the
    /// move goes by the same offset, all one step.
    pub fn move_frame(&mut self, id: &str, x: i32, y: i32, alone: bool) -> String {
        let Some(frame) = self.read(|m| m.frame(id).cloned()).flatten() else {
            return self.refuse(format!("No frame is named {id}."));
        };
        let (dx, dy) = (x - frame.x, y - frame.y);
        let (places, frames) = if alone {
            (Vec::new(), Vec::new())
        } else {
            self.carried(&frame, dx, dy)
        };
        let label = format!("Move frame {}", frame.label);
        answer(self.edit(StepKind::Move, &label, |m| {
            m.set_frame_rect(id, x, y, frame.width, frame.height)?;
            for inner in &frames {
                let f = frame_of(m, inner)?;
                m.set_frame_rect(inner, f.x + dx, f.y + dy, f.width, f.height)?;
            }
            let refs: Vec<(&str, Place)> = places.iter().map(|(i, p)| (i.as_str(), *p)).collect();
            m.move_boxes(&refs)
        }))
    }

    /// What a move of `frame` by (dx, dy) carries: the saved places of the items fully inside it
    /// on the chart of everything, moved, and the frames fully inside it.
    fn carried(&self, frame: &Frame, dx: i32, dy: i32) -> (Vec<(String, Place)>, Vec<String>) {
        let places = self
            .on_world_chart(|c| {
                let drawn: Vec<(String, Place)> = carried_items(frame, &c.items)
                    .map(|(id, at, _)| {
                        let to = Place {
                            x: at.x + dx,
                            y: at.y + dy,
                        };
                        (id.clone(), to)
                    })
                    .collect();
                c.laid.saved_places(&drawn)
            })
            .unwrap_or_default();
        let frames = self
            .read(|m| {
                carried_frames(frame, m.frames())
                    .map(|f| f.id.clone())
                    .collect()
            })
            .unwrap_or_default();
        (places, frames)
    }

    /// `flowEditor.frame.resize {frame, x, y, width, height}` (16 S342): the frame's new world
    /// rectangle (a handle's drag); nothing else moves.
    pub fn resize_frame(&mut self, id: &str, x: i32, y: i32, width: i32, height: i32) -> String {
        let label = format!("Resize frame {}", self.frame_label(id));
        answer(self.edit(StepKind::Move, &label, |m| {
            m.set_frame_rect(id, x, y, width, height)
        }))
    }

    /// `flowEditor.frame.rename {frame, label}` (16 S342: double-click the label, or F2).
    pub fn rename_frame(&mut self, id: &str, label: &str) -> String {
        let step = format!("Rename frame {}", label.trim());
        answer(self.edit(StepKind::Move, &step, |m| m.rename_frame(id, label)))
    }

    /// `flowEditor.frame.delete {frame}` (16 S342): the frame goes; what was inside it stays.
    pub fn delete_frame(&mut self, id: &str) -> String {
        let label = format!("Delete frame {}", self.frame_label(id));
        let result = self.edit(StepKind::Move, &label, |m| m.delete_frame(id));
        if result.is_ok() {
            self.selection.frames.retain(|f| f != id);
        }
        answer(result)
    }

    /// Edit › Delete with frames selected and no box or connection (hooked into
    /// `delete_selection`): the frames go, as one step, and nothing inside them.
    pub(super) fn delete_selected_frames(&mut self) -> String {
        let ids = self.selection.frames.clone();
        let label = match ids.as_slice() {
            [] => return String::new(),
            [one] => format!("Delete frame {}", self.frame_label(one)),
            more => format!("Delete {} frames", more.len()),
        };
        let result = self.edit(StepKind::Move, &label, |m| {
            ids.iter().try_for_each(|id| m.delete_frame(id))
        });
        if result.is_ok() {
            self.selection.frames.clear();
        }
        answer(result)
    }
}
