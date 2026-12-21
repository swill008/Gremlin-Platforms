// SPDX-License-Identifier: GPL-3.0-only

//! Why a control's mappings can't be read (`chips::maps_of`, `chips::mapped_rows`): a map
//! target that is not one of the kinds the chips know. Nothing shows it on screen; the caller
//! drops the chip's rows.
//!
//! Replaced the text-less Python-style `PyError` on 2026-12-21 (user, question 13 a).

use std::fmt;

/// What was wrong with a map target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChipsError {
    /// A vJoy target whose control type is not one of the seven the program has.
    UnknownControlType,
    /// A target that is neither a vJoy control nor an Xbox pad.
    NotAMapTarget,
}

impl fmt::Display for ChipsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ChipsError::UnknownControlType => "unknown control type: not one of the known types",
            ChipsError::NotAMapTarget => "not a map target: not a vJoy control or Xbox pad",
        })
    }
}
