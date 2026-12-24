// SPDX-License-Identifier: GPL-3.0-only

//! The grid new items land on (16 S340; D-16-NO-BANDS) and the heights the chart draws boxes at
//! (16 S324): the Flow Editor tells the open profile, never saved in it and no edit. (The ruler
//! guides of the same file come with the grid's branch.)

use std::collections::HashMap;

use super::ProfileModel;

impl ProfileModel {
    /// The grid new items land on (16 S340): the Flow Editor's Snap to Grid size while Snap to
    /// Grid is on, else None. Read by every place a new item takes with no drop point (the next
    /// free row, an import's block: [`crate::flow_layout::snap_up`]).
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
