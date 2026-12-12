// SPDX-License-Identifier: GPL-3.0-only

//! The control API's window tools, Qt half (13 S38-S45, D-RUST-J-WINDOW-TOOLS): the bridge to
//! `src/window_tools.cpp`. Windows and items cross as pointer-sized integers / walk ids, each
//! checked on the C++ side before use. The rules (naming, picking, key names, answers) are in
//! `gremlin_ui::window_plumbing::tools`; both programs call them. Main (Qt) thread only.

#[cxx_qt::bridge(namespace = "gremlin_window_tools")]
pub mod ffi {
    unsafe extern "C++" {
        include!("gremlin_window_tools_shim.h");

        /// The QQuickWindows as JSON [{"ptr", "title", "visible", "main"}].
        fn windows_json() -> String;
        /// The window's shown item tree with the details, "null" when gone.
        fn items_json(window: usize) -> String;
        /// {"x","y","width","height"} of the window, "null" when gone.
        fn window_geometry(window: usize) -> String;
        /// The last walk's id of the window's active focus item, -1 for none.
        fn focused_id(window: usize) -> i32;
        /// Makes the window the active one.
        fn activate(window: usize);
        /// Gives item `id` (last walk) the keyboard focus; false when gone.
        fn focus_item(id: i32) -> bool;
        /// One key press or release into the window.
        fn key(window: usize, key: i32, modifiers: i32, text: &str, press: bool);
        /// One mouse event (kind 0 press, 1 release, 2 move; button 1/2/4; held: buttons down).
        fn mouse(window: usize, kind: i32, x: f64, y: f64, button: i32, held: i32, gap_ms: i32);
        /// Resizes the window; "<w>x<h>" afterwards, "null" when gone.
        fn resize(window: usize, width: i32, height: i32) -> String;
        /// window.set's step (kind 1 combo, 2 spin, 3 slider, 4 tab bar): JSON.
        fn set_value(id: i32, kind: i32, text: &str, number: f64, by_index: bool) -> String;
        /// `QGuiApplication::platformName()`.
        fn platform_name() -> String;
        /// The clipboard's text; false (untouched) unless the platform is off-screen.
        fn clipboard_text(out: &mut String) -> bool;
        /// Sets the clipboard's text; false (untouched) unless the platform is off-screen.
        fn clipboard_set_text(text: &str) -> bool;
        /// `test.fire_timers`: running QML Timers under the window fired (-1: window gone).
        fn fire_timers(window: usize, name: &str) -> i32;
        /// `test.answer_dialog`: answers each shown QML file or folder dialog (test mode).
        fn dialog_watch_install();
    }

    extern "Rust" {
        /// The next queued dialog answer for a dialog of `kind`: a path, or "\u{1}" to
        /// cancel (also when none is queued, which is logged).
        fn take_dialog_answer(kind: &str) -> String;
    }
}

pub use ffi::{
    activate, clipboard_set_text, clipboard_text, dialog_watch_install, fire_timers, focus_item,
    focused_id, items_json, key, mouse, platform_name, resize, set_value, window_geometry,
    windows_json,
};

use std::collections::VecDeque;
use std::sync::Mutex;

/// `test.answer_dialog`'s queue (13 S48): `Some(path)` or `None` (cancel), oldest first.
static ANSWERS: Mutex<VecDeque<Option<String>>> = Mutex::new(VecDeque::new());

/// Queues the answer for the next file, folder or print dialog the program opens.
pub fn push_dialog_answer(answer: Option<String>) {
    ANSWERS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .push_back(answer);
}

/// The next answer for a dialog of `kind` ("file", "folder", "print"): `Some(path)`, or
/// None to cancel; with none queued the dialog is cancelled and that is logged.
pub fn next_dialog_answer(kind: &str) -> Option<String> {
    let queued = ANSWERS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .pop_front();
    match queued {
        Some(answer) => answer,
        None => {
            log::warn!(
                target: "system",
                "Test mode: a {kind} dialog was cancelled; no answer was waiting."
            );
            None
        }
    }
}

fn take_dialog_answer(kind: &str) -> String {
    next_dialog_answer(kind).unwrap_or_else(|| "\u{1}".to_owned())
}
