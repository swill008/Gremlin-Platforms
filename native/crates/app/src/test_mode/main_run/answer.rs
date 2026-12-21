// SPDX-License-Identifier: GPL-3.0-only

//! The answer a queued Run or Stop owes the window (06 S102, THR-QUICK-STOP). The window
//! counts the Run and Stop commands it queued and waits for one answer each; a job that ended
//! without its answer (a panic, which the input thread catches and logs) would leave that
//! count high for good and the Run indicator would stop following the real state. So the job
//! makes its [`Answer`] first, and the answer is sent when it goes out of scope, however the
//! job ends.

use gremlin_core::sync::lock;

use super::super::Engine;

/// The start's error when the job ended before it said (a panic on the input thread).
const START_ENDED: &str = "The start ended with an internal error (see the log).";

enum Owed {
    /// `on_run_started(ok, error)`: `ok` is whether the Run is going when the job ends.
    Started(String),
    /// `on_run_stopped()`.
    Stopped,
}

/// Sends its answer to the window when dropped (posted to the main thread).
pub(super) struct Answer<'a> {
    engine: &'a Engine,
    owed: Owed,
}

impl<'a> Answer<'a> {
    /// A Run's answer; until [`Answer::set_error`], a failed one says [`START_ENDED`].
    pub(super) fn started(engine: &'a Engine) -> Self {
        Self {
            engine,
            owed: Owed::Started(START_ENDED.to_owned()),
        }
    }

    /// A Stop's answer.
    pub(super) fn stopped(engine: &'a Engine) -> Self {
        Self {
            engine,
            owed: Owed::Stopped,
        }
    }

    /// The error the start reports when the Run is not going (ignored when it is).
    pub(super) fn set_error(&mut self, error: String) {
        if let Owed::Started(slot) = &mut self.owed {
            *slot = error;
        }
    }
}

impl Drop for Answer<'_> {
    fn drop(&mut self) {
        match &mut self.owed {
            Owed::Stopped => self.engine.tell(|events| events.on_run_stopped()),
            Owed::Started(error) => {
                let ok = lock(&self.engine.state).running;
                let error = if ok {
                    String::new()
                } else {
                    std::mem::take(error)
                };
                self.engine
                    .tell(move |events| events.on_run_started(ok, &error));
            }
        }
    }
}
