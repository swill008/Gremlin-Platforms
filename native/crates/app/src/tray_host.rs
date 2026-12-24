// SPDX-License-Identifier: GPL-3.0-only

//! The system tray's program side (LISTEN-TRAY; 01 S63, S73, S85, S87, S173-S176, S194):
//! [`TrayHost`] is the tray's [`TrayBackend`] over the program: the settings (Minimize to tray, the
//! one-time notice), the Window trace and the system log, Start with Windows, Screen Saver Mode and
//! what only the window and the Backend know ([`TrayProgram`], given by the program's wiring).
//!
//! Differences from the old program: a failed backend call is logged, not given to `sys.excepthook`
//! (no traceback, user 2026-12-12); the error object of a failed Windows call is its text. A real
//! tray icon is made by `gremlin_ui::system_tray::new_system_tray(.., native true, ..)` only in
//! normal mode; test mode and tests make it without `native` (every tray call is recorded, nothing
//! reaches Windows).

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;

use gremlin_core::config::{Config, Value};
use gremlin_core::notices::{Notice, NoticeHub, Origin, Topic};
use gremlin_core::trace::{self, Tracer};
use gremlin_ui::backends::options_window::StartupEntry;
use gremlin_ui::backends::screen_saver::SsmManager;
use gremlin_ui::screen_saver_state::ScreenSaverBackend;
use gremlin_ui::screen_saver_window as w;
use gremlin_ui::window_plumbing::state as window_state;
use gremlin_ui::window_plumbing::tray::{ACTIVE_ICON, IDLE_ICON};
use gremlin_ui::window_plumbing::tray_backend::{BackendError, ErrorContext, Reply, TrayBackend};

/// The Window trace's name for the main window (`window_state.MAIN`).
const MAIN: &str = "Main window";

/// The tray's own "hidden to the tray" flag for the window state's reader (Save Window State,
/// the Not responding dump's thread). Read under [`TRAY_GATE`] and only while `tray` is still the
/// program's tray: a reader taken before `release_tray` and called after it answers false and
/// never reads the tray that was let go (it answers `Some(false)`). The dump must not wait on a
/// stuck thread: when the gate stays held past [`READER_WAIT`] the answer is `None` (unknown), and
/// the dump writes "unknown", not "no".
#[cfg(feature = "qt")]
fn tray_trayed(tray: u64) -> Option<bool> {
    let _gate = gate_within(&TRAY_GATE, READER_WAIT)?;
    Some(
        tray != 0
            && CURRENT_TRAY.load(Ordering::SeqCst) == tray
            && gremlin_ui::system_tray::system_tray_get(tray, "trayed") == 1,
    )
}

/// How long the window state's tray reader waits for [`TRAY_GATE`].
#[cfg(feature = "qt")]
const READER_WAIT: std::time::Duration = std::time::Duration::from_millis(50);

/// `gate` (the tray's lock), waiting at most `limit` (real time); none when it stayed held (also
/// by this thread: the gate is not re-entrant).
#[cfg(feature = "qt")]
fn gate_within(
    gate: &'static std::sync::Mutex<()>,
    limit: std::time::Duration,
) -> Option<std::sync::MutexGuard<'static, ()>> {
    use gremlin_core::clock::{Clock, SystemClock};
    use std::sync::TryLockError;

    // Real time: the dump's wait must end whatever clock test mode runs on.
    let clock = SystemClock;
    let end = clock.monotonic() + limit;
    loop {
        match gate.try_lock() {
            Ok(gate) => return Some(gate),
            Err(TryLockError::Poisoned(gate)) => return Some(gate.into_inner()),
            Err(TryLockError::WouldBlock) => {}
        }
        if clock.monotonic() >= end {
            return None;
        }
        clock.sleep(std::time::Duration::from_millis(1));
    }
}

/// Without the Qt side there is no tray object to ask.
#[cfg(not(feature = "qt"))]
fn tray_trayed(_tray: u64) -> Option<bool> {
    Some(false)
}

