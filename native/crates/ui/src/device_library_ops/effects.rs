// SPDX-License-Identifier: GPL-3.0-only

//! What the host does after a state change ([`Effect`]) and what `_now` did before its step
//! ([`Now`]).

use serde_json::Value;

use super::work::Job;

/// What the host does after a state change, in order.
#[derive(Debug, Clone)]
pub enum Effect {
    Changed,
    /// The list's data was read again (`revision` rose).
    RevisionChanged,
    /// The status line's text changed (the counts, the size).
    StatusChanged,
    BusyChanged,
    StepsChanged,
    PlanningChanged,
    /// `result(map)`.
    Result(Value),
    /// Run on the Qt thread at the next turn of the event loop ([`super::run_main`]).
    Main(Job),
    /// Run on a program thread; its value comes back to [`super::finish`] on the Qt thread.
    Thread(Job),
    /// (Re)start a plan's timer: after `delay_ms` ([`super::PLAN_SETTLE_MS`] for a plan, 0 for a
    /// read), [`super::plan_timeout`].
    PlanTimer {
        op: String,
        generation: u64,
        delay_ms: u64,
    },
    /// After [`super::GROUP_LIMIT_MS`], [`super::group_timeout`].
    GroupTimer {
        token: String,
    },
    /// Measure the Library's size on a program thread ([`super::measure`]), then [`super::take_size`].
    Measure,
}

/// What `_now` did before its step.
#[derive(Debug)]
pub enum Now {
    /// Refused (a change runs, an empty name): its Result went out.
    Refused,
    /// Ran from `since`, with this Result to send after the step and the refresh.
    Ran(f64, Value),
}
