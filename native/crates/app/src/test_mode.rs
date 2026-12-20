// SPDX-License-Identifier: GPL-3.0-only

//! Test mode (Python `gremlin/test_api.py`, spec 13 S32-S37): the program with fake
//! drivers (the "Test Stick", vJoy 1, Xbox pads), keys and mouse remembered instead of
//! sent, and a clock only `test.step_clock` moves. Behaviour tests drive it through the
//! control calls registered here; nothing reaches the PC.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::Duration;

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::config::Config;
use gremlin_core::control::{Arg, ArgType, CallError, CallSpec, Code, ControlApi, LONG_TIMEOUT};
use gremlin_core::event::{Event, InputId, InputType, InputValue, UUID_KEYBOARD};
use gremlin_core::health::{self, Facts};
use gremlin_core::input_monitor::{InputMonitor, MonitorNames};
use gremlin_core::input_thread::InputThread;
use gremlin_core::modules::{guid_key, Claim, InputModules, Kind, OutputModule, UUID_OSC};
use gremlin_core::notices::MainThread;
use gremlin_core::output::{HostRecorder, MouseSender, Outputs};
use gremlin_core::profile_model::settings::Settings;
use gremlin_core::profile_xml::{self, Profile};
use gremlin_core::stores::ModuleFile;
use gremlin_core::sync::{lock, Event as Signal};
use gremlin_core::threads::{self, ThreadHandle};
use gremlin_core::wiring::{ActionFactory, InputState, InputStateTable, LogicalDevice, Wiring};
use gremlin_drivers::abi::{DeviceSummary, Guid, JoystickInputData};
use gremlin_drivers::events::{
    event_queue, DriverEvent, EventQueue, EventReceiver, INPUT_AXIS, INPUT_BUTTON, INPUT_HAT,
};
use gremlin_drivers::fakes::{VJoySpec, HATS};
use gremlin_drivers::hat::HatDirection as DriverHat;
use gremlin_drivers::source::JoystickSource;
use gremlin_drivers::vjoy_output::AXIS_COUNT;
use serde_json::{json, Map, Value};

use gremlin_os_win::event_hook::{drain_key_events, KeyEvent, Shared as HookQueue, Wake};
use gremlin_os_win::osc_manager::OscManager;
use gremlin_os_win::sendinput::{WinKeySender, WinMouse, SENDER_FLUSH};

use crate::axis_refresh;
#[cfg(test)]
use crate::hook_host::HookPort;
use crate::hook_host::{HookHost, MouseFeed, NoHooks};
use crate::host::Host;
use crate::module_sources::{ModuleSources, Told};
use crate::osc_feedback::{AppFeedbackSources, OscFeedback};
use crate::osc_host::{self, AppOscHost};
use crate::outputs::{
    core_hat, fake_key_send, AppInputs, RecordedMouse, Sent, SharedKeys, VJoyOut, XboxOut,
};
use crate::runtime::devices::{DeviceDriver, DeviceInfo, HotPlug, HotPlugSink, VJoySetup};
use crate::runtime::drivers::{Drivers, Fakes, Live, VJoyDriver, XboxDriver};
use crate::runtime::hosts::{Hosts, LiveOsc};
use crate::runtime::main_jobs::MainJobs;
use crate::script_osc::{AppOscInputs, AppScriptOsc, Targets};
use crate::scripts;

/// The switch: the command line flag or the environment variable set to 1.
pub const FLAG: &str = "--test-api";
pub const ENV: &str = "GREMLIN_TEST_API";

/// The vJoy devices test mode provides when `GREMLIN_TEST_VJOYS` is not set.
pub const VJOY_IDS: [u32; 1] = [1];
/// More vJoy devices for test mode (13 S114, D-13-TEST-VJOYS): `id:axes:buttons:hats`, comma
/// separated, e.g. `1:8:128:1,2:8:52:1`. Read once, at test-mode start.
pub const VJOYS_ENV: &str = "GREMLIN_TEST_VJOYS";

/// The devices for `env` (the variable's text): none set gives vJoy 1 as always (13 S114).
pub fn vjoy_specs_from(env: Option<&str>) -> Result<Vec<VJoySpec>, String> {
    match env.map(str::trim).filter(|text| !text.is_empty()) {
        None => Ok(VJOY_IDS
            .iter()
            .enumerate()
            .map(|(position, &id)| VJoySpec::default_at(id, position))
            .collect()),
        Some(text) => VJoySpec::parse_list(text).map_err(|why| format!("{VJOYS_ENV}: {why}")),
    }
}

/// The test-mode vJoy devices, from the environment once; a bad value is refused at start
/// ([`check_vjoys_env`]) and reads here as the default.
pub fn vjoy_specs() -> &'static [VJoySpec] {
    static SPECS: OnceLock<Vec<VJoySpec>> = OnceLock::new();
    SPECS.get_or_init(|| {
        let text = std::env::var(VJOYS_ENV).ok();
        vjoy_specs_from(text.as_deref())
            .or_else(|_| vjoy_specs_from(None))
            .unwrap_or_default()
    })
}

/// The ids of [`vjoy_specs`].
pub fn vjoy_ids() -> &'static [u32] {
    static IDS: OnceLock<Vec<u32>> = OnceLock::new();
    IDS.get_or_init(|| vjoy_specs().iter().map(|spec| spec.id).collect())
}

/// Test mode refuses to start on a bad `GREMLIN_TEST_VJOYS` (13 S114).
pub fn check_vjoys_env() -> Result<(), String> {
    vjoy_specs_from(std::env::var(VJOYS_ENV).ok().as_deref()).map(|_| ())
}
/// The longest a call waits for the input thread (Python `INPUT_WAIT_S`).
const INPUT_WAIT: Duration = Duration::from_secs(5);
/// Python's `SETTLE_LIMIT_S`: how long `send_input` waits for playing macros to reach a wait.
const SETTLE_LIMIT: Duration = Duration::from_secs(2);
/// The longest run.start / run.stop / profile.load wait for the input thread.
const RUN_WAIT: Duration = Duration::from_secs(10);
/// Driver events the queue holds before it drops.
const QUEUE_CAPACITY: usize = 10_000;
/// The settings file, below the user folder (`config.py` `_config_file_path`).
const CONFIG_FILE: &str = "configuration.json";
/// The Logical Device's module file, below the user folder (D-04-LD-FILE).
const LOGICAL_DEVICE_FILE: [&str; 3] = ["modules", "Logical Device", "module.json"];
/// A device's module file in its folder (`store.MODULE_FILE`).
const MODULE_FILE: &str = "module.json";
/// The modules folder, below the user folder.
const MODULES_FOLDER: &str = "modules";
/// The most times one input's mode changes refresh the axes in turn (a refresh that
/// changes the mode again refreshes again).
const MODE_REFRESH_ROUNDS: usize = 8;

/// The longest the pump thread waits on the driver queue before a pass with nothing new (its
/// wait ends at once when the driver queues an event or the engine wakes it, PUMP-WAKE).
const PUMP_IDLE: Duration = Duration::from_millis(100);
/// How often a call waiting for the pump looks again, in case a wake-up was missed.
const PUMP_POLL: Duration = Duration::from_millis(25);
/// The longest shutdown waits for the pump thread to end.
const PUMP_STOP_WAIT: Duration = Duration::from_secs(2);
/// The longest a gap between two presses of a key still counts as the key held down
/// (Python `event_handler.REPEAT_GAP_S`).
const REPEAT_GAP: Duration = Duration::from_millis(1200);

/// Whether test mode was asked for (Python `test_api.requested`).
pub fn requested(args: &[String], env: Option<&str>) -> bool {
    args.iter().any(|a| a == FLAG) || env.is_some_and(|v| v.trim() == "1")
}

/// The GUID seed of the next `test.plug` stick (the Test Stick is 1), as Python's.
static NEXT_PLUG_SEED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(2);

/// The Test Stick's input module as test mode seeds it (D-CTL-API-ADDITIONS 5): its folder's
/// `module.json` and `device.json`, claiming what the fake stick has (its DirectInput axes,
/// the buttons and hats), so Calibration, Auto Mapping, Device Bindings and Search have a
/// device to show.
fn test_stick_module_files() -> (Value, Value) {
    use gremlin_drivers::fakes::{stick_guid, FakeJoystickSource, STICK_NAME};
    let id = gremlin_core::modules::stored_guid_key(&guid_text(&stick_guid()));
    // What the fake stick itself reports (axes by DirectInput number), not a second list.
    let devices = FakeJoystickSource::with_vjoy(&[]).devices();
    let stick = &devices[0];
    let axes: Vec<u32> = stick
        .axis_map
        .iter()
        .take(stick.axis_count as usize)
        .map(|m| m.axis_index)
        .collect();
    let buttons: Vec<u32> = (1..=stick.button_count).collect();
    let hats: Vec<u32> = (1..=stick.hat_count).collect();
    let module = json!({
        "kind": "control.hardware",
        "device": STICK_NAME,
        "direction": "source",
        "boundGuidLocal": id,
        "claim": {
            "axes": axes,
            "buttons": buttons,
            "hats": hats,
            "keys": [],
            "friendly": {},
        },
        "nodes": [],
    });
    let device = json!({"format": 1, "id": id, "name": STICK_NAME});
    (module, device)
}

/// Writes the Test Stick's module at test-mode start, when it has none yet (the program's
/// temporary user folder, never a real one). Its folder is found by its id first, as every
/// writer finds a device's folder (03 S130, 10 S64: one folder per device): a stick renamed in
/// the Device Library keeps its renamed folder, and no second "Test Stick" folder is made.
/// With no folder holding its id: `modules/Test Stick`. Called before the runtime is built,
/// so the module store reads it.
pub(crate) fn seed_test_stick_module(user_folder: &Path) -> std::io::Result<()> {
    use gremlin_core::modules::{dir_of_id, folder_name_for, read_folders, ID_FILE, MODULE_FILE};
    let (module, device) = test_stick_module_files();
    let id = device["id"].as_str().unwrap_or_default();
    let modules = user_folder.join("modules");
    let folder = dir_of_id(&read_folders(&modules), id)
        .map(|found| found.path.clone())
        .unwrap_or_else(|| modules.join(folder_name_for(gremlin_drivers::fakes::STICK_NAME)));
    let module_path = folder.join(MODULE_FILE);
    if module_path.exists() {
        return Ok(());
    }
    fs::create_dir_all(&folder)?;
    // A found folder keeps its own device.json (its shown name may be the user's alias).
    let id_path = folder.join(ID_FILE);
    if !id_path.exists() {
        fs::write(
            id_path,
            serde_json::to_string_pretty(&device).unwrap_or_default(),
        )?;
    }
    fs::write(
        module_path,
        serde_json::to_string_pretty(&module).unwrap_or_default(),
    )
}

/// `test.set_driver` {driver, state} (13 S47): the driver checks read this state.
fn set_driver(args: &Map<String, Value>) -> Result<Value, CallError> {
    use gremlin_core::test_drivers;
    let name = args
        .get("driver")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let state_text = args
        .get("state")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let key = test_drivers::driver_key(name).ok_or_else(|| {
        CallError::new(
            format!("No driver '{name}'; use hidhide, vjoy or vigem."),
            Code::BadArgs,
        )
    })?;
    let state = test_drivers::State::parse(state_text).ok_or_else(|| {
        CallError::new(
            format!("No state '{state_text}'; use installed, missing or old."),
            Code::BadArgs,
        )
    })?;
    test_drivers::set(key, state);
    Ok(json!({"driver": name, "state": state_text}))
}

/// A GUID as Python's `str(uuid)`: lower case, dashes, no braces.
pub fn guid_text(guid: &Guid) -> String {
    let d = guid.data4;
    format!(
        "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        guid.data1, guid.data2, guid.data3, d[0], d[1], d[2], d[3], d[4], d[5], d[6], d[7]
    )
}

pub fn device_name(summary: &DeviceSummary) -> String {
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

/// The Logical Device's controls from its module file; none when it is missing or can't
/// be read.
pub fn read_logical_device(user_folder: &Path) -> LogicalDevice {
    let path: PathBuf = LOGICAL_DEVICE_FILE
        .iter()
        .fold(user_folder.to_path_buf(), |p, part| p.join(part));
    // A file that can't be read is left alone (`logical_device_file.load`).
    let reason = gremlin_core::module_file_io::damage_reason(&path);
    if !reason.is_empty() {
        log::warn!(
            target: "system",
            "The Logical Device file can't be read ({reason}): {}. It was left as it is and won't be saved over.",
            path.display()
        );
        return LogicalDevice::default();
    }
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
    // The rows load as Python's `load_dict` loads them: refused rows are skipped and logged.
    let rows = file
        .doc
        .get("logical-device")
        .and_then(|ld| ld.get("controls"))
        .and_then(Value::as_array);
    LogicalDevice::from_rows(rows.map_or(&[][..], Vec::as_slice)).0
}

/// How many bindings (action sequences) the profile's inputs hold.
fn binding_count(profile: &Profile) -> usize {
    profile
        .inputs
        .iter()
        .map(|input| input.bindings.len())
        .sum()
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

/// The output module's vJoy read-back for actions (`output.vjoy_value`).
struct ModuleReader(OutputModule);

impl gremlin_core::output::VJoyReader for ModuleReader {
    fn vjoy_value(&self, vjoy_id: u32, input_type: InputType, id: u32) -> InputValue {
        self.0.vjoy_value(vjoy_id, input_type, id)
    }

    fn vjoy_lost(&self, vjoy_id: u32) -> bool {
        self.0.vjoy_lost(vjoy_id)
    }
}

/// A driver's device summary as the device list holds it (`dill.DeviceSummary`).
pub(crate) fn device_info(summary: &DeviceSummary) -> DeviceInfo {
    let axes = summary
        .axis_map
        .iter()
        .take(usize::try_from(summary.axis_count).unwrap_or(0))
        .map(|m| m.axis_index)
        .collect();
    // Python's `axis_lookup` dict over all 8 slots: a repeated index keeps its first place
    // and its last value.
    let mut axis_lookup: Vec<(u32, u32)> = Vec::new();
    for m in &summary.axis_map {
        match axis_lookup.iter_mut().find(|(k, _)| *k == m.axis_index) {
            Some(entry) => entry.1 = m.linear_index,
            None => axis_lookup.push((m.axis_index, m.linear_index)),
        }
    }
    DeviceInfo {
        guid: guid_text(&summary.device_guid).to_uppercase(),
        name: device_name(summary),
        vendor_id: summary.vendor_id,
        product_id: summary.product_id,
        axes,
        axis_lookup,
        button_count: summary.button_count,
        hat_count: summary.hat_count,
        vjoy_id: -1,
    }
}

/// The fake joystick driver's list, as its device events left it.
struct EngineDevices(Weak<Engine>);

impl DeviceDriver for EngineDevices {
    fn devices(&self) -> Vec<DeviceInfo> {
        self.0
            .upgrade()
            .map(|engine| engine.sources.devices().iter().map(device_info).collect())
            .unwrap_or_default()
    }

    /// `dill.DILL.get_device_name(guid)`: the joystick driver answers, so a device that is not
    /// plugged in is named too (R19; "" when the driver can't tell).
    fn device_name(&self, guid: &str) -> String {
        self.0
            .upgrade()
            .map(|engine| engine.source.device_name(guid))
            .unwrap_or_default()
    }
}

/// vJoy's set-up for the vJoy checks: the driver's ids, layouts and hat check (the fakes:
/// each device's counts as the fake joystick driver lists it, hats continuous); the reset
/// goes through the output module.
struct EngineVJoy(Weak<Engine>);

impl VJoySetup for EngineVJoy {
    fn ids(&self) -> Vec<u32> {
        self.0.upgrade().map(|e| e.vjoy.ids()).unwrap_or_default()
    }

    fn layout(&self, vjoy_id: u32) -> (u32, u32, u32) {
        let wanted = guid_text(&gremlin_drivers::fakes::vjoy_guid(vjoy_id));
        self.0
            .upgrade()
            .and_then(|engine| {
                // The real driver says; the fakes' layout is their listing of the device.
                if let Some(layout) = engine.vjoy.layout(vjoy_id) {
                    return Some(layout);
                }
                engine
                    .source
                    .devices()
                    .iter()
                    .find(|d| guid_text(&d.device_guid) == wanted)
                    .map(|d| (d.axis_count, d.button_count, d.hat_count))
            })
            .unwrap_or_default()
    }

    fn hats_continuous(&self, vjoy_id: u32) -> bool {
        self.0
            .upgrade()
            .is_none_or(|engine| engine.vjoy.hats_continuous(vjoy_id))
    }

    fn reset_vjoy(&self) {
        if let Some(engine) = self.0.upgrade() {
            engine.output.reset_vjoy();
        }
    }
}

/// What the hot-plug tells the engine: an unplugged stick is let go. The input modules
/// and the can't-send notice already follow each driver event (`device_changed`).
struct EngineHotPlug(Weak<Engine>);

impl HotPlugSink for EngineHotPlug {
    fn let_go(&self, guid: &str) {
        if let Some(engine) = self.0.upgrade() {
            engine.let_go(guid);
        }
    }

    fn reconnected(&self, _guid: &str) {}

    fn devices_read(&self) {}

    fn changed_by(&self, what: &str) {
        if let Some(engine) = self.0.upgrade() {
            *lock(&engine.last_device_change) = what.to_owned();
        }
    }

    /// `device_change_event`: the input modules read again, what can't be sent may have
    /// changed and the shown device names are asked of the re-read list.
    fn device_change(&self) {
        if let Some(engine) = self.0.upgrade() {
            engine.sources.forget_names();
            engine.modules.on_device_change();
            engine.output.notify_cant_send();
            engine.tell_device_listeners();
            engine.screen_saver.device_change();
            engine.calibration_device_change();
        }
    }
}

mod live; // CTL-LIVE (control API batch 1): vjoy.read, inputs.read, outputs.*, input.simulate, run.pause
#[cfg_attr(
    not(feature = "qt"),
    allow(
        dead_code,
        reason = "the main window's Run (`crate::main_run`, feature qt) calls it"
    )
)]
pub(crate) mod main_run; // ENGINE-RUN (J3): the engine's side of the main window's Run
mod rig_calls; // CONTROL-API-1: test.clock.set, test.snapshot / test.restore (13 S58, S59)
mod run_log; // LOG (J3): what a Run start and stop write to the logs (06 S190, 01 S184)
mod screens;
mod sensitivity_feed; // PACK-SENS (J3): the input cache's axis for the Sensitivity window
pub(crate) mod snapshots; // CONTROL-API-1: the test home's snapshots and owners' hooks (13 S59)
#[cfg(test)]
mod ssm_feeds_tests; // SSM-GAPS: the engine's feeds into Screen Saver Mode // WIRE-6: what the Calibration, OSC Server and Feedback screens ask of the engine

/// The names the Input Monitor shows: the device as every screen shows it, the key's name.
struct EngineNames(
    Arc<OnceLock<Weak<Engine>>>,
    Mutex<gremlin_core::keys::KeyTables>,
);

impl MonitorNames for EngineNames {
    fn shown_name(&self, guid: &str) -> Option<String> {
        let engine = self.0.get().and_then(Weak::upgrade)?;
        let key = gremlin_core::trace::parse_uuid(guid)?;
        Some(engine.sources.shown_name(key))
    }

    fn key_name(&self, scan_code: u32, extended: bool) -> Option<String> {
        // `key_from_code(...).name` over this PC's keyboard layout (as the actions' keys).
        let mut tables = lock(&self.1);
        let key = tables
            .key_from_code(
                crate::program_key_layout::key_layout().as_ref(),
                scan_code,
                extended,
            )
            .ok()?;
        Some(key.name().to_owned())
    }
}

/// A listener of `device_change_event` (any thread).
pub(crate) type DeviceListener = Arc<dyn Fn() + Send + Sync>;
/// A listener of the input module feed (`InputModuleRuntime().event`; the pump thread).
pub(crate) type ModuleEventListener = Arc<dyn Fn(&Event) + Send + Sync>;
/// A listener of the Keyboard module's key events (`InputModuleRuntime().key_event`; the input
/// thread): the key's id (`key_id_of(identifier)`: scan code, extended in bit 16), pressed,
/// synthetic.
pub(crate) type KeyEventListener = Arc<dyn Fn(i64, bool, bool) + Send + Sync>;

/// Where the hook callbacks' wake goes: one drain job on the input thread at a time (a wake
/// while one is queued adds none; the queue is bounded, a full one leaves the events in the
/// hook's own bounded queue for the next wake). Runs inside the Windows hook call: a flag swap
/// and a bounded `try_send`, nothing waits (D-HOOK-WAKE-DIRECT).
fn request_drain(cell: &OnceLock<Weak<Engine>>, pending: &Arc<AtomicBool>) {
    if pending.swap(true, Ordering::SeqCst) {
        return;
    }
    let Some(engine) = cell.get().and_then(Weak::upgrade) else {
        pending.store(false, Ordering::SeqCst);
        return;
    };
    let (weak, flag) = (Arc::downgrade(&engine), Arc::clone(pending));
    // Ends quietly when the input thread has stopped.
    let queued = engine.input.call(move || {
        flag.store(false, Ordering::SeqCst);
        if let Some(engine) = weak.upgrade() {
            engine.drain_hooks();
        }
    });
    if queued.is_err() {
        pending.store(false, Ordering::SeqCst);
    }
}

/// Which port the engine's hook host runs over.
enum HookChoice {
    /// The drivers say: the real hooks in the real program, none otherwise.
    Drivers,
    /// A test's port (a `FakeHooks`) and its `no_hooks`; never a real hook.
    #[cfg(test)]
    Port(Box<dyn HookPort>, bool),
}

/// The program's engine (test mode on the fakes, normal mode on the real drivers): devices, the
/// input thread, the open profile and its Run.
pub struct Engine {
    /// The clock: the test clock in test mode, the system's in normal mode.
    time: Arc<dyn Clock>,
    /// Test mode's fakes (the `test.*` calls); none in normal mode.
    fakes: Option<Fakes>,
    /// Normal mode's live output (`Drivers::live`): the mouse goes out through SendInput.
    live: bool,
    /// The own-pads list the real Xbox bus keeps (normal mode), for the device list.
    own_pads: Option<Arc<gremlin_drivers::xbox_own_pads::OwnPads>>,
    /// The Input Monitor capture (Live Log Reader); fed by the input path while it is on.
    monitor: Arc<InputMonitor>,
    /// OSC output (its routes follow OSC's file); test mode sends through it only while
    /// loopback OSC is on (13 S55).
    live_osc: LiveOsc,
    /// The keyboard and mouse hooks' one owner (HOOK-E): started at the event listener step,
    /// stopped at quit; the hook callbacks wake the input thread, which drains it.
    hooks: Arc<HookHost>,
    input: InputThread<Event>,
    /// Behind a lock: the Options default macro delay is set at each Run start.
    factory: Mutex<ActionFactory>,
    logical: LogicalDevice,
    source: Arc<dyn JoystickSource>,
    /// The out-of-step watch of the Trace tab (01 S150); stopped at shutdown.
    watch: Arc<gremlin_core::trace_watch::Watch>,
    /// The tracer the input path writes to: the program's own (a test may use its own).
    tracer: Mutex<gremlin_core::trace::Tracer>,
    /// The driver queue's receiving end; the pump thread waits on it (PUMP-WAKE).
    receiver: Arc<Mutex<EventReceiver>>,
    /// The input modules: claim check and calibration before the wiring.
    modules: InputModules,
    /// What the module layer reads of the devices, the settings and the open profile.
    sources: ModuleSources,
    /// The notices the module layer sent.
    #[cfg_attr(not(test), allow(dead_code, reason = "read by the tests"))]
    told: Arc<Told>,
    modules_folder: PathBuf,
    /// The user folder (the scripts folder is below it).
    user_folder: PathBuf,
    /// The output module between the actions and the fake vJoy and Xbox drivers.
    output: OutputModule,
    vjoy: Arc<dyn VJoyDriver>,
    vjoy_out: VJoyOut,
    xbox: Arc<dyn XboxDriver>,
    sent: Sent,
    /// The key sender the actions write to: its queue and thread over the fake send function.
    keys: SharedKeys,
    /// Test mode's fake keyboard hook queue (`fake_key_send` fills it) and its input side;
    /// drained on the input thread with the real hooks' keys (`drain_hooks`).
    hook_queue: Arc<HookQueue<KeyEvent>>,
    hook_rx: Mutex<Receiver<KeyEvent>>,
    /// Sound, speech, OSC and commands, recorded (`host`), and the main thread's jobs.
    host: Host,
    #[cfg_attr(not(test), allow(dead_code, reason = "read by the tests"))]
    recorder: HostRecorder,
    /// The threads test mode's speech was spoken on.
    #[cfg_attr(not(test), allow(dead_code, reason = "read by the tests"))]
    spoken_on: crate::runtime::hosts::SpokenOn,
    main: Arc<MainJobs>,
    /// The event listener's hot-plug (`runtime::devices`), once the runtime made it.
    hot_plug: Mutex<Option<Arc<HotPlug>>>,
    /// `device_change_event`'s listeners besides the engine's own (Health follows it).
    device_listeners: Mutex<Vec<DeviceListener>>,
    /// What the last device list change was ("Name was unplugged."), for the window's notice
    /// when Device change behavior stops the Run.
    last_device_change: Mutex<String>,
    /// The input module feed's listeners (`follow_module_events`).
    module_listeners: Mutex<Vec<ModuleEventListener>>,
    /// Who hears OSC's inputs besides the wiring (`follow_osc_events`): Home's OSC card. Apart
    /// from the module feed, so no other screen is woken by a fader.
    osc_listeners: Mutex<Vec<ModuleEventListener>>,
    /// The Keyboard module's key listeners (`follow_key_events`).
    key_listeners: Mutex<Vec<KeyEventListener>>,
    /// The input listener's streams (`EventListener().joystick_event` / `keyboard_event`).
    listen: Arc<crate::program_bus::ProgramBus>,
    /// OSC's inputs and what they do (`OscRuntime._apply`); no port opens in test mode unless loopback OSC is on (S55).
    osc: Arc<AppOscHost>,
    osc_manager: OscManager,
    /// OSC Feedback (09 S102-S106, S157): started after the Run's start, stopped first.
    feedback: Arc<OscFeedback>,
    table: InputStateTable,
    /// Lock order: `wiring` before `state`, never the other way.
    state: Mutex<RunState>,
    /// The Run's bindings; used on the input thread only.
    wiring: Mutex<Option<Wiring>>,
    /// Inputs sent that are not at rest: (dill type, index, device) -> GUID (13 S36).
    moved: Mutex<BTreeMap<(u8, u8, String), Guid>>,
    fired: AtomicUsize,
    /// TEST-RULES: set by a test that damages its world on purpose (`rules_off`).
    #[cfg(test)]
    rules_off: AtomicBool,
    /// Keys the program sent: when each was last heard (`EventHandler._key_times`).
    key_times: Mutex<BTreeMap<(u32, bool), Duration>>,
    /// The pump thread: the inputs queued, and the count it has handed on (13 S36).
    pump_requested: AtomicU64,
    pump_done: AtomicU64,
    /// The engine's own sending end of the driver queue: wakes the pump thread's wait
    /// ([`Engine::wake_pump`]) and keeps the queue open after the source stops.
    pump_wake: EventQueue,
    pump_stop: Arc<AtomicBool>,
    pump_done_signal: Signal,
    pump_thread: Mutex<Option<ThreadHandle>>,
    /// Screen Saver Mode (`state.screen_saver_mode`): on fakes in test mode, real in normal
    /// mode (SSM-REAL, `crate::ssm`).
    screen_saver: Arc<crate::ssm::Ssm>,
    /// The Calibration models' live feed, once the screen is installed (WIRE-6).
    calibration_feed: OnceLock<gremlin_ui::backends::calibration::CalibrationFeed>,
    /// The Logical Device's rows (`program_owners`), once the program's owners stand: OSC
    /// Feedback's picker reads the controls in memory from it.
    logical_rows: OnceLock<Arc<gremlin_core::logical_device::LogicalDeviceRows>>,
    /// The open profile's owner, once the program has built it (`search_health::install_program`):
    /// the program's facts name a device by the one naming rule for it (02 S151).
    open_profile: OnceLock<Weak<crate::profile_host::ProfileHost>>,
    /// OSC's targets as the program's file owner reads them (`OscFilesOwner::read_targets`), for
    /// a script's `osc.send`; unset: the module file is read here (an engine without the shell).
    script_targets: OnceLock<Targets>,
    /// The one owner of each script's load error a Run asks: the engine's own list until the
    /// program hands over the Scripts page's list (`set_script_errors`).
    script_errors: Mutex<Arc<dyn scripts::ScriptErrors>>,
    /// The engine's own list and the profile it follows; dropped when the program's list
    /// takes over.
    own_scripts: Mutex<Option<crate::own_scripts::OwnScripts>>,
    /// Who hears the Run's start, stop and mode changes (the main window), once set
    /// (`main_run`); none in the headless test mode.
    run_events: Mutex<Option<Arc<dyn main_run::RunEvents>>>,
    /// The program's Health count (`health.broken_count`), once the program hands it over;
    /// unset: `state` counts the engine's own copy.
    health_count: OnceLock<main_run::HealthCount>,
    /// The program's version for `state`, set once by `control_api` (the caller's string).
    version: OnceLock<String>,
    /// `test.snapshot` / `test.restore` (13 S59): the test home's snapshots and hooks.
    snapshots: snapshots::Snapshots,
    me: Weak<Engine>,
}

/// The seed of a fake stick's id (`gremlin_drivers::fakes::test_guid`), so it can come back.
fn stick_seed(guid: &str) -> Option<u32> {
    let first = guid.trim_start_matches('{').split('-').next()?;
    u32::from_str_radix(first, 16)
        .ok()?
        .checked_sub(0x7E57_0000)
        .filter(|seed| *seed <= 0xFFFF)
}

impl Engine {
    /// The fakes, the test clock, the input and output modules and the input thread
    /// (started). vJoy devices are opened at Run start (06 S106) and released at Stop.
    #[cfg(test)]
    pub fn new(user_folder: &Path) -> Result<Arc<Self>, String> {
        Self::with(user_folder, Arc::new(MainJobs::default()), None)
    }

    /// The engine over the fakes, `main` and, when given, the settings (one `Config` per
    /// process); without one it opens the user folder's own. The program builds through
    /// [`Engine::over`] (`Runtime::build_with`).
    #[cfg(test)]
    pub fn with(
        user_folder: &Path,
        main: Arc<MainJobs>,
        config: Option<Arc<Config>>,
    ) -> Result<Arc<Self>, String> {
        Self::over(Drivers::fakes(&VJOY_IDS), user_folder, main, config, None)
    }

    /// The engine over `drivers`: the fakes (test mode) or the real drivers (normal mode).
    /// `folders` are the program's data folders, frozen at start (the Screen Saver Mode journal
    /// follows their data folder, D50); none (the tests): read from the settings when built.
    pub(crate) fn over(
        drivers: Drivers,
        user_folder: &Path,
        main: Arc<MainJobs>,
        config: Option<Arc<Config>>,
        folders: Option<Arc<gremlin_core::data_folder::DataFolders>>,
    ) -> Result<Arc<Self>, String> {
        Self::build(
            drivers,
            user_folder,
            main,
            config,
            folders,
            HookChoice::Drivers,
        )
    }

    /// The engine over the fakes and a test's hook port (a `FakeHooks`; never a real hook).
    #[cfg(test)]
    pub(crate) fn with_hook_port(
        user_folder: &Path,
        port: Box<dyn HookPort>,
        no_hooks: bool,
    ) -> Result<Arc<Self>, String> {
        Self::build(
            Drivers::fakes(&VJOY_IDS),
            user_folder,
            Arc::new(MainJobs::default()),
            None,
            None,
            HookChoice::Port(port, no_hooks),
        )
    }

