// SPDX-License-Identifier: GPL-3.0-only

//! [`Seam`] over the Qt shim (`gremlin_ui_shim::window_tools_ffi`).

use cxx_qt_lib::QImage;
use gremlin_core::notices::MainThread;
use gremlin_ui_shim::window_tools_ffi as ffi;
use serde_json::Value;

use super::place::{PlaceSeam, Screen, State};
use super::{parse_tree, KeyPress, Seam, Tree, WinInfo};

pub struct QtSeam;

impl QtSeam {
    /// Save Diagnostics' window picture: [`Seam::grab`]'s grab (the debug frame hidden) kept in
    /// memory, saved nowhere; None when the window is gone or the grab gives nothing. Main
    /// thread; the picture may then go to any thread to be encoded (`QImage` is reentrant and
    /// its sharing is counted atomically). Not a [`Seam`] call: the trait is built without Qt.
    pub fn grab_image(&self, window: usize) -> Option<QImage> {
        let image = ffi::grab_window_image(window);
        (!image.is_null()).then_some(image)
    }
}

/// The titles of the shown windows with unsaved edits (`program.exit`); main thread.
pub fn unsaved_windows() -> Vec<String> {
    texts(&ffi::unsaved_windows_json())
}

/// Why the shown windows can't let the program end now, which discard doesn't override (their
/// `busyReason()` sentences; `program.exit`, 13 S61); main thread.
pub fn busy_reasons() -> Vec<String> {
    texts(&ffi::busy_windows_json())
}

/// A JSON array of texts (anything else: none).
fn texts(json: &str) -> Vec<String> {
    parse(json)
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
                key: w["key"].as_str().unwrap_or("").to_owned(),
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

    fn mouse(&self, window: usize, kind: i32, x: f64, y: f64, button: i32, held: i32, gap: i32) {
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
                // The item is gone: logged as a warning, no traceback.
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

    fn scroll(&self, id: usize, mode: i32, amount: f64, target: Option<usize>) -> Option<Value> {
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

    fn flow_chart_json(&self, window: usize) -> Option<String> {
        let text = ffi::flow_chart_json(window);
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

/// [`PlaceSeam`] over the Qt shim: the windows and screens of `window.move`, `window.state` and
/// `screens.list` (13 S142). Main thread only.
pub struct QtPlace;

impl PlaceSeam for QtPlace {
    fn windows(&self) -> Vec<WinInfo> {
        QtSeam.windows()
    }

    fn screens(&self) -> Vec<Screen> {
        parse(&ffi::screens_json())
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default()
            .iter()
            .map(|s| Screen {
                name: s["name"].as_str().unwrap_or("").to_owned(),
                x: s["x"].as_i64().unwrap_or(0),
                y: s["y"].as_i64().unwrap_or(0),
                width: s["width"].as_i64().unwrap_or(0),
                height: s["height"].as_i64().unwrap_or(0),
                scale: s["scale"].as_f64().unwrap_or(1.0),
                refresh: s["refresh"].as_f64().unwrap_or(0.0),
                primary: s["primary"].as_bool().unwrap_or(false),
            })
            .collect()
    }

    fn geometry(&self, window: usize) -> Option<(i64, i64, i64, i64)> {
        QtSeam.geometry(window)
    }

    fn move_to(&self, window: usize, x: i64, y: i64) -> bool {
        match (i32::try_from(x), i32::try_from(y)) {
            (Ok(x), Ok(y)) => ffi::move_window(window, x, y),
            _ => false,
        }
    }

    fn set_state(&self, window: usize, state: State) -> bool {
        ffi::set_window_state(window, state.code())
    }
}
