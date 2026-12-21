// SPDX-License-Identifier: GPL-3.0-only

//! MAIN-RUN (feature `qt`): the main window's Run over the engine (TMP-83's Run, the
//! modes and the input highlight). Python: `Backend.activate_gremlin`, `_to_input`,
//! `_on_run_started` / `_on_run_stopped` / `_on_mode_changed` and `_highlight_input`
//! (`gremlin/ui/backend.py`), `RunControl` (`gremlin/code_runner.py`).
//!
//! - [`MainRun`] is the window's [`RunPort`]: the Run's facts (running, paused, the mode) are
//!   the engine's, Run / Stop / the toolbar's mode pick go to the engine's input thread as
//!   commands (`input_call`, no wait; `run_direct` waits, bounded), and the highlight holds are
//!   the program's one [`HighlightHolds`] (`shared_state`).
//! - What the Run did comes back through [`WindowEvents`] (the engine's `RunEvents`, on the main
//!   thread): `on_run_started`, `on_run_stopped` and `on_mode_changed` are called on the
//!   Backend, which tells QML (`activityChanged`) and the control API's waiters ([`RunWaits`],
//!   `runStartHandled` / `runStopHandled`).
//! - The highlight feed: every hardware event the engine heard (`ProgramBus::emit_joystick`, Python's
//!   `EventListener().joystick_event`) goes to the main thread and then to the Backend's
//!   `highlight_input` and the axis series. The Backend asks `should_process(event)` for the
//!   event it is highlighting; the answer is the program's one `Significance`
//!   (`JoystickInputSignificant`, shared with the input listener).
//!
//! `RunEvents::run_profile` (a Load Profile action handed to the main window, port question 10, spec 04 row 104)
//! calls `Backend.run_profile`, the window's own Stop, open and Run.

use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::Duration;

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::event::{Event, InputId, InputType, InputValue};
use gremlin_core::mode_notice::ModeChange;
use gremlin_core::notices::{NoticeHub, Topic};
use gremlin_core::sync::lock;
use gremlin_ui::backends::main_backend::RunPort;
use gremlin_ui::input_listener::relay::{Hear, Wants};
use gremlin_ui::input_listener::significance::Significance;
use gremlin_ui::main_window::backend::{HighlightEvent, InputCommand};
use gremlin_ui::main_window::PyError;
use serde_json::{json, Value};

use crate::listener_host::{Highlight, HighlightHolds};
use crate::mode_manager::ModeManager;
use crate::profile_host::ProfileHost;
use crate::runtime::main_jobs::MainJobs;
use crate::test_mode::main_run::{show_start_failed, RunEvents};
use crate::test_mode::Engine;

/// The longest `run_direct` waits for the input thread.
const RUN_WAIT: Duration = Duration::from_secs(10);

// ---- the Backend, as the Run reaches it ----------------------------------------------------

/// What the Run says to the main window's `Backend` object (all on the main thread).
pub(crate) trait BackendCalls: Send + Sync {
    /// A Backend call by name (`on_run_started` [ok, error], `on_run_stopped`,
    /// `on_mode_changed` [name], `run_profile` [path]).
    fn call(&self, name: &str, args: &Value);
    /// `call("on_run_started", [ok, error])`; false when the Backend says the start-failed box
    /// is not to show again (auto-load failing again the same way, gripe 22).
    fn run_started(&self, ok: bool, error: &str) -> bool {
        self.call("on_run_started", &json!([ok, error]));
        true
    }
    /// `EventListener().joystick_event`: the axis series, then the Backend's highlight.
    fn joystick(&self, event: &Event);
}

/// The `Backend` object at an address that is set once the window is installed (the ports are
/// built before the Backend, so the address arrives later); a call before it is dropped.
#[derive(Default)]
pub(crate) struct BackendAt(OnceLock<usize>);

impl BackendAt {
    /// The Backend's address, once `main_backend::install` made it.
    pub(crate) fn set(&self, address: usize) {
        let _ = self.0.set(address);
    }
}

impl BackendCalls for BackendAt {
    fn run_started(&self, ok: bool, error: &str) -> bool {
        let Some(address) = self.0.get() else {
            return true;
        };
        let answer = gremlin_ui::backend_model::call_address(
            *address,
            "on_run_started",
            &json!([ok, error]),
        );
        if let Some(e) = answer.get("error") {
            log::warn!(target: "system", "The main window's on_run_started failed: {e}");
        }
        answer.as_bool().unwrap_or(true)
    }