/// The tray as the control API's `tray.set` and `tray.state` see it (13 S153): whether its icon is
/// shown, whether the main window is hidden to it, the icon's tool tip, and the one request the
/// tray menu's Show/Hide entry makes. Any thread asks; the request itself runs on Qt's thread.
#[cfg(feature = "qt")]
pub(crate) trait TrayControl: Send + Sync {
    /// The tray icon is shown (the program has one and Windows took it).
    fn shown(&self) -> Result<bool, TrayBusy>;
    /// The main window is hidden to the tray.
    fn trayed(&self) -> Result<bool, TrayBusy>;
    /// The icon's tool tip ("" with no icon).
    fn tooltip(&self) -> Result<String, TrayBusy>;
    /// Does what the menu's Show/Hide entry does so the window is in the tray (`in_tray`) or shown
    /// again; nothing when it already is. False when the request could not be handed to Qt's
    /// thread in time. The state settles a moment later: read [`TrayControl::trayed`].
    fn request(&self, in_tray: bool) -> bool;
    /// Sets the icon's tool tip (NIM_MODIFY with NIF_TIP), on Qt's thread: "Your files need
    /// updating." while the update window waits, the program's name again after (01 S264). Not
    /// there, no tray or no icon: nothing happens.
    fn set_tooltip(&self, _tip: &str) {}
}

/// The tray's lock stayed held past [`API_WAIT`] (a stuck tray call): the API answers `busy` ("The tray is busy; try again.").
#[cfg(feature = "qt")]
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct TrayBusy;

/// True while the update window waits for the main window to be opened (01 S264): the icon's tip
/// says so, also for a tray made after the wait began.
#[cfg(feature = "qt")]
static UPDATE_WAITING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The tip `tray.state` answers (01 S264, 16 S281): the tip a tray without a Windows icon
/// recorded, else the one the program last set for the icon (`tip(waiting)`: "Your files need
/// updating." while the update window waits, the program's name otherwise).
#[cfg(feature = "qt")]
fn icon_tip(recorded: Option<String>, waiting: bool) -> String {
    recorded
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| gremlin_ui::window_plumbing::tray::tip(waiting).to_owned())
}

/// The update window starts or stops waiting (01 S264): remembered, and the icon's tip follows
/// now (a tray made later takes it when it is made).
#[cfg(feature = "qt")]
pub(crate) fn update_waiting(on: bool) {
    UPDATE_WAITING.store(on, Ordering::SeqCst);
    QtTrayControl::new().set_tooltip(gremlin_ui::window_plumbing::tray::tip(on));
}

/// Without the Qt side there is no tray icon to name the wait on.
#[cfg(not(feature = "qt"))]
pub(crate) fn update_waiting(_on: bool) {}

/// The address of the tray `make_tray` made (0: none, or released at quit).
#[cfg(feature = "qt")]
static CURRENT_TRAY: AtomicU64 = AtomicU64::new(0);

/// Held only to read or clear the tray's address and to read its flags, never across a Windows
/// tray call: a tray call that hangs (Explorer) must not hold the API thread. Readers wait for it
/// a bounded time ([`API_WAIT`], [`READER_WAIT`]).
#[cfg(feature = "qt")]
static TRAY_GATE: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// How long the API's tray reads (`tray.state`, `tray.set`'s polls) wait for [`TRAY_GATE`].
#[cfg(feature = "qt")]
const API_WAIT: std::time::Duration = std::time::Duration::from_millis(500);

/// How long a request waits for Qt's thread to pick it up.
#[cfg(feature = "qt")]
const REQUEST_LIMIT: std::time::Duration = std::time::Duration::from_secs(5);

/// [`TrayControl`] over the program's tray (`gremlin_ui::system_tray`); `address` says which.
#[cfg(feature = "qt")]
pub(crate) struct QtTrayControl {
    address: fn() -> u64,
    gate: &'static std::sync::Mutex<()>,
}

