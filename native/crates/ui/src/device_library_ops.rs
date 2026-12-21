// SPDX-License-Identifier: GPL-3.0-only

//! Tools > Device Library (10): the model's changes, plans and steps. Moved from
//! `gremlin/ui/device_library_model.py` (`_now`, `_start`, `_finish`, `_emit_done`, `_plan`,
//! `_run_plan`, `_take_plan`, `_measure`, `_take_size`, `_take_step`, `_grouped`, `_removing`,
//! `beginRemove`, `_end`) and `gremlin/library_undo.py` (`Steps`). No Qt: the cxx-qt model
//! ([`crate::device_library_model`]) is a [`Host`]; the tests drive one with a virtual clock.
//!
//! Threads (section 6, program thread rules), as in Python:
//! - [`Ops`] lives on the Qt thread, in a `RefCell` the host hands out. Its methods call the
//!   [`Backend`] for quick reads and writes (the list, a rename) and say what the host is to
//!   do next as [`Effect`]s: signals, a change to run, a timer. The host performs them after
//!   the borrow ends, so a QML handler that calls back finds the state free.
//! - A change that reaches what the main thread owns (`main=True`) is a [`Job`] the host runs
//!   at the next turn of the Qt event loop ([`run_main`]) inside `library_profiles.responsive()`,
//!   whose file work keeps the event loop going: nothing is borrowed while it runs, so whatever
//!   the event loop delivers meanwhile (a timer, a slot) finds the state free too. Its end
//!   ([`finish`]) runs at once, still inside responsive(), as Python's direct `_done` did.
//! - Work that reads nothing the main thread owns (the saved profiles' scan, the size measure)
//!   runs on a program thread (`gremlin_core::threads`); its value is queued back to the Qt
//!   thread. The backend takes the GIL only around each Python call; no Rust lock is held
//!   while Python runs ([`Steps`] lets go of its lock before a step runs).
//! - Plans wait [`PLAN_SETTLE_MS`] for the ticks to settle (one timer per plan op, restarted by
//!   each ask; a generation number drops a stale tick), run on the Qt thread inside
//!   responsive(), and never while a change runs: [`finish`] runs the ones that waited.

pub use crate::device_library_window::{GROUP_LIMIT_MS, PLAN_SETTLE_MS};

mod backend;
mod effects;
mod error;
mod host;
mod ops;
mod reads;
mod steps;
mod work;

pub use backend::{
    clean_settings, export_dest, moves, py_int_strict, raised, Backend, Failure, Logger,
    STICK_GONE_TEXT,
};
pub use effects::{Effect, Now};
pub use error::LibraryError;
pub use host::{
    finish, group_timeout, measure, now, plan_timeout, refresh, refresh_stale, run_main, run_plan,
    take_size, with, Host,
};
pub use ops::{Action, Ops};
pub use reads::BackendReads;
pub use steps::{history_cleared, Own, Steps};
pub use work::{call, grouped, Job, PlanJob, Work};

#[cfg(test)]
mod tests;
