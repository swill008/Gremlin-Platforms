// SPDX-License-Identifier: GPL-3.0-only

//! Why a model operation did nothing: one sentence, the same words the Binding Flow Editor's
//! status bar and the control API show (16 S80; 04 S49).

/// The one sentence while the profile is running (04 S49): the running note and every refused
/// edit, Undo and Redo.
pub const PROFILE_RUNNING: &str = "The profile is running.";

/// A refused model operation; its text is the sentence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal(pub String);

impl Refusal {
    /// The profile is running (04 S49).
    pub fn running() -> Self {
        Self(PROFILE_RUNNING.to_owned())
    }

    /// Nothing is put back into a mode that is gone (04 S48): today's words of `put_input`.
    pub fn mode_not_in_profile(mode: &str) -> Self {
        Self(format!("The mode '{mode}' isn't in the profile."))
    }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Refusal {}
