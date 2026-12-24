// SPDX-License-Identifier: GPL-3.0-only

//! Test mode (spec 13 S32-S37): the program with fake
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
/// The longest a call waits for the input thread.
const INPUT_WAIT: Duration = Duration::from_secs(5);
/// How long `send_input` waits for playing macros to reach a wait.
const SETTLE_LIMIT: Duration = Duration::from_secs(2);
/// The longest run.start / run.stop / profile.load wait for the input thread.
const RUN_WAIT: Duration = Duration::from_secs(10);
/// Driver events the queue holds before it drops.
const QUEUE_CAPACITY: usize = 10_000;
/// The settings file, below the user folder.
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
/// The longest a gap between two presses of a key still counts as the key held down.
const REPEAT_GAP: Duration = Duration::from_millis(1200);

/// Whether test mode was asked for.
pub fn requested(args: &[String], env: Option<&str>) -> bool {
    args.iter().any(|a| a == FLAG) || env.is_some_and(|v| v.trim() == "1")
}

/// The GUID seed of the next `test.plug` stick (the Test Stick is 1).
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

/// A GUID as text: lower case, dashes, no braces.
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

/// Letters and digits only, upper case, so any GUID spelling matches.
fn norm(text: &str) -> String {
    text.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// One dill input as the program's event, its axis value calibrated by the stick's input
/// module (the input listener's joystick event and calibration).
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
    // The rows load as the file loader loads them: refused rows are skipped and logged.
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
    // The axis lookup over all 8 slots: a repeated index keeps its first place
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

mod drill_calls; // 13 S144: fire drills
#[cfg_attr(
    not(feature = "qt"),
    allow(
        dead_code,
        reason = "the program's test mode (`crate::shell::program`, feature qt) switches it on"
    )
)]
pub(crate) mod fake_bin; // W-13: test mode's Recycle Bin (never the real one) and `test.recycle_bin`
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
mod ssm_feeds_tests;
pub(crate) mod test_home; // TEST-HOME (13 S136, S137): `--test-home`, the marker check // SSM-GAPS: the engine's feeds into Screen Saver Mode // WIRE-6: what the Calibration, OSC Server and Feedback screens ask of the engine

mod calls; // `register_calls` and `control_api`: the test calls
mod engine_build; // `Engine::new`, `with`, `over`, `build`
mod engine_calls; // the control calls: run start/stop, profile load, `state`
mod engine_devices; // the engine as the runtime's parts
mod engine_input; // the work on the input thread
mod engine_parts; // accessors, rules checks, `shutdown`, the tracer
mod engine_pump; // the pump thread, hooks, and the plug/send/step/reset calls
mod engine_run; // stop and start of a Run
mod facts; // what Health and Search know
mod osc; // OSC Feedback, OSC's module file and script targets
#[cfg(test)]
pub(crate) mod tests;
#[cfg(feature = "qt")]
mod vjoy_snapshot; // the vJoy picker's one read of the driver

pub use calls::control_api;
pub(crate) use facts::EngineFacts;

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
    /// The kept answer to the ViGEmBus check over `xbox`, which the facts read (05, fix 2).
    xbox_state: Arc<crate::xbox_wiring::XboxBusState>,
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
    /// The input listener's streams (the joystick and keyboard events).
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