    fn call(&self, name: &str, args: &Value) {
        let Some(address) = self.0.get() else {
            return;
        };
        let answer = gremlin_ui::backend_model::call_address(*address, name, args);
        if let Some(error) = answer.get("error") {
            log::warn!(target: "system", "The main window's {name} failed: {error}");
        }
    }

    fn joystick(&self, event: &Event) {
        let Some(address) = self.0.get() else {
            return;
        };
        let InputId::Index(id) = event.identifier else {
            return;
        };
        let id = i32::try_from(id).unwrap_or(i32::MAX);
        let value = match event.value {
            InputValue::Axis(v) => v,
            InputValue::Button(pressed) => f64::from(u8::from(pressed)),
            InputValue::Hat(_) => 0.0,
        };
        // The fifth argument: `event.value`, which the Backend asks the monitor about.
        let axis = i32::from(event.event_type == InputType::JoystickAxis);
        gremlin_ui::logical_selector_model::axis_event(
            &event.device_guid,
            axis,
            id,
            value,
            event.synthetic,
        );
        let answer = gremlin_ui::backend_model::call_address(
            *address,
            "highlight_input",
            &json!([
                event.device_guid,
                event.event_type.name(),
                id,
                event.synthetic,
                HighlightEvent::value_to_json(event.value)
            ]),
        );
        if let Some(error) = answer.get("error") {
            log::warn!(target: "system", "The main window's highlight_input failed: {error}");
        }
    }
}

// ---- who waits for the Backend's answers ---------------------------------------------------

/// How many Run and Stop answers the Backend gave (`runStartHandled`, `runStopHandled`) and the
/// last start's result: what the control API's `run.start` / `run.stop` wait on
/// (`control_api._RunWaiter`).
#[derive(Default)]
pub(crate) struct RunWaits {
    state: Mutex<Handled>,
    changed: Condvar,
}

#[derive(Default)]
struct Handled {
    started: u64,
    stopped: u64,
    ok: bool,
    error: String,
}

/// The counts when a request was made: an answer is one that comes after it.
#[derive(Clone, Copy)]
pub(crate) struct Mark {
    started: u64,
    stopped: u64,
}

impl RunWaits {
    /// The answers given so far (armed before the request, so an answer cannot come first).
    pub(crate) fn mark(&self) -> Mark {
        let state = lock(&self.state);
        Mark {
            started: state.started,
            stopped: state.stopped,
        }
    }

    /// `runStartHandled(ok, error)`.
    pub(crate) fn started(&self, ok: bool, error: &str) {
        let mut state = lock(&self.state);
        state.started += 1;
        state.ok = ok;
        state.error = error.to_owned();
        self.changed.notify_all();
    }

    /// `runStopHandled`.
    pub(crate) fn stopped(&self) {
        lock(&self.state).stopped += 1;
        self.changed.notify_all();
    }

    /// Waits (bounded) for a start's answer after `mark`: `(ok, error)`, or `None` when it did
    /// not come within `limit`.
    pub(crate) fn wait_started(&self, mark: Mark, limit: Duration) -> Option<(bool, String)> {
        let state = self.wait_for(limit, |s| s.started > mark.started)?;
        Some((state.ok, state.error.clone()))
    }

    /// Waits (bounded) for a stop's answer after `mark`; false when it did not come.
    pub(crate) fn wait_stopped(&self, mark: Mark, limit: Duration) -> bool {
        self.wait_for(limit, |s| s.stopped > mark.stopped).is_some()
    }

    fn wait_for(
        &self,
        limit: Duration,
        done: impl Fn(&Handled) -> bool,
    ) -> Option<std::sync::MutexGuard<'_, Handled>> {
        let clock = SystemClock;
        let deadline = clock.monotonic() + limit;
        let mut state = lock(&self.state);
        while !done(&state) {
            let left = deadline.checked_sub(clock.monotonic())?;
            let (next, _) = self
                .changed
                .wait_timeout(state, left)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            state = next;
        }
        Some(state)
    }
}

static WAITS: OnceLock<Arc<RunWaits>> = OnceLock::new();

/// The program's one set of waiters (the window's events fill it, the control API's calls wait
/// on it).
pub(crate) fn program_waits() -> Arc<RunWaits> {
    Arc::clone(WAITS.get_or_init(Arc::default))
}

// ---- what the engine tells the window --------------------------------------------------------

/// The engine's `RunEvents` over the Backend: each is called on the main thread.
struct WindowEvents {
    modes: Arc<ModeManager>,
    profile: Arc<ProfileHost>,
    window: Arc<dyn BackendCalls>,
    waits: Arc<RunWaits>,
    notices: Arc<dyn NoticeHub>,
    run_watch: RunWatch,
    /// The name the program shows for a device, for the mode pill (04 S102).
    shown_name: ShownName,
}

