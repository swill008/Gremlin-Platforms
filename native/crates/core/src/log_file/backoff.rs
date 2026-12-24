// SPDX-License-Identifier: GPL-3.0-only

//! The wait after a refused rotation (01 S249), one owner for every writer on
//! [`rotate`](super::rotate): when a log can't be moved aside (another program holds it open, a
//! copy is in the way), its writer keeps writing the log and tries again [`RETRY`] later, never
//! at every line.

use std::io;
use std::time::Duration;

/// How long a writer waits after a refused rotation before it tries again.
pub const RETRY: Duration = Duration::from_secs(5);

/// One writer's wait after a refused rotation. The times are its clock's `monotonic()` readings,
/// passed in, so a test needs no timer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RotateRetry {
    /// When the last rotation was refused; none: it went through, or none was tried yet.
    failed_at: Option<Duration>,
}

impl RotateRetry {
    /// Whether a rotation may be tried at `now`: none was refused, or [`RETRY`] has passed since.
    /// A time read before the refusal (another thread's line) waits too.
    pub fn may_try(&self, now: Duration) -> bool {
        self.failed_at
            .is_none_or(|at| now.saturating_sub(at) >= RETRY)
    }

    /// Notes how the rotation tried at `now` went: refused, the next try waits [`RETRY`]; went
    /// through, there is no wait.
    pub fn tried(&mut self, outcome: &io::Result<()>, now: Duration) {
        self.failed_at = outcome.is_err().then_some(now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Fails on the old code: there was no wait; every writer tried a refused rotation again at
    // its next line.
    #[test]
    fn a_refused_rotation_is_not_tried_again_for_five_seconds() {
        let second = Duration::from_secs(1);
        let at = Duration::from_secs(100);
        let refused: io::Result<()> = Err(io::Error::from(io::ErrorKind::PermissionDenied));
        let mut retry = RotateRetry::default();
        assert!(retry.may_try(Duration::ZERO), "nothing refused yet");
        retry.tried(&refused, at);
        assert!(!retry.may_try(at));
        assert!(!retry.may_try(at + 4 * second));
        assert!(
            !retry.may_try(at - second),
            "a time read before the refusal"
        );
        assert!(retry.may_try(at + RETRY));
        assert_eq!(RETRY, 5 * second);
        // Refused again: the wait starts again from that try.
        retry.tried(&refused, at + RETRY);
        assert!(!retry.may_try(at + RETRY + 4 * second));
        // Through: the next rotation is tried at once.
        retry.tried(&Ok(()), at + 2 * RETRY);
        assert!(retry.may_try(at + 2 * RETRY));
        assert_eq!(retry, RotateRetry::default());
    }
}
