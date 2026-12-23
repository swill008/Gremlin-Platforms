// SPDX-License-Identifier: GPL-3.0-only

//! The system tray in the Qt program (feature `qt`; 01 S63, S73, S85, S87, S173-S176, S194):
//! [`TrayHost`] over the program's settings, Screen Saver Mode and the main window's calls,
//! made for the main window once `Main.qml` is up, following `Backend.activityChanged`, and
//! released at quit. A real tray icon only in normal mode: test mode (and every test) makes the
//! tray without `native`, so every tray call is recorded and nothing reaches Windows.

use std::path::Path;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Weak};

use gremlin_core::config::Config;
use gremlin_core::notices::NoticeHub;
use gremlin_ui::backends::options_window::StartupEntry;

use crate::options_host::ProgramStartup;
use crate::test_mode::Engine;
use crate::tray_host::{self, SsmTray, TrayHost, TrayMemory, WindowCalls};

/// The tray's address (0: none made), for `test.read_tray` and the release at quit.
static TRAY: AtomicU64 = AtomicU64::new(0);

/// What the tray reads and calls of the program.
pub(crate) struct Parts<'a> {
    pub(crate) config: &'a Arc<Config>,
    pub(crate) notices: &'a Arc<dyn NoticeHub>,
    pub(crate) engine: &'a Arc<Engine>,
    /// The main window's `Backend` object (toggle) and the window itself (placement, the tray).
    pub(crate) backend: usize,
    pub(crate) window: &'a Arc<AtomicUsize>,
    /// The main window's `QQmlApplicationEngine` address.
    pub(crate) qml_engine: usize,
    pub(crate) exe: &'a Path,
    pub(crate) root: &'a Path,
    pub(crate) test_mode: bool,
}

/// Makes the tray for the main window (call on the Qt thread, after `Main.qml` loaded). The
/// icon is native only in normal mode, when the program enabled real mode.
pub(crate) fn make(parts: &Parts<'_>) {
    let window = parts.window.load(Ordering::SeqCst);
    if window == 0 {
        return;
    }
    let startup: Arc<dyn StartupEntry> = if parts.test_mode {
        Arc::new(ProgramStartup::fake(parts.exe))
    } else {
        Arc::new(ProgramStartup::real(parts.exe))
    };
    let engine: Weak<Engine> = Arc::downgrade(parts.engine);
    let backend = parts.backend;
    let placement_window = Arc::clone(parts.window);
    let tray_window = Arc::clone(parts.window);
    let calls = WindowCalls {
        // The Run's own state, as the pages' edit lock reads it (TMP-83: the main window's
        // `Backend` still answers `gremlinActive` over its stand-in Run).
        active: Arc::new(move || engine.upgrade().is_some_and(|e| e.run_active())),
        toggle: Arc::new(move || {
            gremlin_ui::backend_model::call_address(
                backend,
                "toggle_active_state",
                &serde_json::json!([]),
            );
        }),
        quit: Arc::new(move || {
            gremlin_ui::backend_model::emit_address(backend, "quitRequested", &[]);
        }),
        save_window: Arc::new(move || {
            gremlin_ui::window_placement_model::save_window_at(
                placement_window.load(Ordering::SeqCst),
            );
        }),
        window: tray_window,
        engine: parts.qml_engine,
        memory: Arc::new(QtTrayMemory),
    };
    let ssm = gremlin_ui::screen_saver_state::backend().map(|backend| {
        Arc::new(SsmTray {
            backend,
            manager: Arc::clone(parts.engine.screen_saver().mode())
                as Arc<dyn gremlin_ui::backends::screen_saver::SsmManager>,
            notices: Arc::clone(parts.notices),
        }) as Arc<dyn tray_host::TraySsm>
    });
    let host = TrayHost::new(
        Arc::clone(parts.config),
        Arc::new(calls),
        ssm,
        startup,
        parts.root.to_path_buf(),
    );
    let native = !parts.test_mode && gremlin_core::real_mode::enabled();
    match tray_host::make_tray(window as u64, native, &host) {
        Ok(tray) => {
            TRAY.store(tray, Ordering::SeqCst);
            // `Backend.activityChanged` moves the icon (the tray is read on the Qt thread).
            let followed = Arc::clone(&host);
            gremlin_ui::backend_model::follow_activity(Arc::new(move || {
                tray_host::activity_changed(&followed);
            }));
        }
        Err(text) => ::log::error!(target: "system", "The system tray could not be made: {text}"),
    }
}

/// The hidden window's memory release over Qt (`gremlin_ui::window_trace_model`, 01 S87, S199).
struct QtTrayMemory;

/// The names a gone window or engine is reported by.
const WINDOW_TYPE: &str = "QQuickWindow";
const ENGINE_TYPE: &str = "QQmlApplicationEngine";

impl TrayMemory for QtTrayMemory {
    fn enter(&self, window: u64, engine: u64) -> bool {
        gremlin_ui::window_trace_model::tray_enter_window(window, engine, WINDOW_TYPE, ENGINE_TYPE)
    }
    fn leave(&self, window: u64) -> bool {
        gremlin_ui::window_trace_model::tray_leave_window(window)
    }
    fn release_graphics(&self, window: u64) {
        gremlin_ui::window_trace_model::release_hidden_graphics(window);
    }
}

/// `test.read_tray`: the tray's state as JSON text, none without a tray.
pub(crate) fn read() -> Option<String> {
    let tray = TRAY.load(Ordering::SeqCst);
    (tray != 0).then(|| gremlin_ui::system_tray::system_tray_read(tray))
}

/// Whether the tray icon is there: `--start-minimized` goes to the tray only then (01 S194).
pub(crate) fn icon_shown() -> bool {
    let tray = TRAY.load(Ordering::SeqCst);
    tray != 0 && gremlin_ui::system_tray::system_tray_get(tray, "icon_present") == 1
}

/// The program quit: the tray icon, its window and the native filter go.
pub(crate) fn release() {
    let tray = TRAY.swap(0, Ordering::SeqCst);
    if tray != 0 {
        tray_host::release_tray(tray);
    }
}