/// The name the program shows for a device, given its id and the profile's name for it: the
/// user's own name when set, else the profile's (`DeviceAliases::display_name`). Asked where
/// the pill text is composed, never on the input thread.
pub(crate) type ShownName = Arc<dyn Fn(&str, &str) -> String + Send + Sync>;

/// Told after each Run start and stop (the program passes the live device states' re-ask).
pub(crate) type RunWatch = Arc<dyn Fn() + Send + Sync>;

impl RunEvents for WindowEvents {
    fn on_run_started(&self, ok: bool, error: &str) {
        let show_box = self.window.run_started(ok, error);
        // The mode badge: "Not running" until a Run starts (04 S102).
        #[cfg(feature = "qt")]
        gremlin_ui::mode_notice_model::set_running(ok);
        // The live device states ask again whether they are locked (`control.runStarted`).
        (self.run_watch)();
        if !ok && show_box {
            // The box Python's `CodeRunner` showed: "Could not run the profile."
            show_start_failed(&*self.notices, error);
        }
        if ok {
            // The control API's event feed (13 S62).
            let profile = self
                .profile
                .profile_path()
                .map(|path| path.display().to_string());
            crate::shell::ctl_calls::send_event(
                &*self.notices,
                Topic::RunStarted,
                &json!({ "profile": profile }),
            );
        }
        self.waits.started(ok, error);
    }

    fn on_run_stopped(&self) {
        self.window.call("on_run_stopped", &json!([]));
        #[cfg(feature = "qt")]
        gremlin_ui::mode_notice_model::set_running(false);
        (self.run_watch)();
        crate::shell::ctl_calls::send_event(&*self.notices, Topic::RunStopped, &json!({}));
        self.waits.stopped();
    }

    fn on_activity_changed(&self) {
        self.window.call("activity_changed", &json!([]));
    }

    fn on_mode_changed(&self, change: &ModeChange) {
        let name = change.mode.as_str();
        self.modes.set_stopped_mode(name);
        self.window.call("on_mode_changed", &json!([name]));
        // The mode badge everywhere (04 S102): the words come from core, the badge shows them.
        #[cfg(feature = "qt")]
        gremlin_ui::mode_notice_model::publish(
            name,
            change.held,
            &gremlin_core::mode_notice::pill_text(change, &*self.shown_name).unwrap_or_default(),
        );
    }

    fn flush_last_modes(&self) {
        self.modes.flush();
    }

    fn note_last_mode(&self, name: &str) {
        if let Some(path) = self.profile.profile_path() {
            self.modes.note_mode(&path.display().to_string(), name);
        }
    }

    fn run_profile(&self, path: &str) {
        self.window.call("run_profile", &json!([path]));
    }
}

/// The engine's hardware events to the main thread, then to the window.
struct Feed {
    main: Arc<MainJobs>,
    window: Arc<dyn BackendCalls>,
}

impl Hear for Feed {
    fn joystick(&self, event: &Event) {
        let (event, window) = (event.clone(), Arc::clone(&self.window));
        self.main.post(Box::new(move || window.joystick(&event)));
    }

    fn keyboard(&self, _event: &Event) {}

    fn mouse(&self, _event: &Event) {}
}

// ---- the window's RunPort --------------------------------------------------------------------

/// What [`MainRun::new`] works over.
pub(crate) struct MainRunParts {
    /// None: the program has no engine (the Run answers that it is not available).
    pub engine: Option<Arc<Engine>>,
    pub profile: Arc<ProfileHost>,
    /// The program's one set of input highlighting holds.
    pub holds: Arc<HighlightHolds>,
    pub window: Arc<dyn BackendCalls>,
    pub waits: Arc<RunWaits>,
    pub clock: Arc<dyn Clock>,
    /// `JoystickInputSignificant`: the program's one (`significance::program()`).
    pub significance: Arc<Significance>,
    /// Where the failed-start message goes (the program's notice hub).
    pub notices: Arc<dyn NoticeHub>,
    /// The stopped program's mode and the stored last mode per profile.
    pub modes: Arc<ModeManager>,
    /// Called on the main thread after each start and stop.
    pub run_watch: RunWatch,
    pub shown_name: ShownName,
}

/// `Backend`'s Run, modes and input highlighting over the engine.
pub(crate) struct MainRun {
    engine: Option<Arc<Engine>>,
    profile: Arc<ProfileHost>,
    holds: Arc<HighlightHolds>,
    clock: Arc<dyn Clock>,
    significance: Arc<Significance>,
    modes: Arc<ModeManager>,
    /// The highlight feed's connection to the engine's events (dropping it disconnects).
    _feed: Mutex<Option<crate::program_bus::Guard>>,
}

