// SPDX-License-Identifier: GPL-3.0-only

//! `WindowPlacement`: where windows reopen, the pane and panel settings and the list pages'
//! Appearance (01 S145); every window and page that remembers its place makes one
//! (`import Gremlin.Backend`). The name and
//! slots. The rules are [`crate::window_placement`]; the screens and windows are `src/placement.cpp`;
//! the settings are the program's `Configuration` (`gremlin_ui.set_window_placement_backend`). A
//! slot that fails is logged and does nothing (a Rust slot cannot raise into QML,
//! RUST-H8-SLOT-RAISE); nothing of this object is borrowed while the backend runs.

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;

        include!("gremlin_ui_placement.h");

        #[cxx_name = "gremlin_ui_place_screen_count"]
        fn place_screen_count() -> i32;
        #[cxx_name = "gremlin_ui_place_screen_field"]
        fn place_screen_field(index: i32, field: i32) -> f64;
        #[cxx_name = "gremlin_ui_place_cursor_screen"]
        fn place_cursor_screen() -> i32;
        #[cxx_name = "gremlin_ui_place_main_screen"]
        fn place_main_screen(window: usize) -> i32;
        #[cxx_name = "gremlin_ui_place_window_ok"]
        fn place_window_ok(window: usize) -> bool;
        #[cxx_name = "gremlin_ui_place_window_get"]
        fn place_window_get(window: usize, field: i32) -> i64;
        #[cxx_name = "gremlin_ui_place_window_dpr"]
        fn place_window_dpr(window: usize) -> f64;
        #[cxx_name = "gremlin_ui_place_window_set"]
        fn place_window_set(window: usize, op: i32, a: i64, b: i64, c: i64, d: i64);
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        type WindowPlacement = super::WindowPlacementRust;

        /// The page's list Appearance as a JSON object ("{}" when never set).
        #[qinvokable]
        fn list_appearance(self: &WindowPlacement, page: &QString) -> QString;

        #[qinvokable]
        fn set_list_appearance(self: &WindowPlacement, page: &QString, json_text: &QString);

        /// The scope's look (its own, else the page's shared one) as JSON.
        #[qinvokable]
        fn list_appearance_for(self: &WindowPlacement, page: &QString, scope: &QString) -> QString;

        #[qinvokable]
        fn has_own_list_appearance(self: &WindowPlacement, page: &QString, scope: &QString)
            -> bool;

        #[qinvokable]
        fn set_list_appearance_for(
            self: &WindowPlacement,
            page: &QString,
            scope: &QString,
            json_text: &QString,
        );

        #[qinvokable]
        fn apply_list_appearance_to_all(
            self: &WindowPlacement,
            page: &QString,
            json_text: &QString,
        );

        /// Reopens the main window where it was left.
        #[qinvokable]
        unsafe fn restore(self: &WindowPlacement, window: *mut QObject);

        #[qinvokable]
        unsafe fn save(self: &WindowPlacement, window: *mut QObject);

        #[qinvokable]
        unsafe fn restore_tool(
            self: &WindowPlacement,
            window: *mut QObject,
            name: &QString,
            default_w: i32,
            default_h: i32,
        );

        #[qinvokable]
        unsafe fn save_tool(self: &WindowPlacement, window: *mut QObject, name: &QString);

        /// The tool window has a saved size (D-SENS-SPACE).
        #[qinvokable]
        fn has_tool(self: &WindowPlacement, name: &QString) -> bool;

        /// A tool row's saved state as JSON ("{}" when none).
        #[qinvokable]
        fn tool_row_state(self: &WindowPlacement, name: &QString) -> QString;

        #[qinvokable]
        fn save_tool_row_state(self: &WindowPlacement, name: &QString, state_json: &QString);

        #[qinvokable]
        fn close_pane_after_ok(self: &WindowPlacement) -> bool;

        #[qinvokable]
        fn set_close_pane_after_ok(self: &WindowPlacement, close_after: bool);

        #[qinvokable]
        fn action_pane_width(self: &WindowPlacement) -> i32;

        #[qinvokable]
        fn set_action_pane_width(self: &WindowPlacement, width: i32);

        #[qinvokable]
        fn display_panel_open(self: &WindowPlacement, kind: &QString, device_id: &QString) -> bool;

        #[qinvokable]
        fn set_display_panel_open(
            self: &WindowPlacement,
            kind: &QString,
            device_id: &QString,
            open_panel: bool,
        );
    }

    impl cxx_qt::Initialize for WindowPlacement {}
}

use std::sync::{Arc, Mutex, PoisonError};

use cxx_qt_lib::QString;

use crate::window_placement::{self as rules, BackendStore, Host, Margins, PlacementBackend, Rect};
use crate::window_placement::{Screen, Window};
use qobject::QObject;

/// Rust state behind `WindowPlacement` (none: the settings are the backend's).
#[derive(Default)]
pub struct WindowPlacementRust;