#[cfg(feature = "qt")]
impl QtTrayControl {
    /// Over the tray the program made (none until `make_tray` ran).
    pub(crate) fn new() -> Self {
        Self {
            address: || CURRENT_TRAY.load(Ordering::SeqCst),
            gate: &TRAY_GATE,
        }
    }

    fn state(&self, key: &str) -> Result<bool, TrayBusy> {
        let _gate = gate_within(self.gate, API_WAIT).ok_or(TrayBusy)?;
        let tray = (self.address)();
        Ok(tray != 0 && gremlin_ui::system_tray::system_tray_get(tray, key) == 1)
    }
}

#[cfg(feature = "qt")]
impl TrayControl for QtTrayControl {
    fn shown(&self) -> Result<bool, TrayBusy> {
        self.state("icon_present")
    }

    fn trayed(&self) -> Result<bool, TrayBusy> {
        self.state("trayed")
    }

    fn tooltip(&self) -> Result<String, TrayBusy> {
        if !self.shown()? {
            return Ok(String::new());
        }
        let _gate = gate_within(self.gate, API_WAIT).ok_or(TrayBusy)?;
        let tray = (self.address)();
        if tray == 0 {
            return Ok(String::new());
        }
        // A tray made without its Windows icon (test mode) recorded the tip it was given; the
        // real icon keeps what the program last set, which `UPDATE_WAITING` holds.
        let recorded = serde_json::from_str::<serde_json::Value>(
            &gremlin_ui::system_tray::system_tray_read(tray),
        )
        .ok()
        .and_then(|v| v["tooltip"].as_str().map(str::to_owned));
        Ok(icon_tip(recorded, UPDATE_WAITING.load(Ordering::SeqCst)))
    }

    fn set_tooltip(&self, tip: &str) {
        use gremlin_core::notices::MainThread;

        let main = gremlin_ui::main_thread_qt::QtMainThread;
        let (address, gate, tip) = (self.address, self.gate, tip.to_owned());
        let job = move || {
            set_tip_job(
                address,
                gate,
                &tip,
                gremlin_ui::system_tray::system_tray_set_tip,
            );
        };
        if main.is_main() {
            job();
        } else {
            main.post(Box::new(job));
        }
    }

    fn request(&self, in_tray: bool) -> bool {
        use gremlin_core::notices::MainThread;
        use gremlin_ui::window_plumbing::tray::{ID_SHOW, WM_COMMAND};

        let main = gremlin_ui::main_thread_qt::QtMainThread;
        let address = self.address;
        let tray = address();
        if tray == 0 {
            return false;
        }
        // The menu's entry toggles: it hides a shown window and shows a hidden one. On Qt's
        // thread, where `release_tray` runs too: a tray released after the request was posted
        // is not asked any more.
        let job = move || {
            if address() != tray {
                return false;
            }
            let trayed = gremlin_ui::system_tray::system_tray_get(tray, "trayed") == 1;
            trayed == in_tray
                || gremlin_ui::system_tray::system_tray_dispatch(
                    tray,
                    WM_COMMAND,
                    u64::from(ID_SHOW),
                    0,
                )
                .is_some()
        };
        if main.is_main() {
            return job();
        }
        let given_up = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (send, answer) = std::sync::mpsc::channel();
        let skip = Arc::clone(&given_up);
        main.post(Box::new(move || {
            // The caller gave up first: the toggle must not run late.
            if !skip.load(Ordering::SeqCst) {
                let _ = send.send(job());
            }
        }));
        let handled = answer.recv_timeout(REQUEST_LIMIT).unwrap_or(false);
        if !handled {
            given_up.store(true, Ordering::SeqCst);
        }
        handled
    }
}

