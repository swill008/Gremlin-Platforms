// SPDX-License-Identifier: GPL-3.0-only

//! The main window's one show at the start (01 S79, S194; START-FLASH) over a window that acts as
//! Qt's does: made hidden, placed while hidden by the placement rules, then shown once by the
//! start, never anywhere else first and, with `--start-minimized`, never un-minimized. The last
//! test is a guard on the program's start order.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::config::{Config, Value};
use gremlin_core::data_folder::DataFolders;
use gremlin_core::notices::{Delivery, Handler, Notice, NoticeHub, Origin, SubscriptionId, Topic};
use gremlin_ui::window_placement::{self as placement, Host, Margins, Rect, Screen, Store, Window};
use serde_json::Value as Json;

use super::*;

fn temp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("start-show-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A hub that keeps nothing.
struct NoHub;

impl NoticeHub for NoHub {
    fn subscribe(&self, _: Topic, _: Delivery, _: Handler) -> SubscriptionId {
        SubscriptionId(0)
    }
    fn unsubscribe(&self, _: SubscriptionId) {}
    fn send(&self, _: Notice, _: Origin) {}
}

/// The command line's calls on the main window's Backend, in order.
#[derive(Default)]
struct BackendCalls(Vec<String>);

impl StartWindow for BackendCalls {
    fn load_profile(&mut self, path: &str) -> Result<(), CallFailed> {
        self.0.push(format!("load {path}"));
        Ok(())
    }
    fn open_last_profile(&mut self, path: &str) -> Result<(), CallFailed> {
        self.0.push(format!("last {path}"));
        Ok(())
    }
    fn activate_gremlin(&mut self, activate: bool) -> Result<(), CallFailed> {
        self.0.push(format!("activate {activate}"));
        Ok(())
    }
}

/// What the window looked like the first time it was visible: its place, maximized, minimized.
type Seen = (Rect, bool, bool);

/// A main window as Qt keeps it: hidden until shown; `setWindowStates` while hidden changes the
/// state only, `setVisibility` shows it. Counts every time it became visible.
struct QtLikeWindow {
    visible: Cell<bool>,
    maximized: Cell<bool>,
    minimized: Cell<bool>,
    geometry: Cell<Rect>,
    shows: Cell<u32>,
    first: RefCell<Option<Seen>>,
}

impl QtLikeWindow {
    /// As `Main.qml` makes it: hidden, at its default size and no place.
    fn made_hidden() -> Self {
        Self {
            visible: Cell::new(false),
            maximized: Cell::new(false),
            minimized: Cell::new(false),
            geometry: Cell::new(Rect::new(0, 0, 1400, 900)),
            shows: Cell::new(0),
            first: RefCell::new(None),
        }
    }

    fn becomes_visible(&self) {
        if self.visible.replace(true) {
            return;
        }
        self.shows.set(self.shows.get() + 1);
        let mut first = self.first.borrow_mut();
        if first.is_none() {
            *first = Some((
                self.geometry.get(),
                self.maximized.get(),
                self.minimized.get(),
            ));
        }
    }

    fn first(&self) -> Option<Seen> {
        *self.first.borrow()
    }
}

impl Window for QtLikeWindow {
    fn minimum_size(&self) -> (i64, i64) {
        (0, 0)
    }
    fn frame_margins(&self) -> Margins {
        Margins {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        }
    }
    fn device_pixel_ratio(&self) -> f64 {
        1.25
    }
    fn is_visible(&self) -> bool {
        self.visible.get()
    }
    fn is_maximized(&self) -> bool {
        self.visible.get() && self.maximized.get() && !self.minimized.get()
    }
    fn set_visibility(&self, maximized: bool) {
        self.maximized.set(maximized);
        self.minimized.set(false);
        self.becomes_visible();
    }
    fn set_window_state(&self, maximized: bool) {
        self.maximized.set(maximized);
        self.minimized.set(false);
    }
    fn set_geometry(&self, rect: Rect) {
        self.geometry.set(rect);
    }
    fn set_minimum_width(&self, _: i64) {}
    fn set_minimum_height(&self, _: i64) {}
    fn pos_size(&self) -> Rect {
        self.geometry.get()
    }
    fn set_width(&self, width: i64) {
        let r = self.geometry.get();
        self.geometry.set(Rect::new(r.x, r.y, width, r.h));
    }
    fn set_height(&self, height: i64) {
        let r = self.geometry.get();
        self.geometry.set(Rect::new(r.x, r.y, r.w, height));
    }
}

impl MainWindowShow for QtLikeWindow {
    fn show_placed(&mut self) {
        self.becomes_visible();
    }
    fn show_minimized(&mut self) {
        self.minimized.set(true);
        self.becomes_visible();
    }
}

/// The saved settings of `global/internal`.
#[derive(Default)]
struct Saved(RefCell<HashMap<String, Json>>);

impl Store for Saved {
    fn ensure(&self) {}
    fn get(&self, key: &str) -> Json {
        self.0.borrow().get(key).cloned().unwrap_or(Json::Null)
    }
    fn set(&self, key: &str, value: Json) {
        self.0.borrow_mut().insert(key.to_owned(), value);
    }
}

/// The main screen (the mouse is on it) and a side screen, in Qt's logical pixels.
const MAIN: Screen = Screen {
    avail: Rect {
        x: 0,
        y: 0,
        w: 3413,
        h: 1400,
    },
    dpr: 1.5,
};
const SIDE: Screen = Screen {
    avail: Rect {
        x: 3200,
        y: 2160,
        w: 1536,
        h: 816,
    },
    dpr: 1.25,
};

struct TwoScreens;

impl Host for TwoScreens {
    fn screens(&self) -> Vec<Screen> {
        vec![MAIN, SIDE]
    }
    fn cursor_screen(&self) -> Option<Screen> {
        Some(MAIN)
    }
    fn main_window_screen(&self) -> Option<Screen> {
        Some(MAIN)
    }
}

fn inside(rect: Rect, screen: &Screen) -> bool {
    let a = screen.avail;
    rect.x >= a.x && rect.y >= a.y && rect.x + rect.w <= a.x + a.w && rect.y + rect.h <= a.y + a.h
}

fn minimized(start_minimized: bool) -> StartArgs {
    StartArgs {
        start_minimized,
        ..StartArgs::default()
    }
}

/// 01 S79, S194: the window the start is given is hidden and placed (normal or maximized); the
/// show step shows it once, as it was placed; with `--start-minimized` it is shown minimized
/// (still maximized underneath, so it comes back maximized), or not at all when Minimize to tray
/// is on and the tray icon is there. Fails on the old code: Main.qml showed the window before it
/// was placed and the command line minimized it after; does not compile on it (`start_show`,
/// `show_main_window` and `MainWindowShow` are new).
#[test]
fn the_start_shows_the_main_window_once_as_it_was_placed() {
    let placed = Rect::new(3300, 2210, 1200, 700);
    for maximized in [false, true] {
        // (--start-minimized, Minimize to tray, tray icon) -> (shows, minimized when shown)
        for (args, to_tray, icon, shows, shown_minimized) in [
            (minimized(false), false, true, 1, false),
            (minimized(false), true, true, 1, false),
            (minimized(true), true, true, 0, false),
            (minimized(true), true, false, 1, true),
            (minimized(true), false, true, 1, true),
            (minimized(true), false, false, 1, true),
        ] {
            let mut window = QtLikeWindow::made_hidden();
            window.set_geometry(placed);
            window.set_window_state(maximized);
            show_main_window(start_show(&args, to_tray, icon), &mut window);
            let case = format!("{args:?} to tray {to_tray} icon {icon} maximized {maximized}");
            assert_eq!(window.shows.get(), shows, "{case}");
            if shows == 1 {
                assert_eq!(
                    window.first(),
                    Some((placed, maximized, shown_minimized)),
                    "{case}"
                );
            } else {
                assert!(!window.visible.get(), "{case}");
            }
        }
    }
}

/// Minimize to tray is the option `global/general/minimize-to-tray`; off while it is not there.
#[test]
fn minimize_to_tray_is_read_from_the_settings() {
    let dir = temp("tray");
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let config = Arc::new(Config::open(dir.join("configuration.json"), clock));
    assert!(!minimize_to_tray(&config));
    let folders = DataFolders::new(dir.join("home"), Some(Arc::clone(&config)));
    register_settings(&config, &folders).expect("registered");
    assert!(!minimize_to_tray(&config), "off by default");
    for on in [true, false] {
        config
            .set("global", "general", "minimize-to-tray", Value::Bool(on))
            .unwrap();
        assert_eq!(minimize_to_tray(&config), on);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The start in its order, over the real placement rules: Main.qml makes the window hidden and
/// restores its saved place (`restore_window`), the command line runs, then the show step. The
/// window is first visible at its saved place (on the side screen, maximized as saved), once;
/// with `--start-minimized` it is first visible minimized, or never (the tray). Fails on the old
/// code: `restore_window` showed the window before placing it (at its default place on the main
/// screen) and the command line minimized it after it was shown; does not compile on it (the show
/// step is new). Needs the restore that places without showing (FX2-FLASHUI, 734136eb9).
#[test]
fn the_main_window_is_first_shown_at_its_saved_place_after_the_restore() {
    let dir = temp("order");
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let config = Config::open(dir.join("configuration.json"), clock);
    for maximized in [false, true] {
        for (args, to_tray) in [
            (minimized(false), false),
            (minimized(true), false),
            (minimized(true), true),
        ] {
            let saved = Saved::default();
            saved.set(placement::KEY_X, Json::from(3300));
            saved.set(placement::KEY_Y, Json::from(2210));
            saved.set(placement::KEY_W, Json::from(1200));
            saved.set(placement::KEY_H, Json::from(700));
            saved.set(placement::KEY_MAX, Json::Bool(maximized));
            let mut window = QtLikeWindow::made_hidden();
            // Main.qml's Component.onCompleted.
            placement::restore_window(&saved, &TwoScreens, &window);
            let restored = window.geometry.get();
            assert!(inside(restored, &SIDE), "{restored:?}");
            assert_eq!(window.shows.get(), 0, "the restore showed the window");
            // The command line, then the one show (the tray icon is there).
            let mut calls = BackendCalls::default();
            process_cmd_args_after(
                gremlin_core::trace::global(),
                &args,
                &dir,
                &config,
                None,
                &NoHub,
                &mut calls,
                Closed::Clear,
            )
            .unwrap();
            assert_eq!(window.shows.get(), 0, "the command line showed the window");
            show_main_window(start_show(&args, to_tray, true), &mut window);
            let case = format!("{args:?} to tray {to_tray} maximized {maximized}");
            if args.start_minimized && to_tray {
                assert_eq!(window.shows.get(), 0, "{case}");
            } else {
                assert_eq!(window.shows.get(), 1, "{case}");
                assert_eq!(
                    window.first(),
                    Some((restored, maximized, args.start_minimized)),
                    "{case}"
                );
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The program's start: the test screen is set before Main.qml loads; the one show comes after
/// the command line and the tray, before the event loop; nothing else in the start shows or
/// minimizes the main window. Fails on the old code (no show step; the command line minimized).
#[test]
fn the_programs_start_shows_the_main_window_once_after_the_tray() {
    let program = include_str!("../program.rs");
    let install = include_str!("../program/install.rs");
    let at = |text: &str| program.find(text).unwrap_or_else(|| panic!("{text}"));
    assert_eq!(program.matches("start_steps::show_main_window(").count(), 1);
    assert!(at("self.after_main_loaded(") < at("start_steps::show_main_window("));
    // The update gate is part of `after_main_loaded`, so it comes before the one show and before
    // the tray is made; a start in the tray waits for the main window (01 S264).
    assert!(install.contains("start_steps::convert_gate("));
    assert!(at("tray_wiring::make(") < at("start_steps::show_main_window("));
    assert!(at("start_steps::show_main_window(") < at("Ok(app)"));
    assert!(at("self.place_on_test_screen();") < at("self.root.join(MAIN_QML)"));
    for text in [program, install, include_str!("../program/start_window.rs")] {
        assert!(!text.contains("minimize_window_at"));
    }
    assert!(!include_str!("../start_steps.rs").contains("fn minimize("));
}
