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
//! several connections in (16 S309). A value changer inside a Condition, with actions after the
//! Condition, has those actions connected from the end of each branch ([`carry`], 16 S314).
//! Removed when the user says so (`claude/todo.md`, OT-8).

mod carry;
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
pub use plan::{
    scan, single, zip_outside_test_home, zip_problem, ConvertFs, ConvertPlan, ConvertPorts,
    PlanItem,
};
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
    /// What no binding used, for the report (box review E-4, E-5).
    pub unused: Unused,
}

/// ONE-TIME (OT-8): what no binding of an old file used, listed in the report so nothing goes
/// unsaid (box review E-4, E-5; the lead's readings, on the user's list to confirm).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Unused {
    /// The kind of each old action no binding reached, in file order: each is kept as a box
    /// nothing reaches, in the lane of the first mode, with no binding (it never runs).
    pub kept: Vec<String>,
    /// The old actions not carried over (kind, why): a Root no input used, actions holding each
    /// other. The original in the zip and the Old layout folder keeps them.
    pub left_out: Vec<(String, String)>,
    /// The inputs the new layout doesn't keep (their bindings reach nothing, 04 S68), every one:
    /// each as the report line, "<control> in mode <mode> wasn't carried over, because none of its
    /// actions led anywhere." (16 S317; a named input is its name, else its control with its OSC uid
    /// when it has one).
    pub inputs: Vec<String>,
    /// H9 (the lead, 2026-12-24): the notes the program's reader gave when it opened the
    /// converted file (how something behaves; nothing was repaired or left out), as it says them.
    pub notes: Vec<String>,
}

impl Unused {
    /// True when there is nothing to list.
    pub fn is_empty(&self) -> bool {
        self.kept.is_empty()
            && self.left_out.is_empty()
            && self.inputs.is_empty()
            && self.notes.is_empty()
    }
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
    /// A file in the new layout that says version 14, 15 or 16 (16 S279; Q3 F6).
    AlreadyNewLayout(u32),
    Unreadable(String),
    CheckFailed(String),
}

impl fmt::Display for ConvertError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotOldLayout => f.write_str("This file is not in the old layout."),
            Self::AlreadyNewLayout(version) => {
                f.write_str(&crate::error::already_new_layout_sentence(*version))
            }
            Self::Unreadable(why) | Self::CheckFailed(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for ConvertError {}

/// ONE-TIME (OT-8): old action id to every copy's id, for the OSC Feedback rows (16 S311, S312).
pub fn split_ids(kept: &Converted) -> HashMap<String, Vec<String>> {
    kept.copies.clone()
}

/// ONE-TIME (OT-8): ids made from the old content (box review E-16) for what no link names: a box
/// nothing reaches that can't keep its own id. The same old text gives the same ids every time it
/// is converted, so History reads an old entry the same way each time. Connections, copies and
/// starts take their ids from their link (`link_id`). UUID form (version 8, made from SHA-256 of
/// the text and a count).
pub fn ids_from(old: &str) -> impl FnMut() -> String {
    use sha2::{Digest, Sha256};
    let seed = Sha256::digest(old.as_bytes());
    let mut n = 0u64;
    move || {
        n += 1;
        let mut hasher = Sha256::new();
        hasher.update(seed);
        hasher.update(n.to_le_bytes());
        uuid_of(&hasher.finalize())
    }
}

/// ONE-TIME (OT-8): the id of a connection, of a box that can't keep its old id (a copy), or of a
/// start that can't keep its root's, made from the link itself (the lead's D-1 b): for a
/// connection or a box, the ids of the boxes it joins, the point and its place in the old list;
/// for a start, its input, its place among the input's bindings and its root. A file and another
/// holding the same link, converted apart (an input fixture and Python's answer for it, a profile
/// and its History entry), give it the same id. `n` counts the tries when that id is taken
/// already in the file.
fn link_id(link: &str, n: u32) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(b"link\n");
    hasher.update(link.as_bytes());
    hasher.update(n.to_le_bytes());
    uuid_of(&hasher.finalize())
}

/// The first 16 bytes of a SHA-256 digest as a UUID of version 8.
fn uuid_of(digest: &[u8]) -> String {
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    bytes[6] = (bytes[6] & 0x0f) | 0x80;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex = hex::encode(bytes);
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}