impl cxx_qt::Initialize for qobject::WindowPlacement {
    fn initialize(self: std::pin::Pin<&mut Self>) {
        // The start registers the settings.
        if let Some(be) = rules::backend() {
            be.ensure();
        }
    }
}

fn screen_at(index: i32) -> Option<Screen> {
    if index < 0 {
        return None;
    }
    let field = |f| qobject::place_screen_field(index, f);
    Some(Screen {
        avail: Rect::new(
            field(0) as i64,
            field(1) as i64,
            field(2) as i64,
            field(3) as i64,
        ),
        dpr: field(4),
    })
}

/// The screens the program has.
struct QtHost {
    backend: Arc<dyn PlacementBackend>,
}

impl Host for QtHost {
    fn screens(&self) -> Vec<Screen> {
        (0..qobject::place_screen_count())
            .filter_map(screen_at)
            .collect()
    }
    fn cursor_screen(&self) -> Option<Screen> {
        screen_at(qobject::place_cursor_screen())
    }
    fn main_window_screen(&self) -> Option<Screen> {
        // The address is asked for with nothing of this object borrowed.
        screen_at(qobject::place_main_screen(
            self.backend.main_window_address(),
        ))
    }
}

/// A window, by the address of its QObject (checked to be a QWindow before any call).
struct QtWindow(usize);

impl QtWindow {
    fn get(&self, field: i32) -> i64 {
        qobject::place_window_get(self.0, field)
    }
    fn set(&self, op: i32, a: i64, b: i64, c: i64, d: i64) {
        qobject::place_window_set(self.0, op, a, b, c, d);
    }
}

impl Window for QtWindow {
    fn minimum_size(&self) -> (i64, i64) {
        (self.get(0), self.get(1))
    }
    fn frame_margins(&self) -> Margins {
        Margins {
            left: self.get(2),
            top: self.get(3),
            right: self.get(4),
            bottom: self.get(5),
        }
    }
    fn device_pixel_ratio(&self) -> f64 {
        qobject::place_window_dpr(self.0)
    }
    fn is_visible(&self) -> bool {
        self.get(6) != 0
    }
    fn is_maximized(&self) -> bool {
        self.get(7) != 0
    }
    fn set_visibility(&self, maximized: bool) {
        self.set(0, i64::from(maximized), 0, 0, 0);
    }
    fn set_window_state(&self, maximized: bool) {
        self.set(1, i64::from(maximized), 0, 0, 0);
    }
    fn set_geometry(&self, r: Rect) {
        self.set(2, r.x, r.y, r.w, r.h);
    }
    fn set_minimum_width(&self, width: i64) {
        self.set(3, width, 0, 0, 0);
    }
    fn set_minimum_height(&self, height: i64) {
        self.set(4, height, 0, 0, 0);
    }
    fn pos_size(&self) -> Rect {
        Rect::new(self.get(8), self.get(9), self.get(10), self.get(11))
    }
    fn set_width(&self, width: i64) {
        self.set(5, width, 0, 0, 0);
    }
    fn set_height(&self, height: i64) {
        self.set(6, height, 0, 0, 0);
    }
}

/// The settings, or a logged failure (no backend installed).
fn store(what: &str) -> Option<BackendStore> {
    let be = rules::backend();
    if be.is_none() {
        log::error!("WindowPlacement: {what} has no backend");
    }
    be.map(BackendStore)
}

/// The screens every placement goes by instead of Qt's (a test copy's `--test-screen`, 13 S136);
/// none in normal use.
static PLACED_BY: Mutex<Option<Arc<dyn Host + Send + Sync>>> = Mutex::new(None);

/// Test mode's `--test-screen` (13 S136): every window placed from now on (the main window and
/// each tool window as it opens) goes by `host`'s screens instead of Qt's. The start calls it
/// once, before `Main.qml` loads, and only in test mode.
pub fn place_by(host: Arc<dyn Host + Send + Sync>) {
    *PLACED_BY.lock().unwrap_or_else(PoisonError::into_inner) = Some(host);
}

/// Runs `f` on a window from QML; nothing for a null one (`if window is None`).
fn with_window(
    what: &str,
    window: *mut QObject,
    f: impl FnOnce(&BackendStore, &dyn Host, &QtWindow),
) {
    if window.is_null() {
        return;
    }
    let address = window as usize;
    if !qobject::place_window_ok(address) {
        log::error!("WindowPlacement: {what} was given an object that is not a window");
        return;
    }
    let Some(store) = store(what) else {
        return;
    };
    let placed_by = PLACED_BY
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    match placed_by {
        Some(host) => f(&store, &*host, &QtWindow(address)),
        None => {
            let host = QtHost {
                backend: store.0.clone(),
            };
            f(&store, &host, &QtWindow(address));
        }
    }
}

/// `window_placement.save_window(window)` for the window at `address` (the tray's call).
pub fn save_window_at(address: usize) {
    with_window("save", address as *mut QObject, |s, _, w| {
        rules::save_window(s, w);
    });
}