impl MainRun {
    /// Hands the engine the window's events and connects the highlight feed.
    pub(crate) fn new(parts: MainRunParts) -> Arc<Self> {
        let mut feed = None;
        if let Some(engine) = &parts.engine {
            engine.set_run_events(Arc::new(WindowEvents {
                modes: Arc::clone(&parts.modes),
                profile: Arc::clone(&parts.profile),
                window: Arc::clone(&parts.window),
                waits: parts.waits,
                notices: parts.notices,
                run_watch: parts.run_watch,
                shown_name: parts.shown_name,
            }));
            feed = Some(engine.program_bus().connect(
                Wants {
                    joystick: true,
                    mouse: false,
                },
                Arc::new(Feed {
                    main: engine.main_thread(),
                    window: parts.window,
                }),
            ));
        }
        Arc::new(Self {
            engine: parts.engine,
            profile: parts.profile,
            holds: parts.holds,
            clock: parts.clock,
            significance: parts.significance,
            modes: parts.modes,
            _feed: Mutex::new(feed),
        })
    }

    fn engine(&self) -> Result<&Arc<Engine>, PyError> {
        self.engine.as_ref().ok_or_else(|| {
            PyError::new(
                "RuntimeError",
                "Run isn't available. Restart the program and try again.",
            )
        })
    }

    /// The open profile's first mode, else "Default".
    fn first_mode(&self) -> String {
        self.profile
            .mode_names()
            .into_iter()
            .next()
            .unwrap_or_else(|| "Default".to_owned())
    }
}

impl RunPort for MainRun {
    fn is_running(&self) -> bool {
        self.engine.as_ref().is_some_and(|e| e.run_active())
    }

    fn paused(&self) -> bool {
        self.engine.as_ref().is_some_and(|e| e.run_paused())
    }

    fn current_mode(&self) -> String {
        let mode = self
            .engine
            .as_ref()
            .map(|e| e.run_mode())
            .unwrap_or_default();
        if !mode.is_empty() {
            return mode;
        }
        let stopped = self.modes.stopped_mode();
        if stopped.is_empty() {
            self.first_mode()
        } else {
            stopped
        }
    }

    /// `ModeManager().reset()`: the mode a Run of the open profile starts in (a named start-up
    /// mode, else Last Active), which the stopped program shows.
    fn reset_modes(&self) -> String {
        let mode = self.modes.reset(&self.profile);
        if mode.is_empty() {
            self.first_mode()
        } else {
            mode
        }
    }

    fn input_is_running(&self) -> bool {
        self.engine.as_ref().is_some_and(|e| e.input_is_running())
    }

    fn input_is_inline(&self) -> bool {
        false
    }

    fn input_call(&self, command: &InputCommand) -> Result<(), PyError> {
        let engine = self.engine()?;
        let queued = match command {
            InputCommand::Start { snapshot, mode } => {
                engine.run_snapshot(snapshot.clone(), self.profile.profile_path(), mode.clone())
            }
            InputCommand::Stop => engine.run_stop(),
            InputCommand::SwitchMode(name) => engine.switch_mode(name.clone()),
        };
        // Not queued: no answer will come, so the Backend must not count it (06 THR-QUICK-STOP).
        queued.map_err(|error| PyError::new("RuntimeError", error.to_string()))
    }

    /// The command, and wait (bounded) until the input thread has done it.
    fn run_direct(&self, command: &InputCommand) -> Result<(), PyError> {
        self.input_call(command)?;
        if self.engine()?.wait_input(RUN_WAIT) {
            Ok(())
        } else {
            Err(PyError::new(
                "TimeoutError",
                format!(
                    "The Run didn't finish its command within {} s.",
                    RUN_WAIT.as_secs()
                ),
            ))
        }
    }

    fn hold_highlight(&self, holder: &str) {
        self.holds.hold(holder);
    }

    fn release_highlight(&self, holder: &str) {
        self.holds.release(holder, Duration::ZERO);
    }

    fn suspend_highlight(&self) -> bool {
        self.holds.suspended()
    }

    fn devices_switching(&self) -> bool {
        self.engine
            .as_ref()
            .is_some_and(|e| e.screen_saver().disabler().switching())
    }

    fn should_process(&self, event: &HighlightEvent) -> bool {
        event
            .to_event()
            .is_some_and(|e| self.significance.should_process(&e, self.clock.monotonic()))
    }
}

#[cfg(test)]
pub(crate) mod tests;
