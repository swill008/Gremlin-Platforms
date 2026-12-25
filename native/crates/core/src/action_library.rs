// SPDX-License-Identifier: GPL-3.0-only

//! The Action Library's flows and their store (16 S151-S210; 10 S84; 01 S124, S212): a flow is
//! a few boxes kept to be put in again (16 S180-S182). Built-in flows ship with the program and
//! have no file (16 S169); Mine and Imported are one `.gflow` file each in the Action Library
//! folder, beside the Device Library's folder (16 S170, 10 S84).
//!
//! - [`flow`]: the flow as the Library keeps it ([`SavedFlow`]), its open ends and their
//!   numbers, what it fits, its normal form and its rules.
//! - [`gflow`]: the `.gflow` file, read and written.
//! - [`names`]: the name rules (40 characters, "(copy)", "(2)", file names).
//! - [`store`]: [`ActionLibrary`], the one owner of the folder.
//! - [`built_in`] and [`starter`]: the built-in flows, compiled in (question A-Q3 a).
//!
//! The store never touches the profile, its model, its edit lock, Undo or History (16 S174,
//! S175, S179).

pub mod built_in;
pub mod cut;
pub mod flow;
pub mod gflow;
pub mod names;
pub mod starter;
pub mod store;

pub use built_in::{load_built_ins, BuiltInEntry};
pub use flow::{
    number_open_ends, FlowFault, FlowLevel, FlowNote, FlowOscTarget, FlowTexts, NoteTarget,
    OpenEnd, OscInputRow, SavedFlow,
};
pub use gflow::{read_gflow, write_gflow, FileUse, FlowFileError, FolderFacts};
pub use store::{
    ActionLibrary, FolderMove, ImportError, ImportReport, ItemKey, ItemOrigin, LibraryItem,
    NameClash, SavedAt, Skipped, StoreError,
};

/// The extension of a flow file (16 S170, S187), without the dot.
pub const GFLOW_EXT: &str = "gflow";
/// The flow format a new file is written with (question A-Q2 a: its own number, from 1). It rises
/// only when an older reader would read a file wrongly: a change of the boxes' layout (profile
/// format 17's) or of the file's own parts. A part an older reader can skip (an unknown root
/// child is ignored) doesn't raise it. Format 1 has `<osc-targets>` (D-Q9 a) from the start.
pub const FLOW_FORMAT: u32 = 1;
/// The flow formats this program reads; a higher one is "made by a newer version" (16 S176).
pub const READABLE_FLOW_FORMATS: [u32; 1] = [1];
/// The Action Library folder's name, beside the Device Library's folder (10:39, 10 S84).
pub const FOLDER_NAME: &str = "action library";

#[cfg(test)]
mod tests {
    mod flow;
    mod gflow;
    mod move_with;
    mod starter;
    mod store;
    mod support;
}
