// SPDX-License-Identifier: GPL-3.0-only

//! The Trace tab's System row (01 S228): while it is selected (and Tracing is on) the program
//! listens for sleep and wake, a display off or on, session lock and unlock, Remote Desktop
//! connect and disconnect, screen changes and clock jumps, and writes a SYSTEM line for each.
//! Cleared, no window, thread or registration exists: the watch is started when the row
//! turns on and dropped when it turns off. `test.power_event` and `test.display` (13 S144)
//! call [`handle`] with the event they stand for.

use std::sync::{Arc, Mutex};

use gremlin_core::sync::lock;
use gremlin_core::trace::{self, Row, Tracer};
use gremlin_core::trace_system::{line, SystemEvent};
use gremlin_os_win::system_watch::{self, SystemWatch};

/// The control column of every SYSTEM line.
const CONTROL: &str = "Program";

static WATCH: Mutex<Option<SystemWatch>> = Mutex::new(None);

/// Follows the row: starts the watch while it is on, drops it when it turns off (an
/// `on_change` hook, run on whatever thread changed the checkbox).
pub(crate) fn wire(tracer: &Tracer) {
    let reader = tracer.clone();
    tracer.on_change(move || {
        follow(reader.row_on(Row::System), &WATCH, start_watch);
    });
    // Tracing may already be on with the row saved as selected.
    follow(tracer.row_on(Row::System), &WATCH, start_watch);
}

fn start_watch() -> Result<SystemWatch, String> {
    system_watch::start(Arc::new(handle))
}

/// Starts the watch when `on` and none runs; drops it when not `on`. A failed start is
/// logged and tried again at the next change.
fn follow<W>(on: bool, slot: &Mutex<Option<W>>, start: impl FnOnce() -> Result<W, String>) {
    let mut held = lock(slot);
    if !on {
        // Dropped after the lock is released, so a slow stop never holds it.
        let old = held.take();
        drop(held);
        drop(old);
    } else if held.is_none() {
        match start() {
            Ok(watch) => *held = Some(watch),
            Err(reason) => log::warn!(target: "system", "System row: {reason}"),
        }
    }
}

/// Writes the SYSTEM line of one event (nothing unless the row is on).
pub(crate) fn handle(event: SystemEvent) {
    handle_on(trace::global(), &event);
}

fn handle_on(tracer: &Tracer, event: &SystemEvent) {
    tracer.row_line(Row::System, CONTROL, &line(event), false);
}

#[cfg(test)]
mod tests;
