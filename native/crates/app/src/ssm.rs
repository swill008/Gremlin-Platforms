// SPDX-License-Identifier: GPL-3.0-only

//! Screen Saver Mode's one instance in the program (Python `screen_saver_mode.manager()` and
//! `device_disable.manager()`) and its place in the start and quit order (SSM-REAL).
//!
//! [`Ssm`] holds the mode (`core::screen_saver::ScreenSaverMode`), the device disabler with its
//! Device Helper link (`core::screen_saver::disabler::DeviceDisabler`), the Windows reads and the
//! raw input listener, and the 1 s main-thread timer the mode arms while it is on.
//!
//! - Normal mode ([`Ssm::build`] with `live`): the real Windows layer (`os_win::screen_saver_win`
//!   `WinApi`, `RawListener` with its display-state and timer handlers, `RealDisablerSeams`: the
//!   elevated helper). Under any cargo test it refuses and gives the fakes: a test never turns a
//!   display off, starts the screen saver, registers raw input or starts the elevated helper
//!   (`a_test_never_gets_the_real_windows_layer`).
//! - Test mode: fakes (no screen saver, waits of "never", nothing in front, a listener that never
//!   listens, a helper that never starts), as Python's test mode ran with its hooks off.
//!
//! The program's calls (`start`, `shutdown`, the device hooks, the arrival retry, the tray) are
//! the window backend's ([`SsmProgram`], set by the Qt shell: `gremlin_ui::backends::screen_saver`
//! `program`); without one (the headless test mode) the mode stays off and quit only ends it.
//! Order: [`Ssm::recover_at_start`] at the runtime's build (S24), [`Ssm::start`] at start-up step
//! 85, [`Ssm::shutdown`] at S9, [`Ssm::stop_helper`] at S11.

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use gremlin_core::clock::Clock;
use gremlin_core::event::{Event, HatDirection, InputType, InputValue};
use gremlin_core::modules::OutputModule;
use gremlin_core::notices::MainThread;
use gremlin_core::screen_saver::controller_activity::{
    ControllerActivity, ControllerEvent, ControllerInfo, ControllerTracker, Describe,
};
use gremlin_core::screen_saver::disabler::{
    self, ArrivalFn, DeviceDisabler, DeviceWatch, DisablerSeams, HelperListener, HelperProcess,
    LaunchError,
};
use gremlin_core::screen_saver::{
    InputClock, Listener, MainTimer, OutputInfo, ScreenSaverMode, SsmTrace, WindowsApi,
};
use gremlin_core::sync::lock;
use gremlin_core::threads::{self, TimerHandle};
use gremlin_core::trace;
use gremlin_drivers::abi::{DeviceSummary, Guid};
use gremlin_drivers::device_paths;
use gremlin_drivers::tester_probe;
use gremlin_drivers::xbox_own_pads::OwnPads;
use gremlin_os_win::screen_saver_win::{RawListener, RealDisablerSeams, WinApi};
use serde_json::Value;

/// True when the real Windows layer is never built: a test, test mode or any program that did
/// not turn real mode on (`core::real_mode`; the same rule as the other refusing seams,
/// `os_win::hid_report_scan`, `power_requests`).
fn under_test() -> bool {
    cfg!(test) || gremlin_core::real_mode::refused()
}

/// A listener that never listens (no raw input window in test mode).
struct NoListener;

impl Listener for NoListener {
    fn start(&self) -> Result<(), String> {
        Ok(())
    }
    fn stop(&self) {}
    fn listening(&self) -> bool {
        false
    }
    fn hooks_enabled(&self) -> bool {
        false
    }
    fn arm_timer(&self, _delay_s: f64) -> bool {
        false
    }
    fn arm_poll_timer(&self, _delay_s: f64) -> bool {
        false
    }
    fn watch_controllers(&self, _on: bool) -> bool {
        false
    }
}

/// The Device Helper's Windows calls in test mode: nothing is launched, no pipe opens, no
/// device is read or watched.
struct NoHelper;

const NO_HELPER: &str = "test mode never starts the Device Helper";