/// The start's one show of the main window at `address`, placed while hidden (01 S79): in the
/// state it was placed in, normal or maximized.
pub fn show_placed_window_at(address: usize) {
    qobject::place_window_set(address, 8, 0, 0, 0, 0);
}

/// The start's one show of the main window at `address` with `--start-minimized` (S194):
/// minimized, never shown first; restored, it comes back maximized when it was placed so.
pub fn show_minimized_window_at(address: usize) {
    qobject::place_window_set(address, 7, 0, 0, 0, 0);
}

fn text(s: &QString) -> String {
    s.to_string()
}

fn qs(s: &str) -> QString {
    QString::from(s)
}

impl qobject::WindowPlacement {
    fn list_appearance(&self, page: &QString) -> QString {
        store("listAppearance")
            .map(|s| qs(&rules::list_appearance_json(&s, &text(page))))
            .unwrap_or_default()
    }

    fn set_list_appearance(&self, page: &QString, json_text: &QString) {
        if let Some(s) = store("setListAppearance") {
            rules::set_list_appearance_json(&s, &text(page), &text(json_text));
        }
    }

    fn list_appearance_for(&self, page: &QString, scope: &QString) -> QString {
        store("listAppearanceFor")
            .map(|s| {
                qs(&rules::list_appearance_for_json(
                    &s,
                    &text(page),
                    &text(scope),
                ))
            })
            .unwrap_or_default()
    }

    fn has_own_list_appearance(&self, page: &QString, scope: &QString) -> bool {
        store("hasOwnListAppearance")
            .is_some_and(|s| rules::has_own_list_appearance(&s, &text(page), &text(scope)))
    }

    fn set_list_appearance_for(&self, page: &QString, scope: &QString, json_text: &QString) {
        if let Some(s) = store("setListAppearanceFor") {
            rules::set_list_appearance_for_json(&s, &text(page), &text(scope), &text(json_text));
        }
    }

    fn apply_list_appearance_to_all(&self, page: &QString, json_text: &QString) {
        if let Some(s) = store("applyListAppearanceToAll") {
            rules::apply_list_appearance_to_all_json(&s, &text(page), &text(json_text));
        }
    }

    unsafe fn restore(&self, window: *mut QObject) {
        with_window("restore", window, |s, h, w| rules::restore_window(s, h, w));
    }

    unsafe fn save(&self, window: *mut QObject) {
        with_window("save", window, |s, _, w| rules::save_window(s, w));
    }

    unsafe fn restore_tool(
        &self,
        window: *mut QObject,
        name: &QString,
        default_w: i32,
        default_h: i32,
    ) {
        with_window("restoreTool", window, |s, h, w| {
            rules::restore_tool(
                s,
                h,
                w,
                &text(name),
                i64::from(default_w),
                i64::from(default_h),
            );
        });
    }

    unsafe fn save_tool(&self, window: *mut QObject, name: &QString) {
        with_window("saveTool", window, |s, _, w| {
            rules::save_tool(s, w, &text(name));
        });
    }

    fn has_tool(&self, name: &QString) -> bool {
        store("hasTool")
            .map(|s| rules::has_tool(&s, &text(name)))
            .unwrap_or(false)
    }

    fn tool_row_state(&self, name: &QString) -> QString {
        store("toolRowState")
            .map(|s| qs(&rules::tool_row_state(&s, &text(name))))
            .unwrap_or_default()
    }

    fn save_tool_row_state(&self, name: &QString, state_json: &QString) {
        if let Some(s) = store("saveToolRowState") {
            rules::save_tool_row_state(&s, &text(name), &text(state_json));
        }
    }

    fn close_pane_after_ok(&self) -> bool {
        store("closePaneAfterOk").is_some_and(|s| rules::close_pane_after_ok(&s))
    }

    fn set_close_pane_after_ok(&self, close_after: bool) {
        if let Some(s) = store("setClosePaneAfterOk") {
            rules::set_close_pane_after_ok(&s, close_after);
        }
    }

    fn action_pane_width(&self) -> i32 {
        store("actionPaneWidth").map_or(0, |s| rules::action_pane_width(&s) as i32)
    }

    fn set_action_pane_width(&self, width: i32) {
        if let Some(s) = store("setActionPaneWidth") {
            rules::set_action_pane_width(&s, i64::from(width));
        }
    }

    fn display_panel_open(&self, kind: &QString, device_id: &QString) -> bool {
        store("displayPanelOpen")
            .is_none_or(|s| rules::display_panel_open(&s, &text(kind), &text(device_id)))
    }

    fn set_display_panel_open(&self, kind: &QString, device_id: &QString, open_panel: bool) {
        if let Some(s) = store("setDisplayPanelOpen") {
            rules::set_display_panel_open(&s, &text(kind), &text(device_id), open_panel);
        }
    }
}
