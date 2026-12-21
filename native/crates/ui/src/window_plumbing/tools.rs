// SPDX-License-Identifier: GPL-3.0-only

//! The control API's window tools for the screen tests (13 S38-S45, D-RUST-J-WINDOW-TOOLS):
//! `window.key`, `window.click`, `window.drag`, `window.resize`, `window.set`, the details of
//! `window.read` and `test.clipboard`. The rules (naming and picking items, key names,
//! points, answers, error texts and log lines) are here, Qt-free, over a [`Seam`]; the Qt
//! half is `gremlin_ui_shim::window_tools_ffi` (`ui_shim/src/window_tools.cpp`), reached by
//! [`qt::QtSeam`]. The program calls [`call`] with its windows. Names and errors follow `windows.rs` (13 S25, S27).

use std::collections::VecDeque;
use std::sync::Mutex;

use gremlin_core::pytext;
use serde_json::{json, Map, Value};

use super::windows::{self as cw, CallError, Item, Kind};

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

include!("tools/tree.rs");

include!("tools/keys.rs");

include!("tools/seam.rs");

include!("tools/input_calls.rs");

include!("tools/window_calls.rs");

include!("tools/popup_calls.rs");

include!("tools/find_scroll.rs");

include!("tools/wait.rs");

include!("tools/errors.rs");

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
pub mod qt {
    //! [`Seam`] over the Qt shim (`gremlin_ui_shim::window_tools_ffi`).

    use gremlin_core::notices::MainThread;
    use gremlin_ui_shim::window_tools_ffi as ffi;
    use serde_json::Value;

    use super::{parse_tree, KeyPress, Seam, Tree, WinInfo};

    pub struct QtSeam;

