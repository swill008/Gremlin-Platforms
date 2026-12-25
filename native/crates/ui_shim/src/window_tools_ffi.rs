// SPDX-License-Identifier: GPL-3.0-only

//! The control API's window tools, Qt half (13 S38-S45, D-RUST-J-WINDOW-TOOLS): the bridge to
//! `src/window_tools.cpp`. Windows and items cross as pointer-sized integers / walk ids, each
//! checked on the C++ side before use; a window picture comes back as `cxx_qt_lib::QImage`. The
//! rules (naming, picking, key names, answers) are in `gremlin_ui::window_plumbing::tools`; both
//! programs call them. Main (Qt) thread only.

#[cxx_qt::bridge(namespace = "gremlin_window_tools")]
pub mod ffi {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qimage.h");
        #[namespace = ""]
        type QImage = cxx_qt_lib::QImage;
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
        /// `wait.idle`: shown file or folder dialogs the watch hasn't answered yet.
        fn dialogs_pending() -> usize;
        /// `window.close`: closes the window; true when it is still shown afterwards.
        fn close_window(window: usize) -> bool;
        /// The titles of the shown windows with unsaved edits, as a JSON array (`program.exit`).
        fn unsaved_windows_json() -> String;
        /// Why the shown windows can't let the program end now (their `busyReason()`
        /// sentences), as a JSON array (`program.exit`, 13 S61).
        fn busy_windows_json() -> String;
        /// `window.press`: holds item `id` (last walk) for a queued click; its handle.
        fn hold_item(id: i32) -> i32;
        /// Clicks a held item (its handle is used up); false when it is gone.
        fn click_held(held: i32) -> bool;
        /// The item's text as JSON `[text]`, "null" when the item is gone.
        fn field_text(id: i32) -> String;
        /// `window.type`: selects all and types the text as key events.
        fn type_keys(id: i32, text: &str);
        /// Puts the field's text back.
        fn set_text(id: i32, text: &str);
        /// Finishes the edit (a spin box also takes Enter).
        fn finish_edit(id: i32, in_spin_box: bool);
        /// `QFileInfo(path).absoluteDir()`: "1" or "0" (it exists), then the folder.
        fn folder_of(path: &str) -> String;
        /// `window.screenshot`: "null", "nosave" or "<width>x<height>".
        fn grab_window(window: usize, path: &str) -> String;
        /// Save Diagnostics' window picture: `grab_window`'s grab kept in memory (nothing
        /// saved), a null picture when the window is gone. The picture may go to another
        /// thread to be encoded.
        fn grab_window_image(window: usize) -> QImage;
        /// `window.screenshot` with an item: the window grab cropped to the rectangle:
        /// "null", "nosave", "empty" or "<width>x<height>".
        fn grab_window_rect(
            window: usize,
            path: &str,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
        ) -> String;
        /// `window.scroll` on flickable `id` (last walk): JSON, see the header.
        fn scroll_item(id: i32, mode: i32, amount: f64, target: i32) -> String;
        /// `menu.read`: the QML Menu called `name` as JSON, "null" for none.
        fn menu_read(window: usize, name: &str) -> String;
        /// The QML file the window was made from, "" when unknown.
        fn window_source(window: usize) -> String;
        /// The `chartJson` of the window's one `FlowEditor` object, "" when it has none.
        fn flow_chart_json(window: usize) -> String;
        /// `test.animations`: finish running QML animations before each walk (test mode).
        fn animations_set(off: bool);
        /// Whether any of Qt's own menu, combo or tooltip effects is on.
        fn ui_effects_enabled() -> bool;
        /// `help.get` / `help.search`: the Help book as JSON, `{"error"}` when it did not load.
        fn help_book_json(qml_root: &str) -> String;
        /// `screens.list`: every screen as JSON [{"name","x","y","width","height","scale",
        /// "refresh","primary"}].
        fn screens_json() -> String;
        /// `window.move`: moves the window's top-left corner; false when it is gone.
        fn move_window(window: usize, x: i32, y: i32) -> bool;
        /// `window.state`: 0 hide, 1 normal, 2 minimize, 3 maximize; false when it is gone.
        fn set_window_state(window: usize, state: i32) -> bool;
    }

    extern "Rust" {
        /// The next queued dialog answer for a dialog of `kind`: a path, or "\u{1}" to
        /// cancel (also when none is queued, which is logged).
        fn take_dialog_answer(kind: &str) -> String;
    }
}

pub use ffi::{
    activate, animations_set, busy_windows_json, click_held, clipboard_set_text, clipboard_text,
    close_window, dialog_watch_install, dialogs_pending, field_text, finish_edit, fire_timers,
    flow_chart_json, focus_item, focused_id, folder_of, grab_window, grab_window_image,
    grab_window_rect, help_book_json, hold_item, items_json, key, menu_read, mouse, move_window,
    platform_name, resize, screens_json, scroll_item, set_text, set_value, set_window_state,
    type_keys, ui_effects_enabled, unsaved_windows_json, window_geometry, window_source,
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

#[cfg(test)]
mod tests;
