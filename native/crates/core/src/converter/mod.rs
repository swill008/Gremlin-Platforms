// SPDX-License-Identifier: GPL-3.0-only

//! ONE-TIME (OT-8): the converter from the layout before the Binding Flow Editor (each binding a
//! root action holding lists of actions) to format version 17 (boxes and numbered connections,
//! 16 S290). It finds old files by their shape (16 S279), zips the originals and reads the zip
//! back (16 S286, S287), converts each file into a part file, checks it (16 S292) and only then
//! moves the original into the Old layout folder (16 S289, S291), and sends that folder to the
//! Recycle Bin when asked (16 S299). History entries and files opened later are converted in
//! memory (16 S302, S303).
//!
//! It is the only reader of the old layout (04 S25) and has its own frozen table of the old list
//! tags ([`old_reader`]); it writes only through the version 17 writer. A shared action that keeps
//! a memory becomes one box per place (16 S307, S308); one that keeps none stays one box with
//! several connections in (16 S309). Removed when the user says so (`claude/todo.md`, OT-8).

mod check;
mod convert;
mod delete;
mod detect;
mod memory_split;
mod old_reader;
mod originals_zip;
mod plan;
mod run;

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::fmt;

pub use check::same_meaning;
pub use convert::{
    convert_pack, convert_profile_text, convert_recovery, convert_snapshot, convert_wires,
};
pub use delete::delete_old;
pub use detect::{is_old_layout_pack, is_old_layout_profile, is_old_layout_recovery};
pub use plan::{scan, single, zip_problem, ConvertFs, ConvertPlan, ConvertPorts, PlanItem};
pub use run::{run, Progress, Report};

/// ONE-TIME (OT-8): the folder in the data folder that receives the originals (16 S289).
pub const OLD_FOLDER: &str = "Old layout (before Binding Flow)";

/// ONE-TIME (OT-8): a converted profile: its version 17 text, the behaviours kept by hand
/// (16 S297), and every copy made of a split action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Converted {
    pub text: String,
    pub kept: Vec<KeptByHand>,
    /// Old action id to the id of every box made for it, first box first (the first keeps the old
    /// id). Only the actions made into more than one box are here (16 S311, S312).
    pub copies: HashMap<String, Vec<String>>,
}

/// ONE-TIME (OT-8): one old action kept as several boxes (16 S297): "1 shared Tempo kept as 2
/// boxes (each keeps its own memory, as before)". `kind` is the action's tag (its shown name is
/// `action_registry::shown_name(kind)`), `places` the number of boxes made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptByHand {
    pub kind: String,
    pub places: u32,
}

/// ONE-TIME (OT-8): why a file was not converted (16 S296). Its text is the plain-words reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConvertError {
    /// The file is already in the new layout, or is not a file of this program.
    NotOldLayout,
    Unreadable(String),
    CheckFailed(String),
}

impl fmt::Display for ConvertError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotOldLayout => f.write_str("This file is not in the old layout."),
            Self::Unreadable(why) | Self::CheckFailed(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for ConvertError {}

/// ONE-TIME (OT-8): old action id to every copy's id, for the OSC Feedback rows (16 S311, S312).
pub fn split_ids(kept: &Converted) -> HashMap<String, Vec<String>> {
    kept.copies.clone()
}
