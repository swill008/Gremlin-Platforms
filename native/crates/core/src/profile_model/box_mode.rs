// SPDX-License-Identifier: GPL-3.0-only

//! New Mode... in a Change Mode box's mode list on the Binding Flow Editor's chart (picture C-7;
//! edit-on-chart contract 3.4): the mode is made where Manage Modes makes one and recorded as a
//! mode the box's step made.

use super::refusal::Refusal;
use super::ProfileModel;

impl ProfileModel {
    /// A box's New Mode... (16 S325: "the profile for a mode"): `name` made at the top
    /// (`add_mode`, where Manage Modes' New Mode makes one), not under Default (the insert rule,
    /// `MADE_MODES_GO_UNDER`, is for the modes a flow brings, 16 S196), and recorded as a mode
    /// the step made (`note_made_mode`). Call it inside the step that also commits the box's
    /// draft: that step's Undo takes the box back, then the mode; its Redo puts the mode back
    /// first. The profile shows changed. The editor refuses a blank name ("A mode needs a
    /// name.") and a taken one ("That name is taken.") before it calls this.
    ///
    /// Refused, with nothing changed: while the profile is running (04 S49); `add_mode`'s own
    /// refusals.
    pub fn make_mode_for_box(&mut self, name: &str) -> Result<(), Refusal> {
        if let Some(refusal) = self.lock_refusal(false) {
            return Err(refusal);
        }
        self.add_mode(name).map_err(|e| Refusal(e.to_string()))?;
        self.note_made_mode(name, None);
        Ok(())
    }
}