impl DisablerSeams for NoHelper {
    fn helper_command(&self, _pipe: &str, _journal: &Path, _key: &Path) -> (String, String) {
        (String::new(), String::new())
    }
    fn launch(
        &self,
        _file: &str,
        _parameters: &str,
    ) -> Result<Arc<dyn HelperProcess>, LaunchError> {
        Err(LaunchError::Failed(NO_HELPER.to_owned()))
    }
    fn listen(&self, _address: &str, _authkey: &[u8]) -> Result<Arc<dyn HelperListener>, String> {
        Err(NO_HELPER.to_owned())
    }
    fn write_key(&self, _path: &Path, _key: &[u8]) -> Result<(), String> {
        Err(NO_HELPER.to_owned())
    }
    fn status(&self, _device_id: &str) -> Result<String, String> {
        Err(NO_HELPER.to_owned())
    }
    fn watch(&self, _on_arrival: ArrivalFn) -> Result<Arc<dyn DeviceWatch>, String> {
        Err(NO_HELPER.to_owned())
    }
    fn random_bytes(&self, n: usize) -> Vec<u8> {
        vec![0; n]
    }
}

/// Python `threads.main_timer`: one shot of the given delay; when it fires the mode's
/// `on_timer` runs on the main thread.
struct MainTick {
    mode: Mutex<Weak<ScreenSaverMode>>,
    main: Arc<dyn MainThread>,
    timer: Mutex<Option<TimerHandle>>,
}

impl MainTimer for MainTick {
    fn arm(&self, delay_s: f64) {
        let mode = lock(&self.mode).clone();
        let main = Arc::clone(&self.main);
        let delay = Duration::from_secs_f64(delay_s.max(0.0));
        let fired = threads::timer("Screen Saver Mode tick", delay, move || {
            main.post(Box::new(move || {
                if let Some(mode) = mode.upgrade() {
                    mode.on_timer();
                }
            }));
        });
        match fired {
            Ok(handle) => {
                let old = lock(&self.timer).replace(handle);
                if let Some(old) = old {
                    old.cancel();
                }
            }
            Err(error) => {
                ::log::error!(target: "system", "Screen Saver Mode: timer not started: {error}");
            }
        }
    }

    fn cancel(&self) {
        let timer = lock(&self.timer).take();
        if let Some(timer) = timer {
            timer.cancel();
        }
    }
}

/// The output module's facts for the wake line (Python `screen_saver_mode._output_ids`,
/// `_output_write_age_s`: `output.held_vjoy_ids`, `plugged_xbox_pads`, `last_write_age_s`).
struct OwnOutput(OutputModule);

impl OutputInfo for OwnOutput {
    fn held_vjoy_ids(&self) -> Vec<u32> {
        self.0.held_vjoy_ids()
    }
    fn plugged_xbox_pads(&self) -> Vec<u32> {
        self.0.plugged_xbox_pads()
    }
    fn last_write_age_s(&self) -> Option<f64> {
        self.0.last_write_age().map(|age| age.as_secs_f64())
    }
}

/// The driver's device list as the controller tracker reads it.
pub(crate) type DeviceList = Arc<dyn Fn() -> Vec<DeviceSummary> + Send + Sync>;

/// A device's own HID instance id ("" when it can't be read), the identity two sticks of one
/// model differ by (12 S7b); `None` where no real device list exists (test mode and tests).
pub(crate) type HidReader = Arc<dyn Fn(Guid) -> String + Send + Sync>;

/// The real reader: DirectInput's instance path for the device, one call at a time.
fn directinput_reader() -> HidReader {
    Arc::new(|guid: Guid| {
        let mut bytes = [0u8; 16];
        bytes[..4].copy_from_slice(&guid.data1.to_be_bytes());
        bytes[4..6].copy_from_slice(&guid.data2.to_be_bytes());
        bytes[6..8].copy_from_slice(&guid.data3.to_be_bytes());
        bytes[8..].copy_from_slice(&guid.data4);
        let number = u128::from_be_bytes(bytes);
        device_paths::hid_instance(number, Some(&tester_probe::directinput_instance_path))
    })
}

/// vJoy's vendor and product id (Python `dill.DeviceSummary.is_virtual`).
const VJOY_VENDOR: u32 = 0x1234;
const VJOY_PRODUCT: u32 = 0xBEAD;

