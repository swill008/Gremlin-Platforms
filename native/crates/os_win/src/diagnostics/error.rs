// SPDX-License-Identifier: GPL-3.0-only

//! The error a diagnostics read gives (a device or module list, a window state, a profile's
//! text): what happened, in the program's own words. It is written into the diagnostics
//! zip's files (`devicesError`, `window-state.txt`) as `<what>: <detail>`; it is not shown on
//! screen.
//!
//! Replaced the Python-style `PyError` (a class name such as `RuntimeError` and its text) on
//! 2026-12-21 (user, question 13 a).

use std::fmt;

/// What went wrong in a diagnostics read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiagError {
    /// A part the read needs is not set up (the window trace before it is installed).
    NotSetUp(String),
    /// The read failed, with its own message.
    Failed(String),
}

impl fmt::Display for DiagError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DiagError::NotSetUp(d) => write!(f, "not set up: {d}"),
            DiagError::Failed(d) => write!(f, "failed: {d}"),
        }
    }
}
