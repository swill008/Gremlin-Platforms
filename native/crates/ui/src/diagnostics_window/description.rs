// SPDX-License-Identifier: GPL-3.0-only

//! The Save Diagnostics dialog's "Please describe your issue here" box (01 S253): its text is
//! kept at once (a save takes it as it is) and checked again (README.txt holds it, 01 S240) once
//! the typing pauses for [`TYPING_PAUSE`], not on every key. No Qt: the pause is a
//! `gremlin_core::threads` timer, and the model queues its end back to its own thread.

use std::time::Duration;

use gremlin_core::threads::TimerHandle;

/// How long the description must stay unchanged before it is checked.
pub const TYPING_PAUSE: Duration = Duration::from_millis(700);

/// The description and the pause after the last change.
#[derive(Default)]
pub struct Description {
    text: String,
    pause: Option<TimerHandle>,
}

impl Description {
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The box's text changed: it is kept at once, and the pause starts again; `paused` runs (on
    /// the timer's thread) once the text has stayed the same for [`TYPING_PAUSE`]. The same text
    /// starts nothing and returns false.
    pub fn set(&mut self, text: &str, paused: impl FnOnce() + Send + 'static) -> bool {
        if self.text == text {
            return false;
        }
        text.clone_into(&mut self.text);
        if let Some(pause) = self.pause.take() {
            pause.cancel();
        }
        match gremlin_core::threads::timer("Diagnostics description", TYPING_PAUSE, paused) {
            Ok(pause) => self.pause = Some(pause),
            Err(e) => log::error!("Diagnostics: the description's pause didn't start: {e}"),
        }
        true
    }

    /// The pause ran out (told on the model's thread).
    pub fn settled(&mut self) {
        self.pause = None;
    }
}

impl Drop for Description {
    fn drop(&mut self) {
        // The window went away while the person typed: no check follows.
        if let Some(pause) = self.pause.take() {
            pause.cancel();
        }
    }
}