    fn build(
        drivers: Drivers,
        user_folder: &Path,
        main: Arc<MainJobs>,
        config: Option<Arc<Config>>,
        folders: Option<Arc<gremlin_core::data_folder::DataFolders>>,
        hook_choice: HookChoice,
    ) -> Result<Arc<Self>, String> {
        let Drivers {
            clock,
            source,
            vjoy,
            xbox,
            fakes,
            live,
            own_pads,
        } = drivers;
        let input = InputThread::new(Arc::clone(&clock));
        let (queue, receiver) = event_queue(QUEUE_CAPACITY);
        let pump_wake = queue.clone();
        source.start(queue).map_err(|e| e.to_string())?;
        let vjoy_out = VJoyOut::new(Arc::clone(&vjoy));
        let modules_folder = user_folder.join(MODULES_FOLDER);
        let output = OutputModule::new(
            Arc::new(vjoy_out.clone()),
            Arc::new(XboxOut::new(Arc::clone(&xbox)).with_recent(vjoy_out.recent().clone())),
            Arc::clone(&clock),
            &modules_folder,
        );
        // The settings the module layer reads (twin names, aliases, older calibration).
        let config = config.unwrap_or_else(|| {
            Arc::new(Config::open(
                user_folder.join(CONFIG_FILE),
                Arc::new(SystemClock) as Arc<dyn Clock>,
            ))
        });
        let sources = ModuleSources::new(source.devices(), Arc::clone(&config));
        let told = Arc::new(Told::default());
        let turn_wake = pump_wake.clone();
        told.set_turn(Arc::new(move || turn_wake.wake()));
        output.set_notice_sink(told.sink());
        let modules = InputModules::new();
        let labeler_sources = sources.clone();
        let labeler: gremlin_core::modules::ControlLabeler =
            Arc::new(move |device, kind, index| labeler_sources.control_label(device, kind, index));
        modules.trace_tap().set_labeler(Arc::clone(&labeler));
        output.trace_tap().set_labeler(labeler);
        let reader = sources.clone();
        modules.configure(
            &modules_folder,
            Arc::new(move || reader.gate_sources()),
            Some(sources.calibration_fallback()),
        );
        let table = InputStateTable::new();
        // The fake `keybd_event` remembers a key, then the fake keyboard hook hears it; the
        // input thread drains that hook's queue (`EventHandler._keyboard_handler`).
        let sent = Sent::default();
        let hook_queue = Arc::new(HookQueue::<KeyEvent>::new());
        let hook_rx = hook_queue.open(QUEUE_CAPACITY);
        let me_cell: Arc<OnceLock<Weak<Engine>>> = Arc::default();
        // The Input Monitor's, Input Tester's and Trace's device names: the one naming rule
        // (02 S151) with no holding profile. The engine is only reached through a Weak link.
        let namer_cell = Arc::clone(&me_cell);
        sources.set_namer(Arc::new(move |guid: &str| {
            namer_cell
                .get()
                .and_then(Weak::upgrade)
                .map(|engine| engine.device_name(guid, ""))
                .unwrap_or_default()
        }));
        let axis_cell = Arc::clone(&me_cell);
        sources.set_axis_namer(Arc::new(move |guid: &str, axis| {
            axis_cell
                .get()
                .and_then(Weak::upgrade)
                .map(|engine| engine.modules.axis_custom_name(guid, axis))
                .unwrap_or_default()
        }));
        // The hook callbacks' wake: one drain job on the input thread (D-HOOK-WAKE-DIRECT).
        let drain_pending = Arc::new(AtomicBool::new(false));
        let wake: Wake = {
            let (cell, pending) = (Arc::clone(&me_cell), Arc::clone(&drain_pending));
            Arc::new(move || request_drain(&cell, &pending))
        };
        let listen = crate::program_bus::ProgramBus::new();
        let feed: Arc<dyn MouseFeed> = Arc::clone(&listen) as Arc<dyn MouseFeed>;
        // The real hooks only in the real program with hooks on (`Live.hooks`, the program's
        // one `no_hooks` switch); test mode and every test: none, or a test's port.
        let hooks = match hook_choice {
            HookChoice::Drivers => match live {
                Some(Live { hooks }) => HookHost::for_program(!hooks, feed, Arc::clone(&wake)),
                None => HookHost::new(Box::new(NoHooks), feed, true, Arc::clone(&wake)),
            },
            #[cfg(test)]
            HookChoice::Port(port, no_hooks) => {
                HookHost::new(port, feed, no_hooks, Arc::clone(&wake))
            }
        };
        // Test mode's fake `keybd_event` remembers a key and the fake keyboard hook hears it.
        let heard: Arc<dyn Fn(KeyEvent) + Send + Sync> = {
            let (queue, cell) = (Arc::clone(&hook_queue), Arc::clone(&me_cell));
            Arc::new(move |event| {
                if queue.push(event) {
                    request_drain(&cell, &drain_pending);
                }
            })
        };
        let keys = SharedKeys(
            Arc::new(match live {
                Some(_) => WinKeySender::real(),
                None => WinKeySender::new(fake_key_send(sent.clone(), heard)),
            }),
            vjoy_out.recent().clone(),
        );
        let recorder = HostRecorder::new();
        let main_thread = Arc::clone(&main) as Arc<dyn MainThread>;
        // OSC output reads its routes from OSC's file (`osc_output._settings`). Test mode sends
        // through it only while loopback OSC is on (13 S55); otherwise it records (13 S32).
        let live_osc = {
            let folder = modules_folder.clone();
            LiveOsc::new(Arc::new(move || {
                read_osc_doc(&folder)
                    .and_then(|doc| match doc {
                        Value::Object(doc) => Some(OscManager::routes_of(&ModuleFile { doc })),
                        _ => None,
                    })
                    .unwrap_or_default()
            }))
        };
        let loopback_of: Arc<OnceLock<OscManager>> = Arc::default();
        let (hosts, spoken_on) = if live.is_some() {
            // Voice Settings' files live in the data folder fixed at start (09 S185).
            let data_folder = match &folders {
                Some(folders) => folders.data_folder(),
                None => gremlin_core::data_folder::DataFolders::new(
                    user_folder.parent().unwrap_or(user_folder),
                    Some(Arc::clone(&config)),
                )
                .data_folder(),
            };
            (
                Hosts::real(&config, main_thread, &live_osc, Path::new(&data_folder)),
                Arc::default(),
            )
        } else {
            let (hosts, spoken_on) = Hosts::recording(&recorder, main_thread);
            let manager = Arc::clone(&loopback_of);
            let loopback = Arc::new(move || manager.get().is_some_and(OscManager::loopback_on));
            (
                hosts.with_test_osc(&recorder, &live_osc, loopback),
                spoken_on,
            )
        };
        let host = Host::new(hosts).with_modules(modules_folder.clone());
        // OSC's inputs: read from the module file, applied on the input thread's timers.
        let osc_modules = modules_folder.clone();
        let osc_mode = Arc::clone(&me_cell);
        let osc = AppOscHost::new(
            Arc::new(move || read_osc_doc(&osc_modules)),
            Arc::new(move || {
                osc_mode
                    .get()
                    .and_then(Weak::upgrade)
                    .map(|engine| lock(&engine.state).mode.clone())
                    .unwrap_or_default()
            }),
            Arc::new(input.clone()),
            gremlin_core::trace::global().clone(),
        );
        // Test mode keeps OSC off (13 S32) unless a test turns on loopback OSC (S55, test.osc_loopback);
        // normal mode's manager is not in test mode.
        let osc_manager = OscManager::new(
            osc.clone(),
            gremlin_core::trace::global().clone(),
            live.is_none(),
        );
        live_osc.attach(osc_manager.shared().clone());
        let _ = loopback_of.set(osc_manager.clone());
        let logical = read_logical_device(user_folder);
        let feedback = osc_feedback(&me_cell, &modules_folder, &input, &host, &osc, &output);
        let mut factory = ActionFactory::new();
        // Python's test mode fakes only keybd_event: key lookups (`key_from_code`) still
        // ask this PC's keyboard layout, so the keys of a profile resolve the same way.
        factory.set_key_layout(crate::program_key_layout::key_layout());
        gremlin_actions::register_all(&mut factory);
        factory.set_vjoy_reader(Arc::new(ModuleReader(output.clone())));
        factory.set_osc_runtime(osc.clone());
        let clock_for_monitor = Arc::clone(&clock);
        let me_cell_monitor = Arc::clone(&me_cell);
        // Screen Saver Mode: its device journal is in the data folder (Python `util.data_folder`);
        // its feeds are the output module's facts and the driver's device list.
        let feeds = crate::ssm::Feeds::of(
            &output,
            {
                let sources = sources.clone();
                Arc::new(move || sources.devices())
            },
            own_pads.clone(),
        );
        let screen_saver = crate::ssm::Ssm::build(
            Arc::clone(&clock),
            Arc::clone(&main) as Arc<dyn MainThread>,
            live.map(|l| l.hooks),
            Path::new(&match &folders {
                // The folder fixed at start, as Python's `util.data_folder()` (D50).
                Some(folders) => folders.data_folder(),
                None => gremlin_core::data_folder::DataFolders::new(
                    user_folder.parent().unwrap_or(user_folder),
                    Some(Arc::clone(&config)),
                )
                .data_folder(),
            }),
            feeds,
        );
        scripts::register(&mut factory);
        // The scripts' load errors: the engine's own list until the program hands over its.
        let own_scripts = crate::own_scripts::OwnScripts::new(
            user_folder,
            crate::program_key_layout::key_layout(),
        );
        let own_errors: Arc<dyn scripts::ScriptErrors> = Arc::new(own_scripts.list());
        // The out-of-step watch (`trace_watch.install`, 01 S150): it follows Tracing on/off;
        // the engine keeps it alive and stops it at shutdown.
        let watch = gremlin_core::trace_watch::Watch::install(
            gremlin_core::trace::global(),
            Arc::new(crate::trace_watch_env::AppWatchEnv {
                source: Arc::clone(&source),
                sources: sources.clone(),
                modules: modules.clone(),
                output: output.clone(),
            }),
        );
        let engine = Arc::new_cyclic(|me| Self {
            time: clock,
            fakes,
            live: live.is_some(),
            monitor: InputMonitor::new(
                Arc::clone(&clock_for_monitor),
                Arc::new(EngineNames(me_cell_monitor.clone(), Mutex::default())),
            ),
            live_osc,
            own_pads,
            hooks,
            input,
            factory: Mutex::new(factory),
            logical,
            source,
            watch,
            tracer: Mutex::new(gremlin_core::trace::global().clone()),
            receiver: Arc::new(Mutex::new(receiver)),
            modules,
            sources,
            told,
            modules_folder,
            user_folder: user_folder.to_path_buf(),
            output,
            vjoy_out,
            vjoy,
            xbox,
            sent,
            keys,
            hook_queue,
            hook_rx: Mutex::new(hook_rx),
            host,
            recorder,
            spoken_on,
            main,
            hot_plug: Mutex::new(None),
            device_listeners: Mutex::new(Vec::new()),
            last_device_change: Mutex::new(String::new()),
            module_listeners: Mutex::new(Vec::new()),
            osc_listeners: Mutex::new(Vec::new()),
            key_listeners: Mutex::new(Vec::new()),
            listen,
            feedback,
            osc,
            osc_manager,
            table,
            state: Mutex::default(),
            wiring: Mutex::new(None),
            moved: Mutex::default(),
            fired: AtomicUsize::new(0),
            #[cfg(test)]
            rules_off: AtomicBool::new(false),
            key_times: Mutex::default(),
            pump_requested: AtomicU64::new(0),
            pump_done: AtomicU64::new(0),
            pump_wake,
            pump_stop: Arc::new(AtomicBool::new(false)),
            pump_done_signal: Signal::new(),
            pump_thread: Mutex::new(None),
            screen_saver,
            calibration_feed: OnceLock::new(),
            logical_rows: OnceLock::new(),
            open_profile: OnceLock::new(),
            script_targets: OnceLock::new(),
            script_errors: Mutex::new(Arc::clone(&own_errors)),
            own_scripts: Mutex::new(Some(own_scripts)),
            run_events: Mutex::new(None),
            health_count: OnceLock::new(),
            version: OnceLock::new(),
            snapshots: snapshots::Snapshots::new(user_folder.to_path_buf()),
            me: me.clone(),
        });
        // The program's own keys come back as keyboard input (Python test mode's
        // `keybd_event` calls the keyboard callbacks): the fake send function's hook queue is
        // drained on the input thread.
        let _ = me_cell.set(Arc::downgrade(&engine));
        engine.osc.set_sink(engine.osc_sink());
        engine.osc.set_input_thread(engine.input.clone());
        // A message's and an auto-release's events reach the wiring at once on the input
        // thread, as Python's emit there does (RUST-OSCMGR-THREADS).
        let now = engine.input.clone();
        let heard = Arc::downgrade(&engine);
        engine.osc.set_sink_now(Arc::new(move |event| {
            if let Some(engine) = heard.upgrade() {
                engine.tell_osc_listeners(&event);
            }
            let _ = now.deliver_now(event);
        }));
        engine.input.start().map_err(|e| e.to_string())?;
        engine.install_timing_cpu();
        engine.start_pump()?;
        // The engine's own snapshot hooks (13 S59), test mode only.
        if engine.fakes.is_some() {
            rig_calls::add_engine_hooks(&engine);
        }
        Ok(engine)
    }

    /// True over the fakes (test mode): the `test.*` calls exist and control stays on.
    pub(crate) fn test_mode(&self) -> bool {
        self.fakes.is_some()
    }

