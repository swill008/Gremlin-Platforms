// SPDX-License-Identifier: GPL-3.0-only

//! The program's runtime (J1 group C): the device list and its hot-plug, the input path, the
//! output drivers, Screen Saver Mode and the control API, started and stopped in the Python
//! program's order (`joystick_gremlin.py`; plan sections 2a and 2b). Normal mode builds it
//! over the real drivers, test mode over fakes (D-RUST-J-TESTMODE: one program).
//!
//! Order (golden: `test/golden_files/runtime_order_expected.json`, from `main()` over fakes):
//! - [`Runtime::build`]: the device scan (start-up steps 37-38; a failed scan is kept for
//!   the shell's `MainFailure.qml`, step 68), then the event listener with its hot-plug
//!   (step 55);
//! - [`Runtime::after_window`]: the vJoy notice (step 77), then OSC discovery, OSC's
//!   always-listen port, Screen Saver Mode and the control API (steps 83-87), each failure
//!   logged as Python's `Could not start ...` and the next one still started;
//! - [`Runtime::shutdown`]: `shutdown_cleanup`'s steps S3-S13 ([`Step::SHUTDOWN`]), each only
//!   when it was built, each bounded, each failure logged as `Shutdown: <step>` and the next
//!   one still run. The shell then stops the threads, flushes and releases Qt (S14-S24).
//!
//! No lock of the runtime is held while a part runs.
#![cfg_attr(
    not(test),
    allow(
        dead_code,
        reason = "main builds through it once the context's owners exist (groups E and F);                   until then the tests build it"
    )
)]

pub(crate) mod device_env;
pub(crate) mod devices;
pub(crate) mod hosts;
pub(crate) mod main_jobs;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::error::GremlinError;
use gremlin_core::sync::lock;
use gremlin_core::Result;

use crate::context::{AppContext, Mode};
use crate::server::ControlSwitch;
use crate::test_mode::Engine;
use devices::{DeviceList, HotPlug};

/// `_QUIT_STOP_LIMIT_S`: the longest quitting waits for the Run's Stop (01 S95).
pub(crate) const QUIT_STOP_LIMIT: Duration = Duration::from_secs(5);

/// One step of the runtime's start or shutdown (Python's `shutdown_cleanup` blocks, in
/// their order; their log names are Python's).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Step {
    /// S3: `EventListener.terminate` (hot-plug timer, hooks, driver callbacks).
    EventListener,
    /// S4: the Run stops on the input thread, at most [`QUIT_STOP_LIMIT`].
    RunStop,
    /// S5: the process monitor.
    ProcessMonitor,
    /// S6: OSC's always-listen port.
    OscAlwaysListen,
    /// S7: OSC discovery.
    OscDiscovery,
    /// S8: text to speech's engine.
    TextToSpeech,
    /// S9: Screen Saver Mode.
    ScreenSaverMode,
    /// S10: the control API's pipe.
    ControlApi,
    /// S11: the Device Helper.
    DeviceHelper,
    /// S12: every vJoy device released, every Xbox pad unplugged.
    Drivers,
    /// S13: the notice hub sends nothing more.
    NoticeHub,
}

impl Step {
    /// `shutdown_cleanup`'s order.
    pub(crate) const SHUTDOWN: [Step; 11] = [
        Step::EventListener,
        Step::RunStop,
        Step::ProcessMonitor,
        Step::OscAlwaysListen,
        Step::OscDiscovery,
        Step::TextToSpeech,
        Step::ScreenSaverMode,
        Step::ControlApi,
        Step::DeviceHelper,
        Step::Drivers,
        Step::NoticeHub,
    ];

    /// `main()`'s steps after the window (83-87).
    pub(crate) const AFTER_WINDOW: [Step; 4] = [
        Step::OscDiscovery,
        Step::OscAlwaysListen,
        Step::ScreenSaverMode,
        Step::ControlApi,
    ];

    /// The name in the `Shutdown: <name>` log line.
    pub(crate) fn shutdown_name(self) -> &'static str {
        match self {
            Step::EventListener => "event listener",
            Step::RunStop => "Stop",
            Step::ProcessMonitor => "backend",
            Step::OscAlwaysListen => "OSC",
            Step::OscDiscovery => "OSC discovery",
            Step::TextToSpeech => "text to speech",
            Step::ScreenSaverMode => "Screen Saver Mode",
            Step::ControlApi => "control API",
            Step::DeviceHelper => "device helper",
            Step::Drivers => "vJoy / Xbox",
            Step::NoticeHub => "notice hub",
        }
    }

    /// The log line when its start fails (only the steps of [`Step::AFTER_WINDOW`]).
    pub(crate) fn start_failure(self) -> &'static str {
        match self {
            Step::OscDiscovery => "Could not start OSC discovery",
            Step::OscAlwaysListen => "Could not start OSC listening",
            Step::ScreenSaverMode => "Could not start Screen Saver Mode",
            Step::ControlApi => "Could not start the control API",
            _ => "Could not start",
        }
    }

    /// How long its stop may take: the Run's Stop has its own limit.
    fn limit(self, limit: Duration) -> Duration {
        if self == Step::RunStop {
            QUIT_STOP_LIMIT
        } else {
            limit
        }
    }
}