/// The tool tip's job on Qt's thread: the gate is held only to read the address, and the Windows
/// call (`call`) runs outside it. `release_tray` runs on this same thread, so the tray cannot be
/// freed under the call, and a hung Explorer cannot keep the API's readers off the gate.
#[cfg(feature = "qt")]
fn set_tip_job(
    address: fn() -> u64,
    gate: &'static std::sync::Mutex<()>,
    tip: &str,
    call: impl FnOnce(u64, &str),
) {
    let tray = {
        let _gate = gate.lock().unwrap_or_else(|e| e.into_inner());
        address()
    };
    if tray != 0 {
        call(tray, tip);
    }
}

/// What only the window, the Backend and the Run know.
pub(crate) trait TrayProgram: Send + Sync {
    /// `Backend.gremlinActive`.
    fn gremlin_active(&self) -> bool;
    /// `Backend.toggleActiveState()`.
    fn toggle_active_state(&self);
    /// `Backend.quitRequested.emit()`.
    fn quit_requested(&self);
    /// `window_placement.save_window(window)`.
    fn save_window(&self);
    /// The window went to the tray: unload its pages; false when it could not be told.
    fn enter_tray(&self) -> bool;
    /// The window is shown again: load its pages; false when it could not be told.
    fn leave_tray(&self) -> bool;
    /// A hidden window lets go of its graphics.
    fn release_graphics(&self);
}

/// Screen Saver Mode as the tray's menu uses it.
pub(crate) trait TraySsm: Send + Sync {
    /// The setting "enabled".
    fn enabled(&self) -> bool;
    /// `set_ssm_enabled(on)`: saved, handed to the mode, an open window follows.
    fn set_enabled(&self, on: bool);
    /// `turn_displays_off_now()`.
    fn turn_off_now(&self);
}

/// The tray's backend.
pub(crate) struct TrayHost {
    config: Arc<Config>,
    program: Arc<dyn TrayProgram>,
    ssm: Option<Arc<dyn TraySsm>>,
    startup: Arc<dyn StartupEntry>,
    /// The program's folder: the icons are `gfx/...` below it (`util.resource_path`).
    root: std::path::PathBuf,
    tracer: &'static Tracer,
    /// The tray made over this host (0 before), for [`TrayHost::tray`].
    tray: AtomicU64,
}

impl TrayHost {
    pub(crate) fn new(
        config: Arc<Config>,
        program: Arc<dyn TrayProgram>,
        ssm: Option<Arc<dyn TraySsm>>,
        startup: Arc<dyn StartupEntry>,
        root: std::path::PathBuf,
    ) -> Arc<Self> {
        Arc::new(Self {
            config,
            program,
            ssm,
            startup,
            root,
            tracer: trace::global(),
            tray: AtomicU64::new(0),
        })
    }

    /// The tray this host serves (its address), 0 before it connected.
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "used by the Qt program (feature qt)")
    )]
    pub(crate) fn tray(&self) -> u64 {
        self.tray.load(Ordering::SeqCst)
    }

    fn flag(&self, group: &str, name: &str) -> Option<bool> {
        if !self.config.exists("global", group, name) {
            return None;
        }
        match self.config.value("global", group, name) {
            Ok(Value::Bool(on)) => Some(on),
            _ => Some(false),
        }
    }
}

impl TrayBackend for TrayHost {
    fn window_type(&self) -> String {
        "QQuickWindow".to_owned()
    }

    fn icon_paths(&self) -> Reply<(String, String)> {
        let path = |name: &str| self.root.join(name).to_string_lossy().into_owned();
        Ok((path(IDLE_ICON), path(ACTIVE_ICON)))
    }

    fn strerror(&self, code: u32) -> String {
        // Windows' own text for the error (pywin32's `FormatMessage`), without the final stop.
        let text = std::io::Error::from_raw_os_error(i32::try_from(code).unwrap_or(0)).to_string();
        let text = text
            .split(" (os error")
            .next()
            .unwrap_or("")
            .trim_end()
            .to_owned();
        if text.is_empty() {
            "No error message is available".to_owned()
        } else {
            text
        }
    }

