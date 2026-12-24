// SPDX-License-Identifier: GPL-3.0-only

//! The Save Diagnostics dialog's "Please describe your issue here" box (01 S253): its text is
//! kept at once (a save takes it as it is) and checked again (README.txt holds it, 01 S240) once
//! the typing pauses for [`TYPING_PAUSE`], not on every key. No Qt: the pause is a
//! `gremlin_core::threads` timer ([`program_pause`]), and the model queues its end back to its own
//! thread. One pause lives at a time: a new key cancels the one before.

use std::time::Duration;

/// How long the description must stay unchanged before it is checked.
pub const TYPING_PAUSE: Duration = Duration::from_millis(700);

/// Cancels a pause that hasn't run out: its `paused` won't run.
pub type CancelPause = Box<dyn FnOnce() + Send + Sync>;

/// Starts a pause: `paused` runs after the delay (on the timer's thread) unless the answer's
/// cancel runs first; `Err` when the timer couldn't start.
pub type StartPause =
    Box<dyn Fn(Duration, Box<dyn FnOnce() + Send>) -> Result<CancelPause, String> + Send + Sync>;

/// The program's pause: a `gremlin_core::threads` timer, "Diagnostics description".
pub fn program_pause(
    delay: Duration,
    paused: Box<dyn FnOnce() + Send>,
) -> Result<CancelPause, String> {
    let timer = gremlin_core::threads::timer("Diagnostics description", delay, paused)
        .map_err(|e| e.to_string())?;
    Ok(Box::new(move || timer.cancel()))
}

/// The description and the pause after the last change.
pub struct Description {
    text: String,
    pause: Option<CancelPause>,
    start: StartPause,
}

impl Default for Description {
    /// The dialog's box: its pauses are the program's timers.
    fn default() -> Description {
        Description::with_pauses(Box::new(program_pause))
    }
}

impl Description {
    /// A box whose pauses `start` starts (a test fires them by hand).
    pub fn with_pauses(start: StartPause) -> Description {
        Description {
            text: String::new(),
            pause: None,
            start,
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// The box's text changed: it is kept at once, and the pause starts again (the one before is
    /// cancelled); `paused` runs (on the timer's thread) once the text has stayed the same for
    /// [`TYPING_PAUSE`]. The same text starts nothing and returns false.
    pub fn set(&mut self, text: &str, paused: impl FnOnce() + Send + 'static) -> bool {
        if self.text == text {
            return false;
        }
        text.clone_into(&mut self.text);
        if let Some(cancel) = self.pause.take() {
            cancel();
        }
        match (self.start)(TYPING_PAUSE, Box::new(paused)) {
            Ok(cancel) => self.pause = Some(cancel),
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
        if let Some(cancel) = self.pause.take() {
            cancel();
        }
    }
}