    /// The open profile's file and a copy of it (none before one is opened).
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "Save Diagnostics (feature qt)")
    )]
    pub(crate) fn open_profile_with_path(&self) -> Option<(String, Profile)> {
        let state = lock(&self.state);
        state.profile.clone().map(|p| (state.path.clone(), p))
    }

    /// A copy of the open profile (none before one is opened).
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the Trace tab (feature qt)")
    )]
    pub(crate) fn open_profile(&self) -> Option<Profile> {
        lock(&self.state).profile.clone()
    }

    /// The output module (its claims, for where Map to vJoy sends).
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the Trace tab (feature qt)")
    )]
    pub(crate) fn output_module(&self) -> OutputModule {
        self.output.clone()
    }

    /// `input_monitor.device_name(uid)`: the name every screen shows for a device.
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the Trace tab (feature qt)")
    )]
    pub(crate) fn device_shown_name(&self, uid: &str) -> String {
        self.monitor.device_name(uid)
    }

    /// An axis as Trace names it: the user's own name first (02 S150).
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the Trace tab (feature qt)")
    )]
    pub(crate) fn axis_label(&self, uid: &str, axis: u32) -> String {
        self.sources.axis_label(uid, axis)
    }

    /// The sound, speech, OSC and command services (clones share everything).
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the Options window (feature qt)")
    )]
    pub(crate) fn host(&self) -> Host {
        self.host.clone()
    }

    /// The Input Monitor capture.
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the Live Log (feature qt)")
    )]
    pub(crate) fn input_monitor(&self) -> Arc<InputMonitor> {
        Arc::clone(&self.monitor)
    }

    /// `listener.gremlin_active`: a profile runs.
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the Live Log (feature qt)")
    )]
    pub(crate) fn running_check(&self) -> Arc<dyn Fn() -> bool + Send + Sync> {
        let me = self.me.clone();
        Arc::new(move || me.upgrade().is_some_and(|e| lock(&e.state).running))
    }

    /// The own-pads list the real Xbox bus keeps (none on the fakes).
    pub(crate) fn own_pads(&self) -> Option<Arc<gremlin_drivers::xbox_own_pads::OwnPads>> {
        self.own_pads.clone()
    }

    /// The input thread's heartbeat, for Log When Not Responding (`watchdog::wire`).
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "called by the Qt program")
    )]
    pub(crate) fn input_heartbeat(&self) -> Arc<dyn crate::watchdog::Heartbeat> {
        Arc::new(self.input.clone())
    }

    /// The keyboard and mouse hooks' one owner: the program keeps it for the Macro recorder's
    /// and the listener's mouse hook (`hook_host::set_program_hooks`).
    pub(crate) fn hook_host(&self) -> Arc<HookHost> {
        Arc::clone(&self.hooks)
    }

    /// Step 55 (`EventListener.__init__`): the keyboard hook starts, unless `no_hooks`. Once.
    pub(crate) fn start_listener(&self) {
        self.hooks.start();
    }

    /// TEST-RULES: this test builds damage on purpose; its world's checks are left out.
    #[cfg(test)]
    pub(crate) fn rules_off(&self) {
        self.rules_off.store(true, Ordering::SeqCst);
    }

    /// TEST-RULES: the rule problems of the open profile, the module files and (the Run
    /// stopped first when it still runs) what a Run leaves behind.
    #[cfg(test)]
    pub(crate) fn rules_problems(&self) -> Vec<String> {
        use gremlin_core::rules;
        let mut out = Vec::new();
        let keys = gremlin_core::wiring::KeyService::new(crate::program_key_layout::key_layout());
        let logical = self.logical_now();
        let logical_has = move |uid: Option<&str>, kind: Option<InputType>, id: Option<i64>| {
            let (Some(kind), Some(id)) = (kind, id.and_then(|i| u32::try_from(i).ok())) else {
                return false;
            };
            logical.resolve(uid.unwrap_or(""), kind, id).is_some()
        };
        let macro_problems = move |action: &profile_xml::Element| {
            gremlin_actions::macro_action::MacroData::from_element(action, &keys)
                .map(|data| data.problems)
                .unwrap_or_default()
        };
        let env = rules::ProfileEnv {
            logical_has: Some(&logical_has),
            macro_problems: Some(&macro_problems),
        };
        let profile = lock(&self.state).profile.clone();
        if let Some(profile) = profile {
            out.extend(rules::profile(
                &profile,
                &std::collections::HashSet::new(),
                &env,
            ));
        }
        out.extend(rules::modules(
            &self.modules_folder,
            &[],
            &gremlin_core::modules::DeviceContext::default(),
        ));
        if lock(&self.state).running {
            self.stop_here();
        }
        out.extend(self.rules_run_problems());
        out
    }

    /// TEST-RULES: what the Run in its present state holds (`rules::after_stop`), without
    /// stopping it.
    #[cfg(test)]
    pub(crate) fn rules_run_problems(&self) -> Vec<String> {
        use gremlin_core::rules;
        let mut out = Vec::new();
        if let Some(wiring) = lock(&self.wiring).as_ref() {
            let (held_keys, held_buttons, temporary_modes) = wiring.rules_state();
            out.extend(rules::after_stop(&rules::Stopped {
                scope: Some(wiring.run_scope()),
                output: Some(&self.output),
                held_keys,
                held_buttons,
                temporary_modes,
                active: lock(&self.state).running,
                ..rules::Stopped::default()
            }));
        }
        out
    }

    /// TEST-RULES: fails the test with the damage its world is left in.
    #[cfg(test)]
    fn rules_check(&self) {
        if self.rules_off.load(Ordering::SeqCst) || std::thread::panicking() {
            return;
        }
        gremlin_core::rules::fail_on_damage(&self.rules_problems(), "in the test's engine");
    }

    /// Test mode's fakes (the tests).
    #[cfg(test)]
    pub(crate) fn test_fakes(&self) -> &Fakes {
        self.fakes.as_ref().expect("test mode")
    }

    /// Ends the input thread (bounded).
    /// Input events dropped so far (threads.list's `dropped_events`, 13 S91): the pump's queue
    /// was full or closed, plus events no device route took.
    #[cfg_attr(
        not(feature = "qt"),
        allow(
            dead_code,
            reason = "threads.list reads it; the Qt program runs the shell (feature qt)"
        )
    )]
    pub fn dropped_events(&self) -> u64 {
        self.pump_wake.dropped() + gremlin_drivers::events::unrouted()
    }

    pub fn shutdown(&self) {
        // TEST-RULES (D-TEST-RULES-FAIL): a test that left the profile, the module files or
        // the Run damaged fails here, with the rule's code.
        #[cfg(test)]
        self.rules_check();
        self.hooks.stop();
        self.screen_saver.end();
        self.keys.0.stop();
        self.hook_queue.close();
        self.source.stop();
        self.watch.stop();
        self.stop_pump();
        let _ = self.input.stop(Duration::from_secs(2));
    }

    /// The Timing summary's CPU figure: the input thread's CPU seconds (its handle is taken
    /// on that thread) and the program's (`trace_timing._cpu`, 01 S179).
    fn tracer(&self) -> gremlin_core::trace::Tracer {
        lock(&self.tracer).clone()
    }

    /// A test's own tracer for the input path (RAW, Timing, the module taps).
    #[cfg(test)]
    fn use_tracer(&self, tracer: &gremlin_core::trace::Tracer) {
        *lock(&self.tracer) = tracer.clone();
        self.modules.trace_tap().set_tracer(tracer.clone());
        self.output.trace_tap().set_tracer(tracer.clone());
    }

    fn install_timing_cpu(&self) {
        let cell: Arc<OnceLock<gremlin_os_win::cpu_times::ThreadCpu>> = Arc::default();
        let taken = Arc::clone(&cell);
        let _ = self.input.call(move || {
            if let Some(cpu) = gremlin_os_win::cpu_times::ThreadCpu::of_current_thread() {
                let _ = taken.set(cpu);
            }
        });
        gremlin_core::trace::global().set_timing_cpu(Some(Arc::new(move || {
            Some(gremlin_core::trace_timing::CpuReading {
                which: "input",
                thread_s: cell.get()?.seconds()?,
                process_s: gremlin_os_win::cpu_times::process_seconds()?,
            })
        })));
    }

    fn outputs(&self) -> Outputs {
        let mut outputs = Outputs::new(
            Box::new(self.output.clone()),
            Box::new(self.output.clone()),
            Box::new(self.keys.clone()),
            // The mouse sender keeps what it sends for `outputs.recent` (13 S68).
            Box::new(RecordedMouse::new(
                if self.live {
                    Box::new(WinMouse::real()) as Box<dyn MouseSender>
                } else {
                    Box::new(self.sent.clone())
                },
                self.vjoy_out.recent().clone(),
            )),
        );
        outputs.set_sound_player(Box::new(self.host.clone()));
        outputs.set_speech_service(Box::new(self.host.clone()));
        outputs.set_osc_sender(Box::new(self.host.clone()));
        outputs.set_osc_runtime(self.osc.clone());
        outputs.set_command_launcher(Box::new(self.host.clone()));
        outputs
    }

    /// What actions and scripts read of other inputs and outputs.
    fn app_inputs(&self) -> AppInputs {
        let sources = self.sources.clone();
        AppInputs {
            table: self.table.clone(),
            modules: self.modules.clone(),
            output: self.output.clone(),
            devices: Arc::new(move |guid| sources.listed(guid)),
            osc: Some(Arc::clone(&self.osc)),
        }
    }

    /// Where OSC's events go: the input thread, in order with the calls.
    fn osc_sink(&self) -> Arc<dyn Fn(Event) + Send + Sync> {
        let input = self.input.clone();
        let engine = self.me.clone();
        Arc::new(move |event| {
            if let Some(engine) = engine.upgrade() {
                engine.tell_osc_listeners(&event);
            }
            // Refused (and counted) while no Run is on, as any input then.
            let _ = input.deliver(event);
        })
    }

    /// The connected devices, their twin names and aliases, as the module store's folder
    /// rules read them (`store.device_dir`, `sync_dir_name`).
    pub(crate) fn device_context(&self) -> gremlin_core::modules::DeviceContext {
        self.sources.gate_sources().context()
    }

    /// The owner of which controls a device has (03 S151) over this engine's devices and folder.
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the windows' worlds (J3)")
    )]
    pub(crate) fn device_controls(
        self: &Arc<Self>,
        devices: Arc<crate::runtime::devices::DeviceList>,
    ) -> Arc<crate::known_controls::DeviceControls> {
        let engine = Arc::downgrade(self);
        crate::known_controls::DeviceControls::new(
            devices,
            self.modules_folder.clone(),
            Arc::new(move || {
                engine
                    .upgrade()
                    .map(|e| e.device_context())
                    .unwrap_or_default()
            }),
        )
    }

    /// `output.refresh()`: Run's output claims are read again (after a module file changed).
    pub(crate) fn refresh_output(&self) {
        self.output.refresh();
    }

    /// `device_initialization.output_vjoy_devices()`: the vJoy devices the program's device
    /// list has as outputs, ascending.
    #[cfg_attr(
        not(any(test, feature = "qt")),
        allow(dead_code, reason = "the editors' worlds (J3)")
    )]
    pub(crate) fn output_vjoy_ids(&self) -> Vec<u32> {
        let mut ids = self.vjoy.ids();
        ids.sort_unstable();
        ids
    }

    /// `OscRuntime().add_recorder`: the callback hears every OSC input event, and the port is
    /// held open while any recorder is registered.
    #[cfg_attr(
        not(any(test, feature = "qt")),
        allow(dead_code, reason = "the editors' worlds (J3)")
    )]
    pub(crate) fn add_osc_recorder(&self, recorder: crate::osc_host::Recorder) -> u64 {
        let id = self.osc.add_recorder(recorder);
        self.osc_manager
            .hold_open(gremlin_os_win::osc_manager::RECORDER_TOKEN);
        id
    }

    /// `OscRuntime().remove_recorder`: the port is let go with the last recorder.
    #[cfg_attr(
        not(any(test, feature = "qt")),
        allow(dead_code, reason = "the editors' worlds (J3)")
    )]
    pub(crate) fn remove_osc_recorder(&self, id: u64) {
        self.osc.remove_recorder(id);
        if !self.osc.has_recorders() {
            self.osc_manager
                .release_open(gremlin_os_win::osc_manager::RECORDER_TOKEN);
        }
    }

    /// The open profile's owner the program's facts name devices for (set once, after it is
    /// built).
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the program's open profile (feature qt)")
    )]
    pub(crate) fn set_open_profile(&self, profile: &Arc<crate::profile_host::ProfileHost>) {
        // A second owner never replaces the first: the program has one open profile.
        let _ = self.open_profile.set(Arc::downgrade(profile));
        // The names shown before it knew only the built-ins and the drivers'.
        self.sources.forget_names();
    }

    /// A device's name as every screen shows it: the one naming rule (02 S151,
    /// [`crate::profile_host::ProfileHost::device_name`]), from any spelling of its id; `held`
    /// is the name the profile holding the binding stored ("" when none). Before the open
    /// profile's owner is set (an engine without the program's shell) only a built-in's
    /// name, the connected device's driver name and `held` are known ("" for any other
    /// device); a text that is no device id is named by itself, as the rule names it.
    pub(crate) fn device_name(&self, guid: &str, held: &str) -> String {
        if let Some(profile) = self.open_profile.get().and_then(Weak::upgrade) {
            return profile.device_name(guid, held);
        }
        let wanted = norm(guid);
        if wanted.len() != 32 || !wanted.chars().all(|c| c.is_ascii_hexdigit()) {
            return guid.to_owned();
        }
        if let Some(name) = gremlin_core::references::builtin_name(guid) {
            return name.to_owned();
        }
        self.source
            .devices()
            .iter()
            .find(|d| norm(&guid_text(&d.device_guid)) == wanted)
            .map_or_else(|| held.trim().to_owned(), device_name)
    }

    /// What Search, Health and the Xbox page ask the running program (read live, each time).
    #[cfg_attr(
        not(feature = "qt"),
        allow(
            dead_code,
            reason = "the screens installed by the Qt program (feature qt)"
        )
    )]
    pub(crate) fn program_facts(self: &Arc<Self>) -> Arc<EngineFacts> {
        Arc::new(EngineFacts(Arc::downgrade(self)))
    }

    /// The input listener's event streams (what `EventListener()`'s signals are for it).
    pub(crate) fn program_bus(&self) -> Arc<crate::program_bus::ProgramBus> {
        Arc::clone(&self.listen)
    }

    /// `util._is_output_device`: a vJoy device the profile writes to (not one read as an input)
    /// or one of Gremlin's own Xbox pads.
    pub(crate) fn is_output_device(&self, guid: &str) -> bool {
        let wanted = gremlin_core::modules::guid_key(guid);
        let same = |text: &str| gremlin_core::modules::guid_key(text) == wanted;
        if self.sources.input_axes().iter().any(|(g, _)| same(g)) {
            return false;
        }
        self.sources.devices().iter().any(|summary| {
            if !same(&guid_text(&summary.device_guid)) {
                return false;
            }
            vjoy_ids()
                .iter()
                .any(|&id| gremlin_drivers::fakes::vjoy_guid(id) == summary.device_guid)
                || self.own_pads.as_ref().is_some_and(|pads| {
                    pads.note_device(
                        summary.vendor_id,
                        summary.product_id,
                        &guid_text(&summary.device_guid),
                    )
                })
        })
    }

    /// The Xbox bus (the fake ViGEm in test mode): the Xbox page reads each pad's last report.
    #[cfg_attr(
        not(feature = "qt"),
        allow(
            dead_code,
            reason = "the screens installed by the Qt program (feature qt)"
        )
    )]
    pub(crate) fn xbox_bus(&self) -> Arc<dyn XboxDriver> {
        Arc::clone(&self.xbox)
    }

    /// `output.vjoy_modules()` as the modules themselves (the Xbox and Auto Mapping screens), read
    /// fresh.
    #[cfg_attr(
        not(feature = "qt"),
        allow(
            dead_code,
            reason = "the screens installed by the Qt program (feature qt)"
        )
    )]
    pub(crate) fn vjoy_module_objects(&self) -> Vec<(u32, gremlin_core::modules::Module)> {
        self.output.vjoy_module_objects()
    }

    /// OSC's port manager (the OSC screens follow it, J3).
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the OSC screens (feature qt)")
    )]
    pub(crate) fn osc_manager(&self) -> OscManager {
        self.osc_manager.clone()
    }

    /// `output.vjoy_modules()`: the vJoy output modules (vJoy number, name, claim), read fresh.
    #[cfg_attr(
        not(any(test, feature = "qt")),
        allow(dead_code, reason = "the editors' worlds and the screens (J3)")
    )]
    pub(crate) fn vjoy_module_claims(&self) -> Vec<(u32, String, Claim)> {
        self.output.vjoy_module_claims()
    }

    /// `output.vjoy_driver_ids`: the fake driver's layout, 8 axes, the device's buttons and
    /// 2 hats; nothing for a vJoy it doesn't list (`vjoy_turned_off`).
    pub(crate) fn vjoy_driver_ids(
        &self,
        vjoy_id: u32,
        kind: Kind,
    ) -> std::collections::BTreeSet<u32> {
        if !self.vjoy.ids().contains(&vjoy_id) {
            return std::collections::BTreeSet::new();
        }
        let count = match kind {
            Kind::Axis => AXIS_COUNT,
            Kind::Button => self.vjoy.button_count(vjoy_id),
            Kind::Hat => HATS,
            Kind::Key => 0,
        };
        (1..=count).collect()
    }

    /// The OSC rows' `uid_of(kind, number)` from OSC's module file (None: no file, or no
    /// such input).
    #[cfg(feature = "qt")]
    pub(crate) fn osc_uid(&self, kind: Kind, number: u32) -> Option<String> {
        let input_type = match kind {
            Kind::Axis => InputType::JoystickAxis,
            Kind::Hat => InputType::JoystickHat,
            Kind::Button | Kind::Key => InputType::JoystickButton,
        };
        let doc = read_osc_doc(&self.modules_folder)?;
        gremlin_core::osc_rows::load_inputs(doc.get("inputs")?)
            .rows
            .into_iter()
            .find(|r| r.input_type == input_type && r.id == i64::from(number))
            .and_then(|r| r.uid_text().map(str::to_owned))
    }

    /// What other threads hand to the main thread (speech); the loop in `main` runs it.
    pub fn main_thread(&self) -> Arc<MainJobs> {
        Arc::clone(&self.main)
    }

    /// OSC's module file was written, replaced or restored (Python's oscFeedbackChanged,
    /// oscServerSettingsChanged, oscDeviceReloaded): Feedback reads its rows and settings
    /// again, mid-Run too (09 S155). Any thread; OSC's file owner calls it (J3).
    pub fn osc_file_changed(&self) {
        self.live_osc.refresh_routes();
        self.feedback.file_changed();
    }

    /// Waits (bounded) until every key the program sent has been sent, heard by the fake
    /// keyboard hook and handled, including the keys that handling sent in turn.
    fn settle_keys(&self) {
        for _ in 0..8 {
            self.keys.0.wait_sent(SENDER_FLUSH);
            if self.input.call_wait(|| (), INPUT_WAIT).is_err() || self.keys.0.pending() == 0 {
                return;
            }
        }
    }

    // ---- On the input thread ----------------------------------------------------------

    /// After the wiring ran: the mode and pause state for `state`; the Load Profile
    /// requests it made.
    fn after(&self, wiring: &mut Wiring) -> Vec<String> {
        let mode_changes = wiring.drain_mode_changes();
        let mut state = lock(&self.state);
        state.mode = wiring.current_mode().to_owned();
        let was_paused = std::mem::replace(&mut state.paused, !wiring.is_active());
        let running = state.running;
        let pause_changed = running && state.paused != was_paused;
        drop(state);
        if pause_changed {
            // `EventHandler.is_active` -> `Backend.activityChanged`: the footer reads
            // "(Paused)" again.
            self.tell(|events| events.on_activity_changed());
        }
        if running && !mode_changes.is_empty() {
            let last = wiring
                .modes()
                .stack()
                .iter()
                .rev()
                .find(|m| !m.is_temporary);
            if let Some(last) = last {
                self.note_last_mode(&last.name);
            }
        }
        // Feedback resends at each mode change of a Run (`_on_mode_changed`); the window
        // hears each one, the whole record (`ModeManager.mode_changed`, queued to
        // `Backend._on_mode_changed`; 04 S101).
        for change in mode_changes {
            if running {
                // `_refresh_on_mode_change`: listened to from the Run's own mode start on.
                self.tracer()
                    .event(&format!("Mode changed to {}", change.mode));
            }
            self.feedback.mode_changed();
            self.tell(move |events| events.on_mode_changed(&change));
        }
        wiring.take_profile_loads()
    }

    /// `after`, then the axes sent again for each mode change the Run made, while the
    /// switch is on (`_refresh_on_mode_change`, 02 S42); a refresh that changes the mode
    /// again refreshes again, a bounded number of times.
    fn after_input(&self, wiring: &mut Wiring) -> Vec<String> {
        let mut loads = Vec::new();
        for _ in 0..MODE_REFRESH_ROUNDS {
            let changes = wiring.pending_mode_changes();
            loads.extend(self.after(wiring));
            if changes == 0
                || !axis_refresh::switched_on(self.sources.config(), axis_refresh::ON_MODE_CHANGE)
            {
                return loads;
            }
            for _ in 0..changes {
                self.refresh_axes(wiring);
            }
        }
        loads.extend(self.after(wiring));
        loads
    }

    /// `RefreshPhysicalInputs.refresh_axes`: every input device's axes through the wiring.
    fn refresh_axes(&self, wiring: &mut Wiring) {
        let inputs = self.app_inputs();
        for event in axis_refresh::axis_events(&self.sources, &self.modules, &inputs) {
            wiring.process_event(event);
        }
    }

    fn handle_event(&self, event: Event) {
        let loads = {
            let mut slot = lock(&self.wiring);
            let Some(wiring) = slot.as_mut() else {
                return;
            };
            wiring.process_event(event);
            self.after_input(wiring)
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
            self.after_input(wiring)
        };
        self.load_requested(loads);
    }

    /// Load Profile (06 S16, S105; port question 10, spec 04 row 104): the first request of the Run goes to the
    /// main window (`profile_switch.run_profile` -> `Backend.run_profile`: Stop, open, Run, as
    /// the window's own Load does); later requests of the same Run are dropped (that Stop ended
    /// it). The headless test mode has no window: there the engine opens the file and runs it
    /// itself.
    fn load_requested(&self, loads: Vec<String>) {
        let Some(path) = loads.into_iter().next() else {
            return;
        };
        if lock(&self.run_events).is_some() {
            self.tell(move |events| events.run_profile(&path));
            return;
        }
        if let Err(error) = self.open_here(&path) {
            log::warn!(target: "system", "Load Profile: {error}");
            return;
        }
        if let Err(error) = self.start_here(None) {
            log::warn!(target: "system", "Load Profile: {error}");
        }
    }

    fn stop_here(&self) {
        self.stop_with(false);
    }

    /// Stop; `restarting`: a Run start ends the Run going first, which writes no "Profile
    /// stopped" trace line (`CodeRunner._restarting`).
    fn stop_with(&self, restarting: bool) {
        let tracer = self.tracer();
        tracer.timing_phase_begin("Run stop");
        gremlin_core::trace_response::timed("run.stop", || self.stop_run(restarting));
        tracer.timing_phase_end();
    }

    fn stop_run(&self, restarting: bool) {
        let mut marks = run_log::Marks::new(Arc::clone(&self.time));
        self.input.set_handler(None);
        // Presses no longer switch a button or key (02 S41a: only while Run is on).
        self.table.run_stopped();
        let running = lock(&self.state).running;
        if running {
            // Every start has its stop in the system log, a restart too (06 S190); written
            // before the wiring lock is taken (no log or Tracer call under a lock).
            let name = run_log::profile_name(&lock(&self.state).path);
            log::log!(target: "system", run_log::START_STOP_LEVEL, "Profile stopped ({name})");
            if !restarting {
                self.tracer().event("Profile stopped");
            }
        }
        let mut slot = lock(&self.wiring);
        if running {
            // CUT_INPUT, first: OSC Feedback stops (nothing is sent after this).
            self.feedback.stop();
            if let Some(wiring) = slot.as_mut() {
                // CUT_INPUT: the actions' states are dropped, then every OSC button held is
                // released while the profile's callbacks still see it (`code_runner`
                // `_register_stop`).
                gremlin_actions::action_state::clear();
                self.osc.collect_begin();
                self.osc.release_held_events();
                for event in self.osc.collect_end(self.osc_sink()) {
                    wiring.process_event(event);
                }
                self.after(wiring);
                wiring.stop();
                self.after(wiring);
                // CANCEL: OSC's run ends and its last values go.
                self.osc_manager.stop();
            }
            // Stop's RELEASE_HELD stage ends with the wait for the key sender (`keyboard.
            // wait_sent`): the releases just queued go out before the drivers are reset.
            self.keys.0.wait_sent(SENDER_FLUSH);
            // The NEUTRAL stage: sound and speech stop taking requests.
            self.host.set_run(false);
            // After Stop's steps: devices released at rest, pads unplugged (06 S17).
            self.output.run_stopped();
        }
        drop(slot);
        lock(&self.state).running = false;
        if running {
            // The last mode, kept in memory during play, is saved now (`CodeRunner.stop`:
            // `mode_manager.flush_last_modes`, on the input thread).
            self.flush_last_modes();
        }
        marks.mark("stop stages");
        marks.report("stop", &self.tracer());
    }

    /// Runs the open profile in `mode` (the toolbar mode, `RunControl.start`), or, without
    /// one, its start-up mode (the headless test mode's `run.start` and Load Profile).
    fn start_here(&self, mode: Option<&str>) -> Result<(), String> {
        self.start_as(mode, false)
    }

    /// `restarting`: a Run was going and ended just before (the trace says "restarted").
    fn start_as(&self, mode: Option<&str>, restarting: bool) -> Result<(), String> {
        // Timing probes (01 S179): names the stall line's "waited for" (`RunControl.start`).
        let tracer = self.tracer();
        tracer.timing_phase_begin("Run start");
        let already = lock(&self.state).running;
        let result = gremlin_core::trace_response::timed("run.start", || self.start_run(mode));
        tracer.timing_phase_end();
        match &result {
            Ok(()) if !already && lock(&self.state).running => {
                let (name, mode) = {
                    let state = lock(&self.state);
                    (run_log::profile_name(&state.path), state.mode.clone())
                };
                log::log!(target: "system", run_log::START_STOP_LEVEL, "Profile started ({name})");
                tracer.event(&run_log::started_event(restarting, &mode));
            }
            Err(error) => tracer.event(&format!("Profile start failed: {error}")),
            Ok(()) => {}
        }
        result
    }

    fn start_run(&self, mode: Option<&str>) -> Result<(), String> {
        let mut marks = run_log::Marks::new(Arc::clone(&self.time));
        let (mut profile, mode) = {
            let state = lock(&self.state);
            if state.running {
                return Ok(());
            }
            let profile = state
                .profile
                .clone()
                .ok_or_else(|| "no profile is open".to_owned())?;
            let mode = mode.map_or_else(|| startup_mode(&profile), str::to_owned);
            (profile, mode)
        };
        // This Run's actions report their state afresh (`action_state.clear`, 09 S157).
        gremlin_actions::action_state::clear();
        // The input modules' claims read again: a module saved since the last read counts
        // for this Run (`module_bus.reload()`, 02 S43, S48).
        self.modules.reload_configured();
        // Options > General > vJoy > Keep vJoy devices awake, read before the claimed vJoy
        // devices are opened (`output.keep_alive_enabled`, 06 S54).
        self.output
            .set_keep_alive(keep_alive_on(self.sources.config()));
        // OSC's file read again; its inputs decide whether the profile uses OSC
        // (`profile_uses_osc`), and the OSC bindings follow their input's uid; one whose
        // input is gone never runs (`refresh_osc_items`, D-09-OSC-FILE decision 2).
        self.osc.reload();
        self.osc.set_uses_osc(osc_host::profile_uses_osc(&profile));
        let missing = osc_host::refresh_osc_items(&mut profile, &self.osc.rows());
        marks.mark("OSC reload");
        if missing > 0 {
            log::warn!(
                target: "system",
                "{missing} OSC binding(s) not run: their OSC input no longer exists"
            );
        }
        // Options > Action > Macro > Default delay, read when the Run starts
        // (`profile.options_macro_delay`, `code_runner._start`).
        lock(&self.factory).set_options_macro_delay(macro_delay(self.sources.config()));
        let logical = self.logical_now();
        // The user scripts load first (`_setup_user_scripts`): their callbacks become
        // bindings of the profile this Run is built from.
        let loading = gremlin_core::trace_response::timed("run.scripts_load", || {
            scripts::load(
                &profile,
                &scripts::LoadWith {
                    user_folder: self.user_folder.clone(),
                    clock: Arc::clone(&self.time),
                    logical: logical.clone(),
                    layout: crate::program_key_layout::key_layout(),
                    inputs: self.app_inputs(),
                    output: self.output.clone(),
                    osc_output: Arc::new(AppScriptOsc::new(
                        self.script_osc_targets(),
                        Box::new(self.host.clone()),
                        gremlin_core::trace::global().clone(),
                    )),
                    osc_inputs: Arc::new(AppOscInputs(Arc::clone(&self.osc))),
                    logical_inputs: self.logical_inputs(),
                    errors: Arc::clone(&lock(&self.script_errors)),
                },
            )
        });
        marks.mark("user scripts");
        // A script that can't load stops the Run before it starts (06 S10, S12).
        if !loading.failed.is_empty() {
            return Err(loading.failed.join("\n"));
        }
        scripts::set_active(Some(Arc::clone(&loading.run)));
        let built = gremlin_core::trace_response::timed("run.build", || {
            Wiring::build_with_logical_device(&loading.profile, &lock(&self.factory), logical)
        });
        scripts::set_active(None);
        let mut wiring = built.map_err(|e| e.to_string())?;
        marks.mark("profile setup");
        // Status, not a problem: Info, so it is not in a Warning log (`CodeRunner._start`). The
        // script callbacks are the bindings the scripts added to the profile.
        let sequences = binding_count(&profile);
        let callbacks = binding_count(&loading.profile).saturating_sub(sequences);
        log::info!(
            target: "system",
            "Gremlin start: {sequences} UI sequences, {callbacks} script callbacks, mode={mode}"
        );
        wiring.set_outputs(self.outputs());
        wiring.set_input_state(Box::new(self.app_inputs()));
        // The Logical Device Loop notice, once per Run (logged and kept: test mode has no
        // notifications, as in Python).
        wiring.set_notice_sink(self.told.wiring_sink());
        // A script or Condition that meets a failing vJoy driver: the error box (06 Q10).
        wiring.set_error_sink(self.told.wiring_error_sink());
        // The Input Monitor (Live Log Reader): each event and the bindings it matched.
        wiring.set_monitor(Arc::new(crate::monitor_tap::EngineMonitorTap::new(
            Arc::clone(&self.monitor),
            self.output.clone(),
        )));
        // The Trace tab's WIRING line and current input (the module layer's tracer and names).
        wiring.set_trace_tap(self.modules.trace_tap().clone());
        wiring.run_scope().set_host(Arc::new(self.input.clone()));
        let weak = self.me.clone();
        wiring.run_scope().set_runner(Arc::new(move || {
            if let Some(engine) = weak.upgrade() {
                engine.on_timers();
            }
        }));
        // Output modules read, claimed vJoy devices opened, before any input (06 S106).
        gremlin_core::trace_response::timed("run.open_outputs", || {
            self.output.run_started(wiring.run_scope().clone());
        });
        marks.mark("open outputs");
        // Sound and speech take requests from the Run's start (`AudioPlayer.start`,
        // `TTSManager.start`, before the mode starts).
        self.host.set_run(true);
        wiring.start(&mode);
        marks.mark("mode start");
        scripts::start_periodics(&loading.run, &loading.periodics, wiring.run_scope());
        let loads = self.after(&mut wiring);
        *lock(&self.wiring) = Some(wiring);
        // Every stick button and key starts the Run switched off; presses switch them from
        // now on, before any input reaches the profile (`input_cache.reset_switched`, 02 S41a).
        self.table.run_started();
        lock(&self.state).running = true;
        let weak = self.me.clone();
        self.input.set_handler(Some(Box::new(move |event| {
            if let Some(engine) = weak.upgrade() {
                engine.handle_event(event);
            }
        })));
        // `OscRuntime().start()`: the Run's input state starts fresh and OSC counts as running.
        self.osc.run_started();
        self.osc_manager.start();
        marks.mark("OSC start");
        // `_refresh_axes`: the vJoy Initial Values, always (06 S8), then the axes sent
        // again when the switch is on (02 S42).
        gremlin_core::trace_response::timed("run.initial_values", || {
            axis_refresh::write_initial_values(&profile, &self.output);
        });
        let mut loads = loads;
        if axis_refresh::switched_on(self.sources.config(), axis_refresh::ON_RUN_START) {
            if let Some(wiring) = lock(&self.wiring).as_mut() {
                self.refresh_axes(wiring);
                loads.extend(self.after_input(wiring));
            }
        }
        // After the Initial Values: the first resend shows them (D-09-OSC-FEEDBACK).
        marks.mark("initial values");
        let path = lock(&self.state).path.clone();
        self.feedback
            .start((!path.is_empty()).then_some(path.as_str()));
        marks.mark("OSC feedback");
        marks.report("start", &self.tracer());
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
        self.profile_changed(&profile);
        // The scripts start loading at profile load, without waiting for them (the engine's
        // own list; the program's follows its own open profile).
        if let Some(own) = lock(&self.own_scripts).as_ref() {
            own.open(text.trim_start_matches('\u{feff}'), path);
        }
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

    /// The headless test mode's `run.start`: the engine's own copy in its start-up mode.
    fn ctl_run_start(&self) -> Result<Value, CallError> {
        let started = self.on_input(|e| e.start_here(None), RUN_WAIT)?;
        started.map_err(|reason| {
            let mut text = format!("The profile couldn't start: {reason}");
            if !text.ends_with('.') {
                text.push('.');
            }
            CallError::failed(text)
        })?;
        Ok(json!({"run": "running"}))
    }

    /// The headless test mode's `run.stop`.
    fn ctl_run_stop(&self) -> Result<Value, CallError> {
        self.on_input(Engine::stop_here, RUN_WAIT)?;
        Ok(json!({"run": "stopped"}))
    }

    pub(crate) fn profile_load(&self, args: &Map<String, Value>) -> Result<Value, CallError> {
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

    /// What Health asks the running program (`gremlin/health.py` reads the device list, the
    /// output module and the OSC and Logical Device files).
    fn health_facts(&self) -> TestFacts<'_> {
        TestFacts {
            engine: self,
            devices: self
                .source
                .devices()
                .iter()
                .map(|d| guid_key(&guid_text(&d.device_guid)))
                .collect(),
        }
    }

    /// The program's version `state` reports; the first call wins (`control_api` makes it).
    pub(crate) fn set_version(&self, version: &str) {
        let _ = self.version.set(version.to_owned());
    }

    pub(crate) fn state(&self) -> Value {
        // Health is counted with no engine lock held: its facts name devices through the
        // open profile's owner, which takes the profile's lock, and that owner's
        // `editing_locked` takes `state` (slots -> state); holding `state` here would invert it.
        let health = match self.health_count.get() {
            Some(count) => count(),
            None => {
                let profile = lock(&self.state).profile.clone();
                profile.as_ref().map_or(0, |profile| {
                    health::broken_count_of(profile, &self.health_facts())
                })
            }
        };
        let state = lock(&self.state);
        let name = Path::new(&state.path)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        json!({
            "version": self.version.get().cloned().unwrap_or_default(),
            "api_version": gremlin_core::control::PROTOCOL_VERSION,
            "profile": state.path,
            "profile_name": name,
            "unsaved": false,
            "run": if state.running { "running" } else { "stopped" },
            "paused": state.paused,
            "mode": state.mode,
            // The tracer (core::trace) and the open profile's Health count.
            "tracing": gremlin_core::trace::global().enabled(),
            "health": health,
            "screen_saver_mode": self.screen_saver.state(),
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
    ///
    /// It waits on the driver queue itself, so each event dill queues wakes it at once, as
    /// Python handles each dill callback when it comes (`event_handler.py`, PUMP-WAKE); dill's
    /// thread still only enqueues. The engine's own wakes ([`Engine::wake_pump`]) go through
    /// the same queue. The wait is bounded by [`PUMP_IDLE`].
    fn start_pump(&self) -> Result<(), String> {
        let weak = self.me.clone();
        let receiver = Arc::clone(&self.receiver);
        let (stop_flag, stop_wake) = (Arc::clone(&self.pump_stop), self.pump_wake.clone());
        let handle = threads::start(
            "test driver pump",
            move || {
                // The event that ended the last wait: the next pass hands it on first.
                let mut first = None;
                loop {
                    let Some(engine) = weak.upgrade() else {
                        return;
                    };
                    // Taken before the queue is read: whatever was queued for these calls
                    // is already in it (or is `first`).
                    let requested = engine.pump_requested.load(Ordering::SeqCst);
                    engine.pump(first.take());
                    // The main thread's turn: the can't-send notice for the asks of this pass.
                    engine.told.turn();
                    engine.pump_done.store(requested, Ordering::SeqCst);
                    engine.pump_done_signal.set();
                    let stopping = engine.pump_stop.load(Ordering::SeqCst);
                    drop(engine);
                    if stopping {
                        return;
                    }
                    // The engine is not held while waiting; the engine's own sender keeps the
                    // queue open while it lives, so this never returns at once in a loop.
                    first = lock(&receiver).recv_timeout(PUMP_IDLE);
                }
            },
            Some(Box::new(move || {
                stop_flag.store(true, Ordering::SeqCst);
                stop_wake.wake();
            })),
        )
        .map_err(|e| e.to_string())?;
        *lock(&self.pump_thread) = Some(handle);
        Ok(())
    }

    /// Wakes the pump thread for a pass now (test-mode input, a device wait, the can't-send
    /// turn, shutdown). Never blocks: on a full queue the queued events wake it.
    fn wake_pump(&self) {
        self.pump_wake.wake();
    }

    /// Ends the pump thread (bounded); true when it ended within the bound.
    fn stop_pump(&self) -> bool {
        self.pump_stop.store(true, Ordering::SeqCst);
        self.wake_pump();
        lock(&self.pump_thread)
            .take()
            .is_none_or(|pump| pump.wait(PUMP_STOP_WAIT))
    }

    /// The Trace tab's RAW line: the value as the driver sent it, before the claim gate; one
    /// check while Tracing is off (`EventListener._trace_raw`, D-01-TRACE). It is also what
    /// the out-of-step watch compares the stick's poll with.
    fn trace_raw(&self, event: &Event, raw: i32) {
        use gremlin_core::trace::{Kind, Value as TraceValue};
        let tracer = self.tracer();
        if !tracer.enabled() {
            return;
        }
        let (Some(device), InputId::Index(index)) = (
            gremlin_core::trace::parse_uuid(&event.device_guid),
            &event.identifier,
        ) else {
            return;
        };
        let (kind, value, raw_text) = match &event.value {
            InputValue::Axis(v) => (Kind::Axis, TraceValue::Axis(*v), Some(raw.to_string())),
            InputValue::Button(on) => (Kind::Button, TraceValue::Button(*on), None),
            InputValue::Hat(direction) => {
                (Kind::Hat, TraceValue::Text(format!("{direction:?}")), None)
            }
        };
        tracer.raw(device, kind, *index, &value, raw_text.as_deref(), || {
            self.sources.control_label(device, kind, *index)
        });
    }

    /// Hands what the driver queued to the input thread, keeping the input state current:
    /// calibrated, cached, then only what its input module claims (06 S100).
    /// `first`: the event that ended the pump thread's wait, handed on before the queue.
    fn pump(&self, mut first: Option<DriverEvent>) {
        let receiver = lock(&self.receiver);
        while let Some(item) = first.take().or_else(|| receiver.try_recv()) {
            let data = match item {
                DriverEvent::Input(data) => data,
                DriverEvent::Wake => continue,
                DriverEvent::DeviceChange(device, action) => {
                    self.device_changed(*device, action);
                    continue;
                }
            };
            self.feed_input(&data);
        }
    }

    /// One joystick input from the driver (or the control API's `input.simulate`, which makes
    /// the same data without a driver): calibrated, cached, then handed on only if its input
    /// module claims it (06 S100).
    fn feed_input(&self, data: &JoystickInputData) {
        // Timing probes (01 S179): the driver's call is t0, the emitted event t1.
        let t0 = gremlin_core::trace_timing::counter();
        self.feed_calibration(data);
        let Some(mut event) = to_event(data, &self.modules) else {
            return;
        };
        self.tracer().timing_stamp(&mut event, t0);
        self.trace_raw(&event, data.value);
        self.table.set(&event);
        // `joystick_event.emit` reaches Screen Saver Mode's controller tracker (DirectConnection)
        // before any input module's gate.
        self.screen_saver.joystick_event(&event);
        // Likewise the input listener (Record Inputs, Search's Listen).
        self.listen.emit_joystick(&event);
        if !self
            .modules
            .forward_joystick(&event.device_guid, event.event_type, &event.identifier)
        {
            return;
        }
        self.tell_module_listeners(&event);
        // Refused while no Run is on: the event is dropped, as in Python.
        let _ = self.input.deliver(event);
    }

    /// OSC's inputs, from where they are made, to the listeners that asked for them (Home's
    /// OSC card). The module feed's screens never get them: `InputModuleRuntime().event` carries
    /// the driver's events only, as in Python.
    fn tell_osc_listeners(&self, event: &Event) {
        let listeners: Vec<ModuleEventListener> = lock(&self.osc_listeners).clone();
        for listener in listeners {
            listener(event);
        }
    }

    /// `InputModuleRuntime().event`: the screens that show live input, for the driver's events
    /// from the pump thread; the models queue it to their own thread.
    fn tell_module_listeners(&self, event: &Event) {
        let listeners: Vec<ModuleEventListener> = lock(&self.module_listeners).clone();
        for listener in listeners {
            listener(event);
        }
    }

    /// `signal.profileChanged`: the profile's vJoy read-back settings, then the input modules
    /// read again and what can't be sent may have changed.
    fn profile_changed(&self, profile: &Profile) {
        let as_input = Settings::from_element(&profile.settings)
            .vjoy_inputs()
            .into_iter()
            .filter_map(|id| u32::try_from(id).ok())
            .collect::<BTreeSet<u32>>();
        self.sources.set_vjoy_as_input(as_input);
        self.modules.on_profile_changed();
        self.output.notify_cant_send();
    }

    /// `EventListener().device_change_event`: the device list follows the driver's event,
    /// the input modules read again and what can't be sent may have changed.
    fn device_changed(&self, device: DeviceSummary, action: u8) {
        let info = device_info(&device);
        // The driver's own list (`dill`) follows at once; the device list, the input modules
        // and what can't be sent follow the event listener's hot-plug update, once per burst
        // (`device_change_event`), as Python's do.
        self.sources.device_changed(device, action);
        let hot_plug = lock(&self.hot_plug).clone();
        if let Some(hot_plug) = hot_plug {
            hot_plug.device_event(&info, action == gremlin_drivers::events::DEVICE_CONNECTED);
        }
    }

    /// `signal.configChanged` on the input thread (`InputModuleRuntime.reload`, the Run's
    /// `_listen_to_config`): the input modules read again, the keep-alive option followed and
    /// what can't be sent may have changed (the output claims are read again at their next
    /// use). The settings are the program's one `Config`, already current: nothing is read
    /// from disk.
    fn config_changed(&self) {
        self.modules.on_config_changed();
        self.output
            .set_keep_alive(keep_alive_on(self.sources.config()));
        self.output.notify_cant_send();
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

    /// The input thread's side of a hook wake (`EventHandler._keyboard_handler`,
    /// `_mouse_handler`): the keys of test mode's fake hook, the real hooks' keys and the mouse
    /// events (to the program bus).
    fn drain_hooks(&self) {
        let run_on = || lock(&self.state).running;
        {
            let queue = lock(&self.hook_rx);
            drain_key_events(&queue, run_on, |event| self.key_heard(&event));
        }
        self.hooks
            .drain_keys(run_on, |event| self.key_heard(&event));
        self.hooks.drain_mouse();
    }

    /// A key heard by the keyboard hook: a press of a key already down within the repeat
    /// gap is Windows repeating it and is dropped; the program's own keys reach here only
    /// while no Run is on (`drain_key_events`) and are marked synthetic.
    fn key_heard(&self, key: &KeyEvent) {
        let (scan_code, extended, down) = (key.scan_code & 0xFF, key.is_extended, key.is_pressed);
        let now = self.time.monotonic();
        let was_down = self.table.key_pressed(scan_code, extended);
        let last = lock(&self.key_times).insert((scan_code, extended), now);
        // A lost release (no repeat within the gap) means a new press; the fake has no
        // Windows key state to ask.
        let repeat = was_down && down && last.is_some_and(|t| now.saturating_sub(t) <= REPEAT_GAP);
        if repeat {
            return;
        }
        let mut event = Event::new(
            InputType::Keyboard,
            InputId::Key {
                scan_code,
                extended,
            },
            UUID_KEYBOARD,
            InputValue::Button(down),
        );
        event.synthetic = key.is_own;
        self.table.set(&event);
        // `keyboard_event.emit`: the input listener hears every key, before the module gate.
        self.listen.emit_keyboard(&event);
        // Only what the keyboard's module passes enters the wiring (`_on_key`).
        if !self
            .modules
            .allows(&event.device_guid, event.event_type, &event.identifier)
        {
            return;
        }
        // `InputModuleRuntime().key_event`: the Keyboard page's live tint (each listener
        // queues it to the main thread, none merged).
        let listeners: Vec<KeyEventListener> = lock(&self.key_listeners).clone();
        for listener in listeners {
            listener(
                gremlin_core::modules::key_id(scan_code, extended).into(),
                down,
                event.synthetic,
            );
        }
        // No Run on: dropped, as for any input (the handler is set only while one is).
        if lock(&self.state).running {
            self.handle_event(event);
        }
    }

    /// One input through the driver's queue and the pump thread, then the input thread;
    /// false if either didn't answer in time.
    pub(crate) fn deliver(&self, guid: Guid, input_type: u8, index: u8, raw: i32) -> bool {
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
        if let Some(fakes) = &self.fakes {
            fakes.source.deliver(guid, input_type, index, raw);
        }
        let count = self.pump_requested.fetch_add(1, Ordering::SeqCst) + 1;
        self.wake_pump();
        let handled =
            self.wait_pump(count, INPUT_WAIT) && self.input.call_wait(|| (), INPUT_WAIT).is_ok();
        self.settle_keys();
        handled
    }

    /// Waits (real time, bounded by [`INPUT_WAIT`]) until the module layer's device list
    /// has (`present`) or hasn't the device: the pump has handed the driver's event on.
    fn wait_listed(&self, guid: Guid, present: bool) -> bool {
        let step = Duration::from_millis(10);
        let mut left = INPUT_WAIT;
        loop {
            self.pump_done_signal.clear();
            let listed = self.sources.devices().iter().any(|d| d.device_guid == guid);
            if listed == present {
                return true;
            }
            if left.is_zero() {
                return false;
            }
            self.wake_pump();
            self.pump_done_signal.wait_timeout(step);
            left = left.saturating_sub(step);
        }
    }

    /// `test.plug` {name, axes, buttons, hats} (13 S47): a new fake stick, as a hot plug.
    fn plug(&self, args: &Map<String, Value>) -> Result<Value, CallError> {
        let name = args.get("name").and_then(Value::as_str).unwrap_or_default();
        let count = |key: &str| {
            args.get(key)
                .and_then(Value::as_u64)
                .and_then(|n| u32::try_from(n).ok())
                .unwrap_or(0)
        };
        let seed = match args.get("device").and_then(Value::as_str) {
            Some(text) => stick_seed(text)
                .ok_or_else(|| CallError::new("test.plug: bad device id.", Code::BadArgs))?,
            None => NEXT_PLUG_SEED.fetch_add(1, Ordering::SeqCst),
        };
        let Some(fakes) = &self.fakes else {
            return Err(CallError::new("test.plug: test mode only.", Code::Failed));
        };
        let guid = fakes
            .source
            .plug(name, seed, count("axes"), count("buttons"), count("hats"));
        let listed = self.wait_listed(guid, true);
        Ok(self.with_settled(json!({"device": guid_text(&guid), "listed": listed}), args))
    }

    /// `wait.idle`'s input step (control API batch 1): true once the input thread has run
    /// everything queued before this call and the keys it sent are out, within `limit` (real
    /// time); false if it didn't answer in time.
    pub(crate) fn settle_input(&self, limit: Duration) -> bool {
        let done = self.input.call_wait(|| (), limit).is_ok();
        self.settle_keys();
        done
    }

    /// `settle: true` on `test.plug` / `test.unplug` (13 S62, the approved device.fake_add /
    /// fake_remove): `settled` is true once the main thread has run what the plug queued
    /// before the answer (the device list, Library and windows follow it there); false if
    /// that took longer than the input wait (real time).
    fn with_settled(&self, mut answer: Value, args: &Map<String, Value>) -> Value {
        if args.get("settle").and_then(Value::as_bool) != Some(true) {
            return answer;
        }
        let done = Arc::new(gremlin_core::sync::Event::new());
        let mark = Arc::clone(&done);
        self.main.post(Box::new(move || mark.set()));
        answer["settled"] = json!(done.wait_timeout(INPUT_WAIT));
        answer
    }

    /// `test.unplug` {device} (13 S47): the device goes, as unplugging it.
    fn unplug(&self, args: &Map<String, Value>) -> Result<Value, CallError> {
        let device = args
            .get("device")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let guid = self.find_device(device)?;
        if let Some(fakes) = &self.fakes {
            fakes.source.unplug(guid);
        }
        let listed = !self.wait_listed(guid, false);
        Ok(self.with_settled(json!({"device": guid_text(&guid), "listed": listed}), args))
    }

    fn send_input(&self, args: &Map<String, Value>) -> Result<Value, CallError> {
        let kind = args.get("kind").and_then(Value::as_str).unwrap_or_default();
        if kind == "key" || kind == "mouse" {
            return self.send_heard(kind, args);
        }
        let Some(device) = args.get("device").and_then(Value::as_str) else {
            return Err(CallError::new(
                "test.send_input: an axis, button or hat needs its device.",
                Code::BadArgs,
            ));
        };
        let guid = self.find_device(device)?;
        let index = args
            .get("id")
            .and_then(Value::as_u64)
            .and_then(|n| u8::try_from(n).ok())
            .ok_or_else(|| CallError::new("test.send_input: bad id.", Code::BadArgs))?;
        let value = args.get("value").unwrap_or(&Value::Null);
        let (input_type, raw) = raw_value(kind, value)?;
        let handled = self.deliver(guid, input_type, index, raw);
        // A macro the input started has played up to its first wait (or ended) before the
        // answer; settled is false if one was still playing at the limit (`_send_input`).
        let settled = handled && gremlin_actions::macro_action::wait_settled(SETTLE_LIMIT);
        Ok(json!({
            "device": guid_text(&guid),
            "raw": raw,
            "handled": handled,
            "settled": settled,
        }))
    }

    /// `test.send_input` `kind: key | mouse` (13 S60, the approved input.inject): a key or a
    /// mouse button as the program's keyboard and mouse hooks hear it, on the input thread:
    /// the input listener ("Press a control", Record Inputs, Add Key) hears it, and a key
    /// the keyboard's module passes reaches the bindings while a Run is on. Nothing reaches
    /// the PC.
    fn send_heard(&self, kind: &str, args: &Map<String, Value>) -> Result<Value, CallError> {
        let bad = |text: &str| CallError::new(format!("test.send_input: {text}"), Code::BadArgs);
        let id = args
            .get("id")
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok())
            .ok_or_else(|| bad("bad id."))?;
        let down = match args.get("value") {
            Some(Value::Bool(b)) => *b,
            Some(Value::Number(n)) if n.is_i64() || n.is_u64() => n.as_i64() != Some(0),
            _ => return Err(bad("a key or mouse button value is true or false.")),
        };
        let extended = args.get("extended").and_then(Value::as_bool) == Some(true);
        if kind == "key" {
            let key = KeyEvent {
                scan_code: id,
                is_extended: extended,
                is_pressed: down,
                is_injected: false,
                is_own: false,
            };
            self.on_input(move |engine| engine.key_heard(&key), INPUT_WAIT)?;
            self.settle_keys();
        } else {
            // `program_bus::mouse_event`'s buttons: 1 left, 2 right, 3 middle, 4 forward,
            // 5 back.
            if !(1..=5).contains(&id) {
                return Err(bad(
                    "a mouse button is 1-5 (left, right, middle, forward, back).",
                ));
            }
            let event = Event::new(
                InputType::Mouse,
                InputId::Index(id),
                UUID_KEYBOARD,
                InputValue::Button(down),
            );
            self.on_input(move |engine| engine.listen.emit_mouse(&event), INPUT_WAIT)?;
        }
        let settled = gremlin_actions::macro_action::wait_settled(SETTLE_LIMIT);
        Ok(json!({
            "kind": kind,
            "id": id,
            "extended": extended,
            "handled": true,
            "settled": settled,
        }))
    }

    /// `test.read_outputs {since?}` (13 S34, S61: the test half of outputs.recent): the
    /// fakes' state; `next` is a marker, and with `since` (an earlier `next`) the keyboard,
    /// mouse and each vJoy device's `changes` hold only what came after it (a list shorter
    /// than its marker was cleared by `test.reset`: all of it).
    fn read_outputs(&self, args: &Map<String, Value>) -> Value {
        self.settle_keys();
        let mut answer = json!({
            "vjoy": self.vjoy_out.read(),
            "xbox": XboxOut::new(Arc::clone(&self.xbox)).read(),
            "keyboard": self.sent.keys(),
            "mouse": self.sent.mouse(),
        });
        outputs_since(&mut answer, args.get("since"));
        answer
    }

    fn step_clock(&self, args: &Map<String, Value>) -> Value {
        let Some(fakes) = &self.fakes else {
            return Value::Null;
        };
        let clock = &fakes.clock;
        let ms = args.get("ms").and_then(Value::as_u64).unwrap_or(0);
        let step = clock.step(Duration::from_millis(ms));
        self.settle_keys();
        let fired = self.fired.fetch_add(step.fired, Ordering::SeqCst) + step.fired;
        json!({
            "elapsed_ms": clock.elapsed().as_millis(),
            "woken": step.woken,
            "sleeping": clock.sleeping(),
            "fired": fired,
            "timers": clock.timers(),
            "real_time_timers": [],
            "real_time_kinds": [],
        })
    }

    /// `test.osc_loopback` (13 S55): the real OSC listener on 127.0.0.1, an OS-picked port.
    fn osc_loopback(&self, on: bool) -> Result<Value, CallError> {
        if !on {
            self.osc_manager.close_loopback();
            return Ok(json!({}));
        }
        match self.osc_manager.open_loopback() {
            Some(port) => Ok(json!({ "port": port })),
            None => Err(CallError::new(
                "test.osc_loopback: the port could not open.",
                Code::Failed,
            )),
        }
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
        if let Some(fakes) = &self.fakes {
            fakes.vjoy.reset();
            fakes.xbox.reset();
        }
        self.vjoy_out.clear();
        json!({"reset": true})
    }
}

/// The runtime's parts (`runtime::Runtime`).
impl Engine {
    /// The joystick driver's list, for the device list.
    pub(crate) fn device_driver(self: &Arc<Self>) -> Arc<dyn DeviceDriver> {
        Arc::new(EngineDevices(Arc::downgrade(self)))
    }

    /// The fake vJoy driver's set-up, for the vJoy checks.
    pub(crate) fn vjoy_setup(self: &Arc<Self>) -> Arc<dyn VJoySetup> {
        Arc::new(EngineVJoy(Arc::downgrade(self)))
    }

    /// What a device list update tells the engine.
    pub(crate) fn hot_plug_sink(self: &Arc<Self>) -> Arc<dyn HotPlugSink> {
        Arc::new(EngineHotPlug(Arc::downgrade(self)))
    }

    /// Whether a Run is going (`binding_summary.editing_locked`).
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "Search and Health (feature qt)")
    )]
    pub(crate) fn run_active(&self) -> bool {
        lock(&self.state).running
    }

    /// The last position (-1..1) of each axis of a device, by axis number, from the input
    /// state every driver event keeps (the vJoy Viewer's bars start there).
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the vJoy Viewer reads it (feature qt)")
    )]
    pub(crate) fn axis_positions(&self, device_guid: &str) -> Vec<(i64, f64)> {
        self.table
            .axes_of(device_guid)
            .into_iter()
            .map(|(index, value)| (i64::from(index), value))
            .collect()
    }

    /// `device_change_event.connect(listener)`: called, on the hot-plug's thread, whenever a
    /// device update changed the list (Health's results follow it).
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "Search and Health (feature qt)")
    )]
    pub(crate) fn follow_device_changes(&self, listener: DeviceListener) {
        lock(&self.device_listeners).push(listener);
    }

    /// Follows the input module feed (`InputModuleRuntime().event.connect`): each joystick
    /// event its module lets through, on the pump thread.
    #[cfg_attr(
        not(feature = "qt"),
        allow(
            dead_code,
            reason = "the screens installed by the Qt program (feature qt)"
        )
    )]
    pub(crate) fn follow_module_events(&self, listener: ModuleEventListener) {
        lock(&self.module_listeners).push(listener);
    }

    /// Follows OSC's inputs (Home's OSC card), from the thread that makes them.
    #[cfg_attr(
        not(feature = "qt"),
        allow(
            dead_code,
            reason = "the screens installed by the Qt program (feature qt)"
        )
    )]
    pub(crate) fn follow_osc_events(&self, listener: ModuleEventListener) {
        lock(&self.osc_listeners).push(listener);
    }

    /// How many screens follow the module feed (tests).
    #[cfg(test)]
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the screens' tests (feature qt)")
    )]
    pub(crate) fn module_listener_count(&self) -> usize {
        lock(&self.module_listeners).len()
    }

    /// Follows the Keyboard module's key events (`InputModuleRuntime().key_event.connect`):
    /// each key its claim lets through, on the input thread, before the Run's own check.
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the Keyboard page (feature qt)")
    )]
    pub(crate) fn follow_key_events(&self, listener: KeyEventListener) {
        lock(&self.key_listeners).push(listener);
    }

    /// OSC's inputs and what they do (live values, Send Test; the OSC page reads them).
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the OSC page (feature qt)")
    )]
    pub(crate) fn osc_host(&self) -> Arc<AppOscHost> {
        Arc::clone(&self.osc)
    }

    /// What the last device list change was: "Name was unplugged.", "Name was plugged in." or "".
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the main window (feature qt)")
    )]
    pub(crate) fn last_device_change(&self) -> String {
        lock(&self.last_device_change).clone()
    }

    /// The listeners, called with no lock held.
    fn tell_device_listeners(&self) {
        let listeners: Vec<DeviceListener> = lock(&self.device_listeners).clone();
        for listener in listeners {
            listener();
        }
    }

    /// A device's folder was made (02 S13): the stick takes its numbered name, if it has one.
    pub(crate) fn folder_made(&self, name: &str, guid: &str) {
        let hot_plug = lock(&self.hot_plug).clone();
        if let Some(hot_plug) = hot_plug {
            hot_plug.folder_made(name, guid);
        }
    }

    /// The folder an undone import made is gone (02 S13): its numbered name goes.
    pub(crate) fn folder_gone(&self, id_key: &str) {
        let hot_plug = lock(&self.hot_plug).clone();
        if let Some(hot_plug) = hot_plug {
            hot_plug.folder_gone(id_key);
        }
    }

    /// An imported setup moved to a plugged-in stick's id (03 S153).
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the imported setups' question (feature qt)")
    )]
    pub(crate) fn id_moved(&self, old: &str, new: &str) {
        let hot_plug = lock(&self.hot_plug).clone();
        if let Some(hot_plug) = hot_plug {
            hot_plug.id_moved(old, new);
        }
    }

    /// The event listener's hot-plug: the driver's device events reach it.
    pub(crate) fn set_hot_plug(&self, hot_plug: Arc<HotPlug>) {
        *lock(&self.hot_plug) = Some(hot_plug);
    }

    /// `devices.rescan` (control API batch 2): the device list read again at once, as the
    /// 0.2 s hot-plug update does (the driver's list only; nothing on the PC is reset or
    /// restarted). `not_ready` before the event listener's hot-plug exists.
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the control API's devices.rescan (feature qt)")
    )]
    pub(crate) fn rescan_devices(&self) -> Result<crate::runtime::devices::Rescan, CallError> {
        let hot_plug = lock(&self.hot_plug).clone();
        hot_plug.map(|h| h.rescan_now()).ok_or_else(|| {
            CallError::new(
                "The program isn't ready for this yet. Wait a moment, then try again.",
                Code::NotReady,
            )
        })
    }

    /// S3 (`EventListener.terminate`): the hooks stop and the driver calls nothing more.
    pub(crate) fn close_listener(&self) {
        self.hooks.stop();
        self.hook_queue.close();
        self.source.stop();
    }

    /// S4 (`_stop_run_for_quit`): the Run stops on the input thread within `limit`; a Stop
    /// that takes longer is logged and quitting goes on; with the input thread gone it stops
    /// here.
    pub(crate) fn stop_for_quit(&self, limit: Duration) -> Result<(), String> {
        let weak = self.me.clone();
        match self.input.call_wait(
            move || {
                if let Some(engine) = weak.upgrade() {
                    engine.stop_here();
                }
            },
            limit,
        ) {
            Ok(()) => {}
            Err(gremlin_core::error::GremlinError::Timeout(_)) => {
                log::warn!(
                    target: "system",
                    "Quit: Stop on the {} took over {:.0} s; quitting anyway",
                    gremlin_core::input_thread::NAME,
                    limit.as_secs_f64()
                );
                // The last mode is still saved at quit (Python's hourly write is held and
                // written at quit, `deferred_write.schedule(..., hold=True)`).
                self.flush_last_modes();
            }
            Err(_) => self.stop_here(),
        }
        Ok(())
    }

    /// `store.module_file(name, guid).is_file()` (`_has_module_file`): by the store's folder
    /// rules (`store.device_dir`) with a name, else the folder holding the id.
    pub(crate) fn has_module_file(&self, name: &str, guid: &str) -> bool {
        let folders = gremlin_core::modules::read_folders(&self.modules_folder);
        let folder = if name.is_empty() {
            gremlin_core::modules::dir_of_id(&folders, guid).map(|f| f.path.clone())
        } else {
            let context = self.sources.gate_sources().context();
            match gremlin_core::modules::find_device_dir(&folders, &context, name, guid) {
                gremlin_core::modules::DeviceDir::Existing(found) => Some(found.path.clone()),
                gremlin_core::modules::DeviceDir::New(_) => None,
            }
        };
        folder.is_some_and(|f| f.join(MODULE_FILE).is_file())
    }

    /// `hidhide_setup.forget_devices(label_gone)` over the settings (test mode's HidHide is
    /// the fake driver; forgetting only edits the program's settings).
    pub(crate) fn forget_hidhide(&self, label_gone: &dyn Fn(&str) -> bool) -> Result<(), String> {
        let driver = gremlin_drivers::hidhide::FakeHidHide::default();
        let log = crate::runtime::device_env::HidHideLog::plain();
        let setup =
            gremlin_drivers::hidhide_setup::Setup::new(self.sources.config(), &driver, &log);
        setup.forget_devices(label_gone)
    }

    /// S8: the speech engine is released.
    pub(crate) fn close_speech(&self) {
        self.host.close_speech();
    }

    /// Screen Saver Mode's one instance (the shell's window and tray, the runtime's steps).
    pub(crate) fn screen_saver(&self) -> &Arc<crate::ssm::Ssm> {
        &self.screen_saver
    }

    /// S12 (`output.reset_drivers`): every vJoy released, every pad unplugged.
    pub(crate) fn release_drivers(&self) {
        self.output.run_stopped();
    }

    /// On the input thread: the unplugged stick's axes read centred, then what reads them is
    /// worked out again (05 S105).
    fn centre_readers(&self, guid: &str) {
        self.table.centre_axes(guid);
        let loads = {
            let mut slot = lock(&self.wiring);
            let Some(wiring) = slot.as_mut() else {
                return;
            };
            wiring.centre_readers(guid);
            self.after_input(wiring)
        };
        self.load_requested(loads);
    }

    /// `EventListener._let_go`: an unplugged stick's pressed buttons are let go and its hats
    /// centred, as its own input would (axes stay where they were).
    fn let_go(&self, guid: &str) {
        let wanted = norm(guid);
        let mut buttons: Vec<u8> = Vec::new();
        let mut hats: Vec<u8> = Vec::new();
        {
            let mut moved = lock(&self.moved);
            moved.retain(|(input_type, index, device), _| {
                if norm(device) != wanted {
                    return true;
                }
                match *input_type {
                    INPUT_BUTTON => buttons.push(*index),
                    INPUT_HAT => hats.push(*index),
                    _ => return true,
                }
                false
            });
        }
        buttons.sort_unstable();
        hats.sort_unstable();
        let device = guid.to_lowercase();
        for &index in &buttons {
            let event = Event::new(
                InputType::JoystickButton,
                InputId::Index(u32::from(index)),
                &device,
                InputValue::Button(false),
            );
            self.table.set(&event);
            let _ = self.input.deliver(event);
        }
        for &index in &hats {
            let event = Event::new(
                InputType::JoystickHat,
                InputId::Index(u32::from(index)),
                &device,
                InputValue::Hat(gremlin_core::event::HatDirection::Center),
            );
            self.table.set(&event);
            let _ = self.input.deliver(event);
        }
        // 05 S105: its axes read centred from now on, and every Merge Axis and Dual Axis
        // Deadzone that reads it works its output out again, in order after the releases.
        let weak = self.me.clone();
        let stick = device.clone();
        let _ = self.input.call(move || {
            if let Some(engine) = weak.upgrade() {
                engine.centre_readers(&stick);
            }
        });
        if !buttons.is_empty() || !hats.is_empty() {
            let list = |ids: &[u8]| ids.iter().map(u8::to_string).collect::<Vec<_>>().join(", ");
            log::info!(
                target: "system",
                "Unplugged {device}: let go of buttons [{}], hats [{}]",
                list(&buttons),
                list(&hats)
            );
        }
    }
}