/// What the tracker asks about a device once (Python `controller_activity._describe`: the
/// driver's summary through `hardware.device_info`; `own` for vJoy, then for a pad Gremlin
/// plugged in, `vigem.ids.is_vigem_xbox_summary`). None when the device isn't listed now.
pub(crate) fn describer(
    devices: DeviceList,
    own_pads: Option<Arc<OwnPads>>,
    hid_reader: Option<HidReader>,
) -> Describe {
    Box::new(move |id: &str| {
        let wanted = gremlin_core::modules::guid_key(id);
        let found = devices().into_iter().find(|summary| {
            gremlin_core::modules::guid_key(&crate::test_mode::guid_text(&summary.device_guid))
                == wanted
        })?;
        let own = (found.vendor_id == VJOY_VENDOR && found.product_id == VJOY_PRODUCT)
            || own_pads.as_ref().is_some_and(|pads| {
                pads.note_device(
                    found.vendor_id,
                    found.product_id,
                    &crate::test_mode::guid_text(&found.device_guid),
                )
            });
        Some(ControllerInfo {
            name: crate::test_mode::device_name(&found),
            vendor_id: u16::try_from(found.vendor_id).unwrap_or(0),
            product_id: u16::try_from(found.product_id).unwrap_or(0),
            instance_id: hid_reader
                .as_ref()
                .map(|read| read(found.device_guid))
                .unwrap_or_default(),
            own,
        })
    })
}

/// One joystick event as the tracker's slot sees it (Python `_on_event`: an axis with a
/// number and a value, a button, a hat; keyboard and other events are not the tracker's).
fn controller_event(event: &Event) -> Option<ControllerEvent> {
    match (event.event_type, &event.value) {
        (InputType::JoystickAxis, InputValue::Axis(value)) => {
            let gremlin_core::event::InputId::Index(axis) = event.identifier else {
                return None;
            };
            Some(ControllerEvent::Axis {
                axis,
                value: *value,
            })
        }
        (InputType::JoystickButton, InputValue::Button(pressed)) => {
            Some(ControllerEvent::Button { pressed: *pressed })
        }
        (InputType::JoystickHat, InputValue::Hat(direction)) => Some(ControllerEvent::Hat {
            centred: *direction == HatDirection::Center,
        }),
        _ => None,
    }
}

/// The program's calls on Screen Saver Mode (the window backend's `program` part, set by the
/// Qt shell).
pub(crate) trait SsmProgram: Send + Sync {
    /// `screen_saver_mode_model.start()` (start-up step 85).
    fn start(&self);
    /// `screen_saver_mode_model.shutdown()` (S9).
    fn shutdown(&self);
}

/// `EventListener().device_change_event` for Screen Saver Mode (the arrival retry, S23, and an
/// open window's Wake PC tab): the runtime's hot-plug calls [`Ssm::device_change`] when the
/// device list changed.
#[derive(Default)]
struct Slots {
    next: AtomicU64,
    slots: Mutex<Vec<(u64, Slot)>>,
}

/// One device-change slot.
type Slot = Arc<dyn Fn() + Send + Sync>;

/// The Windows side the mode is built over: the reads and actions, the listener, the helper's
/// seams.
type WindowsSide = (
    Arc<dyn WindowsApi>,
    Arc<dyn Listener>,
    Arc<dyn DisablerSeams>,
);

/// Which Windows layer the mode runs on (what the safety test reads).
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Layer {
    /// The fakes (test mode, and every cargo test).
    Fakes,
    /// `os_win::screen_saver_win` (normal mode).
    Real,
}

/// What the mode is fed from the engine: the output module's facts and the driver's device list.
pub(crate) struct Feeds {
    pub(crate) output: Arc<dyn OutputInfo>,
    pub(crate) describe: Describe,
}

impl Feeds {
    /// Over the engine's output module, device list and own Xbox pads.
    pub(crate) fn of(
        output: &OutputModule,
        devices: DeviceList,
        own_pads: Option<Arc<OwnPads>>,
    ) -> Self {
        Self {
            output: Arc::new(OwnOutput(output.clone())),
            describe: describer(devices, own_pads, (!under_test()).then(directinput_reader)),
        }
    }
}

/// The one Screen Saver Mode and its device disabler.
pub(crate) struct Ssm {
    mode: Arc<ScreenSaverMode>,
    /// The game controller tracker (Python `controller_activity.tracker()`).
    activity: Arc<ControllerActivity>,
    disabler: DeviceDisabler,
    windows: Arc<dyn WindowsApi>,
    /// Test mode's Windows side (`None` on the real layer): what `test.set_windows` and
    /// `test.set_scans` set, and the window's scans.
    fakes: Option<fakes::Fakes>,
    tick: Arc<MainTick>,
    #[cfg(test)]
    layer: Layer,
    /// What the mode reads of the output module (the tests read it back).
    #[cfg(test)]
    output: Arc<dyn OutputInfo>,
    program: Mutex<Option<Arc<dyn SsmProgram>>>,
    arrivals: Slots,
}

