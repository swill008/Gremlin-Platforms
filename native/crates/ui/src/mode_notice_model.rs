// SPDX-License-Identifier: GPL-3.0-only

//! `ModeNotice`: the one object the mode badge binds to (04 S102, 07 S165, D-04-MODE-NOTICE;
//! `ModeBadge.qml`, `import Gremlin.Backend`). Every `ModeNotice {}` the windows make shows the
//! same state: the program-wide [`State`] below, which the run owner sets through [`publish`]
//! (a mode change: the mode's name, whether a Temporary change holds it, the ready-made pill
//! text from `mode_notice::pill_text`) and [`set_running`] (a profile runs or not). The pill
//! shows for [`PILL_MS`] after each change and not at all at Run start (`publish` with an
//! empty pill text); a newer change restarts the 1.5 s, the older timer's end is ignored.
//!
//! Setters may be called from any thread: each live object is told on the Qt thread.

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, mode_name)]
        #[qproperty(bool, held)]
        #[qproperty(QString, pill_text)]
        #[qproperty(bool, pill_shown)]
        #[qproperty(bool, running)]
        type ModeNotice = super::ModeNoticeRust;
    }

    impl cxx_qt::Threading for ModeNotice {}
    impl cxx_qt::Initialize for ModeNotice {}
}

use std::pin::Pin;
use std::sync::Mutex;
use std::time::Duration;

use cxx_qt::Threading;
use cxx_qt_lib::QString;
use gremlin_core::sync::lock;

/// How long the pill shows after a change.
pub const PILL_MS: u64 = 1500;

/// What every `ModeNotice` shows.
#[derive(Clone, Default)]
struct State {
    mode_name: String,
    held: bool,
    pill_text: String,
    pill_shown: bool,
    running: bool,
    /// Counts the changes: a pill timer only clears the pill of the change that started it.
    generation: u64,
}

static STATE: Mutex<State> = Mutex::new(State {
    mode_name: String::new(),
    held: false,
    pill_text: String::new(),
    pill_shown: false,
    running: false,
    generation: 0,
});

/// Handles to the objects that exist (a handle fails once its object is deleted).
static LIVE: Mutex<Vec<cxx_qt::CxxQtThread<qobject::ModeNotice>>> = Mutex::new(Vec::new());

/// Tells every live object the current state, on the Qt thread.
fn broadcast() {
    let state = lock(&STATE).clone();
    lock(&LIVE).retain(|handle| {
        let state = state.clone();
        handle.queue(move |notice| notice.show(&state)).is_ok()
    });
}

/// A mode changed (any thread): the new mode, whether a Temporary change holds it, and the
/// pill's text (`mode_notice::pill_text`; empty at Run start: no pill).
pub fn publish(mode_name: &str, held: bool, pill_text: &str) {
    let generation = {
        let mut state = lock(&STATE);
        state.generation += 1;
        state.mode_name = mode_name.to_owned();
        state.held = held;
        state.pill_text = pill_text.to_owned();
        state.pill_shown = !pill_text.is_empty();
        state.generation
    };
    broadcast();
    if !pill_text.is_empty() {
        // A failed start only leaves the pill up until the next change; nothing else depends on it.
        let _ = gremlin_core::threads::global().timer(
            "mode-pill",
            Duration::from_millis(PILL_MS),
            move || {
                {
                    let mut state = lock(&STATE);
                    if state.generation != generation {
                        return;
                    }
                    state.pill_shown = false;
                }
                broadcast();
            },
        );
    }
}

/// A profile runs or stops (any thread). Stopping ends the pill and the held mark.
pub fn set_running(running: bool) {
    {
        let mut state = lock(&STATE);
        state.running = running;
        if !running {
            state.generation += 1;
            state.pill_shown = false;
            state.held = false;
        }
    }
    broadcast();
}

#[derive(Default)]
pub struct ModeNoticeRust {
    mode_name: QString,
    held: bool,
    pill_text: QString,
    pill_shown: bool,
    running: bool,
}

impl cxx_qt::Initialize for qobject::ModeNotice {
    fn initialize(mut self: Pin<&mut Self>) {
        lock(&LIVE).push(self.qt_thread());
        let state = lock(&STATE).clone();
        self.as_mut().show(&state);
    }
}

impl qobject::ModeNotice {
    fn show(mut self: Pin<&mut Self>, state: &State) {
        self.as_mut()
            .set_mode_name(QString::from(state.mode_name.as_str()));
        self.as_mut().set_held(state.held);
        self.as_mut()
            .set_pill_text(QString::from(state.pill_text.as_str()));
        self.as_mut().set_pill_shown(state.pill_shown);
        self.as_mut().set_running(state.running);
    }
}
