// SPDX-License-Identifier: GPL-3.0-only

//! The grid new items land on (16 S340; D-16-NO-BANDS): the Flow Editor's Snap to Grid, told to
//! the open profile, never saved in it and no edit. (The ruler guides of the same file come with
//! the grid's branch.)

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
}