/// One piece the runtime starts and stops.
pub(crate) trait Part: Send + Sync {
    /// Its start after the window (only the steps of [`Step::AFTER_WINDOW`] are started).
    fn start(&self) -> std::result::Result<(), String> {
        Ok(())
    }
    /// Its stop at quit, within `limit`.
    fn stop(&self, limit: Duration) -> std::result::Result<(), String>;
}

/// A part that only stops.
pub(crate) struct StopPart(Box<dyn Fn(Duration) -> std::result::Result<(), String> + Send + Sync>);

impl StopPart {
    pub(crate) fn part(
        stop: impl Fn(Duration) -> std::result::Result<(), String> + Send + Sync + 'static,
    ) -> Arc<dyn Part> {
        Arc::new(Self(Box::new(stop)))
    }
}

impl Part for StopPart {
    fn stop(&self, limit: Duration) -> std::result::Result<(), String> {
        (self.0)(limit)
    }
}

/// The parts a build made, by step (only what exists is stopped: Python's "only one that
/// was loaded").
#[derive(Default, Clone)]
pub(crate) struct Parts(BTreeMap<Step, Arc<dyn Part>>);

impl Parts {
    pub(crate) fn insert(&mut self, step: Step, part: Arc<dyn Part>) {
        self.0.insert(step, part);
    }

    fn get(&self, step: Step) -> Option<Arc<dyn Part>> {
        self.0.get(&step).cloned()
    }
}

/// What the build is given besides the context.
#[derive(Debug, Clone, Default)]
pub(crate) struct Options {
    /// Off-screen: no keyboard or mouse hooks (start-up steps 16, 24). Test mode has none
    /// either way; normal mode's hooks read it.
    #[allow(dead_code, reason = "normal mode's hooks read it (stage J3)")]
    pub no_hooks: bool,
    /// The user folder (`%USERPROFILE%/Gremlin Platforms`): the control API's endpoint file,
    /// the modules folder and the scripts below it.
    pub user_folder: PathBuf,
}

/// Runs one step; a failure (an error or a panic) is logged as `name` with the reason on
/// the next line (Python's `log.exception(name)`), noted in `steps`, and not passed on.
fn run_step(
    steps: &Mutex<Vec<String>>,
    name: &str,
    step: impl FnOnce() -> std::result::Result<(), String>,
) {
    let reason = match catch_unwind(AssertUnwindSafe(step)) {
        Ok(Ok(())) => return,
        Ok(Err(error)) => error,
        Err(panic) => {
            let text = panic
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| panic.downcast_ref::<&str>().map(|s| (*s).to_owned()))
                .unwrap_or_default();
            format!("panic: {text}")
        }
    };
    ::log::error!(target: "system", "{name}\n{reason}");
    lock(steps).push(format!("ERROR: {name}"));
}

/// The running program's engine. Built after the context, before the QML engine loads.
pub(crate) struct Runtime {
    parts: Parts,
    /// The device list (`device_initialization`).
    devices: Option<Arc<DeviceList>>,
    /// `str(e)[1:-1]` of a failed start-up scan, for `MainFailure.qml`'s `errorString`.
    device_error: Option<String>,
    /// Test mode's engine (fakes, the test clock, the control calls).
    engine: Option<Arc<Engine>>,
    /// Steps run so far, in order (what the order tests read).
    log: Arc<Mutex<Vec<String>>>,
}

impl Runtime {
    /// Builds the runtime over `context`: test mode over fakes; normal mode's real drivers
    /// are not built yet (the program refuses to start without test mode until J3).
    pub(crate) fn build(context: &AppContext, options: Options) -> Result<Runtime> {
        match context.mode {
            Mode::Test => Self::build_test(context, &options),
            Mode::Normal => Err(GremlinError::MissingImplementation(
                "the runtime over the real drivers (normal mode) is built at stage J3".to_owned(),
            )),
        }
    }

