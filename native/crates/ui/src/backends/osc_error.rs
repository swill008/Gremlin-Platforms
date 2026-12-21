// SPDX-License-Identifier: GPL-3.0-only

//! How a failed OSC owner call reads in the log (the Feedback, Server and Monitor backends).
//!
//! The owner's [`OscError`] says whether a number could not be made a whole number
//! ([`OscError::Overflow`]) or a hook or the store failed ([`OscError::Hook`]). The log names
//! the first by what happened ("bad value: ...") and no longer by an error class name (user
//! 2026-12-21, question 13 a). Nothing here reaches the screen.

use gremlin_core::osc_files::OscError;

/// The words the log gets after `<slot> raised: `.
pub(crate) fn log_text(error: &OscError) -> String {
    match error {
        OscError::Overflow(why) => format!("bad value: {why}"),
        OscError::Hook(why) => why.clone(),
    }
}
