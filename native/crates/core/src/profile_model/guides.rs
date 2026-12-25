// SPDX-License-Identifier: GPL-3.0-only

//! The Flow Editor's ruler guides in the profile (16 S339; D-16-NO-BANDS, answer 16 a): saved
//! with the profile's layout as the chart's places are ([`crate::flow::grid`]), so a change of
//! them marks the profile changed and is one Move step when made inside
//! [`record_step`](ProfileModel::record_step) (its Undo puts the guides back), works while the
//! profile is running (a place is not part of what runs, 04 S49) and History skips it. With them
//! what the Flow Editor tells the open profile and never saves in it, no edit: the grid new items
//! land on (16 S340) and the heights the chart draws boxes at (16 S324).

use std::collections::HashMap;

use crate::flow::grid::Guides;

use super::refusal::Refusal;
use super::ProfileModel;

impl ProfileModel {
    /// The ruler guides as saved.
    pub fn guides(&self) -> &Guides {
        &self.doc.guides
    }

    /// Gives the profile these ruler guides (a guide dragged out of a ruler, moved, or dragged
    /// back onto its ruler). The same guides change nothing and make no edit.
    pub fn set_guides(&mut self, guides: Guides) -> Result<(), Refusal> {
        if self.doc.guides != guides {
            self.doc.guides = guides;
            self.note_edit();
        }
        Ok(())
    }

    /// The grid new items land on (16 S340): the Flow Editor's Snap to Grid size while Snap to
    /// Grid is on, else None. Read by every place a new item takes with no drop point (the next
    /// free row, an import's block: rounded up, [`crate::flow::grid::snap_up`]); a drop goes to the
    /// nearest line ([`crate::flow::grid::on_grid`]).
    pub fn new_item_grid(&self) -> Option<i32> {
        self.new_item_grid
    }

    /// The Flow Editor tells the open profile its Snap to Grid (a program-wide view setting,
    /// never saved in the profile and no edit).
    pub fn set_new_item_grid(&mut self, grid: Option<i32>) {
        self.new_item_grid = grid.filter(|g| *g >= 1);
    }

    /// The height the chart last drew each box and control box at (16 S324), by id; one it
    /// doesn't name is `BOX.h`.
    pub fn drawn_heights(&self) -> &HashMap<String, i32> {
        &self.drawn_heights
    }

    /// The chart tells the open profile the heights it drew its boxes at (never saved, no edit),
    /// so items that come from another profile land below them (16 S97, `place_arrivals`).
    pub fn keep_drawn_heights(&mut self, heights: &HashMap<String, i32>) {
        heights.clone_into(&mut self.drawn_heights);
    }
}
