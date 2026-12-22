// SPDX-License-Identifier: GPL-3.0-only

//! The counters behind `threads.list` (01 S235): each repeating timer's runs and overruns, and
//! the last threads that ended. A few atomic adds per timer run; no file, no thread.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use time::format_description::well_known::Rfc3339;
use time::OffsetDateTime;

/// How many ended threads are kept (the newest).
pub const ENDED_KEPT: usize = 20;

/// One repeating timer's counts. A run that took longer than the timer's period is an overrun.
#[derive(Debug, Default)]
pub(super) struct TimerCounts {
    runs: AtomicU64,
    overruns: AtomicU64,
}

impl TimerCounts {
    /// Notes one run of the timer's function that took `took`.
    pub(super) fn record(&self, took: Duration, period: Duration) {
        self.runs.fetch_add(1, Ordering::Relaxed);
        if took > period {
            self.overruns.fetch_add(1, Ordering::Relaxed);
        }
    }

    pub(super) fn runs(&self) -> u64 {
        self.runs.load(Ordering::Relaxed)
    }

    pub(super) fn overruns(&self) -> u64 {
        self.overruns.load(Ordering::Relaxed)
    }
}

/// A repeating timer and how it has run (`threads.list` `timers`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimerInfo {
    /// The name without the thread prefix.
    pub name: String,
    pub runs: u64,
    pub overruns: u64,
}

/// Why a thread ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndReason {
    Ended,
    Panicked,
}

impl EndReason {
    /// The word `threads.list` shows.
    pub fn as_str(self) -> &'static str {
        match self {
            EndReason::Ended => "ended",
            EndReason::Panicked => "panicked",
        }
    }
}

/// A thread that has ended (`threads.list` `ended`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EndedThread {
    /// The name without the thread prefix.
    pub name: String,
    pub reason: EndReason,
    /// When it ended, as UTC `YYYY-MM-DDTHH:MM:SSZ`-style text (RFC 3339).
    pub at: String,
}

/// `time` as RFC 3339 text (empty if it cannot be shown).
pub(super) fn rfc3339(time: SystemTime) -> String {
    OffsetDateTime::from(time)
        .format(&Rfc3339)
        .unwrap_or_default()
}
