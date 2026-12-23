// SPDX-License-Identifier: GPL-3.0-only

//! The answer a queued Run or Stop owes the window (06 S102, THR-QUICK-STOP). The window
//! counts the Run and Stop commands it queued and waits for one answer each; a job that ended
//! without its answer (a panic, which the input thread catches and logs) would leave that
//! count high for good and the Run indicator would stop following the real state. So the job
//! makes its [`Answer`] first, and the answer is sent when it goes out of scope, however the
//! job ends.

use gremlin_core::sync::lock;

use super::super::Engine;

/// The start's error when the job ended before it finished (a panic on the input thread).
pub(super) const START_ENDED: &str = "The profile ended with an internal error (see the log).";

enum Owed {
    /// `on_run_started(ok, error)`: until the start finished, a failure with [`START_ENDED`]
    /// (a start that panics after the Run was marked running did not start well); after it,
    /// `ok` is whether the Run is going and the error is the start's.
    Started(Option<String>),
    /// `on_run_stopped()`.
    Stopped,
}

/// Sends its answer to the window when dropped (posted to the main thread).
pub(super) struct Answer<'a> {
    engine: &'a Engine,
    owed: Owed,
}

impl<'a> Answer<'a> {
    /// A Run's answer; until [`Answer::finished`], a failure that says [`START_ENDED`].
    pub(super) fn started(engine: &'a Engine) -> Self {
        Self {
            engine,
            owed: Owed::Started(None),
        }
    }

    /// A Stop's answer.
    pub(super) fn stopped(engine: &'a Engine) -> Self {
        Self {
            engine,
            owed: Owed::Stopped,
        }
    }

    /// The start ran to its end; `error` is what it reports when the Run is not going
    /// (ignored when it is).
    pub(super) fn finished(&mut self, error: String) {
        if let Owed::Started(slot) = &mut self.owed {
            *slot = Some(error);
        }
    }
}

impl Drop for Answer<'_> {
    fn drop(&mut self) {
        match &mut self.owed {
            Owed::Stopped => self.engine.tell(|events| events.on_run_stopped()),
            Owed::Started(finished) => {
                let (ok, error) = match finished.take() {
                    None => (false, START_ENDED.to_owned()),
                    Some(error) => {
                        let ok = lock(&self.engine.state).running;
                        (ok, if ok { String::new() } else { error })
                    }
                };
                self.engine
                    .tell(move |events| events.on_run_started(ok, &error));
            }
        }
    }
}
