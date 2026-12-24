// SPDX-License-Identifier: GPL-3.0-only

//! The Flow Editor's ruler guides in the profile (16 S339; D-16-NO-BANDS, answer 16 a): saved
//! with the profile's layout as the chart's places are ([`crate::flow::grid`]), so a change of
//! them marks the profile changed and is one Move step when made inside
//! [`record_step`](ProfileModel::record_step) (its Undo puts the guides back), works while the
//! profile is running (a place is not part of what runs, 04 S49) and History skips it.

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
}
