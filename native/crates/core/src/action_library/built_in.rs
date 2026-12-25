// SPDX-License-Identifier: GPL-3.0-only

//! The built-in flows (16 S169, S208): compiled into the program (question A-Q3 a), read-only,
//! with no file in the Action Library folder. The table is [`super::starter::STARTER`] (E's).

use super::flow::SavedFlow;
use super::gflow::read_gflow;

/// One built-in: its file's name (for the log and E's checks) and the file's text
/// (`include_str!` of E's `.gflow` file). E's shape (s2-contract-E 3.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BuiltInEntry {
    pub file: &'static str,
    pub text: &'static str,
}

/// The built-in flows in the table's order (16 S208's; `ItemKey::BuiltIn(n)` is the place
/// here, from 0). An entry that can't be read is left out with one warning in the log, as a
/// folder file is (16 S176); E's tests prove each one reads, so the program never meets one.
pub fn load_built_ins(entries: &[BuiltInEntry]) -> Vec<SavedFlow> {
    entries
        .iter()
        .filter_map(|entry| match read_gflow(entry.text) {
            Ok((flow, _)) => Some(flow),
            Err(error) => {
                ::log::warn!(
                    target: "system",
                    "Action Library: the built-in {} can't be read: {}; it is left out of the list.",
                    entry.file,
                    error.log_reason()
                );
                None
            }
        })
        .collect()
}