impl Ssm {
    /// The mode over the real Windows layer when `live` (normal mode; `hooks` false off-screen
    /// registers no raw input) and not under a cargo test, else over the fakes. `data_folder`
    /// holds the device journal and the helper's key (`<data folder>/screen saver mode`).
    pub(crate) fn build(
        clock: Arc<dyn Clock>,
        main: Arc<dyn MainThread>,
        live: Option<bool>,
        data_folder: &Path,
        feeds: Feeds,
    ) -> Arc<Ssm> {
        let journal = disabler::journal_path(data_folder);
        let key = disabler::key_path(data_folder);
        let disabler_trace: disabler::TraceFn =
            Arc::new(|text: &str| trace::global().screen_saver(text, true, None));
        let tick = Arc::new(MainTick {
            mode: Mutex::new(Weak::new()),
            main,
            timer: Mutex::new(None),
        });
        let input = Arc::new(InputClock::new(Arc::clone(&clock)));
        let fakes = fakes::Fakes::new();
        let raw = match live {
            Some(hooks) if !under_test() => {
                Some(Arc::new(RawListener::new(Arc::clone(&input), hooks)))
            }
            _ => None,
        };
        let (windows, listener, seams): WindowsSide = match &raw {
            Some(raw) => (
                Arc::new(WinApi::new()),
                Arc::clone(raw) as Arc<dyn Listener>,
                Arc::new(RealDisablerSeams::new()),
            ),
            None => (
                Arc::clone(&fakes.windows) as Arc<dyn WindowsApi>,
                Arc::new(NoListener),
                Arc::new(NoHelper),
            ),
        };
        let activity = Arc::new(ControllerActivity::new(Arc::clone(&clock), feeds.describe));
        let output = feeds.output;
        let mode = Arc::new(ScreenSaverMode::new(
            Arc::clone(&clock),
            Arc::clone(&windows),
            input,
            Arc::clone(&listener),
            Some(Arc::clone(&activity) as Arc<dyn ControllerTracker>),
            Arc::clone(&output),
            SsmTrace::tracer(trace::global()),
        ));
        *lock(&tick.mode) = Arc::downgrade(&mode);
        mode.set_main_timer(Some(Arc::clone(&tick) as Arc<dyn MainTimer>));
        if let Some(raw) = &raw {
            set_listener_handlers(raw, &mode);
        }
        let disabler = DeviceDisabler::new(
            journal,
            key,
            seams,
            clock,
            disabler::CONNECT_TIMEOUT_S,
            disabler_trace,
        );
        Arc::new(Ssm {
            mode,
            activity,
            disabler,
            windows,
            fakes: if raw.is_some() { None } else { Some(fakes) },
            tick,
            #[cfg(test)]
            output,
            #[cfg(test)]
            layer: if raw.is_some() {
                Layer::Real
            } else {
                Layer::Fakes
            },
            program: Mutex::new(None),
            arrivals: Slots::default(),
        })
    }

    /// `EventListener().joystick_event` for the controller tracker (Python `attach` connects its
    /// slot, `detach` disconnects it): every joystick event the driver sent, calibrated, before
    /// any input module's gate, on the pump thread. Does nothing while the tracker isn't
    /// attached (the mode is off or Hold while a game controller is in use is off).
    pub(crate) fn joystick_event(&self, event: &Event) {
        if !self.activity.attached() {
            return;
        }
        if let Some(seen) = controller_event(event) {
            self.activity.on_event(&event.device_guid, seen);
        }
    }

    #[cfg(test)]
    pub(crate) fn output_info(&self) -> &Arc<dyn OutputInfo> {
        &self.output
    }

    #[cfg(test)]
    pub(crate) fn activity(&self) -> &Arc<ControllerActivity> {
        &self.activity
    }

    #[cfg(test)]
    pub(crate) fn layer(&self) -> Layer {
        self.layer
    }

    /// The fake Windows side while the mode is on the fakes (test mode, every cargo test).
    pub(crate) fn fakes(&self) -> Option<&fakes::Fakes> {
        self.fakes.as_ref()
    }

