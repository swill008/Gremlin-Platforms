// SPDX-License-Identifier: GPL-3.0-only

//! Test mode (Python `gremlin/test_api.py`, spec 13 S32-S37): the program with fake
//! drivers (the "Test Stick", vJoy 1, Xbox pads), keys and mouse remembered instead of
//! sent, and a clock only `test.step_clock` moves. Behaviour tests drive it through the
//! control calls registered here; nothing reaches the PC.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use gremlin_core::clock::{Clock, SystemClock, VirtualClock};
use gremlin_core::control::{Arg, ArgType, CallError, CallSpec, Code, ControlApi, LONG_TIMEOUT};
use gremlin_core::event::{Event, InputId, InputType, InputValue, UUID_KEYBOARD};
use gremlin_core::input_thread::InputThread;
use gremlin_core::modules::{ConnectedDevice, GateSources, InputModules, OutputModule};
use gremlin_core::output::{Key, Outputs};
use gremlin_core::profile_xml::{self, Profile};
use gremlin_core::stores::ModuleFile;
use gremlin_core::sync::{lock, Event as Signal};
use gremlin_core::threads::{self, ThreadHandle};
use gremlin_core::wiring::{
    ActionFactory, InputState, InputStateTable, LogicalControl, LogicalDevice, Wiring,
};
use gremlin_drivers::abi::{DeviceSummary, Guid, JoystickInputData};
use gremlin_drivers::events::{
    event_queue, DriverEvent, EventReceiver, INPUT_AXIS, INPUT_BUTTON, INPUT_HAT,
};
use gremlin_drivers::fakes::{vjoy_guid, FakeJoystickSource, FakeVJoy, FakeXbox};
use gremlin_drivers::hat::HatDirection as DriverHat;
use gremlin_drivers::source::JoystickSource;
use serde_json::{json, Map, Value};

use crate::outputs::{core_hat, AppInputs, Sent, VJoyOut, XboxOut};
use crate::scripts;

/// The switch: the command line flag or the environment variable set to 1.
pub const FLAG: &str = "--test-api";
pub const ENV: &str = "GREMLIN_TEST_API";

/// The vJoy devices test mode provides.
pub const VJOY_IDS: [u32; 1] = [1];
/// The longest a call waits for the input thread (Python `INPUT_WAIT_S`).
const INPUT_WAIT: Duration = Duration::from_secs(5);
/// The longest run.start / run.stop / profile.load wait for the input thread.
const RUN_WAIT: Duration = Duration::from_secs(10);
/// Driver events the queue holds before it drops.
const QUEUE_CAPACITY: usize = 10_000;
/// The Logical Device's module file, below the user folder (D-04-LD-FILE).
const LOGICAL_DEVICE_FILE: [&str; 3] = ["modules", "Logical Device", "module.json"];
/// The modules folder, below the user folder.
const MODULES_FOLDER: &str = "modules";

/// The longest the pump thread idles before it looks at the driver queue again (it is
/// woken at once by each input).
const PUMP_IDLE: Duration = Duration::from_millis(100);
/// How often a call waiting for the pump looks again, in case a wake-up was missed.
const PUMP_POLL: Duration = Duration::from_millis(25);
/// The longest a gap between two presses of a key still counts as the key held down
/// (Python `event_handler.REPEAT_GAP_S`).
const REPEAT_GAP: Duration = Duration::from_millis(1200);

/// Whether test mode was asked for (Python `test_api.requested`).
pub fn requested(args: &[String], env: Option<&str>) -> bool {
    args.iter().any(|a| a == FLAG) || env.is_some_and(|v| v.trim() == "1")
}

/// A GUID as Python's `str(uuid)`: lower case, dashes, no braces.
pub fn guid_text(guid: &Guid) -> String {
    let d = guid.data4;
    format!(
        "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        guid.data1, guid.data2, guid.data3, d[0], d[1], d[2], d[3], d[4], d[5], d[6], d[7]
    )
}