/// OSC's default target id (`osc_device_file.default_target`: uuid5 of "target:default"),
/// the one target a module file without "targets" has.
const OSC_DEFAULT_TARGET: &str = "296f02b125fa584ea2f77f94cd8de38d";

/// OSC's module file document in the modules folder (None when there is no readable file).
/// OSC Feedback over the engine: OSC's module file, the engine's mode and Run state, the
/// output module's vJoy values, the Logical Device and the OSC host; it polls on the input
/// thread and sends through the Run's OSC sender.
fn osc_feedback(
    me: &Arc<OnceLock<Weak<Engine>>>,
    modules_folder: &Path,
    input: &InputThread<Event>,
    host: &Host,
    osc: &Arc<AppOscHost>,
    output: &OutputModule,
) -> Arc<OscFeedback> {
    let folder = modules_folder.to_path_buf();
    let cell = Arc::clone(me);
    let engine_of = Arc::clone(me);
    let poster = input.clone();
    let feedback = OscFeedback::new(
        Arc::new(move || Ok(read_osc_doc(&folder))),
        Arc::new(AppFeedbackSources {
            run: Arc::new(move || {
                cell.get()
                    .and_then(Weak::upgrade)
                    .map(|engine| {
                        let state = lock(&engine.state);
                        (state.mode.clone(), state.running.then_some(state.paused))
                    })
                    .unwrap_or_default()
            }),
            vjoy: Arc::new(ModuleReader(output.clone())),
            logical: Arc::new(move |key| engine_of.get()?.upgrade()?.logical_value(key)),
            osc: Arc::downgrade(osc),
        }),
        Arc::new(input.clone()),
        // Ends quietly when the input thread has stopped.
        Arc::new(move |job| {
            let _ = poster.call(job);
        }),
        Box::new(host.clone()),
        gremlin_core::trace::global().clone(),
    );
    osc.set_feedback(&feedback);
    feedback
}

fn read_osc_doc(modules_folder: &Path) -> Option<Value> {
    let wanted = guid_key(UUID_OSC);
    fs::read_dir(modules_folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .find(|dir| {
            fs::read_to_string(dir.join("device.json"))
                .ok()
                .and_then(|text| gremlin_core::pyjson::parse(&text).ok())
                .and_then(|doc| doc.get("id").and_then(Value::as_str).map(guid_key))
                .is_some_and(|id| id == wanted)
        })
        .and_then(|dir| {
            // `registry.read_doc`: a damaged file (bad JSON, not UTF-8) is skipped and named
            // in the log; one that can't be read or isn't an object gives nothing.
            let path = dir.join("module.json");
            let bytes = fs::read(&path).ok()?;
            let parsed = String::from_utf8(bytes.clone())
                .map_err(|_| gremlin_core::pyjson::utf8_error_text(&bytes).unwrap_or_default())
                .and_then(|text| gremlin_core::pyjson::parse(&text));
            match parsed {
                Ok(doc) => doc.is_object().then_some(doc),
                Err(error) => {
                    log::warn!(target: "system", "Skipped damaged file {}: {error}", path.display());
                    None
                }
            }
        })
}

/// OSC's targets as `(id, name)` from OSC's module file in `modules_folder` (`read_targets`: a
/// file without "targets" has the one "Default" target).
fn osc_targets(modules_folder: &Path) -> Vec<(String, String)> {
    let doc = read_osc_doc(modules_folder).unwrap_or(Value::Null);
    let text = |target: &serde_json::Map<String, Value>, key: &str| {
        target
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    match doc.get("targets").and_then(Value::as_array) {
        Some(rows) => rows
            .iter()
            .filter_map(Value::as_object)
            .map(|t| (text(t, "id"), text(t, "name")))
            .collect(),
        None => {
            let target = gremlin_core::osc_files::default_target();
            vec![(text(&target, "id"), text(&target, "name"))]
        }
    }
}

impl Engine {
    /// Where a script's `osc.send` finds its target by name.
    fn script_osc_targets(&self) -> Targets {
        if let Some(owned) = self.script_targets.get() {
            return Arc::clone(owned);
        }
        let folder = self.modules_folder.clone();
        Arc::new(move || osc_targets(&folder))
    }
}

/// The macro delay of Options > Action > Macro > Default delay (`profile.options_macro_delay`:
/// `float(Configuration().value(...))`, 0.05 when it can't be read).
pub(crate) fn macro_delay(config: &Config) -> f64 {
    use gremlin_core::config::Value as Setting;
    const FALLBACK: f64 = 0.05;
    match config.value("action", "macro", "default-delay") {
        Ok(Setting::Float(seconds)) => seconds,
        Ok(Setting::Int(seconds)) => seconds as f64,
        Ok(Setting::Bool(on)) => f64::from(u8::from(on)),
        Ok(Setting::Text(text)) => text.trim().parse().unwrap_or(FALLBACK),
        _ => FALLBACK,
    }
}

/// Options > General > vJoy > Keep vJoy devices awake (`output.keep_alive_enabled`, 06 S54):
/// off by default, and off when it can't be read.
fn keep_alive_on(config: &Config) -> bool {
    matches!(
        config.value("global", "vjoy", "keep-alive"),
        Ok(gremlin_core::config::Value::Bool(true))
    )
}

/// What Health knows now, in test mode: the fake devices, the output module and the
/// module files of the user folder.
struct TestFacts<'a> {
    engine: &'a Engine,
    /// The guid keys of the devices plugged in.
    devices: Vec<String>,
}

impl TestFacts<'_> {
    /// OSC's module file document (None when there is no readable file).
    fn osc_doc(&self) -> Option<Value> {
        read_osc_doc(&self.engine.modules_folder)
    }

    /// OSC's module file: (output enabled, target ids) (`osc_device_file.read_server`,
    /// `read_targets`); the defaults when there is no file.
    fn osc(&self) -> (bool, Vec<String>) {
        let doc = self.osc_doc().unwrap_or(Value::Null);
        let enabled = doc
            .get("server")
            .and_then(|s| s.get("output_enabled"))
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let targets = match doc.get("targets").and_then(Value::as_array) {
            Some(rows) => rows
                .iter()
                .filter_map(|t| t.get("id").and_then(Value::as_str).map(str::to_owned))
                .collect(),
            None => vec![OSC_DEFAULT_TARGET.to_owned()],
        };
        (enabled, targets)
    }
}

impl Facts for TestFacts<'_> {
    fn plugged(&self, guid: &str, _name: &str) -> bool {
        self.devices.contains(&guid_key(guid))
    }

    /// The one naming rule's answer (02 S151, [`Engine::device_name`]).
    fn device_name(&self, guid: &str, held: &str) -> String {
        self.engine.device_name(guid, held)
    }

    fn vjoy_off(&self, vjoy_id: u32) -> bool {
        !self.engine.vjoy.ids().contains(&vjoy_id)
    }

    fn vjoy_claim(&self, vjoy_id: u32) -> Claim {
        self.engine.output.vjoy_claim(vjoy_id)
    }

    fn vjoy_driver_ids(&self, vjoy_id: u32, kind: Kind) -> std::collections::BTreeSet<u32> {
        self.engine.vjoy_driver_ids(vjoy_id, kind)
    }

    fn xbox_pad_count(&self) -> u32 {
        u32::try_from(self.engine.output.xbox_pads_on().len()).unwrap_or(1)
    }

    fn xbox_pad_label(&self, pad: u32) -> String {
        self.engine.output.xbox_pad_label(pad)
    }

    fn xbox_available(&self) -> bool {
        true
    }

    fn osc_target_ids(&self) -> Vec<String> {
        self.osc().1
    }

    fn osc_output_enabled(&self) -> bool {
        self.osc().0
    }

    /// The inputs of OSC's module file as `OscRows.load_dict` loads them
    /// (`gremlin_core::osc_rows`, the one owner of that load).
    fn osc_input(&self, uid: &str) -> Option<(InputType, i64)> {
        let doc = self.osc_doc()?;
        gremlin_core::osc_rows::load_inputs(doc.get("inputs")?)
            .rows
            .into_iter()
            .find(|r| r.uid_text() == Some(uid))
            .map(|r| (r.input_type, r.id))
    }

    fn file_accessible(&self, path: &str) -> bool {
        file_accessible(path, &self.engine.modules_folder)
    }

    fn logical(&self) -> LogicalDevice {
        self.engine.logical_now()
    }

    fn key_name(&self, scan_code: u32, extended: bool) -> String {
        gremlin_core::keys::KeyTables::new()
            .key_from_code(
                crate::program_key_layout::key_layout().as_ref(),
                scan_code,
                extended,
            )
            .map(|key| key.name().to_owned())
            .unwrap_or_default()
    }
}

impl gremlin_core::usages::UsageFacts for TestFacts<'_> {
    fn vjoy_module_name(&self, vjoy_id: u32) -> String {
        self.engine.output.vjoy_module_name(vjoy_id)
    }

    /// The vendor and product id of a plugged-in device (15 S24, the Search index's rows).
    fn device_ids(&self, guid: &str) -> Option<(u16, u16)> {
        let key = guid_key(guid);
        self.engine
            .source
            .devices()
            .iter()
            .find(|d| guid_key(&guid_text(&d.device_guid)) == key)
            .and_then(|d| {
                Some((
                    u16::try_from(d.vendor_id).ok()?,
                    u16::try_from(d.product_id).ok()?,
                ))
            })
    }
}

/// Whether the file a path names can be opened; a kept sound is in its device's folder in
/// `modules` (03 S152).
fn file_accessible(path: &str, modules: &Path) -> bool {
    gremlin_core::device_sounds::resolve(path, modules)
        .is_some_and(|file| !path.is_empty() && file.is_file() && fs::File::open(&file).is_ok())
}

/// The program's facts for Search and Health: [`TestFacts`] over the engine, made afresh for
/// each question, so what a window shows is what the program is now. With the engine gone
/// (quitting) every answer is "nothing".
#[cfg_attr(
    not(feature = "qt"),
    allow(
        dead_code,
        reason = "the screens installed by the Qt program (feature qt)"
    )
)]
pub(crate) struct EngineFacts(Weak<Engine>);

impl EngineFacts {
    #[cfg_attr(
        not(feature = "qt"),
        allow(
            dead_code,
            reason = "the screens installed by the Qt program (feature qt)"
        )
    )]
    fn ask<T>(&self, none: T, f: impl FnOnce(&TestFacts<'_>) -> T) -> T {
        match self.0.upgrade() {
            Some(engine) => f(&engine.health_facts()),
            None => none,
        }
    }
}

impl Facts for EngineFacts {
    fn plugged(&self, guid: &str, name: &str) -> bool {
        self.ask(false, |f| f.plugged(guid, name))
    }

    /// The one naming rule's answer for the open profile (02 S151, [`Engine::device_name`]):
    /// the user's name included, so a label adds no alias of its own.
    fn device_name(&self, guid: &str, held: &str) -> String {
        self.0
            .upgrade()
            .map(|engine| engine.device_name(guid, held))
            .unwrap_or_default()
    }

    fn vjoy_off(&self, vjoy_id: u32) -> bool {
        self.ask(true, |f| f.vjoy_off(vjoy_id))
    }

    fn vjoy_claim(&self, vjoy_id: u32) -> Claim {
        self.ask(Claim::default(), |f| f.vjoy_claim(vjoy_id))
    }

    fn vjoy_driver_ids(&self, vjoy_id: u32, kind: Kind) -> BTreeSet<u32> {
        self.ask(BTreeSet::new(), |f| f.vjoy_driver_ids(vjoy_id, kind))
    }

    fn xbox_pad_count(&self) -> u32 {
        self.ask(1, |f| f.xbox_pad_count())
    }

    fn xbox_pad_label(&self, pad: u32) -> String {
        self.ask(String::new(), |f| f.xbox_pad_label(pad))
    }

    fn xbox_available(&self) -> bool {
        self.ask(false, |f| f.xbox_available())
    }

    fn osc_target_ids(&self) -> Vec<String> {
        self.ask(Vec::new(), |f| f.osc_target_ids())
    }

    fn osc_output_enabled(&self) -> bool {
        self.ask(true, |f| f.osc_output_enabled())
    }

    fn osc_input(&self, uid: &str) -> Option<(InputType, i64)> {
        self.ask(None, |f| f.osc_input(uid))
    }

    /// Not asked of a fresh [`TestFacts`]: that lists the devices, and a file needs no list.
    fn file_accessible(&self, path: &str) -> bool {
        self.0
            .upgrade()
            .is_some_and(|engine| file_accessible(path, &engine.modules_folder))
    }

    fn logical(&self) -> LogicalDevice {
        self.ask(LogicalDevice::default(), |f| f.logical())
    }

    fn key_name(&self, scan_code: u32, extended: bool) -> String {
        self.ask(String::new(), |f| f.key_name(scan_code, extended))
    }
}

impl gremlin_core::usages::UsageFacts for EngineFacts {
    fn vjoy_module_name(&self, vjoy_id: u32) -> String {
        self.ask(String::new(), |f| {
            gremlin_core::usages::UsageFacts::vjoy_module_name(f, vjoy_id)
        })
    }

    fn device_ids(&self, guid: &str) -> Option<(u16, u16)> {
        self.ask(None, |f| {
            gremlin_core::usages::UsageFacts::device_ids(f, guid)
        })
    }
}

