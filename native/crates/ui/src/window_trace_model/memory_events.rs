// SPDX-License-Identifier: GPL-3.0-only

//! Memory events from the windows, pages and tray (01 S215, S218; build-now contract 4.4): QML
//! and C++ name an event by its key ("window-opened", "page-loaded", "release", "tray-in"...), the
//! tracer writes the line. "window-closed" is held until the memory release the close asked for
//! has run, so its line comes after the release (decision 12); a skipped release drops it.

use std::sync::Mutex;

use gremlin_core::trace_memory::{self, MemoryEvent};

use super::trim::{Trim, TRIM};

/// Closes held at most (a release that never comes cannot grow this).
const HELD_MAX: usize = 16;

/// The labels of windows closed whose memory release has not run yet.
#[derive(Default)]
pub(super) struct HeldCloses(Vec<String>);

impl HeldCloses {
    fn hold(&mut self, label: &str) {
        if self.0.len() == HELD_MAX {
            self.0.remove(0);
        }
        self.0.push(label.to_owned());
    }

    fn take(&mut self) -> Vec<String> {
        std::mem::take(&mut self.0)
    }
}

static HELD: Mutex<HeldCloses> = Mutex::new(HeldCloses(Vec::new()));

fn held() -> std::sync::MutexGuard<'static, HeldCloses> {
    HELD.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// One event by key. `tracing` is whether the tracer is on (an off tracer keeps nothing, not even
/// a held close); `emit` writes a line. An unknown key does nothing.
fn dispatch(
    held: &mut HeldCloses,
    tracing: bool,
    kind: &str,
    label: &str,
    emit: &mut dyn FnMut(MemoryEvent, &str),
) {
    if !tracing {
        return;
    }
    if kind == MemoryEvent::WindowClosed.key() {
        held.hold(label);
    } else if let Some(event) = MemoryEvent::from_key(kind) {
        emit(event, label);
    }
}

/// The release the close asked for ran (`released`) or was skipped: the held closes are written
/// after it, or dropped.
fn after_release(held: &mut HeldCloses, released: bool, emit: &mut dyn FnMut(MemoryEvent, &str)) {
    let labels = held.take();
    if released {
        for label in labels {
            emit(MemoryEvent::WindowClosed, &label);
        }
    }
}

/// One event by key, as [`dispatch`], and a tool window's close also asks `trim` (01 S232) to
/// trim after the release it asked for; that is not a trace line, so it does not wait for tracing.
fn note_event(
    trim: &Trim,
    held: &mut HeldCloses,
    tracing: bool,
    kind: &str,
    label: &str,
    emit: &mut dyn FnMut(MemoryEvent, &str),
) {
    if kind == MemoryEvent::WindowClosed.key() {
        trim.closed();
    }
    dispatch(held, tracing, kind, label, emit);
}

/// The release ran or was skipped: the held closes are written after it, or dropped, and then
/// `trim_call` is made once when a close asked for the release and the flag is on.
fn finish_release(
    trim: &Trim,
    held: &mut HeldCloses,
    released: bool,
    emit: &mut dyn FnMut(MemoryEvent, &str),
    trim_call: &mut dyn FnMut(),
) {
    after_release(held, released, emit);
    trim.after_release(released, trim_call);
}

/// The QML slot `memoryEvent(kind, label)` and the C++ calls.
pub(super) fn raise(kind: &str, label: &str) {
    let tracing = gremlin_core::trace::global().enabled();
    note_event(
        &TRIM,
        &mut held(),
        tracing,
        kind,
        label,
        &mut trace_memory::event,
    );
}

/// The timer's memory release finished: `released` is its answer.
pub(super) fn release_finished(released: bool) {
    release_in(
        &HELD,
        &TRIM,
        released,
        &mut trace_memory::event,
        &mut super::trim_working_set,
    );
}

/// [`finish_release`] with the held closes locked only while their lines are written: the
/// working-set trim (a slow system call) is made after the guard is let go (01 S232).
fn release_in(
    held: &Mutex<HeldCloses>,
    trim: &Trim,
    released: bool,
    emit: &mut dyn FnMut(MemoryEvent, &str),
    trim_call: &mut dyn FnMut(),
) {
    let mut trim_now = false;
    {
        let mut guard = held
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        finish_release(trim, &mut guard, released, emit, &mut || trim_now = true);
    }
    if trim_now {
        trim_call();
    }
}

#[cfg(test)]
mod tests;
