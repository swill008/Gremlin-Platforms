// SPDX-License-Identifier: GPL-3.0-only

//! The Trace tab's Redraws row (01 S226), wired: Qt's frame signals are connected only while the
//! row is on (Tracing on and Redraws selected). A tracer hook tells the window thread
//! (`gremlin_ui::frame_counter::follow`) each time that changes, and nothing in between; when it
//! goes off the kept counts are dropped (`gremlin_core::trace_frames`).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use gremlin_core::trace::{Row, Tracer};
use gremlin_core::trace_frames::{self, Frames};

/// What turns the frame signals on and off: Qt's on the window thread, a fake in tests.
type Follow = Arc<dyn Fn(bool) + Send + Sync>;

/// `frame_counter::follow` on the window thread (posted when the change is made on another).
#[cfg(feature = "qt")]
fn qt_follow() -> Follow {
    use gremlin_core::notices::MainThread;
    Arc::new(|on: bool| {
        let main = gremlin_ui::main_thread_qt::QtMainThread;
        if main.is_main() {
            gremlin_ui::frame_counter::follow(on);
        } else {
            main.post(Box::new(move || {
                gremlin_ui::frame_counter::follow(on);
            }));
        }
    })
}

#[cfg(not(feature = "qt"))]
fn qt_follow() -> Follow {
    Arc::new(|_on: bool| {})
}

/// Follows the tracer's Redraws row. Once, after the application exists.
pub(crate) fn wire(tracer: &Tracer) {
    wire_with(tracer, trace_frames::global().clone(), qt_follow());
}

fn wire_with(tracer: &Tracer, frames: Frames, follow: Follow) {
    let following = Arc::new(AtomicBool::new(false));
    let check: Arc<dyn Fn() + Send + Sync> = {
        let tracer = tracer.clone();
        Arc::new(move || {
            let on = tracer.row_on(Row::Redraws);
            if following.swap(on, Ordering::AcqRel) == on {
                return;
            }
            if !on {
                frames.forget();
            }
            follow(on);
        })
    };
    let hook = Arc::clone(&check);
    tracer.on_change(move || hook());
    // Kept on after a restart: the row may be on already.
    check();
}

#[cfg(test)]
mod tests;