    /// The mode (the window backend's manager).
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the Qt shell's window")
    )]
    pub(crate) fn mode(&self) -> &Arc<ScreenSaverMode> {
        &self.mode
    }

    /// The device disabler (the window backend's helper).
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the Qt shell's window")
    )]
    pub(crate) fn disabler(&self) -> &DeviceDisabler {
        &self.disabler
    }

    /// The Windows reads (the window's keyboards and mice).
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the Qt shell's window")
    )]
    pub(crate) fn windows(&self) -> &Arc<dyn WindowsApi> {
        &self.windows
    }

    /// The program's calls (the Qt shell, once its window backend is installed).
    #[cfg_attr(
        not(any(test, feature = "qt")),
        allow(dead_code, reason = "the Qt shell's window")
    )]
    pub(crate) fn set_program(&self, program: Arc<dyn SsmProgram>) {
        *lock(&self.program) = Some(program);
    }

    /// Start-up step 85 (`screen_saver_mode_model.start()`); nothing without the program's
    /// calls (the headless test mode: the mode stays off).
    pub(crate) fn start(&self) {
        let program = lock(&self.program).clone();
        if let Some(program) = program {
            program.start();
        }
    }

    /// S9 (`screen_saver_mode_model.shutdown()`): the program's shutdown, or the mode's own.
    pub(crate) fn shutdown(&self) {
        let program = lock(&self.program).clone();
        match program {
            Some(program) => program.shutdown(),
            None => self.mode.shutdown(),
        }
        self.tick.cancel();
    }

    /// The mode ends (the engine's own end, after the runtime's steps; idempotent).
    pub(crate) fn end(&self) {
        self.mode.shutdown();
        self.tick.cancel();
    }

    /// S11 (`device_disable.manager().stop_helper()`): the helper ends with the program.
    pub(crate) fn stop_helper(&self) {
        self.disabler.stop_helper();
    }

    /// S24 (`_recover_devices`): devices the journal lists as not yet enabled are enabled
    /// again (the helper starts for it; async).
    pub(crate) fn recover_at_start(&self) {
        self.disabler.recover_at_start();
    }

    /// Follows the device list's changes (the arrival retry); returns the slot's id.
    #[cfg_attr(
        not(any(test, feature = "qt")),
        allow(dead_code, reason = "the Qt shell's window")
    )]
    pub(crate) fn connect_device_change(&self, slot: Arc<dyn Fn() + Send + Sync>) -> u64 {
        let id = self.arrivals.next.fetch_add(1, Ordering::SeqCst);
        lock(&self.arrivals.slots).push((id, slot));
        id
    }

    #[cfg_attr(
        not(any(test, feature = "qt")),
        allow(dead_code, reason = "the Qt shell's window")
    )]
    pub(crate) fn disconnect_device_change(&self, id: u64) {
        lock(&self.arrivals.slots).retain(|(slot, _)| *slot != id);
    }

    /// `device_change_event.emit()`: every slot, in connection order, outside the lock.
    pub(crate) fn device_change(&self) {
        // After a plug or unplug a GUID may belong to the other twin (12 S7b).
        self.activity.forget_devices();
        let slots: Vec<Slot> = lock(&self.arrivals.slots)
            .iter()
            .map(|(_, slot)| Arc::clone(slot))
            .collect();
        for slot in slots {
            slot();
        }
    }

    /// `state.screen_saver_mode`: the mode's status as Python's `dataclasses.asdict`.
    pub(crate) fn state(&self) -> Value {
        self.mode.status().to_json()
    }
}

/// Screen Saver Mode as a runtime part: started at step 85, ended at S9.
struct Part(Arc<Ssm>);

impl crate::runtime::Part for Part {
    fn start(&self) -> Result<(), String> {
        self.0.start();
        Ok(())
    }
    fn stop(&self, _limit: Duration) -> Result<(), String> {
        self.0.shutdown();
        Ok(())
    }
}

/// The runtime's Screen Saver Mode step.
pub(crate) fn part(ssm: &Arc<Ssm>) -> Arc<dyn crate::runtime::Part> {
    Arc::new(Part(Arc::clone(ssm)))
}

/// The real listener's thread calls the mode: display state, the keep-off re-send timer and
/// the device-wait poll (Python's `InputClock` handlers). Weak: the mode holds the listener.
fn set_listener_handlers(raw: &RawListener, mode: &Arc<ScreenSaverMode>) {
    let (a, b, c) = (
        Arc::downgrade(mode),
        Arc::downgrade(mode),
        Arc::downgrade(mode),
    );
    raw.set_handlers(
        Some(Arc::new(move |on| {
            if let Some(mode) = a.upgrade() {
                mode.on_display_state(on);
            }
        })),
        Some(Arc::new(move || {
            b.upgrade().and_then(|m| m.on_retry_timer())
        })),
        Some(Arc::new(move || {
            c.upgrade().and_then(|m| m.on_power_wait_timer())
        })),
    );
}

pub(crate) mod fakes;
#[cfg(test)]
mod tests;
#[cfg(feature = "qt")]
pub(crate) mod window;