    fn win_error(&self, function: &str, code: u32) -> BackendError {
        // pywintypes.error(code, function, text)
        BackendError::new(format!("({code}, '{function}', '{}')", self.strerror(code)))
    }

    fn log(&self, level: &str, text: &str, error: Option<&BackendError>) {
        let line = match error {
            Some(e) => format!("{text}: {e}"),
            None => text.to_owned(),
        };
        match level {
            "warning" => log::warn!(target: "system", "{line}"),
            "debug" => log::debug!(target: "system", "{line}"),
            _ => log::info!(target: "system", "{line}"),
        }
    }

    fn log_raising(&self, level: &str, text: &str) -> Reply {
        self.log(level, text, None);
        Ok(())
    }

    fn note(&self, text: &str) {
        // `window_state.note(MAIN, text)`: the recent ring always, a WINDOW line while on.
        self.tracer.recent(MAIN, text, None);
        self.tracer.window(MAIN, text);
    }

    fn warn(&self, text: &str) {
        // `window_state.warn`: system.log Warning "Window: <text>" and the recent events.
        let lines = self.tracer.recent_lines();
        let body = if lines.is_empty() {
            "  (none)".to_owned()
        } else {
            lines
                .iter()
                .map(|l| format!("  {l}"))
                .collect::<Vec<_>>()
                .join("\n")
        };
        log::warn!(
            target: "system",
            "Window: {text}\nRecent window events (last {}):\n{body}",
            trace::RECENT_MAX
        );
        self.note(&format!("warning: {text}"));
    }

    fn report(&self, error: &BackendError, context: ErrorContext) {
        match context {
            ErrorContext::WndProc => {
                log::error!(target: "system", "The window-message handler failed: {error}");
            }
            _ => log::error!(target: "system", "Unhandled exception: {error}"),
        }
    }

    fn minimize_to_tray(&self) -> Reply<bool> {
        Ok(self.flag("general", "minimize-to-tray").unwrap_or(false))
    }

    fn notice_due(&self) -> Reply<bool> {
        Ok(self.flag("internal", "tray-notice-shown") == Some(false))
    }

    fn notice_shown(&self) -> Reply {
        self.config
            .set("global", "internal", "tray-notice-shown", Value::Bool(true))
            .map_err(|e| BackendError::new(e.to_string()))
    }

    fn gremlin_active(&self) -> Reply<bool> {
        Ok(self.program.gremlin_active())
    }

    fn toggle_active_state(&self) -> Reply {
        self.program.toggle_active_state();
        Ok(())
    }

    fn quit_requested(&self) -> Reply {
        self.program.quit_requested();
        Ok(())
    }

    fn enter_tray(&self) -> Reply<bool> {
        Ok(self.program.enter_tray())
    }

    fn leave_tray(&self) -> Reply<bool> {
        Ok(self.program.leave_tray())
    }

    fn save_window(&self) -> Reply {
        self.program.save_window();
        Ok(())
    }

    fn release_graphics(&self) -> Reply {
        self.program.release_graphics();
        Ok(())
    }

    fn connect_activity(&self, tray: u64) -> Reply {
        // The program's wiring calls `system_tray_activity(host.tray())` when
        // `Backend.activityChanged` fires.
        self.tray.store(tray, Ordering::SeqCst);
        Ok(())
    }

    fn set_tray_reader(&self, tray: u64) -> Reply {
        self.tray.store(tray, Ordering::SeqCst);
        // The tray state reader: Save Window State and
        // the Not responding dump show the tray's own flag (01 S100's dump, S87).
        window_state::global().set_tray_state_reader(Some(Arc::new(move || tray_trayed(tray))));
        Ok(())
    }

    fn startup_module(&self) -> Reply {
        Ok(())
    }

    fn startup_state(&self) -> Reply<String> {
        Ok(match self.startup.read() {
            Some(true) => "on",
            _ if self.startup.note().is_some() => "off_in_windows",
            _ => "off",
        }
        .to_owned())
    }

