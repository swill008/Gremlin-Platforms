// SPDX-License-Identifier: GPL-3.0-only

//! The Flow Editor's ruler guides and Snap to Grid, the Rust part (16 S59, S339, S340;
//! D-16-NO-BANDS): the Flow Editor's own copy of the Device Mapping Editor's guides (copied by
//! the user's choice, 2026-12-24: not shared). QML draws the guides from the chart's `guides`
//! (`{xs, ys}`, world chart units) and runs `flowEditor.guide.add {axis, at}`,
//! `flowEditor.guide.move {axis, index, at}` and `flowEditor.guide.remove {axis, index}`; each
//! is one Move step of the one Undo list (it works while the profile is running, 04 S49), saved
//! with the profile's layout and skipped by History (answer 16 a).
//!
//! Show Grid, the Size and Snap to Entities are QML's alone (`qml/FlowGuides.qml`); Snap to
//! Grid and the Size also reach here ([`FlowEditor::set_snap_grid`]) because the places new
//! items take with no drop point land on the grid (16 S340, the lead's addendum).

use gremlin_core::flow::grid::{Axis, Guides};
use gremlin_core::profile_model::StepKind;

use super::{answer, FlowEditor};

/// The world's reach for a guide, chart units: far past any item, so a guide the API puts
/// anywhere on the plane is kept, and no number overflows.
const REACH: i32 = 1_000_000;

/// The Undo step names (Edit › Undo "Undo <name>"), one place for all four (the user, grid
/// questions 20 and 22 a: "approved as recommended").
const ADD: &str = "Add Guide";
const MOVE: &str = "Move Guide";
const DELETE: &str = "Delete Guide";
const CLEAR: &str = "Clear Guides";

impl FlowEditor {
    /// `flowEditor.guide.add {axis, at}`: a guide dragged out of a ruler (16 S339).
    pub fn guide_add(&mut self, axis: &str, at: i32) -> String {
        let Some(axis) = self.axis_named(axis) else {
            return self.refusal_text();
        };
        let guides = self.guides_now().added(axis, at.clamp(-REACH, REACH));
        self.save_guides(ADD, guides)
    }

    /// `flowEditor.guide.move {axis, index, at}`: a guide dragged to another place.
    pub fn guide_move(&mut self, axis: &str, index: i32, at: i32) -> String {
        let Some(axis) = self.axis_named(axis) else {
            return self.refusal_text();
        };
        let moved = usize::try_from(index)
            .ok()
            .and_then(|i| self.guides_now().moved(axis, i, at.clamp(-REACH, REACH)));
        match moved {
            Some(guides) => self.save_guides(MOVE, guides),
            None => self.no_guide(axis, index),
        }
    }

    /// `flowEditor.guide.remove {axis, index}`: a guide dragged back onto its ruler.
    pub fn guide_remove(&mut self, axis: &str, index: i32) -> String {
        let Some(axis) = self.axis_named(axis) else {
            return self.refusal_text();
        };
        let left = usize::try_from(index)
            .ok()
            .and_then(|i| self.guides_now().removed(axis, i));
        match left {
            Some(guides) => self.save_guides(DELETE, guides),
            None => self.no_guide(axis, index),
        }
    }

    /// `flowEditor.guides.clear`: View › Clear Guides, every guide in one step (the Device Mapping
    /// Editor's row; the user's answer to the grid question 22 a). With no guide, nothing.
    pub fn guides_clear(&mut self) -> String {
        if self.guides_now().is_empty() {
            return String::new();
        }
        self.save_guides(CLEAR, Guides::default())
    }

    /// Snap to Grid and its Size as QML keeps them (16 S59, S340): `size` while Snap to Grid is
    /// on, 0 while it is off. New items with no drop point land on that grid; the chart is made
    /// again.
    pub fn set_snap_grid(&mut self, size: i32) -> String {
        let grid = Some(size).filter(|s| *s >= 1);
        if self.snap_grid != grid {
            self.snap_grid = grid;
            self.refresh();
        }
        String::new()
    }

    /// The grid this editor tells the profile (16 S340).
    pub fn snap_grid(&self) -> Option<i32> {
        self.snap_grid
    }

    fn guides_now(&self) -> Guides {
        self.read(|m| m.guides().clone()).unwrap_or_default()
    }

    fn save_guides(&mut self, label: &str, guides: Guides) -> String {
        answer(self.edit(StepKind::Move, label, |m| m.set_guides(guides)))
    }

    fn axis_named(&mut self, word: &str) -> Option<Axis> {
        let axis = Axis::of_word(word);
        if axis.is_none() {
            self.refuse(format!("No guide axis {word}: give x or y."));
        }
        axis
    }

    fn no_guide(&mut self, axis: Axis, index: i32) -> String {
        self.refuse(format!("No {} guide {index}.", axis.word()))
    }

    fn refusal_text(&self) -> String {
        self.refusal.clone()
    }
}
