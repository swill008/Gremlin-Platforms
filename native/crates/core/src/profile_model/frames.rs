// SPDX-License-Identifier: GPL-3.0-only

//! The model's edits of the chart's labelled frames (16 S341-S345, D-16-FRAMES): add, give a
//! rectangle (a move or a resize), rename and delete. A frame is layout, as a place is (16 S96,
//! S343): every edit works while the profile is running, marks the profile changed and is no
//! part of what History, `profile.diff` or the fingerprint compare. A frame holds nothing: a
//! drag that carries what is inside it (16 S342) is the editor's, one step of this rectangle
//! and [`move_boxes`](ProfileModel::move_boxes).

use super::refusal::Refusal;
use super::{random_uuid, ProfileModel};
use crate::flow::frames::{self, Frame};
use crate::flow_layout::BandKind;

/// A rename to nothing (16 S342).
pub const EMPTY_LABEL: &str = "A frame needs a label.";

fn no_frame(id: &str) -> Refusal {
    Refusal(format!("No frame is named {id}."))
}

impl ProfileModel {
    /// The frames, in the order drawn (the first is drawn first, under the others).
    pub fn frames(&self) -> &[Frame] {
        &self.doc.frames
    }

    pub fn frame(&self, id: &str) -> Option<&Frame> {
        self.doc.frames.iter().find(|f| f.id == id)
    }

    /// A new frame drawn last (on top of the other frames) with the rectangle from its two
    /// corners ([`Frame::rect`]) and `label`, or [`frames::next_label`] when `label` is None or
    /// blank. Answers its id.
    pub fn add_frame(
        &mut self,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        label: Option<&str>,
        band: Option<BandKind>,
    ) -> Result<String, Refusal> {
        let (x, y, width, height) = Frame::rect(x, y, width, height);
        let label = label
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map_or_else(|| frames::next_label(&self.doc.frames), str::to_owned);
        let id = random_uuid();
        self.doc.frames.push(Frame {
            id: id.clone(),
            label,
            x,
            y,
            width,
            height,
            band,
        });
        self.note_edit();
        Ok(id)
    }

    /// The frame's new rectangle (a move keeps its size, a resize sets it), at least
    /// [`frames::MIN`]. Nothing else moves.
    pub fn set_frame_rect(
        &mut self,
        id: &str,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> Result<(), Refusal> {
        let (x, y, width, height) = Frame::rect(x, y, width, height);
        let frame = self
            .doc
            .frames
            .iter_mut()
            .find(|f| f.id == id)
            .ok_or_else(|| no_frame(id))?;
        if (frame.x, frame.y, frame.width, frame.height) != (x, y, width, height) {
            (frame.x, frame.y, frame.width, frame.height) = (x, y, width, height);
            self.note_edit();
        }
        Ok(())
    }

    /// The frame's new label, trimmed; a blank one is refused ([`EMPTY_LABEL`]).
    pub fn rename_frame(&mut self, id: &str, label: &str) -> Result<(), Refusal> {
        let label = label.trim();
        if label.is_empty() {
            return Err(Refusal(EMPTY_LABEL.to_owned()));
        }
        let frame = self
            .doc
            .frames
            .iter_mut()
            .find(|f| f.id == id)
            .ok_or_else(|| no_frame(id))?;
        if frame.label != label {
            label.clone_into(&mut frame.label);
            self.note_edit();
        }
        Ok(())
    }

    /// Takes the frame away; what was inside it stays where it is (16 S342).
    pub fn delete_frame(&mut self, id: &str) -> Result<(), Refusal> {
        let count = self.doc.frames.len();
        self.doc.frames.retain(|f| f.id != id);
        if self.doc.frames.len() == count {
            return Err(no_frame(id));
        }
        self.note_edit();
        Ok(())
    }
}