    fn startup_set(&self, on: bool) -> Reply<bool> {
        Ok(self.startup.write(on))
    }

    fn startup_open(&self) -> Reply<bool> {
        // Only asked when Windows has the entry off: switching it on there opens Windows'
        // Startup Apps page and leaves the entry as it is.
        let _ = self.startup.write(true);
        Ok(true)
    }

    fn ssm_available(&self) -> Reply<bool> {
        Ok(self.ssm.is_some())
    }

    fn ssm_enabled(&self) -> Reply<bool> {
        Ok(self.ssm.as_ref().is_some_and(|s| s.enabled()))
    }

    fn ssm_set(&self, on: bool) -> Reply {
        if let Some(ssm) = &self.ssm {
            ssm.set_enabled(on);
        }
        Ok(())
    }

    fn ssm_off_now(&self) -> Reply {
        if let Some(ssm) = &self.ssm {
            ssm.turn_off_now();
        }
        Ok(())
    }

    fn ssm_trace(&self, text: &str) {
        self.tracer.screen_saver(text, true, None);
    }
}

/// The window's and the Backend's calls, given by the program's wiring (WIRE).
pub(crate) struct WindowCalls {
    /// `Backend.gremlinActive`.
    pub active: Arc<dyn Fn() -> bool + Send + Sync>,
    /// `Backend.toggleActiveState()`.
    pub toggle: Arc<dyn Fn() + Send + Sync>,
    /// `Backend.quitRequested.emit()`.
    pub quit: Arc<dyn Fn() + Send + Sync>,
    /// `window_placement.save_window(window)`.
    pub save_window: Arc<dyn Fn() + Send + Sync>,
    /// The main window's address (0 until it loaded), as the program's wiring keeps it.
    pub window: Arc<AtomicUsize>,
    /// The main window's `QQmlApplicationEngine` address.
    pub engine: usize,
    /// The hidden window's memory release (01 S87, S199).
    pub memory: Arc<dyn TrayMemory>,
}

/// The Qt side of the memory while the window is hidden to the tray (01 S87, S199; entering and
/// leaving the tray, and letting the hidden window release its graphics). Windows and engines cross
/// as `QObject*` addresses; Qt thread only. The program's is `tray_wiring::QtTrayMemory`; tests
/// give a fake.
pub(crate) trait TrayMemory: Send + Sync {
    /// The window went to the tray: it unloads its pages (`enterTray`), then
    /// `TRAY_SETTLE_MS` later Qt drops its graphics, the engine's unused QML memory (the
    /// JavaScript collection and the component cache trim) and the working set. False when the
    /// window could not be told (its pages stay loaded). `engine` may be 0.
    fn enter(&self, window: u64, engine: u64) -> bool;
    /// The window is shown again: it loads its pages (`leaveTray`); false when it could not be
    /// told.
    fn leave(&self, window: u64) -> bool;
    /// A hidden window lets go of its scene graph and graphics.
    fn release_graphics(&self, window: u64);
}

impl TrayProgram for WindowCalls {
    fn gremlin_active(&self) -> bool {
        (self.active)()
    }
    fn toggle_active_state(&self) {
        (self.toggle)();
    }
    fn quit_requested(&self) {
        (self.quit)();
    }
    fn save_window(&self) {
        (self.save_window)();
    }
    // Entering the tray, leaving it and
    // `let_hidden_window_release_graphics(window)`. `gc.collect` has no Rust counterpart: the
    // Rust program has no garbage collector of its own, so the release's collection step is
    // the JavaScript one only (`MemoryReleaseHost::collect` is empty).
    fn enter_tray(&self) -> bool {
        self.memory.enter(
            self.window.load(Ordering::SeqCst) as u64,
            self.engine as u64,
        )
    }
    fn leave_tray(&self) -> bool {
        let told = self.memory.leave(self.window.load(Ordering::SeqCst) as u64);
        if told {
            // The Memory row's "tray out" line (01 S215); the "tray in" line is written where
            // the tray release ends (gremlin_ui window_trace.cpp).
            gremlin_core::trace_memory::event(gremlin_core::trace_memory::MemoryEvent::TrayOut, "");
        }
        told
    }
    fn release_graphics(&self) {
        self.memory
            .release_graphics(self.window.load(Ordering::SeqCst) as u64);
    }
}