    /// The titles of the shown windows with unsaved edits (`program.exit`); main thread.
    pub fn unsaved_windows() -> Vec<String> {
        parse(&ffi::unsaved_windows_json())
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|t| t.as_str().map(str::to_owned))
            .collect()
    }

    fn parse(text: &str) -> Option<Value> {
        serde_json::from_str::<Value>(text)
            .ok()
            .filter(|v| !v.is_null())
    }

    impl Seam for QtSeam {
        fn windows(&self) -> Vec<WinInfo> {
            parse(&ffi::windows_json())
                .and_then(|v| v.as_array().cloned())
                .unwrap_or_default()
                .iter()
                .map(|w| WinInfo {
                    ptr: w["ptr"].as_str().and_then(|p| p.parse().ok()).unwrap_or(0),
                    title: w["title"].as_str().unwrap_or("").to_owned(),
                    visible: w["visible"].as_bool().unwrap_or(false),
                    main: w["main"].as_bool().unwrap_or(false),
                })
                .collect()
        }

        fn items(&self, window: usize) -> Option<Tree> {
            parse_tree(&ffi::items_json(window))
        }

        fn geometry(&self, window: usize) -> Option<(i64, i64, i64, i64)> {
            let v = parse(&ffi::window_geometry(window))?;
            let n = |k: &str| v[k].as_i64().unwrap_or(0);
            Some((n("x"), n("y"), n("width"), n("height")))
        }

        fn focused_id(&self, window: usize) -> Option<usize> {
            usize::try_from(ffi::focused_id(window)).ok()
        }

        fn activate(&self, window: usize) {
            ffi::activate(window);
        }

        fn focus_item(&self, id: usize) -> bool {
            i32::try_from(id).is_ok_and(ffi::focus_item)
        }

        fn key(&self, window: usize, key: &KeyPress, press: bool) {
            ffi::key(window, key.key, key.modifiers, &key.text, press);
        }

        fn mouse(
            &self,
            window: usize,
            kind: i32,
            x: f64,
            y: f64,
            button: i32,
            held: i32,
            gap: i32,
        ) {
            ffi::mouse(window, kind, x, y, button, held, gap);
        }

        fn resize(&self, window: usize, width: i32, height: i32) -> Option<(i64, i64)> {
            let text = ffi::resize(window, width, height);
            let (w, h) = text.split_once('x')?;
            Some((w.parse().ok()?, h.parse().ok()?))
        }

        fn set_value(
            &self,
            id: usize,
            kind: i32,
            text: &str,
            number: f64,
            by_index: bool,
        ) -> Option<Value> {
            parse(&ffi::set_value(
                i32::try_from(id).ok()?,
                kind,
                text,
                number,
                by_index,
            ))
        }

        fn platform(&self) -> String {
            ffi::platform_name()
        }

        fn clipboard_text(&self) -> Option<String> {
            let mut out = String::new();
            ffi::clipboard_text(&mut out).then_some(out)
        }

        fn close_window(&self, window: usize) -> bool {
            ffi::close_window(window)
        }

        fn press_later(&self, id: usize) {
            let Ok(id) = i32::try_from(id) else { return };
            let held = ffi::hold_item(id);
            // The reply goes first; the click runs on Qt's main thread once it is back there.
            crate::main_thread_qt::QtMainThread.post(Box::new(move || {
                if !ffi::click_held(held) {
                    // Python's wrapper raised a shiboken warning here (no traceback, 2026-12-12).
                    ::log::warn!(target: "system", "API press: the item was gone before the click.");
                }
            }));
        }

        fn field_text(&self, id: usize) -> Option<Option<String>> {
            let v = parse(&ffi::field_text(i32::try_from(id).ok()?))?;
            Some(v.get(0)?.as_str().map(str::to_owned))
        }

        fn type_keys(&self, id: usize, text: &str) {
            if let Ok(id) = i32::try_from(id) {
                ffi::type_keys(id, text);
            }
        }

        fn set_text(&self, id: usize, text: &str) {
            if let Ok(id) = i32::try_from(id) {
                ffi::set_text(id, text);
            }
        }

        fn finish_edit(&self, id: usize, in_spin_box: bool) {
            if let Ok(id) = i32::try_from(id) {
                ffi::finish_edit(id, in_spin_box);
            }
        }

        fn folder_of(&self, path: &str) -> (bool, String) {
            let text = ffi::folder_of(path);
            let (flag, rest) = text.split_at(1.min(text.len()));
            (flag == "1", rest.to_owned())
        }

        fn grab(&self, window: usize, path: &str) -> String {
            ffi::grab_window(window, path)
        }

        fn clipboard_set(&self, text: &str) -> bool {
            ffi::clipboard_set_text(text)
        }

        fn grab_rect(&self, window: usize, path: &str, rect: (i64, i64, i64, i64)) -> String {
            let n = |v: i64| i32::try_from(v).unwrap_or(0);
            ffi::grab_window_rect(window, path, n(rect.0), n(rect.1), n(rect.2), n(rect.3))
        }

        fn scroll(
            &self,
            id: usize,
            mode: i32,
            amount: f64,
            target: Option<usize>,
        ) -> Option<Value> {
            let target = target.and_then(|t| i32::try_from(t).ok()).unwrap_or(-1);
            parse(&ffi::scroll_item(
                i32::try_from(id).ok()?,
                mode,
                amount,
                target,
            ))
        }

        fn read_menu(&self, window: usize, name: &str) -> Option<Value> {
            parse(&ffi::menu_read(window, name))
        }

        fn window_source(&self, window: usize) -> Option<String> {
            let text = ffi::window_source(window);
            (!text.is_empty()).then_some(text)
        }

        fn animations_off(&self, off: bool) {
            ffi::animations_set(off);
        }

        fn fire_timers(&self, window: usize, name: &str) -> Option<i64> {
            let fired = ffi::fire_timers(window, name);
            (fired >= 0).then_some(i64::from(fired))
        }
    }
}

#[cfg(test)]
#[path = "tools_tests.rs"]
mod tests;