/// `test.read_outputs`' marker (13 S61): adds `next` {keyboard, mouse, vjoy: {id: n}} (the
/// lists' lengths) and, with `since`, cuts each list to what came after its marker.
fn outputs_since(answer: &mut Value, since: Option<&Value>) {
    fn cut(list: &mut Value, from: Option<u64>) -> usize {
        let Value::Array(items) = list else {
            return 0;
        };
        let len = items.len();
        let from = from.and_then(|n| usize::try_from(n).ok()).unwrap_or(0);
        // Shorter than the marker: `test.reset` cleared it since; all of it is new.
        if from <= len {
            items.drain(..from);
        }
        len
    }
    let mark = |path: &[&str]| -> Option<u64> {
        let mut at = since?;
        for key in path {
            at = at.get(key)?;
        }
        at.as_u64()
    };
    let keyboard = cut(&mut answer["keyboard"], mark(&["keyboard"]));
    let mouse = cut(&mut answer["mouse"], mark(&["mouse"]));
    let mut vjoy = Map::new();
    if let Some(devices) = answer["vjoy"].as_object_mut() {
        for (id, device) in devices.iter_mut() {
            let n = cut(&mut device["changes"], mark(&["vjoy", id.as_str()]));
            vjoy.insert(id.clone(), json!(n));
        }
    }
    answer["next"] = json!({"keyboard": keyboard, "mouse": mouse, "vjoy": vjoy});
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
        |e, _| e.ctl_run_start(),
    );
    add("run.stop", CallSpec::new("Stops the Run."), |e, _| {
        e.ctl_run_stop()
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
    // The test calls exist only over the fakes (test mode, 13 S32).
    if engine.fakes.is_none() {
        return;
    }
    // The wall clock and the test home's snapshots (13 S58, S59).
    rig_calls::register(api, engine);
    add(
        "test.send_input",
        CallSpec::new(
            "Test mode: a stick input {device, kind, id, value}, as the joystick driver \
             reports it, or a key or mouse button {kind, id, value, extended?}, as the \
             program's hooks hear it.",
        )
        .arg(
            "device",
            Arg::new(ArgType::Str).help("The device's id or shown name (axis, button, hat)."),
        )
        .arg(
            "kind",
            Arg::new(ArgType::Str)
                .required()
                .help("axis, button, hat, key or mouse.")
                .choices(vec![
                    json!("axis"),
                    json!("button"),
                    json!("hat"),
                    json!("key"),
                    json!("mouse"),
                ]),
        )
        .arg(
            "id",
            Arg::new(ArgType::Int)
                .required()
                .help("The input's number; a key's scan code; a mouse button 1-5.")
                .min(1.0)
                .max(255.0),
        )
        .arg(
            "value",
            Arg::new(ArgType::Any)
                .required()
                .help("axis: -1 to 1; button, key, mouse: true or false; hat: [x, y] (-1, 0, 1)."),
        )
        .arg(
            "extended",
            Arg::new(ArgType::Bool).help("key: an extended key (right Ctrl, arrows)."),
        ),
        Engine::send_input,
    );
    add(
        "test.read_outputs",
        CallSpec::new(
            "Test mode: vJoy, Xbox pads, keys and mouse input sent {since?}; next is the \
             marker for since.",
        )
        .arg(
            "since",
            Arg::new(ArgType::Object)
                .help("An earlier answer's next: only what was sent after it."),
        ),
        |e, args| Ok(e.read_outputs(args)),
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
    add(
        "test.osc_loopback",
        CallSpec::new(
            "Test mode: OSC's listener on 127.0.0.1 with an OS-picked port {on}; the answer \
             is {port} when on, {} when off.",
        )
        .arg(
            "on",
            Arg::new(ArgType::Bool)
                .required()
                .help("true: open the port; false: close it."),
        ),
        |e, args| e.osc_loopback(args.get("on").and_then(Value::as_bool) == Some(true)),
    );
    // The test rig (13 S47, D-RUST-J-WINDOW-TOOLS). The window ones (S45, S46, S48, S49)
    // come with the program's windows (13 gap RUST-WINDOW-TOOLS).
    let count = |help: &str, max: f64| {
        Arg::new(ArgType::Int)
            .required()
            .help(help)
            .min(0.0)
            .max(max)
    };
    add(
        "test.plug",
        CallSpec::new(
            "Test mode: plugs in a fake stick {name, axes, buttons, hats, device, settle?}.",
        )
        .arg(
            "name",
            Arg::new(ArgType::Str).required().help("Its shown name."),
        )
        .arg("axes", count("Axes, 0-8.", 8.0))
        .arg("buttons", count("Buttons, 0-128.", 128.0))
        .arg("hats", count("Hats, 0-4.", 4.0))
        .arg(
            "device",
            Arg::new(ArgType::Str).help("The id of a fake stick unplugged before: it comes back."),
        )
        .arg(
            "settle",
            Arg::new(ArgType::Bool)
                .help("true: answer once the program's main thread has followed the change."),
        ),
        Engine::plug,
    );
    add(
        "test.unplug",
        CallSpec::new("Test mode: unplugs a device {device, settle?} (the Test Stick too).")
            .arg(
                "device",
                Arg::new(ArgType::Str)
                    .required()
                    .help("The device's id or shown name."),
            )
            .arg(
                "settle",
                Arg::new(ArgType::Bool)
                    .help("true: answer once the program's main thread has followed the change."),
            ),
        Engine::unplug,
    );
    add(
        "test.set_driver",
        CallSpec::new("Test mode: a driver's state as the driver checks read it {driver, state}.")
            .arg(
                "driver",
                Arg::new(ArgType::Str)
                    .required()
                    .help("hidhide, vjoy or vigem.")
                    .choices(vec![json!("hidhide"), json!("vjoy"), json!("vigem")]),
            )
            .arg(
                "state",
                Arg::new(ArgType::Str)
                    .required()
                    .help("installed, missing or old.")
                    .choices(vec![json!("installed"), json!("missing"), json!("old")]),
            ),
        |_, args| set_driver(args),
    );
    // Screen Saver Mode's Windows side and scans (13 S51, W7).
    add("test.set_windows", windows_spec(), |e, args| {
        match e.screen_saver().fakes() {
            Some(fakes) => fakes.windows.set(args),
            None => Err(CallError::new(NO_FAKES.to_owned(), Code::Failed)),
        }
    });
    add(
        "test.set_scans",
        CallSpec::new(
            "Test mode: what the Screen Saver Mode window's Refresh buttons find \
             {devices, requests, set_ignored, helper, remembered}.",
        )
        .arg(
            "devices",
            Arg::new(ArgType::List).help("[{name, rate, virtual?, id?}]: Refresh Devices' rows."),
        )
        .arg(
            "requests",
            Arg::new(ArgType::List).help(
                "[{name, kind, display?, system?, detail?, ignored?, path?}]: Windows' power requests.",
            ),
        )
        .arg(
            "set_ignored",
            Arg::new(ArgType::Str)
                .help("Whether Windows lets a program be ignored.")
                .choices(vec![json!("accepted"), json!("refused")]),
        )
        .arg(
            "helper",
            Arg::new(ArgType::Str)
                .help("The Device Helper: refused (test mode never starts it).")
                .choices(vec![json!("refused")]),
        )
        .arg(
            "remembered",
            Arg::new(ArgType::List)
                .help("[{id, mode, name?}]: the Devices tab's saved rows, mode automatic or manual."),
        ),
        |e, args| {
            let Some(fakes) = e.screen_saver().fakes() else {
                return Err(CallError::new(NO_FAKES.to_owned(), Code::Failed));
            };
            let answer = fakes.scans.set(args)?;
            if let Some(rows) = args.get("remembered") {
                save_remembered(e, crate::ssm::fakes::remembered_rows(rows)?)?;
            }
            Ok(answer)
        },
    );
    add(
        "test.plug_keyboard",
        CallSpec::new(
            "Test mode: plugs in a fake keyboard or mouse {name, kinds} on Screen Saver Mode's \
             Wake PC list.",
        )
        .arg(
            "name",
            Arg::new(ArgType::Str).required().help("The device's name."),
        )
        .arg(
            "kinds",
            Arg::new(ArgType::Str)
                .help("keyboard, mouse or \"keyboard, mouse\" (default keyboard)."),
        ),
        |e, args| match e.screen_saver().fakes() {
            Some(fakes) => fakes.windows.plug_keyboard(args),
            None => Err(CallError::new(NO_FAKES.to_owned(), Code::Failed)),
        },
    );
}

/// `test.set_scans` `remembered`: the Devices tab's saved list (the window's own option).
fn save_remembered(e: &Engine, rows: Vec<Value>) -> Result<(), CallError> {
    use gremlin_ui::backends::screen_saver::OptionRegistrar;
    use gremlin_ui::screen_saver_window as w;
    let config = e.sources.config();
    if !config.exists(w::SECTION, w::GROUP, w::DEVICES) {
        OptionRegistrar::register(config, &w::option_rows());
    }
    config
        .set(
            w::SECTION,
            w::GROUP,
            w::DEVICES,
            gremlin_core::config::Value::Json(Value::Array(rows)),
        )
        .map_err(|error| CallError::new(error.to_string(), Code::Failed))
}

const NO_FAKES: &str = "Screen Saver Mode is not on the test-mode fakes.";

/// `test.set_windows`'s call spec: every reading is optional.
fn windows_spec() -> CallSpec {
    let mut spec = CallSpec::new("Test mode: what Windows reports to Screen Saver Mode.");
    for (name, kind, help) in [
        (
            "screen_saver_path",
            ArgType::Str,
            "The chosen screen saver file, \"\" for none.",
        ),
        (
            "screen_saver_wait_s",
            ArgType::Int,
            "Windows' screen saver wait, 0 = none.",
        ),
        (
            "display_off_wait_s",
            ArgType::Int,
            "The power plan's display-off time, 0 = never.",
        ),
        (
            "windows_idle_s",
            ArgType::Float,
            "Windows' idle time in seconds.",
        ),
        (
            "display_required",
            ArgType::Bool,
            "A program keeps the display on.",
        ),
        (
            "screen_saver_running",
            ArgType::Bool,
            "The screen saver is showing.",
        ),
        (
            "fullscreen_busy",
            ArgType::Bool,
            "A full-screen program is in front.",
        ),
        ("locked", ArgType::Bool, "The PC is locked."),
        (
            "foreground_program",
            ArgType::Str,
            "The program in front, a file name.",
        ),
    ] {
        spec = spec.arg(name, Arg::new(kind).help(help));
    }
    spec
}

/// The control API in test mode: control counted as on, `hello` and the calls above.
/// `version` is the program's (from `version.json`, read once at start-up); `hello` and
/// `state` both report it.
pub fn control_api(engine: &Arc<Engine>, version: &str) -> Arc<ControlApi> {
    engine.set_version(version);
    let api = ControlApi::new(Arc::new(SystemClock) as Arc<dyn Clock>, || true, version);
    register_calls(&api, engine);
    api
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use gremlin_core::modules::default_calibration;
    use gremlin_core::output::Key;
    use gremlin_core::wiring::ControlId;
    use gremlin_drivers::fakes::{stick_guid, vjoy_guid};

    // D-CTL-API-ADDITIONS 5: the seeded module claims the fake stick's own inputs and is bound to
    // its id, so the Test Stick has a module in test mode.
    #[test]
    fn the_test_stick_gets_a_module_at_test_mode_start() {
        let dir = std::env::temp_dir().join(format!("gremlin-seed-stick-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        seed_test_stick_module(&dir).unwrap();
        let modules = gremlin_core::modules::read_modules(&dir.join("modules"));
        let stick = modules
            .iter()
            .find(|m| m.name == "Test Stick")
            .expect("the Test Stick's module");
        assert!(!stick.is_output());
        let claim = &stick.claim;
        assert!(claim.allows(Kind::Axis, 6));
        assert!(claim.allows(Kind::Button, 64));
        assert!(!claim.allows(Kind::Axis, 4), "the stick has no axis 4");
        // A second start keeps what is there.
        let path = dir.join("modules/Test Stick/module.json");
        fs::write(&path, "{}").unwrap();
        seed_test_stick_module(&dir).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "{}");
        let _ = fs::remove_dir_all(&dir);
    }

    // 03 S130, 10 S64 (decision 6a): one folder per device. A Test Stick renamed in the Device
    // Library ("Ace Stick": folder renamed, device.json's name the alias, same id) keeps that
    // folder at the next start; the seed finds it by id and makes no second "Test Stick".
    #[test]
    fn a_renamed_test_stick_keeps_its_one_folder_at_the_next_start() {
        let dir = std::env::temp_dir().join(format!("gremlin-seed-ace-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        seed_test_stick_module(&dir).unwrap();
        let modules = dir.join("modules");
        let ace = modules.join("Ace Stick");
        fs::rename(modules.join("Test Stick"), &ace).unwrap();
        let id = gremlin_core::modules::stored_guid_key(&guid_text(&stick_guid()));
        let device = json!({"format": 1, "id": id, "name": "Ace Stick"});
        fs::write(ace.join("device.json"), device.to_string()).unwrap();
        let module_before = fs::read_to_string(ace.join("module.json")).unwrap();

        seed_test_stick_module(&dir).unwrap();

        let mut names: Vec<String> = fs::read_dir(&modules)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(names, vec!["Ace Stick".to_owned()], "no second folder");
        assert_eq!(
            fs::read_to_string(ace.join("module.json")).unwrap(),
            module_before
        );
        assert_eq!(
            fs::read_to_string(ace.join("device.json")).unwrap(),
            device.to_string(),
            "the renamed folder keeps its own name"
        );
        // Its folder without a module file (only pictures kept) gets the module there.
        fs::remove_file(ace.join("module.json")).unwrap();
        seed_test_stick_module(&dir).unwrap();
        assert!(ace.join("module.json").is_file());
        assert!(!modules.join("Test Stick").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_switch_is_the_flag_or_the_variable() {
        assert!(requested(&["--test-api".into()], None));
        assert!(requested(&[], Some("1")));
        assert!(!requested(&[], Some("0")));
        assert!(!requested(&[], None));
    }

    #[test]
    fn the_logical_device_file_loads_by_pythons_rules_and_a_damaged_one_loads_nothing() {
        let dir = std::env::temp_dir().join(format!("gremlin-app-ld-load-{}", std::process::id()));
        let file = LOGICAL_DEVICE_FILE
            .iter()
            .fold(dir.clone(), |p, part| p.join(part));
        fs::create_dir_all(file.parent().expect("folder")).expect("folder");
        fs::write(
            &file,
            r#"{"logical-device": {"controls": [
                {"type": "button", "id": 3, "label": "Fire"},
                {"type": "button", "id": 3, "label": "Fire"},
                {"type": "button", "id": "1_0"},
                {"type": "button", "id": 3}]}}"#,
        )
        .expect("write");
        let ld = read_logical_device(&dir);
        let kept: Vec<(InputType, u32)> =
            ld.controls().iter().map(|c| (c.input_type, c.id)).collect();
        assert_eq!(
            kept,
            vec![
                (InputType::JoystickButton, 3),
                (InputType::JoystickButton, 10),
                (InputType::JoystickButton, 1)
            ]
        );
        fs::write(&file, "{ not json").expect("write");
        assert!(read_logical_device(&dir).controls().is_empty());
        fs::write(&file, [0xff_u8, 0xfe, 0x00]).expect("write");
        assert!(read_logical_device(&dir).controls().is_empty());
        let _ = fs::remove_dir_all(&dir);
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

    pub(super) fn engine(tag: &str) -> (Arc<Engine>, PathBuf) {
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

    const TEST_STICK: &str = include_str!(
        "../../../../test/behaviour/user/Gremlin Platforms/modules/Test Stick/module.json"
    );
    const TEST_STICK_DEVICE: &str = include_str!(
        "../../../../test/behaviour/user/Gremlin Platforms/modules/Test Stick/device.json"
    );
    const VJOY_1: &str = include_str!(
        "../../../../test/behaviour/user/Gremlin Platforms/modules/vJoy 1/module.json"
    );
    const VJOY_1_DEVICE: &str = include_str!(
        "../../../../test/behaviour/user/Gremlin Platforms/modules/vJoy 1/device.json"
    );
    const LOGICAL: &str = include_str!(
        "../../../../test/behaviour/user/Gremlin Platforms/modules/Logical Device/module.json"
    );
    const LOGICAL_DEVICE: &str = include_str!(
        "../../../../test/behaviour/user/Gremlin Platforms/modules/Logical Device/device.json"
    );
    pub(crate) const KEY_LOOPBACK: &str =
        include_str!("../../../../test/behaviour/profiles/key_loopback.xml");

    /// The behaviour suite's user folder (the Test Stick's and vJoy 1's modules) under a
    /// fresh engine, a profile file in it opened.
    pub(crate) fn behaviour_engine(tag: &str, profile: &str) -> (Arc<Engine>, PathBuf) {
        let dir = std::env::temp_dir().join(format!(
            "gremlin-app-behaviour-{tag}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        for (name, module, device) in [
            ("Test Stick", TEST_STICK, TEST_STICK_DEVICE),
            ("vJoy 1", VJOY_1, VJOY_1_DEVICE),
            ("Logical Device", LOGICAL, LOGICAL_DEVICE),
        ] {
            let folder = dir.join("modules").join(name);
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("module.json"), module).unwrap();
            fs::write(folder.join("device.json"), device).unwrap();
        }
        let engine = Engine::new(&dir).unwrap();
        let path = dir.join("profile.xml");
        fs::write(&path, profile).unwrap();
        engine.open_here(path.to_str().unwrap()).unwrap();
        (engine, dir)
    }

    /// TEST-RULES: the engine world's end-of-test checks see a Run still on (what a Run
    /// leaves behind) and a damaged module file, and stay quiet on a good world.
    #[test]
    fn the_rule_checks_see_a_run_left_on_and_a_damaged_module_file() {
        let codes = |found: &[String]| -> Vec<String> {
            found
                .iter()
                .map(|p| gremlin_core::rules::code_of(p).to_owned())
                .collect()
        };
        let (engine, dir) = behaviour_engine("rules", KEY_LOOPBACK);
        assert_eq!(engine.rules_problems(), Vec::<String>::new());
        engine
            .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
            .unwrap()
            .unwrap();
        let found = codes(&engine.rules_run_problems());
        for code in ["RUN-OPEN", "RUN-ACTIVE", "RUN-VJOY-HELD"] {
            assert!(found.contains(&code.to_owned()), "{code} in {found:?}");
        }
        // The check stops the Run, then finds nothing left.
        assert_eq!(engine.rules_problems(), Vec::<String>::new());
        fs::write(
            dir.join("modules").join("Test Stick").join("module.json"),
            "{bad",
        )
        .unwrap();
        assert_eq!(
            engine.rules_problems(),
            ["MODULES-DAMAGED: Test Stick/module.json can't be read"]
        );
        engine.rules_off();
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// TEST-RULES: a test that leaves its world damaged fails when the world ends.
    #[test]
    #[should_panic(expected = "MODULES-NO-ID")]
    fn an_engine_world_left_damaged_fails_at_its_end() {
        let (engine, dir) = behaviour_engine("rules-fail", KEY_LOOPBACK);
        let _ = fs::remove_file(dir.join("modules").join("Test Stick").join("device.json"));
        // Removed after the test (the panic skips the line below, the folder is a temp one).
        let _clean = RemoveDir(dir);
        engine.shutdown();
    }

    struct RemoveDir(PathBuf);

    impl Drop for RemoveDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// RUST-APP-SETTLED (13 S33, `test_api._send_input`): `settled` is `handled` and no
    /// macro still playing; an input answered while a macro step is mid-play is handled
    /// but not settled, and settled again once that step ends.
    #[test]
    fn send_input_is_not_settled_while_a_macro_is_playing() {
        let (engine, dir) = behaviour_engine("settled", KEY_LOOPBACK);
        engine
            .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
            .unwrap()
            .unwrap();
        let args = |value: bool| {
            let mut map = Map::new();
            map.insert("device".into(), json!("Test Stick"));
            map.insert("kind".into(), json!("button"));
            map.insert("id".into(), json!(3));
            map.insert("value".into(), json!(value));
            map
        };
        let answer = engine.send_input(&args(true)).unwrap();
        assert_eq!(answer["handled"], json!(true));
        assert_eq!(answer["settled"], json!(true), "nothing was playing");
        let playing = gremlin_actions::macro_action::Playing::enter();
        let answer = engine.send_input(&args(false)).unwrap();
        assert_eq!(answer["handled"], json!(true));
        assert_eq!(answer["settled"], json!(false), "a macro was still playing");
        drop(playing);
        let answer = engine.send_input(&args(true)).unwrap();
        assert_eq!(answer["settled"], json!(true));
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// 46: an OSC input's press reaches the listeners of OSC's inputs (Home's OSC card, so its
    /// "last:" line moves) and not the module feed's screens. Fails on old code: OSC's events
    /// went to the input thread alone (and, as first fixed, to every module feed screen).
    #[test]
    fn an_osc_press_in_a_run_reaches_the_module_feed() {
        let (engine, dir) = behaviour_engine("osc-feed", KEY_LOOPBACK);
        let heard: Arc<Mutex<Vec<(String, InputType)>>> = Arc::default();
        let sink = Arc::clone(&heard);
        engine.follow_osc_events(Arc::new(move |event: &Event| {
            lock(&sink).push((event.device_guid.clone(), event.event_type));
        }));
        // The module feed's screens (Device Bindings rows, Xbox, curves, Sensitivity) never hear it.
        let feed: Arc<Mutex<usize>> = Arc::default();
        let counted = Arc::clone(&feed);
        engine.follow_module_events(Arc::new(move |_: &Event| *lock(&counted) += 1));
        engine.osc_host().set_rows_source(Arc::new(|| {
            Some(json!({"inputs": [{"uid": "o1", "type": "button", "label": "/o1"}]}))
        }));
        engine
            .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
            .unwrap()
            .unwrap();
        assert!(engine.osc_host().play("o1", "button", 1.0));
        {
            let heard = lock(&heard);
            assert_eq!(heard.len(), 1, "{heard:?}");
            assert_eq!(
                gremlin_core::event::normalize_guid(&heard[0].0),
                gremlin_core::event::normalize_guid(UUID_OSC)
            );
            assert_eq!(heard[0].1, InputType::JoystickButton);
        }
        assert_eq!(
            *lock(&feed),
            0,
            "the module feed is for the driver's events"
        );
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// LISTEN-TRAY: a stick button sent through the control API's path ends a listener's
    /// listening, a key reaches it, and the program's own vJoy is one of its outputs.
    #[test]
    fn a_listener_hears_what_send_input_and_the_key_hook_deliver() {
        use crate::listener_host::{HighlightHolds, ProgramSource};
        use gremlin_ui::input_listener::relay::InputListener;
        let (engine, dir) = behaviour_engine("listen", KEY_LOOPBACK);
        let source = ProgramSource::new(
            engine.program_bus(),
            Arc::new(HighlightHolds::new(Arc::clone(&engine.time))),
            Arc::clone(&engine) as Arc<dyn crate::listener_host::Program>,
        );
        let heard: Arc<Mutex<Vec<Vec<gremlin_ui::input_listener::Heard>>>> = Arc::default();
        let sink = Arc::clone(&heard);
        let listener = InputListener::new(
            Arc::new(source),
            Arc::clone(&engine.time),
            Arc::new(move |inputs| lock(&sink).push(inputs)),
        );
        listener
            .set_event_types(&["button".to_owned(), "key".to_owned()])
            .unwrap();
        listener.set_enabled(true);
        let mut map = Map::new();
        map.insert("device".into(), json!("Test Stick"));
        map.insert("kind".into(), json!("button"));
        map.insert("id".into(), json!(3));
        map.insert("value".into(), json!(true));
        engine.send_input(&map).unwrap();
        let first = lock(&heard).clone();
        assert_eq!(first.len(), 1, "{first:?}");
        assert_eq!(first[0][0].event_type, "button");
        assert_eq!(first[0][0].identifier, vec![3]);
        // Listening ended (the page switches it off and on to listen again), then a key.
        listener.set_enabled(false);
        listener.set_enabled(true);
        engine.key_heard(&KeyEvent {
            scan_code: 30,
            is_extended: false,
            is_pressed: true,
            is_injected: false,
            is_own: false,
        });
        let both = lock(&heard).clone();
        assert_eq!(both.len(), 2);
        assert_eq!(both[1][0].event_type, "key");
        assert_eq!(both[1][0].identifier, vec![30, 0]);
        assert!(engine.is_output_device(&guid_text(&gremlin_drivers::fakes::vjoy_guid(1))));
        assert!(!engine.is_output_device(&guid_text(&gremlin_drivers::fakes::stick_guid())));
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// HOOKS: the input listener (Record Inputs, Search's Listen) and the Macro recorder's
    /// connections hear the joystick and the keyboard through the engine's one bus, and the
    /// joystick event is emitted BEFORE the input module's gate (as the driver callback did in
    /// Python): a button no module forwards still reaches them.
    #[test]
    fn listeners_and_the_recorder_hear_through_one_bus_before_the_module_gate() {
        use crate::listener_host::{HighlightHolds, ProgramSource};
        use crate::program_bus::Kind;
        use gremlin_ui::input_listener::relay::InputListener;
        let (engine, dir) = behaviour_engine("one-bus", KEY_LOOPBACK);
        let bus = engine.program_bus();
        let source = ProgramSource::new(
            Arc::clone(&bus),
            Arc::new(HighlightHolds::new(Arc::clone(&engine.time))),
            Arc::clone(&engine) as Arc<dyn crate::listener_host::Program>,
        );
        let listened: Arc<Mutex<Vec<Vec<gremlin_ui::input_listener::Heard>>>> = Arc::default();
        let sink = Arc::clone(&listened);
        let listener = InputListener::new(
            Arc::new(source),
            Arc::clone(&engine.time),
            Arc::new(move |inputs| lock(&sink).push(inputs)),
        );
        listener
            .set_event_types(&["button".to_owned(), "key".to_owned()])
            .unwrap();
        listener.set_enabled(true);
        // The recorder's two connections (`AppMacroWorld::listener`).
        let recorded: Arc<Mutex<Vec<String>>> = Arc::default();
        let tap = |name: &'static str| -> crate::program_bus::EventSink {
            let recorded = Arc::clone(&recorded);
            Arc::new(move |event| lock(&recorded).push(format!("{name} {}", event.identifier)))
        };
        let _joystick = bus.connect_kind(Kind::Joystick, tap("joystick"));
        let _keyboard = bus.connect_kind(Kind::Keyboard, tap("keyboard"));
        // Button 250 is outside anything the Test Stick's module claims: the gate drops it.
        assert!(!engine.modules.forward_joystick(
            &gremlin_core::event::normalize_guid(&guid_text(&gremlin_drivers::fakes::stick_guid())),
            InputType::JoystickButton,
            &InputId::Index(250)
        ));
        let mut gated = Map::new();
        gated.insert("device".into(), json!("Test Stick"));
        gated.insert("kind".into(), json!("button"));
        gated.insert("id".into(), json!(250));
        gated.insert("value".into(), json!(true));
        engine.send_input(&gated).unwrap();
        engine.key_heard(&KeyEvent {
            scan_code: 30,
            is_extended: false,
            is_pressed: true,
            is_injected: false,
            is_own: false,
        });
        assert_eq!(
            *lock(&recorded),
            ["joystick 250".to_owned(), "keyboard (30, False)".to_owned()]
        );
        let heard = lock(&listened).clone();
        assert_eq!(
            heard.len(),
            1,
            "the listener hears the first input: {heard:?}"
        );
        assert_eq!(heard[0][0].event_type, "button");
        assert_eq!(heard[0][0].identifier, vec![250]);
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// A Logical Device loop raises the "Logical Device Loop" notice once per Run, however
    /// often the loop repeats, and again after a Stop and a new Run.
    #[test]
    fn a_logical_device_loop_raises_its_notice_once_per_run() {
        const LOGICAL_ROOT: &str = "df3f0bc6-58f0-5d76-bd01-c995c2e7dc6d";
        let profile =
            include_str!("../../../../test/behaviour/profiles/amore_map_to_logical_device.xml");
        // The Logical Device's button 1 sends to its own button 1 again.
        let at = profile
            .find(&format!("<action id=\"{LOGICAL_ROOT}\""))
            .unwrap();
        let old = "<action-id>ead41f50-8f44-58d0-b090-489bd0bade19</action-id>";
        let from = at + profile[at..].find(old).unwrap();
        let new = "<action-id>929a1b35-bde1-5a55-8486-4e86d7ef75ab</action-id>";
        let looped = format!("{}{new}{}", &profile[..from], &profile[from + old.len()..]);
        let (engine, dir) = behaviour_engine("ldloop", &looped);
        let stick = stick_guid();
        for run in 1..=2 {
            engine
                .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
                .unwrap()
                .unwrap();
            for pressed in [1, 0, 1] {
                assert!(engine.deliver(stick, INPUT_BUTTON, 1, pressed));
            }
            assert!(
                eventually(&engine, || engine.told.shown().len() >= run),
                "run {run}: the notice was raised"
            );
            let shown = engine.told.shown();
            assert_eq!(shown.len(), run, "once per Run: {shown:?}");
            assert_eq!(shown[run - 1].0, "Logical Device Loop");
            engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
        }
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// RUST-KBHOOK-DRAIN, end to end: stick button 1 sends key 37 through the key sender,
    /// the fake hook queues it, the input thread drains it, and the key 37 binding sets
    /// vJoy button 2 (`test_own_keys_and_stop_rest.py`).
    #[test]
    fn keys_the_program_sends_come_back_as_keyboard_input() {
        let (engine, dir) = behaviour_engine("loopback", KEY_LOOPBACK);
        engine
            .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
            .unwrap()
            .unwrap();
        let stick = stick_guid();
        assert!(engine.deliver(stick, INPUT_BUTTON, 1, 1));
        let buttons = |engine: &Engine| engine.vjoy_out.read()["1"]["buttons"].clone();
        assert_eq!(buttons(&engine), json!([2]), "the key came back as input");
        assert!(engine.deliver(stick, INPUT_BUTTON, 1, 0));
        assert_eq!(buttons(&engine), json!([]));
        assert_eq!(
            engine.sent.keys().as_array().map(Vec::len),
            Some(2),
            "the press and the release were sent"
        );
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// LOG (06 S190): a Run's trace lines: "Profile started (mode X)", a restart says
    /// "restarted" and writes no "Profile stopped" for the Run it ends, a mode change says
    /// "Mode changed to X", and the Stop writes "Profile stopped". Old code wrote none.
    #[test]
    fn a_run_writes_its_start_restart_mode_and_stop_trace_lines() {
        let (engine, dir) = behaviour_engine("runlog", KEY_LOOPBACK);
        let tracer =
            gremlin_core::trace::Tracer::new(Arc::new(engine.test_fakes().clock.clone()), None);
        engine.use_tracer(&tracer);
        tracer.set_enabled(true);
        let events = |tracer: &gremlin_core::trace::Tracer| -> Vec<String> {
            tracer
                .lines()
                .into_iter()
                .filter(|l| l.point == gremlin_core::trace::EVENT)
                .map(|l| l.detail)
                // Turning tracing on writes its own header lines; keep the Run's.
                .filter(|d| d.starts_with("Profile "))
                .collect()
        };
        engine
            .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
            .unwrap()
            .unwrap();
        let mode = engine.run_mode();
        assert_eq!(
            events(&tracer),
            vec![format!("Profile started (mode {mode})")]
        );
        // The window's Run pressed again: the Run going ends first, then starts again.
        engine.run_snapshot(KEY_LOOPBACK.to_owned(), None, mode.clone());
        assert!(engine.wait_input(RUN_WAIT));
        assert_eq!(
            events(&tracer),
            vec![
                format!("Profile started (mode {mode})"),
                format!("Profile restarted (mode {mode})")
            ]
        );
        engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
        assert_eq!(
            events(&tracer).last().map(String::as_str),
            Some("Profile stopped")
        );
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// An unfinished action (a Map to Keyboard with no keys chosen) is left out of the Run
    /// as Python does (05 Q3, `base_classes.is_unfinished`); the finished action beside it
    /// still runs.
    #[test]
    fn an_unfinished_action_is_left_out_of_the_run() {
        // A checkout may give the profile file Windows line endings; the search below
        // spans a line break.
        let loopback = KEY_LOOPBACK.replace("\r\n", "\n");
        let start = loopback
            .find(
                "<input>
                <property type=\"int\">",
            )
            .unwrap();
        let end = start + loopback[start..].find("</input>").unwrap() + "</input>".len();
        let mut profile = format!("{}{}", &loopback[..start], &loopback[end..]);
        let kb = "<action-id>5bc484b8-5afd-499d-98fb-d655bf1453d7</action-id>";
        profile = profile.replacen(
            kb,
            &format!("{kb}<action-id>f9becf57-1f9a-4076-bee9-56dcf159c045</action-id>"),
            1,
        );
        let (engine, dir) = behaviour_engine("unfinished", &profile);
        engine
            .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
            .unwrap()
            .unwrap();
        assert!(engine.deliver(stick_guid(), INPUT_BUTTON, 1, 1));
        assert_eq!(
            engine.vjoy_out.read()["1"]["buttons"],
            json!([2]),
            "the finished action ran"
        );
        assert_eq!(
            engine.sent.keys().as_array().map(Vec::len),
            Some(0),
            "the unfinished Map to Keyboard sent nothing"
        );
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// RUST-KBHOOK-DRAIN: the program's own keys (marked in the hook) are not input while a
    /// Run is on, and are handed on, marked synthetic, when none is.
    #[test]
    fn own_keys_in_the_hook_queue_are_skipped_in_a_run() {
        let (engine, dir) = behaviour_engine("own", KEY_LOOPBACK);
        let own = KeyEvent {
            scan_code: 37,
            is_extended: false,
            is_pressed: true,
            is_injected: true,
            is_own: true,
        };
        engine
            .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
            .unwrap()
            .unwrap();
        assert!(engine.hook_queue.push(own));
        engine.on_input(Engine::drain_hooks, INPUT_WAIT).unwrap();
        assert!(!engine.table.key_pressed(37, false), "skipped in a Run");
        assert!(lock(&engine.key_times).is_empty());
        assert!(engine.vjoy_out.read()["1"]["buttons"] == json!([]));
        engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
        // No Run: the key is heard (and would be marked synthetic).
        assert!(engine.hook_queue.push(own));
        engine.on_input(Engine::drain_hooks, INPUT_WAIT).unwrap();
        assert!(engine.table.key_pressed(37, false));
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// The engine over a `FakeHooks` port (never a real hook), and the fake to drive it.
    fn hooked_engine(
        tag: &str,
        no_hooks: bool,
    ) -> (Arc<Engine>, crate::hook_host::FakeHooks, PathBuf) {
        let dir =
            std::env::temp_dir().join(format!("gremlin-app-hooked-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let fake = crate::hook_host::FakeHooks::default();
        let engine = Engine::with_hook_port(&dir, Box::new(fake.clone()), no_hooks).unwrap();
        (engine, fake, dir)
    }

    /// Polls (real time, at most 5 s) until `check` holds.
    fn wait_for(check: impl Fn() -> bool) -> bool {
        let tick = Signal::new();
        for _ in 0..1000 {
            if check() {
                return true;
            }
            tick.wait_timeout(Duration::from_millis(5));
        }
        check()
    }

    fn hook_key(scan_code: u32, is_pressed: bool) -> KeyEvent {
        KeyEvent {
            scan_code,
            is_extended: false,
            is_pressed,
            is_injected: false,
            is_own: false,
        }
    }

    /// HOOK-E: a key the keyboard hook queues wakes the input thread, which drains it into
    /// `key_heard` and so onto the program bus (the callback sets the wake, no pump thread).
    #[test]
    fn a_hook_key_wakes_the_input_thread_and_reaches_the_bus() {
        use crate::program_bus::Kind;
        let (engine, fake, dir) = hooked_engine("key", false);
        engine.start_listener();
        let heard: Arc<Mutex<Vec<String>>> = Arc::default();
        let sink = Arc::clone(&heard);
        let _guard = engine.program_bus().connect_kind(
            Kind::Keyboard,
            Arc::new(move |event| lock(&sink).push(format!("{}", event.identifier))),
        );
        assert!(fake.press_key(hook_key(30, true)));
        assert!(wait_for(|| lock(&heard).len() == 1));
        assert!(engine.table.key_pressed(30, false));
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// HOOK-E: a mouse event the mouse hook queues reaches the bus's mouse stream (device
    /// `UUID_KEYBOARD`, the button as the id); one with no known button is dropped.
    #[test]
    fn a_hook_mouse_event_reaches_the_bus() {
        use crate::program_bus::Kind;
        use gremlin_core::output::MouseButton;
        use gremlin_os_win::event_hook::MouseEvent;
        let (engine, fake, dir) = hooked_engine("mouse", false);
        let heard: Arc<Mutex<Vec<Event>>> = Arc::default();
        let sink = Arc::clone(&heard);
        let _guard = engine.program_bus().connect_kind(
            Kind::Mouse,
            Arc::new(move |event| lock(&sink).push(event.clone())),
        );
        engine.hook_host().mouse_acquire();
        assert!(fake.click(MouseEvent {
            button: None,
            is_pressed: true
        }));
        assert!(fake.click(MouseEvent {
            button: Some(MouseButton::Right),
            is_pressed: true
        }));
        assert!(wait_for(|| !lock(&heard).is_empty()));
        let got = lock(&heard).clone();
        assert_eq!(got.len(), 1, "the unknown button was dropped: {got:?}");
        assert_eq!(got[0].event_type, InputType::Mouse);
        assert_eq!(got[0].device_guid, UUID_KEYBOARD);
        assert_eq!(got[0].identifier, InputId::Index(2));
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// HOOK-E: `no_hooks` starts nothing: no keyboard hook at the listener step, no mouse hook
    /// for a Listen.
    #[test]
    fn no_hooks_starts_nothing() {
        let (engine, fake, dir) = hooked_engine("off", true);
        engine.start_listener();
        engine.hook_host().mouse_acquire();
        assert!(fake.calls().is_empty(), "{:?}", fake.calls());
        assert!(!fake.press_key(hook_key(30, true)));
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// HOOK-E: the keyboard hook starts once at the listener step and stops at S3 (and the
    /// engine's shutdown after it stops nothing twice).
    #[test]
    fn the_keyboard_hook_starts_once_and_stops_at_the_listener_step() {
        let (engine, fake, dir) = hooked_engine("once", false);
        assert!(fake.calls().is_empty(), "nothing starts at build");
        engine.start_listener();
        engine.start_listener();
        assert_eq!(fake.calls(), ["start_keys"]);
        engine.close_listener();
        engine.shutdown();
        assert_eq!(fake.calls(), ["start_keys", "stop_keys"]);
        let _ = fs::remove_dir_all(&dir);
    }

    /// HOOK-E: a slow input thread does not block the hook side: the callback's push and wake
    /// return at once, only one drain job is queued however many keys come, and the hook's own
    /// queue is bounded (the overflow is dropped, as Python's `put_nowait` did).
    #[test]
    fn a_slow_input_thread_does_not_block_the_hook_side() {
        use crate::program_bus::Kind;
        let (engine, fake, dir) = hooked_engine("slow", false);
        engine.start_listener();
        let count = Arc::new(AtomicUsize::new(0));
        let sink = Arc::clone(&count);
        let _guard = engine.program_bus().connect_kind(
            Kind::Keyboard,
            Arc::new(move |_| {
                sink.fetch_add(1, Ordering::SeqCst);
            }),
        );
        let gate = Arc::new(Signal::new());
        let hold = Arc::clone(&gate);
        engine
            .input
            .call(move || {
                hold.wait_timeout(Duration::from_secs(10));
            })
            .unwrap();
        let capacity = gremlin_os_win::event_hook::QUEUE_CAPACITY;
        let accepted = (0..capacity + 500)
            .filter(|i| fake.press_key(hook_key(30, i % 2 == 0)))
            .count();
        // Every push and wake returned with the input thread held: the hook side never waited.
        assert_eq!(accepted, capacity, "the queue is bounded");
        gate.set();
        assert!(
            wait_for(|| count.load(Ordering::SeqCst) == capacity),
            "heard {}",
            count.load(Ordering::SeqCst)
        );
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// Windows repeating a held key is not new input; a press after the gap is.
    #[test]
    fn a_press_after_the_repeat_gap_is_a_new_press() {
        let (engine, dir) = engine("gap");
        let mut keys = engine.keys.clone();
        gremlin_core::output::KeySender::send_key(&mut keys, key(31), true);
        engine.settle_keys();
        let first = lock(&engine.key_times).get(&(31, false)).copied();
        gremlin_core::output::KeySender::send_key(&mut keys, key(31), true);
        engine.settle_keys();
        assert_eq!(
            lock(&engine.key_times).get(&(31, false)).copied(),
            first,
            "a repeat inside the gap is dropped before it is noted"
        );
        engine
            .test_fakes()
            .clock
            .step(REPEAT_GAP + Duration::from_millis(1));
        gremlin_core::output::KeySender::send_key(&mut keys, key(31), true);
        engine.settle_keys();
        assert_ne!(lock(&engine.key_times).get(&(31, false)).copied(), first);
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// RUST-SENDINPUT-WAIT: Stop waits for the key sender after releasing the held keys, so
    /// the releases are sent when `run.stop` answers.
    #[test]
    fn stop_waits_for_the_key_sender_after_releasing_held_keys() {
        let (engine, dir) = behaviour_engine("stopwait", KEY_LOOPBACK);
        engine
            .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
            .unwrap()
            .unwrap();
        assert!(engine.deliver(stick_guid(), INPUT_BUTTON, 1, 1));
        let held = engine.sent.keys().as_array().map(Vec::len);
        assert_eq!(held, Some(1), "key 37 is down");
        engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
        assert_eq!(
            engine.keys.0.pending(),
            0,
            "nothing left in the sender queue"
        );
        let keys = engine.sent.keys();
        assert_eq!(
            keys.as_array().map(Vec::len),
            Some(2),
            "Stop released the key"
        );
        assert_eq!(keys[1]["pressed"], json!(false));
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// RUST-HOST-TRAITS, end to end: Play Sound, Run Command and Text to Speech on three stick
    /// buttons reach the recording host services; speech is recorded on the main thread; with
    /// the Run stopped sound and speech are dropped (06 Q8).
    #[test]
    fn host_services_are_recorded_during_a_run_and_speech_goes_to_the_main_thread() {
        use gremlin_core::output::{
            HostCall, PlaybackMode, SoundRequest, SpeechQueueMode, SpeechRequest,
        };
        let stick = "7e570001-0001-7e57-7e57-000000000001";
        let prop = |kind: &str, name: &str, value: &str| {
            format!(
                "<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>"
            )
        };
        let input = |id: u32, root: &str| {
            format!(
                "<input><device-id>{stick}</device-id><input-type>button</input-type>                 <mode>Default</mode><input-id>{id}</input-id><action-configuration>                 <root-action>{root}</root-action><behavior>button</behavior>                 </action-configuration></input>"
            )
        };
        let root = |id: &str, child: &str| {
            format!(
                "<action id=\"{id}\" type=\"root\"><actions><action-id>{child}</action-id>                 </actions>{}</action>",
                prop("string", "activation-mode", "disallowed")
            )
        };
        let dir = std::env::temp_dir().join(format!("gremlin-app-sound-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let sound = dir.join("beep.wav");
        fs::write(&sound, b"x").unwrap();
        let sound_path = sound.to_str().unwrap().replace('\\', "/");
        let xml = format!(
            "<profile version=\"16\"><inputs>{}{}{}</inputs><library>             <action id=\"s\" type=\"play-sound\">{}{}{}</action>{}             <action id=\"c\" type=\"run-command\">{}{}{}</action>{}             <action id=\"t\" type=\"text-to-speech\">{}{}{}{}{}{}</action>{}             </library><modes><mode>Default</mode></modes></profile>",
            input(1, "rs"),
            input(2, "rc"),
            input(3, "rt"),
            prop("string", "filename", &sound_path),
            prop("int", "volume", "35"),
            prop("string", "activation-mode", "press"),
            root("rs", "s"),
            prop("string", "executable", "tool.exe"),
            prop("string", "arguments", "a b"),
            prop("string", "activation-mode", "press"),
            root("rc", "c"),
            prop("string", "text", "hello"),
            prop("string", "queue-mode", "queue-back"),
            prop("float", "playback-rate", "0.25"),
            prop("float", "playback-volume", "0.5"),
            prop("float", "playback-pitch", "-0.5"),
            prop("string", "activation-mode", "press"),
            root("rt", "t"),
        );
        let (engine, dir) = behaviour_engine("host", &xml);
        let stick_id = stick_guid();
        engine
            .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
            .unwrap()
            .unwrap();
        for button in 1..=3 {
            assert!(engine.deliver(stick_id, INPUT_BUTTON, button, 1));
            assert!(engine.deliver(stick_id, INPUT_BUTTON, button, 0));
        }
        let speech = |text: &str| {
            HostCall::Speech(
                SpeechRequest {
                    text: text.into(),
                    rate: 0.25,
                    volume: 0.5,
                    pitch: -0.5,
                },
                SpeechQueueMode::QueueBack,
            )
        };
        let before_main = engine.recorder.calls();
        assert_eq!(
            before_main,
            vec![
                HostCall::Sound(
                    SoundRequest {
                        file: sound_path.clone(),
                        volume: 35
                    },
                    PlaybackMode::Sequential
                ),
                HostCall::Command("tool.exe".into(), vec!["a".into(), "b".into()]),
            ],
            "speech waits for the main thread"
        );
        assert_eq!(engine.main_thread().run_pending(), 1);
        assert_eq!(engine.recorder.calls()[2], speech("hello"));
        assert_eq!(
            lock(&engine.spoken_on).clone(),
            vec![std::thread::current().id()]
        );
        // Stopped: sound and speech are dropped; a command is still started.
        engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
        let mut host = engine.host.clone();
        gremlin_core::output::SoundPlayer::play(
            &mut host,
            SoundRequest {
                file: sound_path,
                volume: 1,
            },
        )
        .unwrap();
        gremlin_core::output::SpeechService::speak(
            &mut host,
            SpeechRequest {
                text: "late".into(),
                rate: 0.0,
                volume: 1.0,
                pitch: 0.0,
            },
            SpeechQueueMode::QueueBack,
        );
        assert_eq!(engine.main_thread().run_pending(), 0);
        assert_eq!(engine.recorder.calls().len(), 3);
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// `hardware.device_connected` asks the driver's device list: an unplugged stick reads
    /// as gone.
    #[test]
    fn device_connected_follows_the_device_list() {
        let (engine, dir) = engine("connected");
        let stick = stick_guid();
        let inputs = engine.app_inputs();
        assert!(inputs.device_connected(&guid_text(&stick).to_uppercase()));
        assert!(
            !inputs.device_connected(UUID_KEYBOARD),
            "not a driver device"
        );
        let summary = engine
            .source
            .devices()
            .into_iter()
            .find(|d| d.device_guid == stick)
            .unwrap();
        engine.device_changed(summary, gremlin_drivers::events::DEVICE_DISCONNECTED);
        assert!(!inputs.device_connected(&guid_text(&stick)));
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
        assert_eq!(
            engine.test_fakes().clock.sleeping(),
            0,
            "idle waits are real time"
        );
        // Other threads' waits still follow the test clock.
        let event = Signal::new();
        let clock = engine.test_fakes().clock.clone();
        let waiter =
            std::thread::spawn(move || clock.wait_timeout(&event, Duration::from_secs(60)));
        let pause = Signal::new();
        for _ in 0..400 {
            if engine.test_fakes().clock.sleeping() > 0 {
                break;
            }
            pause.wait_timeout(Duration::from_millis(5));
        }
        assert_eq!(engine.test_fakes().clock.sleeping(), 1);
        engine.test_fakes().clock.step(Duration::from_secs(61));
        assert!(!waiter.join().unwrap());
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// test/behaviour/test_health.py: the Health count in `state` is the open profile's
    /// bindings whose output isn't found, worked out from the vJoy 1 output module's claim
    /// cut to the fake driver (the behaviour suite's user folder).
    #[test]
    fn health_counts_the_bindings_whose_output_is_not_found() {
        const PROFILE: &str =
            include_str!("../../../../test/behaviour/profiles/avjoy_map_to_vjoy.xml");
        const MODULE: &str = include_str!(
            "../../../../test/behaviour/user/Gremlin Platforms/modules/vJoy 1/module.json"
        );
        const DEVICE: &str = include_str!(
            "../../../../test/behaviour/user/Gremlin Platforms/modules/vJoy 1/device.json"
        );
        let (engine, dir) = engine("health");
        let module = dir.join("modules").join("vJoy 1");
        fs::create_dir_all(&module).unwrap();
        fs::write(module.join("module.json"), MODULE).unwrap();
        fs::write(module.join("device.json"), DEVICE).unwrap();
        let health = |engine: &Engine| engine.state()["health"].clone();
        assert_eq!(health(&engine), json!(0), "no profile open");
        let open = |name: &str, text: &str| {
            let path = dir.join(name);
            fs::write(&path, text).unwrap();
            engine.open_here(path.to_str().unwrap()).unwrap();
        };
        open("good.xml", PROFILE);
        assert_eq!(health(&engine), json!(0), "every output is there");
        // Button 1 -> vJoy 9 button 5: no such vJoy.
        let at = PROFILE.find("000000a71019\" type=\"map-to-vjoy\"").unwrap();
        let value = at + PROFILE[at..].find("<value>1</value>").unwrap();
        let mut other_vjoy = PROFILE.to_owned();
        other_vjoy.replace_range(value..value + "<value>1</value>".len(), "<value>9</value>");
        open("vjoy9.xml", &other_vjoy);
        assert_eq!(health(&engine), json!(1), "vJoy 9 is not there");
        // Button 1 -> vJoy 1 button 99: the fake driver has 64.
        let at = PROFILE.find("000000a71019\" type=\"map-to-vjoy\"").unwrap();
        let value = at + PROFILE[at..].find("<value>5</value>").unwrap();
        let mut high_button = PROFILE.to_owned();
        high_button.replace_range(value..value + "<value>5</value>".len(), "<value>99</value>");
        open("button99.xml", &high_button);
        assert_eq!(health(&engine), json!(1), "button 99 is not there");
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// The Input Monitor (Live Log Reader): while it is on, each input the Run handles is
    /// recorded with the actions its binding ran, Map to vJoy with where it sends
    /// (`EventHandler.process_event` -> `input_monitor.record`).
    #[test]
    fn the_input_monitor_records_each_input_with_its_bindings_actions() {
        const PROFILE: &str =
            include_str!("../../../../test/behaviour/profiles/avjoy_map_to_vjoy.xml");
        const MODULE: &str = include_str!(
            "../../../../test/behaviour/user/Gremlin Platforms/modules/vJoy 1/module.json"
        );
        const DEVICE: &str = include_str!(
            "../../../../test/behaviour/user/Gremlin Platforms/modules/vJoy 1/device.json"
        );
        const STICK_MODULE: &str = include_str!(
            "../../../../test/behaviour/user/Gremlin Platforms/modules/Test Stick/module.json"
        );
        const STICK_DEVICE: &str = include_str!(
            "../../../../test/behaviour/user/Gremlin Platforms/modules/Test Stick/device.json"
        );
        let (engine, dir) = engine("monitor");
        for (folder, module_json, device_json) in [
            ("vJoy 1", MODULE, DEVICE),
            ("Test Stick", STICK_MODULE, STICK_DEVICE),
        ] {
            let module = dir.join("modules").join(folder);
            fs::create_dir_all(&module).unwrap();
            fs::write(module.join("module.json"), module_json).unwrap();
            fs::write(module.join("device.json"), device_json).unwrap();
        }
        let path = dir.join("p.xml");
        fs::write(&path, PROFILE).unwrap();
        engine.open_here(path.to_str().unwrap()).unwrap();
        engine.ctl_run_start().unwrap();
        let send = |pressed: bool| {
            let args: Map<String, Value> = serde_json::from_value(json!({
                "device": "Test Stick", "kind": "button", "id": 1, "value": pressed
            }))
            .unwrap();
            engine.send_input(&args).unwrap();
        };
        // Off: nothing is recorded.
        send(true);
        send(false);
        assert!(engine.input_monitor().entries().is_empty());
        engine.input_monitor().set_enabled(true);
        send(true);
        let entries = engine.input_monitor().entries();
        assert_eq!(entries.len(), 1, "{entries:?}");
        assert!(
            entries[0].1.contains("Map to vJoy (vJoy 1 B5"),
            "{:?}",
            entries[0].1
        );
        engine.ctl_run_stop().unwrap();
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// Polls (real time, bounded) until `check` holds.
    pub(super) fn eventually(engine: &Engine, check: impl Fn() -> bool) -> bool {
        for _ in 0..200 {
            if check() {
                return true;
            }
            engine.pump_done_signal.clear();
            engine.wake_pump();
            engine
                .pump_done_signal
                .wait_timeout(Duration::from_millis(25));
        }
        check()
    }

    const VJOY_MODULE: &str = r#"{"device": "vJoy 1", "direction": "dest",
        "claim": {"buttons": [1, 2], "axes": [1, 3]}}"#;

    /// The program's test mode, built as `main` builds it (through the runtime).
    fn runtime_engine(tag: &str) -> (crate::runtime::Runtime, Arc<Engine>, PathBuf) {
        let (runtime, engine, dir, _) = runtime_engine_with_hub(tag);
        (runtime, engine, dir)
    }

    /// [`runtime_engine`] and the notice hub the program was built over.
    fn runtime_engine_with_hub(
        tag: &str,
    ) -> (
        crate::runtime::Runtime,
        Arc<Engine>,
        PathBuf,
        Arc<dyn gremlin_core::notices::NoticeHub>,
    ) {
        runtime_engine_versioned(tag, "test")
    }

    /// [`runtime_engine_with_hub`] with the program version given in `Options::version`.
    fn runtime_engine_versioned(
        tag: &str,
        version: &str,
    ) -> (
        crate::runtime::Runtime,
        Arc<Engine>,
        PathBuf,
        Arc<dyn gremlin_core::notices::NoticeHub>,
    ) {
        let dir =
            std::env::temp_dir().join(format!("gremlin-app-runtime-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let main = Arc::new(MainJobs::default());
        let hub: Arc<dyn gremlin_core::notices::NoticeHub> = Arc::new(
            gremlin_core::notices::hub::Hub::new(Arc::clone(&main) as Arc<dyn MainThread>),
        );
        let runtime = crate::runtime::Runtime::build_test_mode(
            crate::runtime::TestInputs {
                clock: Arc::new(SystemClock),
                config: Arc::new(Config::open(
                    dir.join(CONFIG_FILE),
                    Arc::new(SystemClock) as Arc<dyn Clock>,
                )),
                notices: Arc::clone(&hub),
                main,
            },
            &crate::runtime::Options {
                user_folder: dir.clone(),
                folders: None,
                version: version.to_owned(),
            },
        )
        .unwrap();
        let engine = Arc::clone(runtime.engine().unwrap());
        (runtime, engine, dir, hub)
    }

    /// `_CantSendNotice.listen` and `display_error`: in the program the module layer's
    /// notices go through the hub. A setting, the profile, OSC's settings or devices and the
    /// Logical Device asking send `cantSendChanged` (once per burst); a vJoy another program
    /// holds is the error box; the Logical Device Loop notice is a notification. On the old
    /// code nothing was sent to the hub: the sinks only logged.
    #[test]
    fn the_module_layers_notices_and_the_programs_triggers_go_through_the_hub() {
        use gremlin_core::notices::{Delivery, Notice as HubNotice, Origin, Topic};
        let (runtime, engine, dir, hub) = runtime_engine_with_hub("hub-notices");
        let seen: Arc<Mutex<Vec<String>>> = Arc::default();
        for topic in [
            Topic::CantSendChanged,
            Topic::ShowError,
            Topic::ShowNotification,
        ] {
            let seen = Arc::clone(&seen);
            hub.subscribe(
                topic,
                Delivery::Direct,
                Arc::new(move |n: &HubNotice| lock(&seen).push(format!("{n:?}"))),
            );
        }
        let sent = |what: &str| lock(&seen).iter().filter(|n| n.contains(what)).count();
        for topic in [
            Topic::ConfigChanged,
            Topic::ProfileChanged,
            Topic::OscServerSettingsChanged,
            Topic::OscDeviceReloaded,
            Topic::LogicalDeviceModified,
            Topic::LogicalDeviceReloaded,
        ] {
            let before = sent("CantSendChanged");
            hub.send(HubNotice::Plain(topic), Origin::Rust);
            assert!(
                eventually(&engine, || sent("CantSendChanged") > before),
                "{topic:?} sends the can't-send notice"
            );
        }
        // A topic that decides nothing sends none.
        let before = sent("CantSendChanged");
        hub.send(HubNotice::Plain(Topic::DeviceNamesChanged), Origin::Rust);
        engine.wake_pump();
        engine
            .pump_done_signal
            .wait_timeout(Duration::from_millis(200));
        assert_eq!(sent("CantSendChanged"), before);
        // The module layer's error box and the wiring's notification.
        (engine.told.sink())(&gremlin_core::modules::Notice::Error {
            title: "vJoy 1 is in use by another program.".into(),
            detail: "Its outputs won't move until that program lets it go.".into(),
        });
        assert_eq!(sent("vJoy 1 is in use by another program."), 1);
        (engine.told.wiring_sink())("Logical Device Loop", "A loop.");
        assert_eq!(sent("Logical Device Loop"), 1);
        runtime.shutdown(Duration::from_secs(2));
        let _ = fs::remove_dir_all(dir);
    }

    /// The Keyboard input module, claiming only `keys` (`keysChosen`), saved in `dir`.
    fn save_keyboard_module(dir: &Path, keys: &[u32]) {
        let module = dir.join("modules").join("Keyboard");
        fs::create_dir_all(&module).unwrap();
        fs::write(
            module.join("module.json"),
            json!({"device": "Keyboard", "direction": "source",
                   "boundGuidLocal": gremlin_core::modules::stored_guid_key(UUID_KEYBOARD),
                   "claim": {"keys": keys, "keysChosen": true}})
            .to_string(),
        )
        .unwrap();
        fs::write(
            module.join("device.json"),
            json!({"format": 1, "id": gremlin_core::modules::stored_guid_key(UUID_KEYBOARD),
                   "name": "Keyboard"})
            .to_string(),
        )
        .unwrap();
    }

    /// N7, behaviour walk A 02 S43/S48 (Python: `InputModuleRuntime` reloads on
    /// `configChanged`; the Run listens to it, `_listen_to_config`): a Keyboard module saved
    /// during a Run counts once the save's config change is sent, without a restart; the
    /// change reaches the engine through the program's notice hub.
    #[test]
    fn a_config_change_during_a_run_reads_the_input_modules_again() {
        let (runtime, engine, dir, hub) = runtime_engine_with_hub("config-run");
        let path = dir.join("profile.xml");
        fs::write(&path, KEY_LOOPBACK).unwrap();
        engine.open_here(path.to_str().unwrap()).unwrap();
        engine
            .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
            .unwrap()
            .unwrap();
        let key = InputId::Key {
            scan_code: 37,
            extended: false,
        };
        let claimed = |e: &Engine| e.modules.allows(UUID_KEYBOARD, InputType::Keyboard, &key);
        assert!(claimed(&engine), "no Keyboard module: every key passes");
        save_keyboard_module(&dir, &[30]);
        hub.send(
            gremlin_core::notices::Notice::Plain(gremlin_core::notices::Topic::ConfigChanged),
            gremlin_core::notices::Origin::Rust,
        );
        assert!(engine.wait_input(RUN_WAIT));
        assert!(
            !claimed(&engine),
            "the saved module counts in the Run going on"
        );
        assert!(engine.run_active(), "the Run goes on");
        engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
        runtime.shutdown(Duration::from_secs(2));
        let _ = fs::remove_dir_all(&dir);
    }

    /// N5 (02 S41a; Python `Button.update`, `Keyboard.update`, `reset_switched` at Run
    /// start): a stick button and a key heard during a Run switch on at a press and off at
    /// the next; outside a Run nothing switches; each Run starts with every one off.
    #[test]
    fn presses_during_a_run_switch_buttons_and_keys_and_each_run_starts_them_off() {
        let (engine, dir) = behaviour_engine("switched", KEY_LOOPBACK);
        let stick = stick_guid();
        let name = guid_text(&stick);
        let button_on = |e: &Engine| e.table.button_switched_on(&name, &ControlId::Index(1));
        let key_on = |e: &Engine| e.table.key_switched_on(30, false);
        let press_key = |e: &Arc<Engine>, down: bool| {
            assert!(e.hook_queue.push(hook_key(30, down)));
            e.on_input(Engine::drain_hooks, INPUT_WAIT).unwrap();
        };
        // No Run: a press switches nothing.
        assert!(engine.deliver(stick, INPUT_BUTTON, 1, 1));
        assert!(engine.deliver(stick, INPUT_BUTTON, 1, 0));
        press_key(&engine, true);
        press_key(&engine, false);
        assert!(!button_on(&engine) && !key_on(&engine));
        engine
            .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
            .unwrap()
            .unwrap();
        assert!(engine.deliver(stick, INPUT_BUTTON, 1, 1));
        press_key(&engine, true);
        assert!(
            button_on(&engine),
            "a press during the Run switches the button on"
        );
        assert!(key_on(&engine), "and the key");
        assert!(engine.deliver(stick, INPUT_BUTTON, 1, 0));
        press_key(&engine, false);
        assert!(
            button_on(&engine) && key_on(&engine),
            "a release switches nothing"
        );
        assert!(engine.deliver(stick, INPUT_BUTTON, 1, 1));
        assert!(!button_on(&engine), "the next press switches it off");
        assert!(engine.deliver(stick, INPUT_BUTTON, 1, 0));
        engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
        // The key stays on through Stop; the next Run starts with it off.
        assert!(key_on(&engine));
        engine
            .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
            .unwrap()
            .unwrap();
        assert!(!key_on(&engine) && !button_on(&engine));
        engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// N6 (06 S54; Python `output.keep_alive_enabled` read when a device is opened): with
    /// Keep vJoy devices awake on, the Run start's claimed vJoy device arms its keep-alive;
    /// off (the default), none is armed.
    #[test]
    fn the_run_start_follows_the_keep_alive_option() {
        for on in [false, true] {
            let (engine, dir) = behaviour_engine(&format!("keep-alive-{on}"), KEY_LOOPBACK);
            let here = dir.display().to_string();
            gremlin_core::settings_registry::register_with(engine.sources.config(), &here, &here)
                .unwrap();
            engine
                .sources
                .config()
                .set(
                    "global",
                    "vjoy",
                    "keep-alive",
                    gremlin_core::config::Value::Bool(on),
                )
                .unwrap();
            engine
                .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
                .unwrap()
                .unwrap();
            let armed = engine.output.keep_alive_armed();
            assert_eq!(armed, if on { vec![1] } else { vec![] }, "keep-alive {on}");
            engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
            engine.shutdown();
            let _ = fs::remove_dir_all(&dir);
        }
    }

    /// 13 S10: `state` and `hello` report the version the caller gave (the program's, from
    /// `version.json`), not the crate's `CARGO_PKG_VERSION` (0.0.0).
    #[test]
    fn state_and_hello_report_the_version_given_at_construction() {
        let (runtime, engine, dir, _) = runtime_engine_versioned("version", "1.2.3");
        assert_ne!(env!("CARGO_PKG_VERSION"), "1.2.3");
        // The program's own API (built by the runtime from `Options::version`).
        let api = runtime.control_api().expect("the runtime's control API");
        let state = api.dispatch("state", None);
        assert_eq!(state["result"]["version"], "1.2.3", "{state}");
        let hello = api.dispatch("hello", None);
        assert_eq!(hello["result"]["program_version"], "1.2.3", "{hello}");
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// `GREMLIN_TEST_VJOYS` (13 S114, D-13-TEST-VJOYS): four vJoys with their own counts; unset
    /// gives vJoy 1 only. Old code had one fixed vJoy and no such list.
    #[test]
    fn test_vjoys_list_gives_four_devices_and_default_is_one() {
        let default = vjoy_specs_from(None).unwrap();
        assert_eq!(default.iter().map(|s| s.id).collect::<Vec<_>>(), vec![1]);
        assert_eq!(vjoy_specs_from(Some("  ")).unwrap(), default);
        let four = vjoy_specs_from(Some("1:8:128:1,2:8:52:1,3:8:52:1,4:8:52:1")).unwrap();
        assert_eq!(four.len(), 4);
        let drivers = Drivers::fakes_with(&four);
        let fakes = drivers.fakes.as_ref().unwrap();
        assert_eq!(fakes.vjoy.ids(), vec![1, 2, 3, 4]);
        assert_eq!(fakes.vjoy.button_count(1), 128);
        assert_eq!(fakes.vjoy.button_count(3), 52);
        let list = fakes.source.devices();
        assert_eq!(list.len(), 5, "the Test Stick and four vJoys");
        assert_eq!(list[1].button_count, 128);
        assert_eq!(list[4].button_count, 52);
        let err = vjoy_specs_from(Some("1:9:8:1")).unwrap_err();
        assert!(err.starts_with(VJOYS_ENV), "{err}");
    }

    /// `test.osc_loopback` (13 S55, D-OSC-TEST-LOOPBACK): off by default; on opens the real OSC
    /// listener on 127.0.0.1, a packet reaches the Monitor's receive path; off closes it.
    #[test]
    fn osc_loopback_call_opens_and_closes_the_real_port() {
        let (runtime, engine, dir) = runtime_engine("osc-loopback");
        let api = control_api(&engine, "test");
        assert!(!engine.osc_manager.is_open(), "off by default");
        let on = api.dispatch("test.osc_loopback", Some(&json!({"on": true})));
        let port = on["result"]["port"].as_u64().expect("a port") as u16;
        assert_ne!(port, 0, "{on}");
        assert_eq!(
            engine.osc_manager.bound_addr().map(|a| a.to_string()),
            Some(format!("127.0.0.1:{port}"))
        );
        let socket = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        let bytes = gremlin_core::osc::encode_message(&gremlin_core::osc::Message {
            address: "/loop/test".to_owned(),
            args: vec![gremlin_core::osc::Value::Double(1.0)],
        })
        .unwrap();
        // The receive thread and the manager's own pump hand the packet on in real time (no
        // engine pump round moves them), so the test waits for the Monitor's note itself.
        let noted = Arc::new(Signal::new());
        let listener = {
            let noted = Arc::clone(&noted);
            engine
                .osc_manager
                .shared()
                .traffic()
                .add_listener(Arc::new(move |_| noted.set()))
        };
        socket.send_to(&bytes, ("127.0.0.1", port)).unwrap();
        assert!(
            noted.wait_timeout(Duration::from_secs(5)),
            "the packet reached the Monitor's receive path"
        );
        engine
            .osc_manager
            .shared()
            .traffic()
            .remove_listener(listener);
        let seen = engine.osc_manager.shared().traffic().recent();
        assert_eq!(
            seen.first().map(|e| e.address.clone()),
            Some("/loop/test".to_owned())
        );
        let off = api.dispatch("test.osc_loopback", Some(&json!({"on": false})));
        assert_eq!(off["result"], json!({}), "{off}");
        assert!(!engine.osc_manager.is_open(), "off closes the port");
        runtime.shutdown(Duration::from_secs(2));
        let _ = fs::remove_dir_all(dir);
    }

    /// `test.plug` / `test.unplug` (13 S47): a new stick is listed and takes input; unplugged,
    /// it is gone. `test.set_driver` sets the state the driver checks read.
    #[test]
    fn plug_unplug_and_driver_states_through_the_test_calls() {
        let (runtime, engine, dir) = runtime_engine("plug");
        let api = control_api(&engine, "test");
        let plugged = api.dispatch(
            "test.plug",
            Some(&json!({"name": "Twin Stick", "axes": 3, "buttons": 12, "hats": 1})),
        );
        let id = plugged["result"]["device"].as_str().unwrap().to_owned();
        assert_eq!(plugged["result"]["listed"], json!(true), "{plugged}");
        let summary = engine
            .sources
            .devices()
            .into_iter()
            .find(|d| guid_text(&d.device_guid) == id)
            .unwrap();
        assert_eq!(device_name(&summary), "Twin Stick");
        assert_eq!(
            (summary.axis_count, summary.button_count, summary.hat_count),
            (3, 12, 1)
        );
        assert_eq!(summary.axis_map[2].axis_index, 3);
        assert_eq!(summary.axis_map[3].axis_index, 0);
        let sent = api.dispatch(
            "test.send_input",
            Some(&json!({"device": "Twin Stick", "kind": "button", "id": 2, "value": true})),
        );
        assert_eq!(sent["ok"], json!(true), "{sent}");
        let gone = api.dispatch("test.unplug", Some(&json!({"device": id})));
        assert_eq!(gone["result"]["listed"], json!(false), "{gone}");
        let again = api.dispatch("test.unplug", Some(&json!({"device": "Twin Stick"})));
        assert_eq!(again["code"], json!("not_found"), "{again}");
        let bad = api.dispatch(
            "test.plug",
            Some(&json!({"name": "X", "axes": 9, "buttons": 0, "hats": 0})),
        );
        assert_eq!(bad["code"], json!("bad_args"), "{bad}");
        let set = api.dispatch(
            "test.set_driver",
            Some(&json!({"driver": "vigem", "state": "old"})),
        );
        assert_eq!(set["result"], json!({"driver": "vigem", "state": "old"}));
        assert_eq!(
            gremlin_core::test_drivers::get("vigembus"),
            Some(gremlin_core::test_drivers::State::Old)
        );
        let wrong = api.dispatch(
            "test.set_driver",
            Some(&json!({"driver": "dill", "state": "old"})),
        );
        assert_eq!(wrong["code"], json!("bad_args"));
        runtime.shutdown(Duration::from_secs(2));
        let _ = fs::remove_dir_all(dir);
    }

    /// `test.set_windows` / `test.set_scans` (13 S51): what Windows reports and what the window's
    /// scans find are what a test set, and a bad name or type is `bad_args`.
    #[test]
    fn set_windows_and_set_scans_through_the_test_calls() {
        let (runtime, engine, dir) = runtime_engine("set-windows");
        let api = control_api(&engine, "test");
        let windows = engine.screen_saver().windows();
        assert_eq!(windows.screen_saver_wait_s(), Ok(0));
        let set = api.dispatch(
            "test.set_windows",
            Some(&json!({
                "screen_saver_path": "C:\\Windows\\System32\\Mystify.scr",
                "screen_saver_wait_s": 120,
                "display_off_wait_s": 300,
                "locked": true,
            })),
        );
        assert_eq!(set["ok"], json!(true), "{set}");
        assert_eq!(set["result"]["screen_saver_wait_s"], json!(120));
        assert_eq!(windows.screen_saver_wait_s(), Ok(120));
        assert_eq!(windows.display_off_wait_s(), Ok(300));
        assert!(windows.locked());
        assert_eq!(
            windows.screen_saver_path(),
            Ok("C:\\Windows\\System32\\Mystify.scr".to_owned())
        );
        // Another call leaves the rest as it was.
        api.dispatch("test.set_windows", Some(&json!({"locked": false})));
        assert!(!windows.locked());
        assert_eq!(windows.screen_saver_wait_s(), Ok(120));
        let bad = api.dispatch("test.set_windows", Some(&json!({"locked": "yes"})));
        assert_eq!(bad["code"], json!("bad_args"), "{bad}");
        let unknown = api.dispatch("test.set_windows", Some(&json!({"nothing": 1})));
        assert_eq!(unknown["code"], json!("bad_args"), "{unknown}");
        let scans = api.dispatch(
            "test.set_scans",
            Some(&json!({
                "devices": [{"name": "PD200X", "rate": 18}],
                "requests": [{"name": "chrome.exe", "kind": "PROCESS", "display": true}],
                "set_ignored": "accepted",
            })),
        );
        assert_eq!(
            scans["result"],
            json!({"devices": 1, "requests": 1, "set_ignored": "accepted"}),
            "{scans}"
        );
        let fakes = engine.screen_saver().fakes().unwrap();
        assert_eq!(fakes.scans.devices()[0].0, "PD200X");
        assert!(fakes.scans.set_ignored_accepted());
        let wrong = api.dispatch("test.set_scans", Some(&json!({"set_ignored": "maybe"})));
        assert_eq!(wrong["code"], json!("bad_args"), "{wrong}");
        let rows = api.dispatch("test.set_scans", Some(&json!({"devices": [{"rate": 1}]})));
        assert_eq!(rows["code"], json!("bad_args"), "{rows}");
        runtime.shutdown(Duration::from_secs(2));
        let _ = fs::remove_dir_all(dir);
    }

    /// `test.plug_keyboard` and `test.set_scans` `helper` / `remembered` (13 S51): the plugged
    /// keyboards and mice are what the Wake PC list reads, the remembered rows are the Devices
    /// tab's saved list, and a bad value is `bad_args`. `display_request_program` is gone: the
    /// mode names no program for a display request (Python's `hold_program` is the full-screen
    /// program only).
    #[test]
    fn plug_keyboard_and_the_remembered_devices_through_the_test_calls() {
        let (runtime, engine, dir) = runtime_engine("plug-keyboard");
        let api = control_api(&engine, "test");
        let windows = engine.screen_saver().windows();
        assert!(windows.input_devices().is_empty());
        let first = api.dispatch(
            "test.plug_keyboard",
            Some(&json!({"name": "Logitech G815"})),
        );
        assert_eq!(first["ok"], json!(true), "{first}");
        api.dispatch(
            "test.plug_keyboard",
            Some(&json!({"name": "Steam Controller", "kinds": "mouse, keyboard"})),
        );
        let found = windows.input_devices();
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].name, "Logitech G815");
        assert_eq!(found[0].kinds, ["keyboard"]);
        assert_eq!(found[1].kinds, ["keyboard", "mouse"]);
        assert_ne!(found[0].physical_id, found[1].physical_id);
        for bad in [
            json!({"kinds": "keyboard"}),
            json!({"name": "X", "kinds": "joystick"}),
            json!({"name": "X", "kinds": ""}),
        ] {
            let answer = api.dispatch("test.plug_keyboard", Some(&bad));
            assert_eq!(answer["code"], json!("bad_args"), "{bad}: {answer}");
        }
        let set = api.dispatch(
            "test.set_scans",
            Some(&json!({
                "helper": "refused",
                "remembered": [{"id": "HID\\VID_1&PID_2\\1", "mode": "automatic"}],
            })),
        );
        assert_eq!(set["ok"], json!(true), "{set}");
        let saved = engine
            .sources
            .config()
            .value("global", "screen-saver-mode", "devices");
        let rows = gremlin_ui::screen_saver_window::saved_devices(&match saved.unwrap() {
            gremlin_core::config::Value::Json(v) => v,
            other => panic!("{other:?}"),
        });
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].choice, "automatic");
        assert_eq!(rows[0].instance_ids, ["HID\\VID_1&PID_2\\1"]);
        for bad in [
            json!({"helper": "running"}),
            json!({"remembered": [{"id": "A", "mode": "sometimes"}]}),
            json!({"remembered": [{"mode": "manual"}]}),
        ] {
            let answer = api.dispatch("test.set_scans", Some(&bad));
            assert_eq!(answer["code"], json!("bad_args"), "{bad}: {answer}");
        }
        let gone = api.dispatch(
            "test.set_windows",
            Some(&json!({"display_request_program": "chrome.exe"})),
        );
        assert_eq!(gone["code"], json!("bad_args"), "{gone}");
        runtime.shutdown(Duration::from_secs(2));
        let _ = fs::remove_dir_all(dir);
    }

    /// `EventListener.device_change_event` (Python): the input modules read again and the
    /// can't-send notice follow the hot-plug's update, once per burst of driver events and
    /// only after its 0.2 s timer; the driver's own list follows each event at once.
    #[test]
    fn a_burst_of_device_changes_reads_the_modules_once_after_the_hot_plug_timer() {
        let (runtime, engine, dir) = runtime_engine("device-change");
        assert_eq!(engine.sources.gate_sources().sticks.len(), 1);
        let before = engine.told.cant_send_changes();
        let stick = engine
            .source
            .devices()
            .into_iter()
            .position(|d| d.device_guid == gremlin_drivers::fakes::stick_guid())
            .unwrap();
        use gremlin_drivers::events::{DEVICE_CONNECTED, DEVICE_DISCONNECTED};
        for action in [DEVICE_DISCONNECTED, DEVICE_CONNECTED, DEVICE_DISCONNECTED] {
            assert!(engine.test_fakes().source.send_device_change(stick, action));
        }
        assert!(eventually(&engine, || engine
            .sources
            .gate_sources()
            .sticks
            .is_empty()));
        assert_eq!(
            engine.told.cant_send_changes(),
            before,
            "nothing re-read before the hot-plug timer"
        );
        // Real time: the hot-plug timer runs on it (bounded, 3 s).
        let pause = gremlin_core::sync::Event::new();
        let mut waited = Duration::ZERO;
        while engine.told.cant_send_changes() == before && waited < Duration::from_secs(3) {
            engine.wake_pump();
            pause.wait_timeout(Duration::from_millis(25));
            waited += Duration::from_millis(25);
        }
        assert!(
            engine.told.cant_send_changes() > before,
            "what can't be sent may have changed"
        );
        let after = engine.told.cant_send_changes();
        // Well past another timer: the burst made one update.
        gremlin_core::sync::Event::new().wait_timeout(Duration::from_millis(500));
        engine.told.turn();
        assert_eq!(engine.told.cant_send_changes(), after);
        assert_eq!(after, before + 1);
        runtime.shutdown(Duration::from_secs(2));
        let _ = fs::remove_dir_all(&dir);
    }

    /// `_forget_unplugged` with the store's and HidHide's owners: at a scan that unplugs
    /// devices, a HidHide link whose device has no module file and isn't plugged in is
    /// forgotten; one whose device has a module file is kept (D-02-GL243-FORGET).
    #[test]
    fn an_unplugged_device_without_a_module_file_loses_its_hidhide_link() {
        let (runtime, engine, dir) = runtime_engine("forget");
        let folder = dir
            .join(MODULES_FOLDER)
            .join(gremlin_core::modules::folder_name_for("Test Stick"));
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join(MODULE_FILE), "{}").unwrap();
        fs::write(folder.join("device.json"), TEST_STICK_DEVICE).unwrap();
        let driver = gremlin_drivers::hidhide::FakeHidHide::default();
        let log = crate::runtime::device_env::HidHideLog::plain();
        let setup =
            gremlin_drivers::hidhide_setup::Setup::new(engine.sources.config(), &driver, &log);
        setup.save_links(&[
            ("HID_GONE".to_owned(), "Gone Stick".to_owned()),
            ("HID_KEPT".to_owned(), "Test Stick".to_owned()),
        ]);
        let stick = engine
            .source
            .devices()
            .into_iter()
            .position(|d| d.device_guid == gremlin_drivers::fakes::stick_guid())
            .unwrap();
        assert!(engine
            .test_fakes()
            .source
            .send_device_change(stick, gremlin_drivers::events::DEVICE_DISCONNECTED));
        let pause = gremlin_core::sync::Event::new();
        let mut waited = Duration::ZERO;
        while setup.load_links().unwrap().len() == 2 && waited < Duration::from_secs(3) {
            engine.wake_pump();
            engine.main_thread().run_pending();
            pause.wait_timeout(Duration::from_millis(25));
            waited += Duration::from_millis(25);
        }
        assert_eq!(
            setup.load_links().unwrap(),
            vec![("HID_KEPT".to_owned(), "Test Stick".to_owned())]
        );
        runtime.shutdown(Duration::from_secs(2));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_profile_load_passes_a_vjoy_read_back_as_input() {
        let (engine, dir) = engine("profile-changed");
        let vjoy = guid_text(&vjoy_guid(1));
        let gate = |engine: &Engine| {
            engine
                .modules
                .allows(&vjoy, InputType::JoystickButton, &InputId::Index(1))
        };
        assert!(!gate(&engine), "an unclaimed vJoy is dropped");
        let before = engine.told.cant_send_changes();
        let profile = profile_xml::read(
            "<profile version=\"16\"><inputs/><settings><startup-mode>Default</startup-mode>             <vjoy-input-id>1</vjoy-input-id></settings><library/>             <modes><mode>Default</mode></modes><devices/></profile>",
        )
        .unwrap();
        engine.profile_changed(&profile);
        assert!(gate(&engine), "a vJoy read back as an input passes");
        assert!(eventually(&engine, || engine.told.cant_send_changes() > before));
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_config_change_reads_the_aliases_again() {
        let (engine, dir) = engine("config-changed");
        assert!(engine.sources.gate_sources().aliases.is_empty());
        let config = engine.sources.config();
        config
            .register(
                "devices",
                "display",
                "aliases",
                gremlin_core::config::PropertyType::List,
                gremlin_core::config::Value::Json(json!([["abc", "Mine"]])),
                "",
                serde_json::Map::new(),
                false,
            )
            .unwrap();
        let before = engine.told.cant_send_changes();
        engine.config_changed();
        assert_eq!(engine.sources.gate_sources().aliases.len(), 1);
        assert!(eventually(&engine, || engine.told.cant_send_changes() > before));
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_burst_of_changes_sends_one_cant_send_notice() {
        let (engine, dir) = engine("burst");
        let before = engine.told.cant_send_changes();
        {
            // The pump thread can't take its turn while the driver queue is held.
            let _held = lock(&engine.receiver);
            for _ in 0..5 {
                engine.output.notify_cant_send();
            }
            assert_eq!(
                engine.told.cant_send_changes(),
                before,
                "none before the turn"
            );
        }
        assert!(eventually(&engine, || engine.told.cant_send_changes() > before));
        // Let any further turn happen, then count: five asks, one notice.
        engine.wake_pump();
        engine
            .pump_done_signal
            .wait_timeout(Duration::from_millis(200));
        assert_eq!(engine.told.cant_send_changes(), before + 1);
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// PUMP-WAKE: the joystick events the program bus heard, and a signal set on each.
    fn hear_joystick(
        engine: &Engine,
    ) -> (
        Arc<Mutex<Vec<Event>>>,
        Arc<Signal>,
        crate::program_bus::Guard,
    ) {
        let (seen, heard) = (Arc::<Mutex<Vec<Event>>>::default(), Arc::new(Signal::new()));
        let (sink, signal) = (Arc::clone(&seen), Arc::clone(&heard));
        let guard = engine.listen.connect_kind(
            crate::program_bus::Kind::Joystick,
            Arc::new(move |event: &Event| {
                lock(&sink).push(event.clone());
                signal.set();
            }),
        );
        (seen, heard, guard)
    }

    /// PUMP-WAKE: waits (real time, bounded) for the end of the pump's next pass, so the pump
    /// thread is in its wait when the test sends.
    fn pump_waiting(engine: &Engine) {
        engine.pump_done_signal.clear();
        assert!(
            engine.pump_done_signal.wait_timeout(Duration::from_secs(2)),
            "the pump made no pass"
        );
    }

    /// PUMP-WAKE (06 S100, Python `event_handler.py` handles each dill callback at once): an
    /// event the driver queues, with no wake from the engine, reaches the listeners at once,
    /// not at the pump's next idle pass (up to 100 ms later on the old wait).
    #[test]
    #[allow(clippy::disallowed_methods, reason = "a test waits in real time")]
    fn a_driver_event_reaches_the_listeners_without_waiting_for_the_idle_pass() {
        let (engine, dir) = engine("pump-wake");
        let (seen, heard, _guard) = hear_joystick(&engine);
        let stick = gremlin_drivers::fakes::stick_guid();
        let mut took = Vec::new();
        for round in 0..5u8 {
            pump_waiting(&engine);
            heard.clear();
            let sent = std::time::Instant::now();
            // The source's enqueue, as dill's callback does; no `wake_pump`.
            assert!(engine
                .test_fakes()
                .source
                .send_button(stick, 1, round % 2 == 0));
            assert!(heard.wait_timeout(Duration::from_secs(2)), "never heard");
            took.push(sent.elapsed());
        }
        took.sort();
        assert!(
            took[2] < Duration::from_millis(50),
            "the pump waited for its idle pass: {took:?}"
        );
        assert_eq!(lock(&seen).len(), 5);
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// PUMP-WAKE: a burst the driver queues with no wake is handed on whole, in order, at once.
    #[test]
    #[allow(clippy::disallowed_methods, reason = "a test waits in real time")]
    fn a_burst_of_driver_events_is_handed_on_in_order_at_once() {
        let (engine, dir) = engine("pump-burst");
        let (seen, _heard, _guard) = hear_joystick(&engine);
        let stick = gremlin_drivers::fakes::stick_guid();
        let values: Vec<i32> = (0..200).map(|i| i * 100 - 10_000).collect();
        pump_waiting(&engine);
        let sent = std::time::Instant::now();
        for &value in &values {
            assert!(engine
                .test_fakes()
                .source
                .deliver(stick, INPUT_AXIS, 1, value));
        }
        let pause = Signal::new();
        while lock(&seen).len() < values.len() && sent.elapsed() < Duration::from_secs(2) {
            pause.wait_timeout(Duration::from_millis(1));
        }
        let took = sent.elapsed();
        // The raw values rise, so the calibrated ones never fall when the order is kept.
        let got: Vec<f64> = lock(&seen)
            .iter()
            .map(|event| match event.value {
                InputValue::Axis(value) => value,
                ref other => panic!("not an axis value: {other:?}"),
            })
            .collect();
        assert_eq!(got.len(), values.len(), "every event handed on");
        assert!(
            got.windows(2).all(|w| w[0] <= w[1]),
            "out of order: {got:?}"
        );
        assert!(got[0] < got[got.len() - 1], "the values moved");
        assert!(
            took < Duration::from_millis(50),
            "the burst waited for the pump's idle pass: {took:?}"
        );
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// PUMP-WAKE: shutdown ends the pump thread within its bound from the new wait, also when
    /// the driver queue is full (the engine's wake is dropped; the queued events wake it).
    #[test]
    #[allow(clippy::disallowed_methods, reason = "a test waits in real time")]
    fn shutdown_ends_the_pump_also_with_a_full_driver_queue() {
        let (engine, dir) = engine("pump-stop");
        let stick = gremlin_drivers::fakes::stick_guid();
        {
            // The pump can't take events while the queue is held: fill it.
            let _held = lock(&engine.receiver);
            let mut queued = 0;
            while engine
                .test_fakes()
                .source
                .deliver(stick, INPUT_BUTTON, 1, queued % 2)
            {
                queued += 1;
            }
            // Full now (an earlier wake may hold one place).
            assert!(queued >= 9_000, "the queue took only {queued}");
            let started = std::time::Instant::now();
            engine.pump_stop.store(true, Ordering::SeqCst);
            engine.wake_pump();
            assert!(
                started.elapsed() < Duration::from_millis(50),
                "the wake blocked"
            );
        }
        let started = std::time::Instant::now();
        assert!(engine.stop_pump(), "the pump did not end within its bound");
        assert!(started.elapsed() < PUMP_STOP_WAIT);
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// `_on_key`: only the keys the Keyboard's input module claims enter the wiring (the key
    /// loop-back profile's key 37 binding fires only when 37 is claimed).
    #[test]
    fn only_the_keys_the_keyboard_module_claims_enter_the_wiring() {
        for (claimed, fires) in [(30, false), (37, true)] {
            let (engine, dir) = behaviour_engine(&format!("key-gate-{claimed}"), KEY_LOOPBACK);
            // Saved after the engine read the modules: the Run start reads them again
            // (`module_bus.reload()`; behaviour walk A, 02 S43/S48).
            save_keyboard_module(&dir, &[claimed]);
            engine
                .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
                .unwrap()
                .unwrap();
            assert!(engine.deliver(stick_guid(), INPUT_BUTTON, 1, 1));
            let expected = if fires { json!([2]) } else { json!([]) };
            assert_eq!(
                engine.vjoy_out.read()["1"]["buttons"],
                expected,
                "key 37 with only key {claimed} claimed"
            );
            assert!(
                engine.table.key_pressed(37, false),
                "the input state still follows every key"
            );
            engine.shutdown();
            let _ = fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn a_dropped_input_is_traced_with_the_devices_shown_name() {
        let (engine, dir) = engine("trace-label");
        let tracer =
            gremlin_core::trace::Tracer::new(Arc::new(engine.test_fakes().clock.clone()), None);
        engine.modules.trace_tap().set_tracer(tracer.clone());
        let stick =
            gremlin_core::trace::parse_uuid(&guid_text(&gremlin_drivers::fakes::stick_guid()))
                .unwrap();
        tracer.set_tick(stick, gremlin_core::trace::Kind::Button, 5, true);
        tracer.set_enabled(true);
        assert!(engine.deliver(gremlin_drivers::fakes::stick_guid(), INPUT_BUTTON, 5, 1));
        let lines: Vec<(String, String)> = tracer
            .lines()
            .into_iter()
            .filter(|l| l.point == gremlin_core::trace::WIRING)
            .map(|l| (l.control, l.detail))
            .collect();
        assert_eq!(
            lines,
            vec![(
                "Test Stick Button 5".to_owned(),
                "not claimed, dropped".to_owned()
            )]
        );
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// 02 S151 (user 11a): the Input Monitor, Input Tester and Trace name a device by the one
    /// rule through the open profile's owner: an unplugged stick by the name its profile
    /// stored (not "Unknown device"), the Virtual button by its built-in name.
    #[test]
    fn the_monitor_names_an_unplugged_stick_by_the_one_rule() {
        const GONE: &str = "03357ca0-a6e3-11f1-8001-444553540000";
        let (engine, dir) = engine("monitor-rule");
        let w = crate::profile_host::tests::world("monitor-rule", 0);
        fs::write(
            w.dir.0.join("p.xml"),
            format!(
                "<?xml version=\"1.0\" ?><profile version=\"16\"><inputs/><settings>\
                 <startup-mode>Last Active</startup-mode>\
                 <macro-default-delay>0.05</macro-default-delay></settings><library/>\
                 <modes><mode>Default</mode></modes><scripts/><devices><device>\
                 <device-id>{{{}}}</device-id><device-name> Stored Stick </device-name>\
                 </device></devices></profile>",
                GONE.to_uppercase()
            ),
        )
        .unwrap();
        w.host.load(&w.dir.0.join("p.xml")).unwrap();
        engine.set_open_profile(&w.host);
        let key = |guid: &str| gremlin_core::trace::parse_uuid(guid).unwrap();
        assert_eq!(engine.sources.shown_name(key(GONE)), "Stored Stick");
        assert_eq!(
            engine
                .sources
                .control_label(key(GONE), gremlin_core::trace::Kind::Axis, 2),
            "Stored Stick Y Axis"
        );
        assert_eq!(
            engine
                .sources
                .shown_name(key(gremlin_core::event::UUID_VIRTUAL)),
            "Virtual button"
        );
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// The Monitor's and Trace's names are kept per device; the open profile's owner being
    /// set, and a device list re-read, ask the rule again (a name shown before is not kept).
    #[test]
    fn the_open_profiles_owner_and_a_list_re_read_rename_a_shown_device() {
        const GONE: &str = "03357ca0-a6e3-11f1-8001-444553540000";
        let write_profile = |dir: &std::path::Path| {
            fs::write(
                dir.join("p.xml"),
                format!(
                    "<?xml version=\"1.0\" ?><profile version=\"16\"><inputs/><settings>\
                     <startup-mode>Last Active</startup-mode>\
                     <macro-default-delay>0.05</macro-default-delay></settings><library/>\
                     <modes><mode>Default</mode></modes><scripts/><devices><device>\
                     <device-id>{{{}}}</device-id><device-name>Stored Stick</device-name>\
                     </device></devices></profile>",
                    GONE.to_uppercase()
                ),
            )
            .unwrap();
            dir.join("p.xml")
        };
        let key = gremlin_core::trace::parse_uuid(GONE).unwrap();
        let id = gremlin_core::trace::uuid_text(key);
        // The owner set through the engine's own call.
        let (first, dir) = engine("names-owner");
        let w = crate::profile_host::tests::world("names-owner", 0);
        w.host.load(&write_profile(&w.dir.0)).unwrap();
        assert_eq!(first.sources.shown_name(key), id, "no owner yet: the id");
        first.set_open_profile(&w.host);
        assert_eq!(first.sources.shown_name(key), "Stored Stick");
        first.shutdown();
        let _ = fs::remove_dir_all(&dir);
        // The owner already there, a name kept from before: the hot-plug's re-read asks again.
        let (second, dir) = engine("names-hot-plug");
        let w = crate::profile_host::tests::world("names-hot-plug", 0);
        w.host.load(&write_profile(&w.dir.0)).unwrap();
        assert_eq!(second.sources.shown_name(key), id);
        let _ = second.open_profile.set(Arc::downgrade(&w.host));
        assert_eq!(
            second.sources.shown_name(key),
            id,
            "kept until a name can change"
        );
        EngineHotPlug(Arc::downgrade(&second)).device_change();
        assert_eq!(second.sources.shown_name(key), "Stored Stick");
        second.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// The engine's own tracer on the test clock, with the stick's axis 1 ticked.
    fn traced(engine: &Engine) -> (gremlin_core::trace::Tracer, gremlin_core::trace::DeviceKey) {
        let tracer =
            gremlin_core::trace::Tracer::new(Arc::new(engine.test_fakes().clock.clone()), None);
        engine.use_tracer(&tracer);
        let stick =
            gremlin_core::trace::parse_uuid(&guid_text(&gremlin_drivers::fakes::stick_guid()))
                .unwrap();
        tracer.set_tick(stick, gremlin_core::trace::Kind::Axis, 1, true);
        (tracer, stick)
    }

    /// TRACE-WIRE (01 S179): an event the pump makes from a driver item carries the driver's
    /// call time and the emit time while Timing is on, and none while it is off.
    #[test]
    fn the_pump_stamps_a_driver_event_only_while_timing_is_on() {
        let (engine, dir) = engine("timing-stamp");
        let (tracer, _) = traced(&engine);
        let seen: Arc<Mutex<Vec<Event>>> = Arc::default();
        let sink = Arc::clone(&seen);
        let _guard = engine.listen.connect_kind(
            crate::program_bus::Kind::Joystick,
            Arc::new(move |event: &Event| lock(&sink).push(event.clone())),
        );
        let stick = gremlin_drivers::fakes::stick_guid();
        assert!(engine.deliver(stick, INPUT_AXIS, 1, 1000));
        tracer.set_timing(true);
        tracer.set_enabled(true);
        assert!(engine.deliver(stick, INPUT_AXIS, 1, 2000));
        let events = lock(&seen).clone();
        assert_eq!(events.len(), 2);
        assert!(events[0].t_rx.is_none(), "Timing was off");
        let Some(gremlin_core::trace_timing::RxStamp(t0, t1)) = events[1].t_rx else {
            panic!("the pump gave the event no stamp");
        };
        assert!(t1 >= t0, "emit after the driver's call");
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// TRACE-WIRE (D-01-TRACE): a ticked axis is traced RAW, the value as the driver sent it
    /// with its calibrated value, before the claim gate (the watch compares with it).
    #[test]
    fn a_ticked_axis_is_traced_raw_with_its_driver_value() {
        let (engine, dir) = engine("trace-raw");
        let (tracer, _) = traced(&engine);
        tracer.set_enabled(true);
        let stick = gremlin_drivers::fakes::stick_guid();
        assert!(engine.deliver(stick, INPUT_AXIS, 1, 16000));
        assert!(
            engine.deliver(stick, INPUT_AXIS, 2, 16000),
            "axis 2 is not ticked"
        );
        let lines: Vec<(String, String)> = tracer
            .lines()
            .into_iter()
            .filter(|l| l.point == gremlin_core::trace::RAW)
            .map(|l| (l.control, l.detail))
            .collect();
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!(lines[0].0, "Test Stick X Axis");
        assert!(
            lines[0].1.starts_with("raw 16000  calibrated +0."),
            "{}",
            lines[0].1
        );
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// TRACE-WIRE (01 S150): the watch over the program's own devices, driver and input
    /// module warns when the driver's poll and the last RAW value are apart for over a second.
    #[test]
    fn the_watch_over_the_program_warns_when_the_driver_and_the_events_are_apart() {
        let (engine, dir) = engine("trace-watch");
        let (tracer, stick_key) = traced(&engine);
        tracer.set_enabled(true);
        tracer.set_oos(stick_key, true);
        let stick = gremlin_drivers::fakes::stick_guid();
        let at_rest = gremlin_drivers::fakes::stick_axis_raw(0.1);
        assert!(engine.deliver(stick, INPUT_AXIS, 1, at_rest));
        let watch = gremlin_core::trace_watch::Watch::new(
            tracer.clone(),
            Arc::new(crate::trace_watch_env::AppWatchEnv {
                source: Arc::clone(&engine.source),
                sources: engine.sources.clone(),
                modules: engine.modules.clone(),
                output: engine.output.clone(),
            }),
        );
        let warnings = || -> Vec<(String, String)> {
            tracer
                .lines()
                .into_iter()
                .filter(|l| l.point == gremlin_core::trace::OUT_OF_STEP)
                .map(|l| (l.control, l.detail))
                .collect()
        };
        // The stick in step: the driver reads what the event said.
        engine.test_fakes().source.set_axis_raw(
            stick,
            1,
            gremlin_drivers::fakes::stick_axis_raw(0.1),
        );
        watch.check(Some(0.0));
        watch.check(Some(3.0));
        assert!(warnings().is_empty(), "{:?}", warnings());
        // The driver now reads another value than the program was told.
        engine.test_fakes().source.set_axis_raw(
            stick,
            1,
            gremlin_drivers::fakes::stick_axis_raw(0.8),
        );
        watch.check(Some(4.0));
        watch.check(Some(5.5));
        let got = warnings();
        assert_eq!(got.len(), 1, "{got:?}");
        assert_eq!(got[0].0, "Test Stick X Axis");
        assert!(got[0].1.starts_with("stick reads 0.8"), "{}", got[0].1);
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// TRACE-WIRE (01 S179): a Run start is a named phase on the tracer, so a stall that
    /// ends the same way says what the input thread waited for.
    #[test]
    fn a_run_start_names_the_stall_it_caused() {
        use gremlin_core::trace_timing::{counter, RxStamp};
        let (engine, dir) = behaviour_engine("timing-phase", KEY_LOOPBACK);
        let (tracer, stick_key) = traced(&engine);
        tracer.set_timing(true);
        tracer.set_enabled(true);
        let before = counter();
        engine
            .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
            .unwrap()
            .unwrap();
        SystemClock.sleep(Duration::from_millis(80));
        let device = guid_text(&gremlin_drivers::fakes::stick_guid());
        let mut event = Event::new(
            InputType::JoystickButton,
            InputId::Index(1),
            &device,
            InputValue::Button(true),
        );
        // Queued before the Run start, dispatched after it: the wait covers the phase.
        event.t_rx = Some(RxStamp(before, before + 1_000));
        tracer.timing_dispatch(&event);
        tracer.timing_begin(&event);
        tracer.timing_end();
        // A prompt event ends the stall episode, which writes its line.
        let mut next = event.clone();
        let now = counter();
        next.t_rx = Some(RxStamp(now, now));
        tracer.timing_dispatch(&next);
        tracer.timing_begin(&next);
        tracer.timing_end();
        let _ = stick_key;
        let lines: Vec<String> = tracer
            .lines()
            .into_iter()
            .filter(|l| l.point == gremlin_core::trace::TIMING && l.warning)
            .map(|l| l.detail)
            .collect();
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(
            lines[0].ends_with("; waited for Run start)"),
            "{}",
            lines[0]
        );
        engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_vjoy_another_program_holds_is_told_once() {
        let (engine, dir) = engine("busy");
        let module = dir.join("modules").join("vJoy 1");
        fs::create_dir_all(&module).unwrap();
        fs::write(module.join("module.json"), VJOY_MODULE).unwrap();
        fs::write(module.join("device.json"), VJOY_1_DEVICE).unwrap();
        engine.test_fakes().vjoy.set_busy(1, true);
        engine
            .output
            .run_started(gremlin_core::run_scope::RunScope::new());
        let errors = engine.told.errors();
        assert_eq!(errors.len(), 1, "told once: {errors:?}");
        assert!(errors[0].0.contains("vJoy 1"));
        engine.output.run_stopped();
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// SCRIPTS-FIN: a Run reads each script's load error from the one owner by the script's
    /// id (the engine's own list here), retries one that failed (a start, then the Run's own
    /// load: its top-level code runs twice), and writes a failure of its own back to it. The
    /// same as `test/behaviour/test_scripts.py` asks of the whole program.
    #[test]
    fn a_run_reads_and_writes_a_scripts_load_error_by_id_in_the_one_owner() {
        const COUNTS_RUNS: &str = include_str!("../../../../test/behaviour/scripts/counts_runs.py");
        const FIRST: &str = "5d2e3f4a-6b7c-4d8e-9f0a-1b2c3d4e5f60";
        const SECOND: &str = "7f4a5b6c-8d9e-4fa0-b1c2-3d4e5f607182";
        let dir =
            std::env::temp_dir().join(format!("gremlin-app-script-errors-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let (counted, broken) = (dir.join("counted"), dir.join("broken"));
        for folder in [&counted, &broken] {
            fs::create_dir_all(folder).unwrap();
        }
        let script = counted.join("counts_runs.py");
        fs::write(&script, COUNTS_RUNS).unwrap();
        fs::write(counted.join("fail.flag"), "").unwrap();
        let still_broken = broken.join("broken.py");
        fs::write(&still_broken, "def (:\n").unwrap();
        let entry = |id: &str, path: &Path, name: &str| {
            format!(
                "<script id=\"{id}\"><property type=\"path\"><name>path</name><value>{}</value>\
                 </property><property type=\"string\"><name>name</name><value>{name}</value>\
                 </property></script>",
                path.display()
            )
        };
        let profile = format!(
            "<profile version=\"16\"><inputs/><settings><startup-mode>Default</startup-mode>\
             <macro-default-delay>0.05</macro-default-delay></settings><library/><modes><mode>Default</mode></modes><scripts>{}{}</scripts></profile>",
            entry(FIRST, &script, "Counted"),
            entry(SECOND, &still_broken, "Broken"),
        );
        let (engine, dir_again) = behaviour_engine("script-errors", &profile);
        let errors = Arc::clone(&lock(&engine.script_errors));
        // The profile load started both without anyone waiting; both say why they failed.
        let first_error = errors.load_error(FIRST);
        assert!(first_error.contains("RuntimeError"), "{first_error:?}");
        assert!(!errors.load_error(SECOND).is_empty());
        assert_eq!(errors.load_error("no-such-id"), "");
        // The first is fixed before the Run: retried (a run), then loaded (a second).
        fs::remove_file(counted.join("fail.flag")).unwrap();
        // The second is still broken at the Run: the Run does not start (gripe 22), the
        // reason is kept and told with the script's file name.
        let refused = engine
            .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
            .unwrap()
            .unwrap_err();
        assert!(
            refused.contains("Script 'broken.py' couldn't load: Syntax error"),
            "{refused}"
        );
        assert_eq!(fs::read_to_string(counted.join("runs.txt")).unwrap(), "xx");
        assert_eq!(errors.load_error(FIRST), "");
        assert!(errors.load_error(SECOND).contains("Syntax error"));
        // Mended, it loads and the Run starts.
        fs::write(&still_broken, "x = 1\n").unwrap();
        engine
            .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
            .unwrap()
            .unwrap();
        assert_eq!(errors.load_error(SECOND), "");
        // A failure of the Run's own load is written to the owner: the first fails at its
        // second load now.
        engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
        fs::write(counted.join("fail.flag"), "").unwrap();
        let refused = engine
            .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
            .unwrap()
            .unwrap_err();
        assert!(refused.contains("RuntimeError"), "{refused}");
        assert!(errors.load_error(FIRST).contains("RuntimeError"));
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(&dir_again);
    }

    #[test]
    fn a_script_axis_by_linear_index_goes_through_the_output_module() {
        let (engine, dir) = engine("linear");
        let module = dir.join("modules").join("vJoy 1");
        fs::create_dir_all(&module).unwrap();
        fs::write(module.join("module.json"), VJOY_MODULE).unwrap();
        fs::write(module.join("device.json"), VJOY_1_DEVICE).unwrap();
        engine
            .output
            .run_started(gremlin_core::run_scope::RunScope::new());
        let script = gremlin_core::modules::ScriptVJoy::new(
            engine.output.clone(),
            Arc::new(|reason| panic!("the vJoy driver works: {reason}")),
        );
        // The third axis is claimed, the second is not.
        let third = script.device(1).axis(None, Some(3));
        third.set_value(0.5);
        script.device(1).axis(None, Some(2)).set_value(0.25);
        let out = engine.vjoy_out.read();
        assert!((out["1"]["axes"]["3"].as_f64().unwrap() - 0.5).abs() < 1e-3);
        assert!(out["1"]["axes"]["2"].as_f64().unwrap().abs() < 1e-3);
        assert!((third.value() - 0.5).abs() < 1e-3);
        engine.output.run_stopped();
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    // ---- OSC, action state and the macro delay (RUST-OSCMGR-HOST and friends) ----------

    const OSC_GUID: &str = "a7c3e91b-4d2f-4e18-9b06-2f8c1d5a6e70";
    const OSC_FILE: &str = r#"{"inputs": [
        {"uid": "fire", "type": "button", "label": "/fire", "trigger": false},
        {"uid": "level", "mode": "axis", "label": "/level"}
    ]}"#;

    /// An action in the profile's library: the properties of a vJoy button mapping.
    fn vjoy_button(id: &str, button: u32) -> String {
        format!(
            "<action id=\"{id}\" type=\"map-to-vjoy\"><property type=\"int\"><name>vjoy-device-id</name>\
             <value>1</value></property><property type=\"int\"><name>vjoy-input-id</name>\
             <value>{button}</value></property><property type=\"input_type\">\
             <name>vjoy-input-type</name><value>button</value></property><property type=\"bool\">\
             <name>button-inverted</name><value>False</value></property><property \
             type=\"activation-mode\"><name>activation-mode</name><value>both</value></property>\
             </action>"
        )
    }

    fn root_action(id: &str, child: &str) -> String {
        format!(
            "<action id=\"{id}\" type=\"root\"><actions><action-id>{child}</action-id></actions>\
             <property type=\"activation-mode\"><name>activation-mode</name>\
             <value>disallowed</value></property></action>"
        )
    }

    fn input_item(device: &str, kind: &str, id: u32, uid: Option<&str>, root: &str) -> String {
        let uid = uid.map_or_else(String::new, |u| format!("<osc-uid>{u}</osc-uid>"));
        format!(
            "<input><device-id>{device}</device-id><input-type>{kind}</input-type>\
             <mode>Default</mode><input-id>{id}</input-id>{uid}<action-configuration>\
             <root-action>{root}</root-action><behavior>{kind}</behavior>\
             </action-configuration></input>"
        )
    }

    /// 114 (06 Q10), the whole path with a vJoy driver that can't open the device: Map to
    /// vJoy only logs it; a Condition that checks a vJoy output shows the error box and pauses
    /// the Run, once for any number of events.
    #[test]
    fn a_failing_vjoy_driver_pauses_the_run_at_a_condition_and_not_at_map_to_vjoy() {
        let condition = "<action id=\"cond\" type=\"condition\"><property type=\"string\">\
             <name>logical-operator</name><value>all</value></property><condition>\
             <property type=\"string\"><name>condition-type</name><value>vjoy</value></property>\
             <comparator><property type=\"string\"><name>comparator-type</name>\
             <value>pressed</value></property><property type=\"bool\"><name>is-pressed</name>\
             <value>True</value></property></comparator><property type=\"int\">\
             <name>vjoy-id</name><value>1</value></property><property type=\"input_type\">\
             <name>input-type</name><value>button</value></property><property type=\"int\">\
             <name>input-id</name><value>1</value></property></condition><true-actions>\
             </true-actions><false-actions></false-actions><property type=\"activation-mode\">\
             <name>activation-mode</name><value>both</value></property></action>";
        let profile = format!(
            "<profile version=\"16\"><inputs>{}{}</inputs><settings><startup-mode>Default\
             </startup-mode><macro-default-delay>0.05</macro-default-delay></settings>\
             <library>{}{}{}{condition}</library><modes><mode>Default</mode></modes></profile>",
            input_item(
                "7e570001-0001-7e57-7e57-000000000001",
                "button",
                1,
                None,
                "r1"
            ),
            input_item(
                "7e570001-0001-7e57-7e57-000000000001",
                "button",
                2,
                None,
                "r2"
            ),
            vjoy_button("b1", 1),
            root_action("r1", "b1"),
            root_action("r2", "cond"),
        );
        let (engine, dir) = behaviour_engine("vjoy-failing", &profile);
        engine.test_fakes().vjoy.set_failing(1, true);
        engine
            .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
            .unwrap()
            .unwrap();
        let stick = stick_guid();
        let paused = |e: &Engine| lock(&e.state).paused;
        assert!(engine.deliver(stick, INPUT_BUTTON, 1, 1));
        assert!(engine.deliver(stick, INPUT_BUTTON, 1, 0));
        assert!(!paused(&engine) && engine.told.errors().is_empty());
        for raw in [1, 0, 1, 0] {
            assert!(engine.deliver(stick, INPUT_BUTTON, 2, raw));
        }
        assert!(paused(&engine));
        let errors = engine.told.errors();
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].0, "Error encountered with vJoy.");
        assert!(errors[0].1.contains("Failed to acquire"), "{errors:?}");
        engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// 114 (06 Q10): a script whose vJoy write the driver refuses shows the error box and
    /// pauses the Run, once while it goes on writing.
    #[test]
    fn a_script_write_the_vjoy_driver_refuses_pauses_the_run_once() {
        const WRITES: &str = "from gremlin import user_script\n\n\n\
            @user_script.periodic(0.05)\ndef tick(vjoy):\n    \
            vjoy[1].button(1).is_pressed = True\n";
        let scripts =
            std::env::temp_dir().join(format!("gremlin-app-vjoy-refuses-{}", std::process::id()));
        let _ = fs::remove_dir_all(&scripts);
        fs::create_dir_all(&scripts).unwrap();
        let script = scripts.join("writes_vjoy.py");
        fs::write(&script, WRITES).unwrap();
        let profile = format!(
            "<profile version=\"16\"><inputs/><settings><startup-mode>Default</startup-mode>\
             <macro-default-delay>0.05</macro-default-delay></settings><library/><modes>\
             <mode>Default</mode></modes><scripts>\
             <script id=\"2b3c4d5e-6f70-4a81-9b2c-3d4e5f607182\"><property type=\"path\">\
             <name>path</name><value>{}</value></property><property type=\"string\">\
             <name>name</name><value>Writes</value></property></script></scripts></profile>",
            script.display()
        );
        let (engine, dir) = behaviour_engine("vjoy-refuses", &profile);
        engine
            .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
            .unwrap()
            .unwrap();
        // Held by the Run; from now on the driver refuses each write.
        engine.test_fakes().vjoy.set_failing(1, true);
        // It goes on writing while paused: no second box.
        for _ in 0..5 {
            engine.test_fakes().clock.step(Duration::from_millis(60));
            engine.input.call_wait(|| (), INPUT_WAIT).unwrap();
        }
        let errors = engine.told.errors();
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].0, "Error encountered with vJoy.");
        assert!(
            errors[0].1.contains("Failed setting button value"),
            "{errors:?}"
        );
        assert!(lock(&engine.state).paused);
        engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(&scripts);
    }

    /// OSC button "fire" (saved as number 9, its uid finds number 1) maps to vJoy button 1;
    /// an OSC button whose uid OSC's file doesn't have is dropped; stick button 1 runs a
    /// Condition on the OSC button 1 and maps to vJoy button 5 while it is held.
    fn osc_profile() -> String {
        let condition = format!(
            "<action id=\"cond\" type=\"condition\"><property type=\"string\"><name>logical-operator\
             </name><value>all</value></property><condition><property type=\"string\">\
             <name>condition-type</name><value>joystick</value></property><comparator>\
             <property type=\"string\"><name>comparator-type</name><value>pressed</value></property>\
             <property type=\"bool\"><name>is-pressed</name><value>True</value></property>\
             </comparator><input><property type=\"uuid\"><name>device-guid</name>\
             <value>{OSC_GUID}</value></property><property type=\"input_type\">\
             <name>input-type</name><value>button</value></property><property type=\"int\">\
             <name>input-id</name><value>1</value></property></input></condition><true-actions>\
             <action-id>b5</action-id></true-actions><false-actions></false-actions>\
             <property type=\"activation-mode\"><name>activation-mode</name><value>both</value>\
             </property></action>"
        );
        format!(
            "<profile version=\"16\"><inputs>{}{}{}</inputs><settings><startup-mode>Default\
             </startup-mode><macro-default-delay>0.05</macro-default-delay></settings>\
             <library>{}{}{}{}{}</library><modes><mode>Default</mode></modes></profile>",
            input_item(OSC_GUID, "button", 9, Some("fire"), "r1"),
            input_item(OSC_GUID, "button", 77, Some("gone"), "r1"),
            input_item(
                "7e570001-0001-7e57-7e57-000000000001",
                "button",
                1,
                None,
                "r2"
            ),
            vjoy_button("b1", 1),
            vjoy_button("b5", 5),
            root_action("r1", "b1"),
            root_action("r2", "cond"),
            condition,
        )
    }

    fn osc_engine(tag: &str, profile: &str) -> (Arc<Engine>, PathBuf) {
        let dir =
            std::env::temp_dir().join(format!("gremlin-app-osc-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        for (name, module, device) in [
            ("Test Stick", TEST_STICK, TEST_STICK_DEVICE),
            ("vJoy 1", VJOY_1, VJOY_1_DEVICE),
            (
                "OSC",
                OSC_FILE,
                r#"{"format": 1, "id": "A7C3E91B4D2F4E189B062F8C1D5A6E70", "name": "OSC"}"#,
            ),
        ] {
            let folder = dir.join("modules").join(name);
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("module.json"), module).unwrap();
            fs::write(folder.join("device.json"), device).unwrap();
        }
        let engine = Engine::new(&dir).unwrap();
        let path = dir.join("profile.xml");
        fs::write(&path, profile).unwrap();
        engine.open_here(path.to_str().unwrap()).unwrap();
        (engine, dir)
    }

    fn osc_message(engine: &Engine, address: &str, args: Vec<gremlin_core::osc::Value>) {
        engine
            .osc_manager
            .dispatch(&gremlin_os_win::osc_net::Received {
                address: address.to_owned(),
                args,
                peer: "127.0.0.1:9000".parse().unwrap(),
                time: 0.0,
            });
        // The event is on the input thread's queue: wait for what was queued before it.
        engine.input.call_wait(|| (), INPUT_WAIT).unwrap();
        engine.settle_keys();
    }

    /// RUST-OSCMGR-HOST, RUST-COND-OSC: a message through the manager reaches the binding
    /// found by the input's uid (the profile saved number 9, the file says 1), a Condition
    /// reads the OSC input's state, a binding whose input is gone does not run, and Stop
    /// releases what is held (`code_runner._register_stop`, `osc._apply`).
    #[test]
    fn an_osc_message_runs_the_binding_found_by_uid_and_a_condition_reads_its_state() {
        let (engine, dir) = osc_engine("binding", &osc_profile());
        engine
            .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
            .unwrap()
            .unwrap();
        let buttons = |engine: &Engine| engine.vjoy_out.read()["1"]["buttons"].clone();
        let stick = stick_guid();
        let one = || vec![gremlin_core::osc::Value::Double(1.0)];
        let zero = || vec![gremlin_core::osc::Value::Double(0.0)];
        assert_eq!(buttons(&engine), json!([]));
        osc_message(&engine, "/fire", one());
        assert_eq!(buttons(&engine), json!([1]), "OSC button 1 is held");
        // The Condition reads the OSC input's last value (`OscState.button`).
        assert!(engine.deliver(stick, INPUT_BUTTON, 1, 1));
        assert_eq!(buttons(&engine), json!([1, 5]));
        assert!(engine.deliver(stick, INPUT_BUTTON, 1, 0));
        assert_eq!(buttons(&engine), json!([1]));
        osc_message(&engine, "/fire", zero());
        assert_eq!(buttons(&engine), json!([]));
        assert!(engine.deliver(stick, INPUT_BUTTON, 1, 1));
        assert_eq!(
            buttons(&engine),
            json!([]),
            "OSC button 1 is up: the false branch"
        );
        assert!(engine.deliver(stick, INPUT_BUTTON, 1, 0));
        // Held at Stop: the release runs through the wiring before it stops.
        osc_message(&engine, "/fire", one());
        assert_eq!(engine.osc.held_count_now(), 1);
        engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
        assert_eq!(engine.osc.held_count_now(), 0);
        assert!(
            !engine.osc.button_by_number(1),
            "the Run's values are dropped"
        );
        // No Run: a message makes no event.
        osc_message(&engine, "/fire", one());
        assert_eq!(buttons(&engine), json!([]));
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// RUST-MACRO-OSC: a macro's OSC step plays the input by its uid through the app's OSC
    /// host (`OscAction.__call__`): the binding of that OSC input runs (held), a step on a
    /// uid OSC's file lacks plays nothing, and a later step still plays (09 S159).
    #[test]
    fn a_macro_osc_step_plays_the_input_through_the_app() {
        let step = |uid: &str| {
            format!(
                "<macro-action type=\"osc\" uid=\"{uid}\"><property type=\"input_type\">                 <name>input-type</name><value>button</value></property><property type=\"bool\">                 <name>value</name><value>True</value></property></macro-action>"
            )
        };
        let macro_xml = format!(
            "<action id=\"m\" type=\"macro\"><property type=\"bool\"><name>is-exclusive</name>             <value>False</value></property><property type=\"bool\"><name>is-preemptive</name>             <value>False</value></property><property type=\"string\"><name>repeat-mode</name>             <value>Single</value></property><property type=\"int\"><name>repeat-count</name>             <value>1</value></property><property type=\"float\"><name>repeat-delay</name>             <value>0.1</value></property>{}{}<property type=\"activation-mode\">             <name>activation-mode</name><value>press</value></property></action>",
            step("nobody"),
            step("fire")
        );
        let xml = format!(
            "<profile version=\"16\"><inputs>{}{}</inputs><settings><startup-mode>Default             </startup-mode><macro-default-delay>0.05</macro-default-delay></settings>             <library>{}{macro_xml}{}{}</library><modes><mode>Default</mode></modes></profile>",
            input_item(OSC_GUID, "button", 9, Some("fire"), "r1"),
            input_item(
                "7e570001-0001-7e57-7e57-000000000001",
                "button",
                1,
                None,
                "r2"
            ),
            vjoy_button("b1", 1),
            root_action("r1", "b1"),
            root_action("r2", "m"),
        );
        let (engine, dir) = osc_engine("macro-osc", &xml);
        engine
            .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
            .unwrap()
            .unwrap();
        let buttons = |engine: &Engine| engine.vjoy_out.read()["1"]["buttons"].clone();
        assert_eq!(buttons(&engine), json!([]));
        assert!(engine.deliver(stick_guid(), INPUT_BUTTON, 1, 1));
        // The first step (a uid OSC lacks) plays nothing; the macro then waits its delay.
        engine.settle_keys();
        assert_eq!(buttons(&engine), json!([]));
        engine.test_fakes().clock.step(Duration::from_millis(100));
        assert!(
            eventually(&engine, || buttons(&engine) == json!([1])),
            "the OSC input's binding ran: {:?}",
            buttons(&engine)
        );
        engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// RUST-ACTION-STATE-READER (the clear half): the action states are dropped at Run start
    /// and at Stop (`action_state.clear`).
    #[test]
    fn the_action_states_are_cleared_at_run_start_and_stop() {
        struct On;
        impl gremlin_actions::action_state::StateSource for On {
            fn feedback_state(&self) -> bool {
                true
            }
        }
        let (engine, dir) = osc_engine("action-state", &osc_profile());
        let source: Arc<dyn gremlin_actions::action_state::StateSource> = Arc::new(On);
        gremlin_actions::action_state::register("state-test-1", Arc::downgrade(&source));
        assert_eq!(
            gremlin_actions::action_state::read("state-test-1"),
            Some(true)
        );
        engine
            .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
            .unwrap()
            .unwrap();
        assert_eq!(
            gremlin_actions::action_state::read("state-test-1"),
            None,
            "this Run's actions report afresh"
        );
        gremlin_actions::action_state::register("state-test-1", Arc::downgrade(&source));
        engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
        assert_eq!(gremlin_actions::action_state::read("state-test-1"), None);
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// RUST-OPTIONS-MACRO-DELAY-APP: a macro with no delay of its own uses Options > Action >
    /// Macro > Default delay (`profile.options_macro_delay`), read at the Run's start.
    #[test]
    fn the_options_macro_delay_reaches_the_macro() {
        let step = |button: u32| {
            format!(
                "<macro-action type=\"vjoy\"><property type=\"int\"><name>vjoy-id</name>\
                 <value>1</value></property><property type=\"input_type\"><name>input-type</name>\
                 <value>button</value></property><property type=\"int\"><name>input-id</name>\
                 <value>{button}</value></property><property type=\"bool\"><name>value</name>\
                 <value>True</value></property></macro-action>"
            )
        };
        let macro_xml = format!(
            "<action id=\"m\" type=\"macro\"><property type=\"bool\"><name>is-exclusive</name>\
             <value>False</value></property><property type=\"bool\"><name>is-preemptive</name>\
             <value>False</value></property><property type=\"string\"><name>repeat-mode</name>\
             <value>Single</value></property><property type=\"int\"><name>repeat-count</name>\
             <value>1</value></property><property type=\"float\"><name>repeat-delay</name>\
             <value>0.1</value></property>{}{}<property type=\"activation-mode\">\
             <name>activation-mode</name><value>press</value></property></action>",
            step(1),
            step(2)
        );
        let xml = format!(
            "<profile version=\"16\"><inputs>{}</inputs><settings><startup-mode>Default\
             </startup-mode><macro-delay-source>options</macro-delay-source>\
             <macro-default-delay>0.05</macro-default-delay></settings><library>{macro_xml}{}\
             </library><modes><mode>Default</mode></modes></profile>",
            input_item(
                "7e570001-0001-7e57-7e57-000000000001",
                "button",
                1,
                None,
                "r"
            ),
            root_action("r", "m"),
        );
        let (engine, dir) = osc_engine("macro-delay", &xml);
        engine
            .sources
            .config()
            .register(
                "action",
                "macro",
                "default-delay",
                gremlin_core::config::PropertyType::Float,
                gremlin_core::config::Value::Float(0.3),
                "",
                limits(),
                true,
            )
            .unwrap();
        assert!((macro_delay(engine.sources.config()) - 0.3).abs() < 1e-9);
        engine
            .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
            .unwrap()
            .unwrap();
        let buttons = |engine: &Engine| engine.vjoy_out.read()["1"]["buttons"].clone();
        assert!(engine.deliver(stick_guid(), INPUT_BUTTON, 1, 1));
        // The macro runs on its own thread: wait for it to reach its first pause.
        assert!(eventually(&engine, || buttons(&engine) == json!([1])));
        engine.test_fakes().clock.step(Duration::from_millis(100));
        engine.settle_keys();
        // The old fixed 0.05 s is long past; the Options' 0.3 s is not.
        assert_eq!(buttons(&engine), json!([1]));
        engine.test_fakes().clock.step(Duration::from_millis(250));
        assert!(eventually(&engine, || buttons(&engine) == json!([1, 2])));
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// `{"min": 0.0, "max": 10.0}`: the properties Python registers the option with.
    fn limits() -> serde_json::Map<String, Value> {
        let Value::Object(map) = json!({"min": 0.0, "max": 10.0}) else {
            unreachable!()
        };
        map
    }

    /// The Options value is read as Python's `float(...)` with 0.05 for anything unreadable.
    #[test]
    fn the_macro_delay_option_reads_like_python() {
        let (engine, dir) = engine("macro-delay-read");
        let config = engine.sources.config();
        assert!((macro_delay(config) - 0.05).abs() < 1e-9, "not set: 0.05");
        let register = |value| {
            config
                .register(
                    "action",
                    "macro",
                    "default-delay",
                    gremlin_core::config::PropertyType::Float,
                    value,
                    "",
                    limits(),
                    true,
                )
                .unwrap();
        };
        register(gremlin_core::config::Value::Float(1.5));
        assert!((macro_delay(config) - 1.5).abs() < 1e-9);
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// RUST-OSC-FEEDBACK-PORT: Feedback runs with the Run (`code_runner` start/stop,
    /// `osc_feedback`): the start's resend, a vJoy change sent by the 10 ms poll, the mode
    /// row, the sync address through the manager (consumed, every row again), and nothing
    /// after Stop, a sync then included (09 S104-S106).
    #[test]
    fn osc_feedback_runs_with_the_run_and_answers_the_sync_address() {
        use gremlin_core::output::HostCall;
        let (engine, dir) = osc_engine("feedback", &osc_profile());
        let mut file: Value = serde_json::from_str(OSC_FILE).unwrap();
        file["feedback"] = json!([
            {"id": "f1", "source": {"kind": "vjoy_button", "device": 1, "input": 1},
             "address": "/fb/b1", "type": "int"},
            {"id": "f2", "source": {"kind": "mode"}, "address": "/fb/mode"}
        ]);
        fs::write(
            dir.join("modules").join("OSC").join("module.json"),
            file.to_string(),
        )
        .unwrap();
        let sent = |engine: &Engine| -> Vec<(String, String)> {
            engine
                .recorder
                .take()
                .into_iter()
                .filter_map(|call| match call {
                    HostCall::Osc(r) => Some((r.address, format!("{:?}", r.args[0].value))),
                    _ => None,
                })
                .collect()
        };
        let settle = |engine: &Engine, ms: u64| {
            engine.test_fakes().clock.step(Duration::from_millis(ms));
            engine.input.call_wait(|| (), INPUT_WAIT).unwrap();
        };
        engine
            .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
            .unwrap()
            .unwrap();
        assert_eq!(
            sent(&engine),
            vec![
                ("/fb/b1".to_owned(), "Number(0.0)".to_owned()),
                ("/fb/mode".to_owned(), "Text(\"Default\")".to_owned())
            ],
            "every row at Run start"
        );
        // OSC button 1 presses vJoy 1 button 1 (the profile's binding); the poll sends it.
        osc_message(
            &engine,
            "/fire",
            vec![gremlin_core::osc::Value::Double(1.0)],
        );
        settle(&engine, 30);
        assert_eq!(
            sent(&engine),
            vec![("/fb/b1".to_owned(), "Number(1.0)".to_owned())]
        );
        osc_message(&engine, "/GREMLIN/sync", vec![]);
        assert_eq!(sent(&engine).len(), 2, "the sync sends every row again");
        assert_eq!(engine.osc.held_count_now(), 1, "the sync reached no input");
        engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
        sent(&engine);
        osc_message(&engine, "/gremlin/sync", vec![]);
        settle(&engine, 50);
        assert!(sent(&engine).is_empty(), "nothing after Stop");
        let notes = engine.osc_manager.shared().traffic().recent();
        assert_eq!(
            notes.last().map(|e| e.matched.clone()),
            Some(vec!["Sync".to_owned()]),
            "the Monitor shows the sync"
        );
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// 09 S155 through the engine: OSC's file written mid-Run, then the change notice
    /// (`Engine::osc_file_changed`): the new row sends at once, on the next poll.
    #[test]
    fn an_osc_file_edit_mid_run_reaches_feedback_at_once() {
        use gremlin_core::output::HostCall;
        let (engine, dir) = osc_engine("feedback-edit", &osc_profile());
        let path = dir.join("modules").join("OSC").join("module.json");
        let mut file: Value = serde_json::from_str(OSC_FILE).unwrap();
        file["feedback"] = json!([{"id": "f2", "source": {"kind": "mode"}, "address": "/fb/mode"}]);
        fs::write(&path, file.to_string()).unwrap();
        engine
            .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
            .unwrap()
            .unwrap();
        let addresses = |engine: &Engine| -> Vec<String> {
            engine
                .recorder
                .take()
                .into_iter()
                .filter_map(|call| match call {
                    HostCall::Osc(r) => Some(r.address),
                    _ => None,
                })
                .collect()
        };
        assert_eq!(addresses(&engine), vec!["/fb/mode".to_owned()]);
        // A row added (an edited row with the same value sends nothing, as in Python).
        file["feedback"] = json!([
            {"id": "f2", "source": {"kind": "mode"}, "address": "/fb/mode"},
            {"id": "f3", "source": {"kind": "mode"}, "address": "/fb/edited"}
        ]);
        fs::write(&path, file.to_string()).unwrap();
        engine.osc_file_changed();
        engine.input.call_wait(|| (), INPUT_WAIT).unwrap();
        engine.test_fakes().clock.step(Duration::from_millis(30));
        engine.input.call_wait(|| (), INPUT_WAIT).unwrap();
        assert_eq!(
            addresses(&engine),
            vec!["/fb/edited".to_owned()],
            "the edited row went at once"
        );
        engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    // ---- Control API batch 1, test mode (13 S58-S62) ----------------------------------

    use std::time::SystemTime;

    /// `test.clock.set` (13 S58): the engine's wall clock and the program clock (saved dates,
    /// History) read the set time; monotonic time and timers don't move; `real: true` clears
    /// it. Fails on the old code: `test.clock.set` was `unknown_call`, and test mode's
    /// program clock was a plain `SystemClock` nothing could set.
    #[test]
    fn the_wall_clock_is_set_without_moving_timers() {
        let (runtime, engine, dir) = runtime_engine("clockset");
        // The program clock as `AppProgram::new` makes it in test mode.
        let program: Arc<dyn Clock> = Arc::new(gremlin_core::clock::ShiftedClock::new(Arc::new(
            SystemClock,
        )));
        let fakes = engine.fakes.as_ref().unwrap();
        // The runtime's own program clock is the SystemClock the helper gave it.
        assert!(fakes.program_clock.as_ref().unwrap().wall_shift().is_none());
        let api = control_api(&engine, "test");
        let before_mono = fakes.clock.monotonic();
        let before_timers = fakes.clock.timers();
        let set = api.dispatch(
            "test.clock.set",
            Some(&json!({"iso": "2026-03-07T04:05:59Z"})),
        );
        assert_eq!(set["ok"], json!(true), "{set}");
        assert_eq!(set["result"]["now"], json!("2026-03-07T04:05:59Z"), "{set}");
        assert_eq!(set["result"]["epoch_ms"], json!(1_772_856_359_000_i64));
        assert_eq!(
            fakes.clock.now(),
            SystemTime::UNIX_EPOCH + Duration::from_secs(1_772_856_359)
        );
        assert_eq!(fakes.clock.monotonic(), before_mono, "monotonic time stays");
        assert_eq!(fakes.clock.timers(), before_timers, "no timer fired");
        // The program clock follows the same set.
        assert!(gremlin_core::clock::set_wall(
            program.as_ref(),
            SystemTime::UNIX_EPOCH + Duration::from_secs(1_772_856_359)
        ));
        let read = program
            .now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        assert!((1_772_856_359..1_772_856_369).contains(&read), "{read}");
        // Exactly one of iso, epoch_ms, real; a time needs its zone.
        for bad in [
            json!({}),
            json!({"iso": "2026-03-07T04:05:59"}),
            json!({"iso": "2026-03-07T04:05:59Z", "epoch_ms": 0}),
            // Audit lows: out-of-range times are refused, never an overflow panic. Fail on the
            // old code: `from_epoch_ms` and `parse_iso` used unchecked arithmetic.
            json!({"epoch_ms": i64::MAX}),
            json!({"epoch_ms": i64::MIN}),
            json!({"iso": "9223372036854775807-01-01T00:00:00Z"}),
            json!({"iso": "99999-01-01T00:00:00Z"}),
        ] {
            let got = api.dispatch("test.clock.set", Some(&bad));
            assert_eq!(got["code"], json!("bad_args"), "{bad} -> {got}");
        }
        let real = api.dispatch("test.clock.set", Some(&json!({"real": true})));
        assert_eq!(real["ok"], json!(true), "{real}");
        assert_eq!(fakes.clock.wall_shift().unwrap().nanos(), 0);
        runtime.shutdown(Duration::from_secs(2));
        let _ = fs::remove_dir_all(dir);
    }

    /// The test runtime gives the program clock to the fakes, so `test.clock.set` moves the
    /// dates the program writes (History, the Library read `Program.clock`). Fails on the old
    /// code: `Fakes` had no `program_clock`.
    #[test]
    fn the_test_runtime_hands_the_program_clock_to_the_fakes() {
        let dir = std::env::temp_dir().join(format!(
            "gremlin-app-runtime-progclock-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let main = Arc::new(MainJobs::default());
        let hub: Arc<dyn gremlin_core::notices::NoticeHub> = Arc::new(
            gremlin_core::notices::hub::Hub::new(Arc::clone(&main) as Arc<dyn MainThread>),
        );
        let program: Arc<dyn Clock> = Arc::new(gremlin_core::clock::ShiftedClock::new(Arc::new(
            SystemClock,
        )));
        let runtime = crate::runtime::Runtime::build_test_mode(
            crate::runtime::TestInputs {
                clock: Arc::clone(&program),
                config: Arc::new(Config::open(
                    dir.join(CONFIG_FILE),
                    Arc::new(SystemClock) as Arc<dyn Clock>,
                )),
                notices: hub,
                main,
            },
            &crate::runtime::Options {
                user_folder: dir.clone(),
                folders: None,
                version: "test".to_owned(),
            },
        )
        .unwrap();
        let engine = Arc::clone(runtime.engine().unwrap());
        let api = control_api(&engine, "test");
        let set = api.dispatch("test.clock.set", Some(&json!({"epoch_ms": 86_400_000})));
        assert_eq!(set["ok"], json!(true), "{set}");
        let secs = program
            .now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        assert!(
            (86_400..86_410).contains(&secs),
            "the program clock moved: {secs}"
        );
        runtime.shutdown(Duration::from_secs(2));
        let _ = fs::remove_dir_all(dir);
    }

    /// `test.snapshot` / `test.restore` (13 S59) through the calls: a setting, a file and a
    /// plugged stick changed after the snapshot come back; outputs are at rest; the answer
    /// names the owners not put back. Fails on the old code: both calls were `unknown_call`.
    #[test]
    fn a_snapshot_round_trip_through_the_calls() {
        let (runtime, engine, dir) = runtime_engine("snapshot");
        let api = control_api(&engine, "test");
        let config = engine.sources.config();
        fs::write(dir.join("kept.txt"), "before").unwrap();
        // Audit M1/Q4: without the harness's marker in the USERPROFILE root (the folder above
        // the program folder) both calls are refused. Fails on the old code, which only
        // compared the folder's name to the account's profile path.
        let marker = dir
            .parent()
            .unwrap()
            .join(crate::test_mode::snapshots::TEST_HOME_MARKER);
        let _ = fs::remove_file(&marker);
        for call in ["test.snapshot", "test.restore"] {
            let refused = api.dispatch(call, Some(&json!({"name": "start"})));
            assert_eq!(refused["code"], json!("refused"), "{call}: {refused}");
        }
        fs::write(&marker, b"").unwrap();
        let taken = api.dispatch("test.snapshot", Some(&json!({"name": "start"})));
        assert_eq!(taken["ok"], json!(true), "{taken}");
        assert!(taken["result"]["files"].as_u64().unwrap() >= 1, "{taken}");
        // The test changes things.
        fs::write(dir.join("kept.txt"), "after").unwrap();
        fs::write(dir.join("new.txt"), "new").unwrap();
        let plugged = api.dispatch(
            "test.plug",
            Some(&json!({"name": "Extra Stick", "axes": 2, "buttons": 4, "hats": 0})),
        );
        let extra = plugged["result"]["device"].as_str().unwrap().to_owned();
        let before = config.snapshot();
        config.restore(Vec::new());

        let back = api.dispatch("test.restore", Some(&json!({"name": "start"})));
        assert_eq!(back["ok"], json!(true), "{back}");
        assert_eq!(fs::read_to_string(dir.join("kept.txt")).unwrap(), "before");
        assert!(!dir.join("new.txt").exists());
        assert!(config.snapshot() == before, "settings put back");
        assert!(
            !engine
                .sources
                .devices()
                .iter()
                .any(|d| guid_text(&d.device_guid) == extra),
            "the stick plugged after the snapshot is gone"
        );
        let put_back = back["result"]["put_back"].as_array().unwrap();
        for owner in ["settings", "run", "devices", "outputs"] {
            assert!(put_back.contains(&json!(owner)), "{back}");
        }
        assert!(
            back["result"]["not_put_back"]
                .as_array()
                .unwrap()
                .contains(&json!("history")),
            "{back}"
        );
        let missing = api.dispatch("test.restore", Some(&json!({"name": "other"})));
        assert_eq!(missing["code"], json!("not_found"), "{missing}");
        let bad = api.dispatch("test.snapshot", Some(&json!({"name": "../x"})));
        assert_eq!(bad["code"], json!("bad_args"), "{bad}");
        let _ = fs::remove_file(&marker);
        runtime.shutdown(Duration::from_secs(2));
        let _ = fs::remove_dir_all(dir);
    }

    /// `test.send_input` `kind: key` (13 S60, the approved input.inject): the key reaches the
    /// input listener the way the keyboard hook's does, with no device. Fails on the old code:
    /// `key` was not one of the kinds (`bad_args`) and the device was required.
    #[test]
    fn send_input_gives_the_listener_a_heard_key_and_mouse_button() {
        use crate::program_bus::Kind;
        let (engine, dir) = behaviour_engine("heard", KEY_LOOPBACK);
        let api = control_api(&engine, "test");
        let keys: Arc<Mutex<Vec<String>>> = Arc::default();
        let sink = Arc::clone(&keys);
        let _keys = engine.program_bus().connect_kind(
            Kind::Keyboard,
            Arc::new(move |event| lock(&sink).push(format!("{}", event.identifier))),
        );
        let mice: Arc<Mutex<Vec<Event>>> = Arc::default();
        let sink = Arc::clone(&mice);
        let _mice = engine.program_bus().connect_kind(
            Kind::Mouse,
            Arc::new(move |event| lock(&sink).push(event.clone())),
        );
        let key = api.dispatch(
            "test.send_input",
            Some(&json!({"kind": "key", "id": 30, "value": true})),
        );
        assert_eq!(key["ok"], json!(true), "{key}");
        assert_eq!(lock(&keys).len(), 1, "{:?}", lock(&keys));
        assert!(engine.table.key_pressed(30, false));
        let click = api.dispatch(
            "test.send_input",
            Some(&json!({"kind": "mouse", "id": 2, "value": true})),
        );
        assert_eq!(click["ok"], json!(true), "{click}");
        let got = lock(&mice).clone();
        assert_eq!(got.len(), 1, "{got:?}");
        assert_eq!(got[0].identifier, InputId::Index(2));
        let bad = api.dispatch(
            "test.send_input",
            Some(&json!({"kind": "mouse", "id": 9, "value": true})),
        );
        assert_eq!(bad["code"], json!("bad_args"), "{bad}");
        let no_device = api.dispatch(
            "test.send_input",
            Some(&json!({"kind": "button", "id": 1, "value": true})),
        );
        assert_eq!(no_device["code"], json!("bad_args"), "{no_device}");
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// `settle_input` answers once the input thread has handled what was queued before it.
    /// Fails on the old code: there was no `settle_input`.
    #[test]
    fn settle_input_waits_for_the_input_thread() {
        let (runtime, engine, dir) = runtime_engine("settleinput");
        // A key sent through the input thread, then the settle: the key is out.
        let sent = engine.on_input(
            |engine| {
                engine.key_heard(&KeyEvent {
                    scan_code: 30,
                    is_extended: false,
                    is_pressed: true,
                    is_injected: false,
                    is_own: false,
                });
            },
            Duration::from_secs(2),
        );
        assert!(sent.is_ok());
        assert!(engine.settle_input(Duration::from_secs(2)));
        assert!(engine.table.key_pressed(30, false));
        runtime.shutdown(Duration::from_secs(2));
        let _ = fs::remove_dir_all(dir);
    }

    /// `test.read_outputs {since}` (13 S61): `next` marks the lists' ends; with it only what
    /// came after is answered. Fails on the old code: no `next`, and `since` was `bad_args`.
    #[test]
    fn read_outputs_answers_only_what_came_after_the_marker() {
        let mut answer = json!({
            "vjoy": {"1": {"changes": [1, 2, 3]}},
            "xbox": {},
            "keyboard": ["a", "b"],
            "mouse": [],
        });
        outputs_since(&mut answer, None);
        assert_eq!(
            answer["next"],
            json!({"keyboard": 2, "mouse": 0, "vjoy": {"1": 3}})
        );
        assert_eq!(answer["keyboard"], json!(["a", "b"]), "no since: all of it");
        let mut later = json!({
            "vjoy": {"1": {"changes": [1, 2, 3, 4]}},
            "xbox": {},
            "keyboard": ["a", "b", "c"],
            "mouse": ["m"],
        });
        outputs_since(&mut later, Some(&answer["next"]));
        assert_eq!(later["keyboard"], json!(["c"]));
        assert_eq!(later["mouse"], json!(["m"]));
        assert_eq!(later["vjoy"]["1"]["changes"], json!([4]));
        // A list shorter than its marker was reset since: all of it is new.
        let mut reset = json!({"vjoy": {}, "xbox": {}, "keyboard": ["z"], "mouse": []});
        outputs_since(&mut reset, Some(&later["next"]));
        assert_eq!(reset["keyboard"], json!(["z"]));

        let (runtime, engine, dir) = runtime_engine("outsince");
        let api = control_api(&engine, "test");
        let first = api.dispatch("test.read_outputs", Some(&json!({})));
        assert!(first["result"]["next"].is_object(), "{first}");
        let again = api.dispatch(
            "test.read_outputs",
            Some(&json!({"since": first["result"]["next"]})),
        );
        assert_eq!(again["ok"], json!(true), "{again}");
        runtime.shutdown(Duration::from_secs(2));
        let _ = fs::remove_dir_all(dir);
    }

    /// `test.plug {settle: true}` (13 S62): `settled` once the main thread ran what the plug
    /// queued; without `settle` the answer is as before. Fails on the old code: `settle` was
    /// an unknown argument (`bad_args`).
    #[test]
    fn plug_settles_on_the_main_thread_when_asked() {
        let (runtime, engine, dir) = runtime_engine("settle");
        let api = control_api(&engine, "test");
        let main = engine.main_thread();
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let running = Arc::clone(&stop);
        // The main thread's loop (the headless program's `main`): runs the queued jobs.
        let pump = std::thread::spawn(move || {
            while !running.load(Ordering::SeqCst) {
                main.wait(Duration::from_millis(20));
                main.run_pending();
            }
        });
        let plain = api.dispatch(
            "test.plug",
            Some(&json!({"name": "Plain", "axes": 1, "buttons": 1, "hats": 0})),
        );
        assert!(plain["result"].get("settled").is_none(), "{plain}");
        let settled = api.dispatch(
            "test.plug",
            Some(&json!({"name": "Settled", "axes": 1, "buttons": 1, "hats": 0, "settle": true})),
        );
        assert_eq!(settled["result"]["settled"], json!(true), "{settled}");
        stop.store(true, Ordering::SeqCst);
        let _ = pump.join();
        runtime.shutdown(Duration::from_secs(2));
        let _ = fs::remove_dir_all(dir);
    }
}
