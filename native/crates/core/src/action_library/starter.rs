// SPDX-License-Identifier: GPL-3.0-only

//! The built-in flows' table (16 S208): its nine entries, each an `include_str!` of its `.gflow`
//! file in `starter/`, in S208's order. Each file is the one place its flow and its four texts
//! (16 S165) are written; `tests/starter.rs` proves each one reads, is in normal form and keeps
//! S208's and S209's rules.

use super::built_in::BuiltInEntry;

/// One entry: the file's name and its text, compiled in (16 S169: no file in the folder).
macro_rules! entry {
    ($file:literal) => {
        BuiltInEntry {
            file: $file,
            text: include_str!(concat!("starter/", $file)),
        }
    };
}

/// 16 S208's built-ins, in its order: `ItemKey::BuiltIn(n)` is the place here, from 0.
pub const STARTER: &[BuiltInEntry] = &[
    entry!("01-toggle-on-press.gflow"),
    entry!("02-short-long-press.gflow"),
    entry!("03-double-tap-for-a-second-button.gflow"),
    entry!("04-hold-to-repeat-a-key.gflow"),
    entry!("05-mode-shift.gflow"),
    entry!("06-cycle-through-modes.gflow"),
    entry!("07-axis-curve-gentle-center.gflow"),
    entry!("08-throttle-detents.gflow"),
    entry!("09-two-stage-trigger.gflow"),
];
