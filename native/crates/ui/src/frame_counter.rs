// SPDX-License-Identifier: GPL-3.0-only

//! The Redraws row's Qt part (01 S226): Qt's frame signals and window input, connected only while
//! the row is on. The Qt part is `src/frame_counter.cpp` (feature `qt_base`); the counts are
//! `gremlin_core::trace_frames`. The program turns it on and off on the window thread
//! (`app/src/frames_wiring.rs`).

// cxx-qt's generated bridge code holds `unsafe` blocks and `extern` blocks; this file has no
// hand-written unsafe.
#![allow(unsafe_code)]

use cxx_qt_lib::QString;

#[cxx_qt::bridge]
mod ffi {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("gremlin_ui_frame_counter.h");

        /// Follows every window's frames and input while `on`; see the header.
        #[cxx_name = "gremlin_ui_frames_follow"]
        fn frames_follow(on: bool) -> bool;
    }

    extern "Rust" {
        /// One frame of a window (window thread).
        #[cxx_name = "gremlin_ui_frames_frame"]
        fn frame_seen(window: &QString, frame_ms: f64);
        /// Input reached a window (window thread).
        #[cxx_name = "gremlin_ui_frames_input"]
        fn input_seen(window: &QString);
    }
}

/// Connects (`on`) or disconnects every window's frame signal and input filter, windows made
/// later included while on. Window thread only. True while following.
pub fn follow(on: bool) -> bool {
    ffi::frames_follow(on)
}

fn frame_seen(window: &QString, frame_ms: f64) {
    gremlin_core::trace_frames::frame(&String::from(window), frame_ms);
}

fn input_seen(window: &QString) {
    gremlin_core::trace_frames::input_seen(&String::from(window));
}
