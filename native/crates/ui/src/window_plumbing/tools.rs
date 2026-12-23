// SPDX-License-Identifier: GPL-3.0-only

//! The control API's window tools for the screen tests (13 S38-S45, D-RUST-J-WINDOW-TOOLS):
//! `window.key`, `window.click`, `window.drag`, `window.resize`, `window.set`, the details of
//! `window.read` and `test.clipboard`. The rules (naming and picking items, key names,
//! points, answers, error texts and log lines) are here, Qt-free, over a [`Seam`]; the Qt
//! half is `gremlin_ui_shim::window_tools_ffi` (`ui_shim/src/window_tools.cpp`), reached by
//! [`qt::QtSeam`]. The program calls [`call`] with its windows. Names and errors follow
//! `windows.rs` (13 S25, S27). The parts: `tree`, `keys`, `seam`, one file per group of calls
//! (`input_calls`, `window_calls`, `popup_calls`, `find_scroll`, `wait`, `errors`), and `qt`.

use gremlin_core::json_value::truthy;
use serde_json::Value;

use super::windows as cw;
use super::windows::CallError;

mod errors;
mod find_scroll;
mod input_calls;
mod keys;
pub mod place; // 13 S142: window.move, window.state, screens.list over a PlaceSeam
mod popup_calls;
mod seam;
mod tree;
mod wait;
mod window_calls;

use errors::errors_call;
use find_scroll::{animations_call, close_all_call, find_call, scroll_call};
use input_calls::{click_call, drag_call, key_call, read_call, resize_call, set_call};
use popup_calls::{menu_call, popups_call};
use seam::done;
use window_calls::{
    clipboard_call, close_call, fire_timers_call, press_call, read_plain_call, screenshot_call,
    type_call,
};

pub use errors::{record_message, ErrorEntry, ErrorRing, BENIGN, ERROR_RING_MAX};
pub use find_scroll::FIND_LIMIT_MAX;
pub use input_calls::set_kind;
pub use keys::{parse_keys, target_of, KeyPress, Target, ALT, CTRL, META, SHIFT};
pub use seam::{Done, Seam, WinInfo};
pub use tree::{detail_rows, label, list_call, parse_tree, pick_any, Extra, Tree};
pub use wait::{wait_timeout_ms, Waiter, WAIT_DEFAULT_MS, WAIT_MAX_MS, WAIT_POLL_MS};
pub use window_calls::{open_call, Command, Commands};

/// Class bits beyond [`cw::class`], as `ui_shim/src/window_tools.cpp` sets them.
pub mod class {
    pub const COMBO_BOX: u32 = 128; // QQuickComboBox
    pub const SLIDER: u32 = 256; // QQuickSlider
    pub const TAB_BAR: u32 = 512; // QQuickTabBar
    pub const POPUP: u32 = 1024; // QQuickPopupItem (a Popup's or Menu's item)
    pub const FLICKABLE: u32 = 2048; // QQuickFlickable (a Flickable, ListView, GridView)
    pub const RANGE_SLIDER: u32 = 4096; // QQuickRangeSlider (two handles)
}

/// At most this many keys in one `window.key`.
pub const MAX_KEYS: usize = 50;
/// The steps of a drag between its press and its release.
pub const DRAG_STEPS: u32 = 10;
/// The event clock's gap before a fresh click (over any double-click time) and between the
/// events of one click or drag.
pub const FRESH_GAP_MS: i32 = 1000;
pub const STEP_GAP_MS: i32 = 16;
pub const NOT_OFFSCREEN: &str = "The clipboard tool works only on the off-screen window system.";

fn err(text: String, code: &'static str) -> CallError {
    CallError { text, code }
}

fn bad(text: String) -> CallError {
    err(text, "bad_args")
}

/// The window tools' names (S39-S44) and the test-mode one (S45).
pub const WINDOW_CALLS: [&str; 9] = [
    "window.close",
    "window.press",
    "window.type",
    "window.screenshot",
    "window.key",
    "window.click",
    "window.drag",
    "window.resize",
    "window.set",
];
pub const TEST_CALLS: [&str; 4] = [
    "test.clipboard",
    "test.fire_timers",
    "test.animations",
    "window.close_all",
];
/// Batch 1 window calls open in every mode (`window.wait` has its own loop in the app).
pub const READ_CALLS: [&str; 6] = [
    "window.popups",
    "menu.read",
    "window.errors",
    "window.find",
    "window.scroll",
    "window.wait",
];

/// Runs tool `name` (or `window.read` with details) with `args` (a JSON object); `program`
/// is the program's title (windows may be named by their title bar text).
pub fn call(seam: &dyn Seam, name: &str, args: &Value, program: &str) -> Result<Done, CallError> {
    match name {
        "window.list" => done(list_call(seam), None),
        "window.key" => key_call(seam, args, program),
        "window.click" => click_call(seam, args, program),
        "window.drag" => drag_call(seam, args, program),
        "window.resize" => resize_call(seam, args, program),
        "window.set" => set_call(seam, args, program),
        "window.close" => close_call(seam, args, program),
        "window.press" => press_call(seam, args, program),
        "window.type" => type_call(seam, args, program),
        "window.screenshot" => screenshot_call(seam, args, program),
        "window.read" if args.get("details").is_some_and(truthy) => read_call(seam, args, program),
        "window.read" => read_plain_call(seam, args, program),
        "window.popups" => popups_call(seam, args, program),
        "menu.read" => menu_call(seam, args, program),
        "window.errors" => errors_call(seam, args, program),
        "window.find" => find_call(seam, args, program),
        "window.scroll" => scroll_call(seam, args, program),
        "window.close_all" => close_all_call(seam),
        "test.animations" => animations_call(seam, args),
        "test.clipboard" => clipboard_call(seam, args),
        "test.fire_timers" => fire_timers_call(seam, args, program),
        _ => Err(err(
            format!("No call called {}.", cw::q(name)),
            "unknown_call",
        )),
    }
}

#[cfg(feature = "qt_base")]
pub mod qt;

#[cfg(test)]
mod tests;