    fn build_test(context: &AppContext, options: &Options) -> Result<Runtime> {
        let engine = Engine::new(&options.user_folder).map_err(GremlinError::Gremlin)?;
        // Steps 37-38: the device list and the vJoy checks over the fakes.
        let devices = DeviceList::new(
            engine.device_driver(),
            engine.vjoy_setup(),
            device_env::AppDeviceEnv::new(
                Arc::clone(&context.config),
                Arc::clone(&context.clock),
                engine.device_driver(),
                options.user_folder.join("modules"),
            ),
            Arc::clone(&context.notices),
            engine.main_thread(),
        );
        let device_error = devices.initialize().err().map(|e| e.to_string());
        // Step 55: the event listener and its hot-plug.
        let hot_plug = HotPlug::new(Arc::clone(&devices), engine.hot_plug_sink());
        engine.set_hot_plug(Arc::clone(&hot_plug));
        let mut parts = Parts::default();
        let (e, h) = (Arc::clone(&engine), Arc::clone(&hot_plug));
        parts.insert(
            Step::EventListener,
            StopPart::part(move |_| {
                h.terminate();
                e.close_listener();
                Ok(())
            }),
        );
        let e = Arc::clone(&engine);
        parts.insert(
            Step::RunStop,
            StopPart::part(move |limit| e.stop_for_quit(limit)),
        );
        let e = Arc::clone(&engine);
        parts.insert(
            Step::TextToSpeech,
            StopPart::part(move |_| {
                e.close_speech();
                Ok(())
            }),
        );
        let e = Arc::clone(&engine);
        parts.insert(
            Step::ScreenSaverMode,
            StopPart::part(move |_| {
                e.screen_saver_shutdown();
                Ok(())
            }),
        );
        parts.insert(
            Step::ControlApi,
            ControlSwitch::new(
                crate::test_mode::control_api(&engine),
                Arc::clone(&context.config),
                Arc::clone(&context.notices),
                options.user_folder.clone(),
                true,
            ),
        );
        let e = Arc::clone(&engine);
        parts.insert(
            Step::Drivers,
            StopPart::part(move |_| {
                e.release_drivers();
                Ok(())
            }),
        );
        Ok(Runtime {
            parts,
            devices: Some(devices),
            device_error,
            engine: Some(engine),
            log: Arc::default(),
        })
    }

    /// A runtime over the given parts (the order tests).
    #[cfg(test)]
    pub(crate) fn from_parts(parts: Parts) -> Runtime {
        Runtime {
            parts,
            devices: None,
            device_error: None,
            engine: None,
            log: Arc::default(),
        }
    }

    /// The failed start-up scan's text (step 68), if it failed.
    #[cfg_attr(not(test), allow(dead_code, reason = "the shell reads it at J3"))]
    pub(crate) fn device_error(&self) -> Option<&str> {
        self.device_error.as_deref()
    }

    /// The device list.
    #[cfg_attr(
        not(test),
        allow(dead_code, reason = "the shell and screens read it at J3")
    )]
    pub(crate) fn devices(&self) -> Option<&Arc<DeviceList>> {
        self.devices.as_ref()
    }

    /// Test mode's engine.
    #[cfg_attr(
        not(test),
        allow(dead_code, reason = "main calls it once test mode switches")
    )]
    pub(crate) fn engine(&self) -> Option<&Arc<Engine>> {
        self.engine.as_ref()
    }

    /// The window is up: the vJoy notice (step 77), then steps 83-87 in order.
    pub(crate) fn after_window(&self) {
        if let Some(devices) = &self.devices {
            devices.announce_vjoy_problems();
        }
        for step in Step::AFTER_WINDOW {
            let Some(part) = self.parts.get(step) else {
                continue;
            };
            lock(&self.log).push(format!("start {step:?}"));
            run_step(&self.log, step.start_failure(), || part.start());
        }
    }

    /// `shutdown_cleanup` (S3-S13), once: each built step within `limit` (the Run's Stop
    /// within [`QUIT_STOP_LIMIT`]); a failing step is logged and the next one runs. Then the
    /// engine's own threads end (bounded).
    pub(crate) fn shutdown(self, limit: Duration) {
        for step in Step::SHUTDOWN {
            let Some(part) = self.parts.get(step) else {
                continue;
            };
            lock(&self.log).push(format!("stop {step:?}"));
            let name = format!("Shutdown: {}", step.shutdown_name());
            run_step(&self.log, &name, || part.stop(step.limit(limit)));
        }
        if let Some(engine) = &self.engine {
            engine.shutdown();
        }
    }

    /// The steps run so far.
    #[cfg(test)]
    pub(crate) fn steps(&self) -> Arc<Mutex<Vec<String>>> {
        Arc::clone(&self.log)
    }
}