fn device_name(summary: &DeviceSummary) -> String {
    let bytes: Vec<u8> = summary
        .name
        .iter()
        .take_while(|&&c| c != 0)
        .map(|&c| c as u8)
        .collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Letters and digits only, upper case (Python `_norm`), so any GUID spelling matches.
fn norm(text: &str) -> String {
    text.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// One dill input as the program's event, its axis value calibrated by the stick's input
/// module (`EventListener._joystick_event`, `_apply_calibration`).
pub fn to_event(data: &JoystickInputData, modules: &InputModules) -> Option<Event> {
    let guid = guid_text(&data.device_guid);
    let index = InputId::Index(u32::from(data.input_index));
    let (input_type, value) = match data.input_type {
        INPUT_AXIS => (
            InputType::JoystickAxis,
            InputValue::Axis(modules.calibrate(
                &guid,
                u32::from(data.input_index),
                i64::from(data.value),
            )),
        ),
        INPUT_BUTTON => (
            InputType::JoystickButton,
            InputValue::Button(data.value == 1),
        ),
        INPUT_HAT => (
            InputType::JoystickHat,
            InputValue::Hat(core_hat(DriverHat::from_continuous(data.value))),
        ),
        _ => return None,
    };
    Some(Event::new(input_type, index, &guid, value))
}

/// The Logical Device's controls from its module file; none when it is missing.
pub fn read_logical_device(user_folder: &Path) -> LogicalDevice {
    let path: PathBuf = LOGICAL_DEVICE_FILE
        .iter()
        .fold(user_folder.to_path_buf(), |p, part| p.join(part));
    let Ok(text) = fs::read_to_string(&path) else {
        return LogicalDevice::default();
    };
    let file = match ModuleFile::read(&text) {
        Ok(file) => file,
        Err(error) => {
            log::warn!(target: "system", "{} could not be read: {error}", path.display());
            return LogicalDevice::default();
        }
    };
    let controls = file
        .doc
        .get("logical-device")
        .and_then(|ld| ld.get("controls"))
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .filter_map(|row| {
                    let input_type = InputType::from_name(row.get("type")?.as_str()?).ok()?;
                    let id = u32::try_from(row.get("id")?.as_u64()?).ok()?;
                    let uid = row.get("uid").and_then(Value::as_str).unwrap_or("");
                    Some(LogicalControl {
                        input_type,
                        id,
                        uid: uid.to_owned(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    LogicalDevice::new(controls)
}

/// The mode a Run starts in: the profile's start-up mode when it names one of its modes,
/// else its first mode.
pub fn startup_mode(profile: &Profile) -> String {
    let wanted = profile
        .settings
        .child("startup-mode")
        .and_then(profile_xml::Element::text);
    if let Some(name) = wanted {
        if profile.modes.iter().any(|m| m.name == name) {
            return name;
        }
    }
    profile
        .modes
        .first()
        .map_or_else(|| "Default".to_owned(), |m| m.name.clone())
}

#[derive(Default)]
struct RunState {
    path: String,
    profile: Option<Profile>,
    mode: String,
    running: bool,
    paused: bool,
}

/// The program in test mode: devices, the input thread, the open profile and its Run.
pub struct Engine {
    pub clock: VirtualClock,
    input: InputThread<Event>,
    factory: ActionFactory,
    logical: LogicalDevice,
    source: FakeJoystickSource,
    receiver: Mutex<EventReceiver>,
    /// The input modules: claim check and calibration before the wiring.
    modules: InputModules,
    modules_folder: PathBuf,
    /// The user folder (the scripts folder is below it).
    user_folder: PathBuf,
    /// The output module between the actions and the fake vJoy and Xbox drivers.
    output: OutputModule,
    vjoy: Arc<FakeVJoy>,
    vjoy_out: VJoyOut,
    xbox: Arc<FakeXbox>,
    sent: Sent,
    table: InputStateTable,
    /// Lock order: `wiring` before `state`, never the other way.
    state: Mutex<RunState>,
    /// The Run's bindings; used on the input thread only.
    wiring: Mutex<Option<Wiring>>,
    /// Inputs sent that are not at rest: (dill type, index, device) -> GUID (13 S36).
    moved: Mutex<BTreeMap<(u8, u8, String), Guid>>,
    fired: AtomicUsize,
    /// Keys the program sent: when each was last heard (`EventHandler._key_times`).
    key_times: Mutex<BTreeMap<(u32, bool), Duration>>,
    /// The pump thread: the inputs queued, and the count it has handed on (13 S36).
    pump_requested: AtomicU64,
    pump_done: AtomicU64,
    pump_wake: Arc<Signal>,
    pump_stop: Arc<AtomicBool>,
    pump_done_signal: Signal,
    pump_thread: Mutex<Option<ThreadHandle>>,
    /// Screen Saver Mode on fakes, off (`state.screen_saver_mode`).
    screen_saver: gremlin_core::screen_saver::ScreenSaverMode,
    me: Weak<Engine>,
}

impl Engine {
    /// The fakes, the test clock, the input and output modules and the input thread
    /// (started). vJoy devices are opened at Run start (06 S106) and released at Stop.
    pub fn new(user_folder: &Path) -> Result<Arc<Self>, String> {
        let clock = VirtualClock::starting_now();
        let input = InputThread::new(Arc::new(clock.clone()) as Arc<dyn Clock>);
        let source = FakeJoystickSource::with_vjoy(&VJOY_IDS);
        let (queue, receiver) = event_queue(QUEUE_CAPACITY);
        source.start(queue).map_err(|e| e.to_string())?;
        let vjoy = Arc::new(FakeVJoy::new(&VJOY_IDS));
        let xbox = Arc::new(FakeXbox::new());
        let vjoy_out = VJoyOut::new(Arc::clone(&vjoy));
        let modules_folder = user_folder.join(MODULES_FOLDER);
        let output = OutputModule::new(
            Arc::new(vjoy_out.clone()),
            Arc::new(XboxOut::new(Arc::clone(&xbox))),
            Arc::new(clock.clone()),
            &modules_folder,
        );
        let modules = InputModules::new();
        modules.reload(&modules_folder, &gate_sources(&source), None);
        let table = InputStateTable::new();
        let mut factory = ActionFactory::new();
        // Python's test mode fakes only keybd_event: key lookups (`key_from_code`) still
        // ask this PC's keyboard layout, so the keys of a profile resolve the same way.
        factory.set_key_layout(Arc::new(gremlin_os_win::key_layout::WinKeyLayout));
        gremlin_actions::register_all(&mut factory);
        let clock_for_ssm = clock.clone();
        scripts::register(&mut factory);
        let engine = Arc::new_cyclic(|me| Self {
            clock,
            input,
            factory,
            logical: read_logical_device(user_folder),
            source,
            receiver: Mutex::new(receiver),
            modules,
            modules_folder,
            user_folder: user_folder.to_path_buf(),
            output,
            vjoy_out,
            vjoy,
            xbox,
            sent: Sent::default(),
            table,
            state: Mutex::default(),
            wiring: Mutex::new(None),
            moved: Mutex::default(),
            fired: AtomicUsize::new(0),
            key_times: Mutex::default(),
            pump_requested: AtomicU64::new(0),
            pump_done: AtomicU64::new(0),
            pump_wake: Arc::new(Signal::new()),
            pump_stop: Arc::new(AtomicBool::new(false)),
            pump_done_signal: Signal::new(),
            pump_thread: Mutex::new(None),
            screen_saver: crate::ssm::build(Arc::new(clock_for_ssm.clone())),
            me: me.clone(),
        });
        engine.input.start().map_err(|e| e.to_string())?;
        // The program's own keys come back as keyboard input (Python test mode's
        // `keybd_event` calls the keyboard callbacks).
        let weak = Arc::downgrade(&engine);
        engine.sent.set_hook(Some(Arc::new(move |key, down| {
            if let Some(engine) = weak.upgrade() {
                engine.key_heard(key, down);
            }
        })));
        engine.start_pump()?;
        Ok(engine)
    }

    /// Ends the input thread (bounded).
    pub fn shutdown(&self) {
        self.screen_saver.shutdown();
        self.sent.set_hook(None);
        self.source.stop();
        self.pump_stop.store(true, Ordering::SeqCst);
        self.pump_wake.set();
        if let Some(pump) = lock(&self.pump_thread).take() {
            pump.wait(Duration::from_secs(2));
        }
        let _ = self.input.stop(Duration::from_secs(2));
    }

    fn outputs(&self) -> Outputs {
        Outputs::new(
            Box::new(self.output.clone()),
            Box::new(self.output.clone()),
            Box::new(self.sent.clone()),
            Box::new(self.sent.clone()),
        )
    }

    // ---- On the input thread ----------------------------------------------------------

    /// After the wiring ran: the mode and pause state for `state`; the Load Profile
    /// requests it made.
    fn after(&self, wiring: &mut Wiring) -> Vec<String> {
        wiring.drain_mode_changes();
        let mut state = lock(&self.state);
        state.mode = wiring.current_mode().to_owned();
        state.paused = !wiring.is_active();
        drop(state);
        wiring.take_profile_loads()
    }

    fn handle_event(&self, event: Event) {
        let loads = {
            let mut slot = lock(&self.wiring);
            let Some(wiring) = slot.as_mut() else {
                return;
            };
            wiring.process_event(event);
            self.after(wiring)
        };
        self.load_requested(loads);
    }

    fn on_timers(&self) {
        let loads = {
            let mut slot = lock(&self.wiring);
            let Some(wiring) = slot.as_mut() else {
                return;
            };
            wiring.run_due_timers();
            self.after(wiring)
        };
        self.load_requested(loads);
    }

    /// Load Profile (06 S16, S105): Stop, open the file, Run it; later requests of the same
    /// Run are dropped (that Stop ended it).
    fn load_requested(&self, loads: Vec<String>) {
        let Some(path) = loads.into_iter().next() else {
            return;
        };
        if let Err(error) = self.open_here(&path) {
            log::warn!(target: "system", "Load Profile: {error}");
            return;
        }
        if let Err(error) = self.start_here() {
            log::warn!(target: "system", "Load Profile: {error}");
        }
    }

    fn stop_here(&self) {
        self.input.set_handler(None);
        let mut slot = lock(&self.wiring);
        let running = lock(&self.state).running;
        if running {
            if let Some(wiring) = slot.as_mut() {
                wiring.stop();
                self.after(wiring);
            }
            // After Stop's steps: devices released at rest, pads unplugged (06 S17).
            self.output.run_stopped();
        }
        drop(slot);
        lock(&self.state).running = false;
    }

    fn start_here(&self) -> Result<(), String> {
        let (profile, mode) = {
            let state = lock(&self.state);
            if state.running {
                return Ok(());
            }
            let profile = state
                .profile
                .clone()
                .ok_or_else(|| "no profile is open".to_owned())?;
            let mode = startup_mode(&profile);
            (profile, mode)
        };
        // The user scripts load first (`_setup_user_scripts`): their callbacks become
        // bindings of the profile this Run is built from.
        let loading = scripts::load(
            &profile,
            &scripts::LoadWith {
                user_folder: self.user_folder.clone(),
                clock: Arc::new(self.clock.clone()) as Arc<dyn Clock>,
                logical: self.logical.clone(),
                layout: Arc::new(gremlin_os_win::key_layout::WinKeyLayout),
                inputs: AppInputs {
                    table: self.table.clone(),
                    modules: self.modules.clone(),
                    output: self.output.clone(),
                },
                output: self.output.clone(),
                vjoy: self.vjoy_out.clone(),
            },
        );
        scripts::set_active(Some(Arc::clone(&loading.run)));
        let built = Wiring::build_with_logical_device(
            &loading.profile,
            &self.factory,
            self.logical.clone(),
        );
        scripts::set_active(None);
        let mut wiring = built.map_err(|e| e.to_string())?;
        // The input modules read again (`InputModuleRuntime.reload` at a profile change).
        self.modules
            .reload(&self.modules_folder, &gate_sources(&self.source), None);
        wiring.set_outputs(self.outputs());
        wiring.set_input_state(Box::new(AppInputs {
            table: self.table.clone(),
            modules: self.modules.clone(),
            output: self.output.clone(),
        }));
        wiring.run_scope().set_host(Arc::new(self.input.clone()));
        let weak = self.me.clone();
        wiring.run_scope().set_runner(Arc::new(move || {
            if let Some(engine) = weak.upgrade() {
                engine.on_timers();
            }
        }));
        // Output modules read, claimed vJoy devices opened, before any input (06 S106).
        self.output.run_started(wiring.run_scope().clone());
        wiring.start(&mode);
        scripts::start_periodics(&loading.run, &loading.periodics, wiring.run_scope());
        let loads = self.after(&mut wiring);
        *lock(&self.wiring) = Some(wiring);
        lock(&self.state).running = true;
        let weak = self.me.clone();
        self.input.set_handler(Some(Box::new(move |event| {
            if let Some(engine) = weak.upgrade() {
                engine.handle_event(event);
            }
        })));
        self.load_requested(loads);
        Ok(())
    }

    /// Opens the profile file at `path`; once it has been read, the Run stops and it
    /// replaces the open profile (a file that can't be read leaves both as they are).
    fn open_here(&self, path: &str) -> Result<(), String> {
        let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
        let profile =
            profile_xml::read(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
        self.stop_here();
        *lock(&self.wiring) = None;
        let mut state = lock(&self.state);
        state.mode = startup_mode(&profile);
        state.paused = false;
        state.path = path.to_owned();
        state.profile = Some(profile);
        Ok(())
    }

    // ---- The calls (on the control API's threads) -------------------------------------

    fn on_input<T: Send + 'static>(
        &self,
        f: impl FnOnce(&Engine) -> T + Send + 'static,
        wait: Duration,
    ) -> Result<T, CallError> {
        let weak = self.me.clone();
        let outcome = self
            .input
            .call_wait(move || weak.upgrade().map(|engine| f(&engine)), wait)
            .map_err(|e| CallError::new(e.to_string(), Code::Timeout))?;
        outcome.ok_or_else(|| CallError::failed("The program is closing."))
    }

    fn run_start(&self) -> Result<Value, CallError> {
        let started = self.on_input(Engine::start_here, RUN_WAIT)?;
        started.map_err(|reason| {
            let mut text = format!("Could not run the profile: {reason}");
            if !text.ends_with('.') {
                text.push('.');
            }
            CallError::failed(text)
        })?;
        Ok(json!({"run": "running"}))
    }

    fn run_stop(&self) -> Result<Value, CallError> {
        self.on_input(Engine::stop_here, RUN_WAIT)?;
        Ok(json!({"run": "stopped"}))
    }

    fn profile_load(&self, args: &Map<String, Value>) -> Result<Value, CallError> {
        let path = args.get("path").and_then(Value::as_str).unwrap_or_default();
        if !Path::new(path).is_absolute() {
            return Err(CallError::new("Give the full path.", Code::BadArgs));
        }
        if !Path::new(path).is_file() {
            return Err(CallError::new(
                format!("No profile file '{path}'."),
                Code::NotFound,
            ));
        }
        let owned = path.to_owned();
        self.on_input(move |engine| engine.open_here(&owned), RUN_WAIT)?
            .map_err(|reason| {
                CallError::failed(format!("The profile '{path}' didn't open: {reason}."))
            })?;
        Ok(json!({"profile": path}))
    }

    fn state(&self) -> Value {
        let state = lock(&self.state);
        let name = Path::new(&state.path)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        json!({
            "version": env!("CARGO_PKG_VERSION"),
            "api_version": gremlin_core::control::PROTOCOL_VERSION,
            "profile": state.path,
            "profile_name": name,
            "unsaved": false,
            "run": if state.running { "running" } else { "stopped" },
            "paused": state.paused,
            "mode": state.mode,
            // The tracer (core::trace); the program's Health count has no Rust owner yet
            // and no test-mode profile has a binding to a missing output: 0.
            "tracing": gremlin_core::trace::global().enabled(),
            "health": 0,
            "screen_saver_mode": crate::ssm::state(&self.screen_saver),
        })
    }

    fn find_device(&self, wanted: &str) -> Result<Guid, CallError> {
        let key = norm(wanted);
        self.source
            .devices()
            .iter()
            .find(|d| device_name(d) == wanted || norm(&guid_text(&d.device_guid)) == key)
            .map(|d| d.device_guid)
            .ok_or_else(|| {
                CallError::new(
                    format!("No device '{wanted}' (devices lists them)."),
                    Code::NotFound,
                )
            })
    }

    /// The pump thread (the callback path of `dill`): hands what the driver queued to the
    /// input thread, in order, while the control call that sent it waits (13 S36).
    fn start_pump(&self) -> Result<(), String> {
        let weak = self.me.clone();
        let wake = Arc::clone(&self.pump_wake);
        let (stop_flag, stop_wake) = (Arc::clone(&self.pump_stop), Arc::clone(&self.pump_wake));
        let handle = threads::start(
            "test driver pump",
            move || loop {
                let Some(engine) = weak.upgrade() else {
                    return;
                };
                engine.pump_wake.clear();
                // Taken before the queue is read: whatever was queued for these calls
                // is already in it.
                let requested = engine.pump_requested.load(Ordering::SeqCst);
                engine.pump();
                engine.pump_done.store(requested, Ordering::SeqCst);
                engine.pump_done_signal.set();
                let stopping = engine.pump_stop.load(Ordering::SeqCst);
                drop(engine);
                if stopping {
                    return;
                }
                wake.wait_timeout(PUMP_IDLE);
            },
            Some(Box::new(move || {
                stop_flag.store(true, Ordering::SeqCst);
                stop_wake.set();
            })),
        )
        .map_err(|e| e.to_string())?;
        *lock(&self.pump_thread) = Some(handle);
        Ok(())
    }

    /// Hands what the driver queued to the input thread, keeping the input state current:
    /// calibrated, cached, then only what its input module claims (06 S100).
    fn pump(&self) {
        let receiver = lock(&self.receiver);
        while let Some(item) = receiver.try_recv() {
            let DriverEvent::Input(data) = item else {
                continue;
            };
            let Some(event) = to_event(&data, &self.modules) else {
                continue;
            };
            self.table.set(&event);
            if !self
                .modules
                .allows(&event.device_guid, event.event_type, &event.identifier)
            {
                continue;
            }
            // Refused while no Run is on: the event is dropped, as in Python.
            let _ = self.input.deliver(event);
        }
    }

    /// Waits (real time, bounded) until the pump has handed on the first `count` inputs.
    fn wait_pump(&self, count: u64, limit: Duration) -> bool {
        let mut left = limit;
        loop {
            self.pump_done_signal.clear();
            if self.pump_done.load(Ordering::SeqCst) >= count {
                return true;
            }
            if left.is_zero() {
                return false;
            }
            let step = left.min(PUMP_POLL);
            self.pump_done_signal.wait_timeout(step);
            left = left.saturating_sub(step);
        }
    }

    /// A key the program sent, heard as the keyboard hook hears it
    /// (`EventHandler._keyboard_handler`): not an own key in test mode, so it counts as
    /// input; a press of a key already down within the repeat gap is Windows repeating it
    /// and is dropped.
    fn key_heard(&self, key: Key, down: bool) {
        let (scan_code, extended) = (key.scan_code & 0xFF, key.extended);
        let now = self.clock.monotonic();
        let was_down = self.table.key_pressed(scan_code, extended);
        let last = lock(&self.key_times).insert((scan_code, extended), now);
        // A lost release (no repeat within the gap) means a new press; the fake has no
        // Windows key state to ask.
        let repeat = was_down && down && last.is_some_and(|t| now.saturating_sub(t) <= REPEAT_GAP);
        if repeat {
            return;
        }
        let event = Event::new(
            InputType::Keyboard,
            InputId::Key {
                scan_code,
                extended,
            },
            UUID_KEYBOARD,
            InputValue::Button(down),
        );
        self.table.set(&event);
        // Refused while no Run is on: dropped, as for any input.
        let _ = self.input.deliver(event);
    }

    /// One input through the driver's queue and the pump thread, then the input thread;
    /// false if either didn't answer in time.
    fn deliver(&self, guid: Guid, input_type: u8, index: u8, raw: i32) -> bool {
        let rest = match input_type {
            INPUT_HAT => -1,
            _ => 0,
        };
        {
            let mut moved = lock(&self.moved);
            let key = (input_type, index, guid_text(&guid));
            if raw == rest {
                moved.remove(&key);
            } else {
                moved.insert(key, guid);
            }
        }
        self.source.deliver(guid, input_type, index, raw);
        let count = self.pump_requested.fetch_add(1, Ordering::SeqCst) + 1;
        self.pump_wake.set();
        self.wait_pump(count, INPUT_WAIT) && self.input.call_wait(|| (), INPUT_WAIT).is_ok()
    }

    fn send_input(&self, args: &Map<String, Value>) -> Result<Value, CallError> {
        let device = args
            .get("device")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let guid = self.find_device(device)?;
        let kind = args.get("kind").and_then(Value::as_str).unwrap_or_default();
        let index = args
            .get("id")
            .and_then(Value::as_u64)
            .and_then(|n| u8::try_from(n).ok())
            .ok_or_else(|| CallError::new("test.send_input: bad id.", Code::BadArgs))?;
        let value = args.get("value").unwrap_or(&Value::Null);
        let (input_type, raw) = raw_value(kind, value)?;
        let handled = self.deliver(guid, input_type, index, raw);
        Ok(json!({
            "device": guid_text(&guid),
            "raw": raw,
            "handled": handled,
            "settled": handled,
        }))
    }

    fn read_outputs(&self) -> Value {
        json!({
            "vjoy": self.vjoy_out.read(),
            "xbox": XboxOut::new(Arc::clone(&self.xbox)).read(),
            "keyboard": self.sent.keys(),
            "mouse": self.sent.mouse(),
        })
    }

    fn step_clock(&self, args: &Map<String, Value>) -> Value {
        let ms = args.get("ms").and_then(Value::as_u64).unwrap_or(0);
        let step = self.clock.step(Duration::from_millis(ms));
        let fired = self.fired.fetch_add(step.fired, Ordering::SeqCst) + step.fired;
        json!({
            "elapsed_ms": self.clock.elapsed().as_millis(),
            "woken": step.woken,
            "sleeping": self.clock.sleeping(),
            "fired": fired,
            "timers": self.clock.timers(),
            "real_time_timers": [],
            "real_time_kinds": [],
        })
    }

    fn reset(&self) -> Value {
        // The stick's inputs at rest through the driver path first, so what that writes is
        // cleared with the rest.
        let moved: Vec<((u8, u8, String), Guid)> = lock(&self.moved)
            .iter()
            .map(|(k, g)| (k.clone(), *g))
            .collect();
        for ((input_type, index, _), guid) in moved {
            let rest = if input_type == INPUT_HAT { -1 } else { 0 };
            self.deliver(guid, input_type, index, rest);
        }
        self.sent.clear();
        self.vjoy.reset();
        self.vjoy_out.clear();
        self.xbox.reset();
        json!({"reset": true})
    }
}

/// The connected devices for the input modules: the sticks, and the vJoy devices dill
/// lists (`device_initialization.physical_devices` / `vjoy_devices`).
fn gate_sources(source: &FakeJoystickSource) -> GateSources {
    let mut sources = GateSources::default();
    for summary in source.devices() {
        let guid = guid_text(&summary.device_guid);
        match VJOY_IDS
            .iter()
            .find(|&&id| vjoy_guid(id) == summary.device_guid)
        {
            Some(&id) => sources.vjoys.push((id, guid)),
            None => sources.sticks.push(ConnectedDevice {
                guid,
                name: device_name(&summary),
            }),
        }
    }
    sources
}

/// (dill input type, raw value) for test.send_input's value (Python `_raw_value`).
fn raw_value(kind: &str, value: &Value) -> Result<(u8, i32), CallError> {
    let bad = |text: &str| CallError::new(format!("test.send_input: {text}"), Code::BadArgs);
    match kind {
        "axis" => {
            let v = value
                .as_f64()
                .filter(|_| value.is_number())
                .ok_or_else(|| bad("an axis value is a number."))?;
            Ok((INPUT_AXIS, gremlin_drivers::fakes::stick_axis_raw(v)))
        }
        "button" => {
            let pressed = match value {
                Value::Bool(b) => *b,
                Value::Number(n) if n.is_i64() || n.is_u64() => n.as_i64() != Some(0),
                _ => return Err(bad("a button value is true or false.")),
            };
            Ok((INPUT_BUTTON, i32::from(pressed)))
        }
        _ => {
            let xy = value
                .as_array()
                .filter(|a| a.len() == 2)
                .and_then(|a| {
                    let x = a[0].as_i64().filter(|v| (-1..=1).contains(v))?;
                    let y = a[1].as_i64().filter(|v| (-1..=1).contains(v))?;
                    DriverHat::from_xy(i8::try_from(x).ok()?, i8::try_from(y).ok()?)
                })
                .ok_or_else(|| bad("a hat value is [x, y], each -1, 0 or 1."))?;
            Ok((INPUT_HAT, xy.continuous()))
        }
    }
}

type Handler = fn(&Engine, &Map<String, Value>) -> Result<Value, CallError>;

/// The calls the behaviour suite uses (spec 13): Run, profile, state and the test.* calls.
pub fn register_calls(api: &ControlApi, engine: &Arc<Engine>) {
    let add = |name: &str, spec: CallSpec, handler: Handler| {
        let engine = Arc::clone(engine);
        api.register(name, spec, Arc::new(move |args| handler(&engine, args)));
    };
    add(
        "state",
        CallSpec::new("Version, profile, Run state, mode, tracing, Health count."),
        |e, _| Ok(e.state()),
    );
    add(
        "run.start",
        CallSpec::new("Runs the open profile."),
        |e, _| e.run_start(),
    );
    add("run.stop", CallSpec::new("Stops the Run."), |e, _| {
        e.run_stop()
    });
    add(
        "profile.load",
        CallSpec::new("Opens a profile file {path}.")
            .timeout(LONG_TIMEOUT)
            .arg(
                "path",
                Arg::new(ArgType::Str)
                    .required()
                    .help("The profile file's full path."),
            ),
        Engine::profile_load,
    );
    add(
        "test.send_input",
        CallSpec::new(
            "Test mode: a stick input {device, kind, id, value}, as the joystick driver \
             reports it.",
        )
        .arg(
            "device",
            Arg::new(ArgType::Str)
                .required()
                .help("The device's id or shown name."),
        )
        .arg(
            "kind",
            Arg::new(ArgType::Str)
                .required()
                .help("axis, button or hat.")
                .choices(vec![json!("axis"), json!("button"), json!("hat")]),
        )
        .arg(
            "id",
            Arg::new(ArgType::Int)
                .required()
                .help("The input's number.")
                .min(1.0)
                .max(255.0),
        )
        .arg(
            "value",
            Arg::new(ArgType::Any)
                .required()
                .help("axis: -1 to 1; button: true or false; hat: [x, y] (-1, 0, 1)."),
        ),
        Engine::send_input,
    );
    add(
        "test.read_outputs",
        CallSpec::new("Test mode: vJoy, Xbox pads, keys and mouse input sent."),
        |e, _| Ok(e.read_outputs()),
    );
    add(
        "test.step_clock",
        CallSpec::new("Test mode: moves the program's clock on {ms}.")
            .timeout(LONG_TIMEOUT)
            .arg(
                "ms",
                Arg::new(ArgType::Int)
                    .required()
                    .help("Milliseconds.")
                    .min(0.0)
                    .max(3_600_000.0),
            ),
        |e, args| Ok(e.step_clock(args)),
    );
    add(
        "test.reset",
        CallSpec::new("Test mode: forgets sent keys and mouse input; fake devices at rest."),
        |e, _| Ok(e.reset()),
    );
}

/// The control API in test mode: control counted as on, `hello` and the calls above.
pub fn control_api(engine: &Arc<Engine>) -> Arc<ControlApi> {
    let api = ControlApi::new(
        Arc::new(SystemClock) as Arc<dyn Clock>,
        || true,
        env!("CARGO_PKG_VERSION"),
    );
    register_calls(&api, engine);
    api
}

#[cfg(test)]
mod tests {
    use super::*;
    use gremlin_core::modules::default_calibration;
    use gremlin_core::wiring::ControlId;
    use gremlin_drivers::fakes::stick_guid;

    #[test]
    fn the_switch_is_the_flag_or_the_variable() {
        assert!(requested(&["--test-api".into()], None));
        assert!(requested(&[], Some("1")));
        assert!(!requested(&[], Some("0")));
        assert!(!requested(&[], None));
    }

    #[test]
    fn the_stick_guid_reads_as_the_harness_writes_it() {
        assert_eq!(
            guid_text(&stick_guid()),
            "7e570001-0001-7e57-7e57-000000000001"
        );
    }

    #[test]
    fn axis_values_without_a_curve_use_the_default() {
        let modules = InputModules::new();
        let data = |value| JoystickInputData {
            device_guid: stick_guid(),
            input_type: INPUT_AXIS,
            input_index: 1,
            value,
        };
        let axis = |value| to_event(&data(value), &modules).map(|e| e.value);
        assert_eq!(axis(0), Some(InputValue::Axis(0.0)));
        assert_eq!(axis(32767), Some(InputValue::Axis(1.0)));
        assert_eq!(axis(-32768), Some(InputValue::Axis(-1.0)));
        assert!((default_calibration(16384) - 0.5).abs() < 1e-4);
    }

    #[test]
    fn the_stick_and_vjoy_are_told_apart_for_the_gate() {
        let sources = gate_sources(&FakeJoystickSource::with_vjoy(&VJOY_IDS));
        assert_eq!(sources.sticks.len(), 1);
        assert_eq!(sources.sticks[0].name, "Test Stick");
        assert_eq!(sources.vjoys.len(), 1);
        assert_eq!(sources.vjoys[0].0, 1);
    }

    #[test]
    fn send_input_values_are_checked() {
        assert_eq!(
            raw_value("button", &json!(true)).unwrap(),
            (INPUT_BUTTON, 1)
        );
        assert!(raw_value("button", &json!(0.5)).is_err());
        assert_eq!(raw_value("hat", &json!([0, 1])).unwrap(), (INPUT_HAT, 0));
        assert!(raw_value("hat", &json!([2, 0])).is_err());
        assert_eq!(raw_value("axis", &json!(1)).unwrap(), (INPUT_AXIS, 32767));
        assert!(raw_value("axis", &json!("x")).is_err());
    }

    fn engine(tag: &str) -> (Arc<Engine>, PathBuf) {
        let dir =
            std::env::temp_dir().join(format!("gremlin-app-engine-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        (Engine::new(&dir).unwrap(), dir)
    }

    fn key(scan_code: u32) -> Key {
        Key {
            scan_code,
            extended: false,
            virtual_code: 0,
        }
    }

    #[test]
    fn keys_the_program_sends_come_back_as_keyboard_input() {
        let (engine, dir) = engine("keys");
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&seen);
        engine.input.set_handler(Some(Box::new(move |event: Event| {
            lock(&log).push((event.identifier, event.value, event.synthetic));
        })));
        let mut sent = engine.sent.clone();
        gremlin_core::output::KeySender::send_key(&mut sent, key(30), true);
        // Windows repeating the held key is not new input.
        gremlin_core::output::KeySender::send_key(&mut sent, key(30), true);
        gremlin_core::output::KeySender::send_key(&mut sent, key(30), false);
        engine.input.call_wait(|| (), INPUT_WAIT).unwrap();
        let id = InputId::Key {
            scan_code: 30,
            extended: false,
        };
        assert_eq!(
            *lock(&seen),
            vec![
                (id, InputValue::Button(true), false),
                (id, InputValue::Button(false), false)
            ]
        );
        assert!(!engine.table.key_pressed(30, false));
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_press_after_the_repeat_gap_is_a_new_press() {
        let (engine, dir) = engine("gap");
        let count = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&count);
        engine.input.set_handler(Some(Box::new(move |_| {
            counter.fetch_add(1, Ordering::SeqCst);
        })));
        let mut sent = engine.sent.clone();
        gremlin_core::output::KeySender::send_key(&mut sent, key(31), true);
        engine.clock.step(REPEAT_GAP + Duration::from_millis(1));
        gremlin_core::output::KeySender::send_key(&mut sent, key(31), true);
        engine.input.call_wait(|| (), INPUT_WAIT).unwrap();
        assert_eq!(count.load(Ordering::SeqCst), 2);
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_pump_thread_hands_each_input_on_before_the_call_answers() {
        let (engine, dir) = engine("pump");
        let guid = gremlin_drivers::fakes::stick_guid();
        let name = guid_text(&guid);
        // Press, release, press ...: each call answers once the pump has the input in the
        // input state (the stick has no input module here, so none reaches the handler).
        for n in 0..5 {
            let pressed = n % 2 == 0;
            assert!(engine.deliver(guid, INPUT_BUTTON, 1, i32::from(pressed)));
            assert_eq!(
                engine.table.button_pressed(&name, &ControlId::Index(1)),
                pressed
            );
        }
        assert_eq!(engine.pump_done.load(Ordering::SeqCst), 5);
        let pump = lock(&engine.pump_thread).clone().unwrap();
        assert!(pump.is_alive());
        engine.shutdown();
        assert!(
            pump.wait(Duration::from_secs(2)),
            "the pump ends at shutdown"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_idle_input_thread_does_not_sleep_on_the_test_clock() {
        let (engine, dir) = engine("idle");
        engine.input.call_wait(|| (), INPUT_WAIT).unwrap();
        assert_eq!(engine.clock.sleeping(), 0, "idle waits are real time");
        // Other threads' waits still follow the test clock.
        let event = Signal::new();
        let clock = engine.clock.clone();
        let waiter =
            std::thread::spawn(move || clock.wait_timeout(&event, Duration::from_secs(60)));
        let pause = Signal::new();
        for _ in 0..400 {
            if engine.clock.sleeping() > 0 {
                break;
            }
            pause.wait_timeout(Duration::from_millis(5));
        }
        assert_eq!(engine.clock.sleeping(), 1);
        engine.clock.step(Duration::from_secs(61));
        assert!(!waiter.join().unwrap());
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }
}