/// Screen Saver Mode's tray calls (`screen_saver_mode_model.ssm_enabled`, `set_ssm_enabled`,
/// `turn_displays_off_now`) over the window's backend and the mode.
pub(crate) struct SsmTray {
    pub backend: Arc<dyn ScreenSaverBackend>,
    pub manager: Arc<dyn SsmManager>,
    pub notices: Arc<dyn NoticeHub>,
}

impl TraySsm for SsmTray {
    fn enabled(&self) -> bool {
        matches!(
            self.backend.value(w::ENABLED),
            serde_json::Value::Bool(true)
        )
    }

    fn set_enabled(&self, on: bool) {
        if on == self.enabled() {
            return;
        }
        self.backend.trace(&w::tray_trace(on));
        if let Err(text) = self.backend.set(w::ENABLED, &serde_json::Value::Bool(on)) {
            log::error!(target: "system", "Screen Saver Mode: the setting could not be saved: {text}");
            return;
        }
        // `_settings_changed()`, `signal.configChanged.emit()`, `snapshot_changed()`.
        self.backend.changed();
        self.notices
            .send(Notice::Plain(Topic::ConfigChanged), Origin::Rust);
    }

    fn turn_off_now(&self) {
        self.backend.trace(w::TRACE_TURN_OFF_NOW);
        self.manager.turn_off_now();
    }
}

/// The tray's wiring that needs Qt: the tray itself, made over `host` for the main window at
/// `window`. Without `native` (test mode, tests) no tray window or icon reaches Windows and
/// every tray call is recorded.
#[cfg(feature = "qt")]
pub(crate) fn make_tray(window: u64, native: bool, host: &Arc<TrayHost>) -> Result<u64, String> {
    // A real tray icon only in normal mode: anything else must never show one.
    gremlin_ui::system_tray::new_system_tray(
        window,
        native,
        Arc::clone(host) as Arc<dyn TrayBackend>,
    )
    .inspect(|tray| {
        CURRENT_TRAY.store(*tray, Ordering::SeqCst);
        // The update window already waits: the new icon says so (01 S264).
        if UPDATE_WAITING.load(Ordering::SeqCst) {
            QtTrayControl::new().set_tooltip(gremlin_ui::window_plumbing::tray::tip(true));
        }
    })
    .map_err(|e| e.to_string())
}

/// `Backend.activityChanged`: the icon follows the Run (call on the Qt thread).
#[cfg(feature = "qt")]
pub(crate) fn activity_changed(host: &TrayHost) {
    let tray = host.tray();
    if tray != 0 {
        gremlin_ui::system_tray::system_tray_activity(tray);
    }
}

/// The program quit: the tray icon, its window and the native filter go.
#[cfg(feature = "qt")]
pub(crate) fn release_tray(tray: u64) {
    release_with(
        &TRAY_GATE,
        tray,
        gremlin_ui::system_tray::system_tray_release,
    );
}

/// The gate is held only to clear the address (it waits out a read in flight); the Windows
/// release (`call`) runs outside it, so a hung one holds no reader.
#[cfg(feature = "qt")]
fn release_with(gate: &'static std::sync::Mutex<()>, tray: u64, call: impl FnOnce(u64)) {
    {
        let _gate = gate.lock().unwrap_or_else(|e| e.into_inner());
        CURRENT_TRAY.store(0, Ordering::SeqCst);
        // The reader holds the tray's address: it goes before the tray does.
        window_state::global().set_tray_state_reader(None);
    }
    call(tray);
}

#[cfg(test)]
mod tests;
