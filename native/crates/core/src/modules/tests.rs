use super::*;
use crate::clock::VirtualClock;
use crate::run_scope::{HostTimer, TimerHost};
use serde_json::json;
use std::time::SystemTime;

const STICK: &str = "7e570001-0001-7e57-7e57-000000000001";

fn doc(value: Value) -> Map<String, Value> {
    value.as_object().cloned().unwrap()
}

fn write_module(folder: &Path, name: &str, module: Value, id: Option<&str>) {
    let dir = folder.join(name);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(MODULE_FILE), module.to_string()).unwrap();
    if let Some(id) = id {
        fs::write(
            dir.join(ID_FILE),
            json!({"format": 1, "id": id, "name": name}).to_string(),
        )
        .unwrap();
    }
}

fn temp_folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gremlin-modules-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn stick() -> ConnectedDevice {
    ConnectedDevice {
        guid: STICK.to_owned(),
        name: "Test Stick".to_owned(),
    }
}

// test_module_claim.py::test_read_claim_gives_clean_ids
#[test]
fn read_claim_gives_clean_ids() {
    let claim = Claim::read(&doc(json!({"claim": {
        "buttons": [3, "1", 3, -2, "x", 0],
        "axes": [2.0, 1],
        "hats": [],
        "keys": [30, 30, 65566],
        "friendly": {"button:3": " Fire "}
    }})));
    assert_eq!(claim.buttons, BTreeSet::from([1, 3]));
    assert_eq!(claim.axes, BTreeSet::from([1, 2]));
    assert_eq!(claim.keys, vec![30, 30, 65566]);
    assert_eq!(claim.friendly(Kind::Button, 3), "Fire");
    assert_eq!(claim.friendly(Kind::Button, 4), "");
}

// test_module_claim.py::test_missing_claim_reads_as_empty, test_keys_alone_are_not_empty
#[test]
fn missing_claim_reads_as_empty_and_keys_count() {
    assert!(Claim::read(&doc(json!({}))).is_empty());
    assert!(Claim::read(&doc(json!({"claim": "bad"}))).is_empty());
    assert!(!Claim::read(&doc(json!({"claim": {"keys": [30]}}))).is_empty());
}

// test_module_claim.py::test_allows_and_ids_by_kind, test_kind_of_input_types_and_names
#[test]
fn allows_and_kinds() {
    let claim = Claim::read(&doc(
        json!({"claim": {"buttons": [1], "axes": [2], "hats": [3]}}),
    ));
    assert!(claim.allows(Kind::Button, 1));
    assert!(!claim.allows(Kind::Button, 2));
    assert!(claim.allows(Kind::Axis, 2));
    assert!(claim.allows(Kind::Hat, 3));
    assert_eq!(claim.ids(Kind::Axis), BTreeSet::from([2]));
    assert_eq!(kind_of(InputType::JoystickHat), Some(Kind::Hat));
    assert_eq!(kind_of(InputType::Keyboard), Some(Kind::Key));
    assert_eq!(kind_of(InputType::Mouse), None);
}

// test_keyboard_gate.py (key id, claimed / unclaimed, no saved claim, bare scan codes)
#[test]
fn keyboard_claims() {
    assert_eq!(key_id(0x1D, true), 0x1001D);
    let claim = Claim::read(&doc(json!({"claim": {"keys": [key_id(30, false)]}})));
    assert!(claim_allows_key(Some(&claim), 30, false));
    assert!(!claim_allows_key(Some(&claim), 31, false));
    let none = Claim::read(&doc(json!({"claim": {"keys": []}})));
    assert!(claim_allows_key(Some(&none), 31, false));
    let chosen = Claim::read(&doc(json!({"claim": {"keys": [], "keysChosen": true}})));
    assert!(!claim_allows_key(Some(&chosen), 31, false));
    let bare = Claim::read(&doc(json!({"claim": {"keys": [30]}})));
    assert!(claim_allows_key(Some(&bare), 30, true));
}

fn entry(name: &str, id: &str) -> FolderEntry {
    FolderEntry {
        path: PathBuf::from(name),
        name: name.to_owned(),
        id: id.to_owned(),
        shown: String::new(),
    }
}

/// Fails on the old code: `numbered_folder_name` did not exist, so a stick whose folder is
/// "Pilot (2)" because another device has "Pilot" kept the plain name (02 S13).
#[test]
fn a_numbered_folder_names_its_stick_only_when_another_device_has_the_plain_name() {
    let one = "7E570001-0001-7E57-7E57-000000000001";
    let two = "7E570002-0002-7E57-7E57-000000000002";
    let both = [entry("Pilot", one), entry("Pilot (2)", two)];
    assert_eq!(
        numbered_folder_name(&both, two, "Pilot").as_deref(),
        Some("Pilot (2)")
    );
    // The first stick, and a stick with no folder, keep their names.
    assert_eq!(numbered_folder_name(&both, one, "Pilot"), None);
    assert_eq!(
        numbered_folder_name(&both, "7E57FFFF-0000-0000-0000-000000000000", "Pilot"),
        None
    );
    // Alone (02 S15): nothing else has the plain name, so the stick is not renamed here
    // (its stored twin name stays, 02 S16).
    assert_eq!(numbered_folder_name(&both[1..], two, "Pilot"), None);
    // A driver name that itself ends in "(2)", and an alias: not numbered again.
    let own = [entry("Gadget", one), entry("Gadget (2)", two)];
    assert_eq!(numbered_folder_name(&own, two, "Gadget (2)"), None);
    assert_eq!(numbered_folder_name(&both, two, "Throttle"), None);
    // Two folders already numbered keep their numbers.
    let three = [entry("Pilot", one), entry("Pilot (3)", two)];
    assert_eq!(
        numbered_folder_name(&three, two, "Pilot").as_deref(),
        Some("Pilot (3)")
    );
}

#[test]
fn guid_keys_compare_any_spelling() {
    assert_eq!(
        guid_key("{7E570001-0001-7E57-7E57-000000000001}"),
        guid_key(STICK)
    );
    assert_eq!(stored_guid_key(STICK), "7E57000100017E577E57000000000001");
}

#[test]
fn names_and_directions() {
    assert!(is_gremlin_xbox_name("Xbox 360 Controller"));
    assert!(is_gremlin_xbox_name("Xbox 360 2"));
    assert!(is_gremlin_xbox_name("xbox"));
    assert!(!is_gremlin_xbox_name("Xbox Wireless Controller"));
    assert!(is_output_name("vJoy 1"));
    assert_eq!(xbox_pad_of("Xbox 360 Controller"), 1);
    assert_eq!(xbox_pad_of("Xbox 360 3"), 3);
    assert_eq!(xbox_pad_of("Xbox pad 9"), 1);
    assert_eq!(vjoy_id_from_name("vJoy 1 (2)"), 1);
    assert_eq!(
        module_direction(&doc(json!({"direction": "Target"})), "x", "x"),
        Direction::Dest
    );
    assert_eq!(
        module_direction(&doc(json!({"device": "vJoy 2"})), "x", "x"),
        Direction::Dest
    );
    assert_eq!(
        module_direction(&doc(json!({})), "test_stick", "Test Stick"),
        Direction::Source
    );
}

// util.with_center_calibration / no_center_calibration; calibration.curve_problem
#[test]
fn curves_calibrate_as_python_does() {
    assert_eq!(default_calibration(0), 0.0);
    assert_eq!(default_calibration(32767), 1.0);
    assert_eq!(default_calibration(-32768), -1.0);
    assert_eq!(default_calibration(99_999), 1.0);
    let centre = Curve {
        low: -1000,
        center_low: -100,
        center_high: 100,
        high: 1000,
        with_center: true,
    };
    assert_eq!(centre.apply(50), 0.0);
    assert_eq!(centre.apply(-550), -0.5);
    assert_eq!(centre.apply(550), 0.5);
    let slider = Curve {
        low: 0,
        center_low: 0,
        center_high: 0,
        high: 1000,
        with_center: false,
    };
    assert_eq!(slider.apply(250), -0.5);
    assert_eq!(slider.apply(-5), -1.0);
    assert_eq!(
        Curve::from_value(&json!([10, 0, 0, 5, true])),
        None,
        "low not below high"
    );
    assert_eq!(Curve::from_value(&json!([0, 50, 10, 100, 1])), None);
    assert_eq!(
        Curve::from_value(&json!([0, 50, 10, 100, false])).map(|c| c.with_center),
        Some(false)
    );
    assert_eq!(Curve::from_value(&json!([0, 1, 2])), None);
}

// test_input_module_gate.py: claimed axis passes, unclaimed button dropped, dest vJoy
// never enters, OSC passes, unknown device dropped; test_logical_events_pass_gate.py.
#[test]
fn the_gate_passes_only_what_input_modules_claim() {
    let folder = temp_folder("gate");
    write_module(
        &folder,
        "Test Stick",
        json!({"device": "Test Stick", "direction": "source",
               "boundGuidLocal": stored_guid_key(STICK),
               "claim": {"buttons": [1], "axes": [1]}}),
        Some(&stored_guid_key(STICK)),
    );
    write_module(
        &folder,
        "vJoy 1",
        json!({"device": "vJoy 1", "direction": "dest",
               "boundGuidLocal": "7E570101-0101-7E57-7E57-010000000001",
               "claim": {"buttons": [1]}}),
        Some("name:vjoy_1"),
    );
    write_module(&folder, "cache", json!({"device": "Nope"}), None);
    let modules = read_modules(&folder);
    assert_eq!(modules.len(), 2);
    let sources = GateSources {
        sticks: vec![stick()],
        ..GateSources::default()
    };
    let gate = InputGate::build(&modules, &sources);
    let b = |n| InputId::Index(n);
    assert!(gate.allows(STICK, InputType::JoystickAxis, &b(1)));
    assert!(gate.allows(STICK, InputType::JoystickButton, &b(1)));
    assert!(!gate.allows(STICK, InputType::JoystickButton, &b(2)));
    assert!(!gate.allows(STICK, InputType::JoystickHat, &b(1)));
    let vjoy = "7e570101-0101-7e57-7e57-010000000001";
    assert!(!gate.allows(vjoy, InputType::JoystickButton, &b(1)));
    assert!(gate.allows(UUID_OSC, InputType::JoystickButton, &b(9)));
    assert!(gate.allows(UUID_LOGICAL_DEVICE, InputType::JoystickAxis, &b(4)));
    assert!(!gate.allows(
        "12345678-0000-0000-0000-000000000000",
        InputType::JoystickButton,
        &b(1)
    ));
    assert!(!gate.allows("", InputType::JoystickButton, &b(1)));
    // A vJoy read back as an input passes unfiltered.
    let read_back = InputGate::build(
        &modules,
        &GateSources {
            sticks: vec![stick()],
            vjoys: vec![(1, vjoy.to_owned())],
            vjoy_as_input: BTreeSet::from([1]),
            ..GateSources::default()
        },
    );
    assert!(read_back.allows(vjoy, InputType::JoystickButton, &b(7)));
    let _ = fs::remove_dir_all(&folder);
}

// runtime._bind_live_physical: a connected stick found by its folder's name when its id
// is new; none found, nothing passes.
#[test]
fn a_stick_with_a_new_id_finds_its_folder_by_name() {
    let folder = temp_folder("by-name");
    write_module(
        &folder,
        "Test Stick",
        json!({"device": "Test Stick", "claim": {"buttons": [2]}}),
        None,
    );
    let modules = read_modules(&folder);
    let gate = InputGate::build(
        &modules,
        &GateSources {
            sticks: vec![stick()],
            ..GateSources::default()
        },
    );
    assert!(gate.allows(STICK, InputType::JoystickButton, &InputId::Index(2)));
    let other = InputGate::build(
        &modules,
        &GateSources {
            sticks: vec![ConnectedDevice {
                guid: STICK.into(),
                name: "Other".into(),
            }],
            ..GateSources::default()
        },
    );
    assert!(!other.allows(STICK, InputType::JoystickButton, &InputId::Index(2)));
    let _ = fs::remove_dir_all(&folder);
}

// calibration.values_for_device: the module file wins, else the fallback, else default;
// Keyboard / OSC files are not calibrated.
#[test]
fn calibration_comes_from_the_sticks_input_module() {
    let folder = temp_folder("calibration");
    write_module(
        &folder,
        "Test Stick",
        json!({"device": "Test Stick", "boundGuidLocal": stored_guid_key(STICK),
               "calibration": {"1": [-1000, -100, 100, 1000, true], "2": [5, 0, 0, 1, true]}}),
        Some(&stored_guid_key(STICK)),
    );
    let modules = read_modules(&folder);
    let fallback: CalibrationFallback = Arc::new(|_, axis| {
        (axis == 3).then_some(Curve {
            low: 0,
            center_low: 0,
            center_high: 0,
            high: 100,
            with_center: false,
        })
    });
    let curves = Calibrations::build(&modules, &[stick()], Some(fallback));
    assert_eq!(curves.apply(STICK, 1, 550), 0.5);
    // A bad curve in the file is dropped: the default.
    assert_eq!(curves.apply(STICK, 2, 32767), 1.0);
    assert_eq!(curves.apply(STICK, 3, 75), 0.5);
    assert_eq!(curves.apply(STICK, 4, -32768), -1.0);
    let inputs = InputModules::new();
    inputs.reload(
        &folder,
        &GateSources {
            sticks: vec![stick()],
            ..GateSources::default()
        },
        None,
    );
    assert_eq!(inputs.calibrate(STICK, 1, -550), -0.5);
    let _ = fs::remove_dir_all(&folder);
}

// ---- Output module ----

#[derive(Default)]
struct FakeDevices {
    held: Mutex<BTreeSet<u32>>,
    busy: Mutex<BTreeSet<u32>>,
    writes: Mutex<Vec<(u32, VJoyWrite)>>,
    refreshed: Mutex<Vec<u32>>,
    acquired: Mutex<u32>,
    /// Turned off in the vJoy configuration tool: the device list still has them.
    driver_off: Mutex<BTreeSet<u32>>,
    taken: Mutex<BTreeSet<u32>>,
    /// The driver fails: opening and writing give this error.
    failing: Mutex<Option<String>>,
}

impl VJoyDevices for FakeDevices {
    fn owned(&self, vjoy_id: u32) -> bool {
        !lock(&self.taken).contains(&vjoy_id)
    }
    fn listed(&self, vjoy_id: u32) -> bool {
        vjoy_id <= 2 && !lock(&self.driver_off).contains(&vjoy_id)
    }
    fn in_device_list(&self, vjoy_id: u32) -> bool {
        vjoy_id <= 2
    }
    /// Axes 1, 2 and 6 (sparse).
    fn axis_at(&self, _: u32, linear_index: u32) -> Option<u32> {
        [1, 2, 6]
            .get(usize::try_from(linear_index).ok()?.checked_sub(1)?)
            .copied()
    }
    fn vjoy_of_guid(&self, _: &str) -> Option<u32> {
        None
    }
    fn acquire(&self, vjoy_id: u32) -> Result<(), OpenError> {
        if lock(&self.busy).contains(&vjoy_id) {
            return Err(OpenError::Busy("busy".into()));
        }
        let failing = lock(&self.failing).clone();
        if let Some(text) = failing {
            return Err(OpenError::Failed(text));
        }
        *lock(&self.acquired) += 1;
        lock(&self.held).insert(vjoy_id);
        Ok(())
    }
    fn relinquish(&self, vjoy_id: u32) {
        lock(&self.held).remove(&vjoy_id);
    }
    fn has(&self, _: u32, kind: Kind, id: u32) -> bool {
        kind != Kind::Hat || id <= 2
    }
    fn write(&self, vjoy_id: u32, write: VJoyWrite) -> Result<(), String> {
        let failing = lock(&self.failing).clone();
        if let Some(text) = failing {
            return Err(text);
        }
        lock(&self.writes).push((vjoy_id, write));
        Ok(())
    }
    fn value(&self, vjoy_id: u32, _: Kind, id: u32) -> Option<InputValue> {
        lock(&self.writes).iter().rev().find_map(|(v, w)| match w {
            VJoyWrite::Button(n, p) if *v == vjoy_id && *n == id => Some(InputValue::Button(*p)),
            _ => None,
        })
    }
    fn held_elsewhere(&self, vjoy_id: u32) -> bool {
        lock(&self.busy).contains(&vjoy_id) && !lock(&self.held).contains(&vjoy_id)
    }
    fn refresh(&self, vjoy_id: u32) -> Result<(), String> {
        lock(&self.refreshed).push(vjoy_id);
        Ok(())
    }
}

#[derive(Default)]
struct FakePads {
    sent: Mutex<Vec<(u32, XboxTarget)>>,
    plugged: Mutex<BTreeSet<u32>>,
    /// The index the bus answers for a plugged pad (`None`: the n-th plugged pad's n).
    index: Mutex<Option<u32>>,
}

impl XboxPads for FakePads {
    fn apply(&self, pad_id: u32, target: XboxTarget, _: XboxValue) -> Result<(), String> {
        lock(&self.plugged).insert(pad_id);
        lock(&self.sent).push((pad_id, target));
        Ok(())
    }
    fn plugged(&self) -> Vec<u32> {
        lock(&self.plugged).iter().copied().collect()
    }
    fn user_index(&self, pad_id: u32) -> Option<u32> {
        let plugged = lock(&self.plugged);
        let at = plugged.iter().position(|&p| p == pad_id)?;
        Some((*lock(&self.index)).unwrap_or(at as u32))
    }
    fn remove_all(&self) {
        lock(&self.plugged).clear();
    }
}

/// Run timers that only remember their delays (the keep-alive's checks are called by
/// hand).
#[derive(Default)]
struct Host {
    delays: Mutex<Vec<Duration>>,
    clock: Option<Arc<dyn Clock>>,
}

struct NoTimer;
impl HostTimer for NoTimer {
    fn cancel(&self) {}
}

impl TimerHost for Host {
    fn schedule(
        &self,
        _: &str,
        delay: Duration,
        _: Box<dyn FnOnce() + Send>,
    ) -> Box<dyn HostTimer> {
        lock(&self.delays).push(delay);
        Box::new(NoTimer)
    }
    fn clock(&self) -> Arc<dyn Clock> {
        self.clock.clone().unwrap()
    }
}

struct Rig {
    module: OutputModule,
    devices: Arc<FakeDevices>,
    pads: Arc<FakePads>,
    clock: VirtualClock,
    host: Arc<Host>,
    scope: RunScope,
    folder: PathBuf,
}

fn rig(tag: &str) -> Rig {
    let folder = temp_folder(tag);
    write_module(
        &folder,
        "vJoy 1",
        json!({"device": "vJoy 1", "direction": "dest",
               "claim": {"buttons": [1, 2], "axes": [1], "hats": [1, 5]}}),
        Some("name:vjoy_1"),
    );
    write_module(
        &folder,
        "vJoy 2",
        json!({"device": "vJoy 2", "direction": "dest", "claim": {}}),
        Some("name:vjoy_2"),
    );
    let clock = VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::from_secs(1000));
    let devices = Arc::new(FakeDevices::default());
    let pads = Arc::new(FakePads::default());
    let module = OutputModule::new(
        devices.clone(),
        pads.clone(),
        Arc::new(clock.clone()),
        &folder,
    );
    let host = Arc::new(Host {
        delays: Mutex::default(),
        clock: Some(Arc::new(clock.clone())),
    });
    let scope = RunScope::new();
    scope.set_host(host.clone());
    Rig {
        module,
        devices,
        pads,
        clock,
        host,
        scope,
        folder,
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

// test_output_guards.py: a vJoy write after Stop sends nothing; during a Run it is
// sent; an Xbox write after Stop plugs no pad, during a Run reaches it.
#[test]
fn nothing_is_sent_while_stopped() {
    let mut r = rig("stopped");
    assert!(!r.module.write_vjoy(1, VJoyWrite::Button(1, true)));
    assert!(!r
        .module
        .write_xbox(1, XboxTarget::A, XboxValue::Button(true)));
    assert!(lock(&r.devices.writes).is_empty());
    assert!(r.pads.plugged().is_empty());
    assert_eq!(r.module.run_started(r.scope.clone()), vec![1]);
    assert!(r.module.write_vjoy(1, VJoyWrite::Button(1, true)));
    assert!(r
        .module
        .write_xbox(1, XboxTarget::A, XboxValue::Button(true)));
    assert_eq!(lock(&r.devices.writes).len(), 1);
    assert_eq!(r.pads.plugged(), vec![1]);
    r.module.run_stopped();
    assert!(!r.module.vjoy_held(1));
    assert!(lock(&r.devices.held).is_empty());
    assert!(r.pads.plugged().is_empty());
    assert!(!r.module.write_vjoy(1, VJoyWrite::Button(1, true)));
}

// G6 (03 S41): Home's card says "vJoy in use by another program" from the driver's answer
// and only for a device the program does not hold itself. Fails on old code: the world
// answered false for every id (`vjoy_in_use_elsewhere` had no owner here).
#[test]
fn a_vjoy_another_program_holds_is_told_by_the_output_module() {
    let r = rig("elsewhere");
    assert!(!r.module.vjoy_in_use_elsewhere(1));
    lock(&r.devices.busy).insert(1);
    assert!(r.module.vjoy_in_use_elsewhere(1));
    assert!(!r.module.vjoy_in_use_elsewhere(2));
}

// G6: the claimed controls of a held vJoy, axes then buttons, as `output.vjoy_state`
// reads them; nothing for a device the program does not hold. Fails on old code: the
// world's `vjoy_state` answered null for every device.
#[test]
fn the_claimed_values_of_a_held_vjoy_are_read_axes_then_buttons() {
    let mut r = rig("state");
    let claim = Claim {
        buttons: [1, 2].into(),
        axes: [1].into(),
        ..Claim::default()
    };
    assert!(r.module.vjoy_state(1, &claim).is_empty());
    assert_eq!(r.module.run_started(r.scope.clone()), vec![1]);
    assert!(r.module.write_vjoy(1, VJoyWrite::Button(2, true)));
    assert_eq!(
        r.module.vjoy_state(1, &claim),
        vec![
            (Kind::Axis, 1, 0.0),
            (Kind::Button, 1, 0.0),
            (Kind::Button, 2, 1.0)
        ]
    );
    r.module.run_stopped();
    assert!(r.module.vjoy_state(1, &claim).is_empty());
}

// S153: a press and release between two reads is reported once, then cleared; a hat is
// reported by number; nothing for a vJoy not held. Fails on old code: `vjoy_taps` did
// not exist (and nothing marked presses), so the viewer saw only the value at the poll.
#[test]
fn a_quick_tap_between_two_reads_is_reported_once_then_cleared() {
    let mut r = rig("taps");
    assert!(r.module.vjoy_taps(1).is_empty());
    assert_eq!(r.module.run_started(r.scope.clone()), vec![1]);
    assert!(r.module.write_vjoy(1, VJoyWrite::Button(2, true)));
    assert!(r.module.write_vjoy(1, VJoyWrite::Button(2, false)));
    assert_eq!(r.module.vjoy_taps(1), vec![(Kind::Button, 2)]);
    assert!(r.module.vjoy_taps(1).is_empty());
    // A release alone marks nothing.
    assert!(r.module.write_vjoy(1, VJoyWrite::Button(1, false)));
    assert!(r.module.vjoy_taps(1).is_empty());
}

#[test]
fn a_hat_tap_is_reported_by_hat_number_and_a_vjoy_not_held_has_none() {
    let mut r = rig("taps_hat");
    assert_eq!(r.module.run_started(r.scope.clone()), vec![1]);
    r.module
        .write_vjoy(1, VJoyWrite::Hat(1, HatDirection::North));
    r.module
        .write_vjoy(1, VJoyWrite::Hat(1, HatDirection::Center));
    assert!(r.module.write_vjoy(1, VJoyWrite::Button(1, true)));
    assert_eq!(
        r.module.vjoy_taps(1),
        vec![(Kind::Button, 1), (Kind::Hat, 1)]
    );
    assert!(r.module.vjoy_taps(2).is_empty());
    r.module.write_vjoy(1, VJoyWrite::Button(1, true));
    r.module.run_stopped();
    assert!(r.module.vjoy_taps(1).is_empty());
}

// G6: `gate.dest_last_change`: a button that went on first, then an axis that moved more
// than 0.04; nothing while either state is empty (the first poll). Fails on old code: the
// world answered None always, so a card's last line never named an output change.
#[test]
fn the_last_change_of_an_output_is_the_first_button_on_else_the_first_axis_moved() {
    let before = [(Kind::Axis, 1, 0.0), (Kind::Button, 1, 0.0)];
    assert_eq!(dest_last_change(&[], &before), None);
    assert_eq!(dest_last_change(&before, &[]), None);
    let both = [(Kind::Axis, 1, 0.5), (Kind::Button, 1, 1.0)];
    assert_eq!(dest_last_change(&before, &both), Some((Kind::Button, 1)));
    let axis = [(Kind::Axis, 1, 0.5), (Kind::Button, 1, 0.0)];
    assert_eq!(dest_last_change(&before, &axis), Some((Kind::Axis, 1)));
    // Within the 0.04 step, or a button already on: no change.
    let small = [(Kind::Axis, 1, 0.04), (Kind::Button, 1, 0.0)];
    assert_eq!(dest_last_change(&before, &small), None);
    let held = [(Kind::Axis, 1, 0.0), (Kind::Button, 1, 1.0)];
    assert_eq!(dest_last_change(&held, &held), None);
    // A button missing from the old state counts as off; an axis missing is skipped.
    assert_eq!(
        dest_last_change(
            &[(Kind::Axis, 1, 0.0)],
            &[(Kind::Axis, 1, 0.0), (Kind::Button, 3, 1.0)]
        ),
        Some((Kind::Button, 3))
    );
    assert_eq!(
        dest_last_change(&[(Kind::Button, 1, 0.0)], &[(Kind::Axis, 1, 0.9)]),
        None
    );
}

// output.xbox_slot (02 S105, S106): the bus's 0-based user index plus 1; nothing for a pad
// that is not plugged in, and nothing for an index outside 0 to 3; asking never plugs.
#[test]
fn xbox_slot_is_the_bus_index_plus_one() {
    let mut r = rig("xbox-slot");
    assert_eq!(r.module.xbox_slot(1), None);
    assert!(r.pads.plugged().is_empty());
    assert_eq!(r.module.run_started(r.scope.clone()), vec![1]);
    assert!(r
        .module
        .write_xbox(1, XboxTarget::A, XboxValue::Button(true)));
    assert_eq!(r.module.xbox_slot(1), Some(1));
    assert_eq!(r.module.xbox_slot(2), None);
    *lock(&r.pads.index) = Some(3);
    assert_eq!(r.module.xbox_slot(1), Some(4));
    *lock(&r.pads.index) = Some(4);
    assert_eq!(r.module.xbox_slot(1), None);
    assert_eq!(r.pads.plugged(), vec![1]);
}

// output.reset_vjoy (the device list, when the vJoy devices changed): every held vJoy
// is released; the Xbox pads stay plugged in.
#[test]
fn reset_vjoy_releases_vjoy_only() {
    let mut r = rig("reset-vjoy");
    assert_eq!(r.module.run_started(r.scope.clone()), vec![1]);
    assert!(r
        .module
        .write_xbox(1, XboxTarget::A, XboxValue::Button(true)));
    r.module.reset_vjoy();
    assert!(!r.module.vjoy_held(1));
    assert!(lock(&r.devices.held).is_empty());
    assert_eq!(r.pads.plugged(), vec![1]);
    assert!(r.module.keep_alive_armed().is_empty());
}

// output._passes / S106: unclaimed outputs are blocked; a device with no claim is not
// opened at Run start; a control the device lacks is missing.
#[test]
fn only_claimed_outputs_are_written() {
    let r = rig("claims");
    r.module.run_started(r.scope.clone());
    assert!(!r.module.vjoy_held(2), "vJoy 2 claims nothing: not opened");
    assert_eq!(
        r.module.write_vjoy_outcome(1, VJoyWrite::Button(3, true)),
        WriteOutcome::NotClaimed
    );
    assert_eq!(
        r.module.write_vjoy_outcome(1, VJoyWrite::Axis(1, 0.5)),
        WriteOutcome::Written
    );
    assert!(matches!(
        r.module
            .write_vjoy_outcome(1, VJoyWrite::Hat(5, HatDirection::North)),
        WriteOutcome::Missing(_)
    ));
    assert!(matches!(
        r.module.write_vjoy_outcome(3, VJoyWrite::Button(1, true)),
        WriteOutcome::NotClaimed
    ));
    assert_eq!(r.module.vjoy_module_name(1), "vJoy 1");
}

// output.vjoy_value: neutral when unclaimed or not held; a read never opens a device.
#[test]
fn reads_never_open_a_device() {
    let mut r = rig("reads");
    assert_eq!(
        r.module.vjoy_value(1, InputType::JoystickButton, 1),
        InputValue::Button(false)
    );
    assert_eq!(*lock(&r.devices.acquired), 0);
    r.module.run_started(r.scope.clone());
    r.module.write_vjoy(1, VJoyWrite::Button(1, true));
    assert_eq!(
        r.module.vjoy_value(1, InputType::JoystickButton, 1),
        InputValue::Button(true)
    );
    assert_eq!(
        r.module.vjoy_value(1, InputType::JoystickAxis, 4),
        InputValue::Axis(0.0)
    );
}

// output.vjoy_lost: only a device the program opened and no longer owns; one not
// opened yet is not lost (05 S83).
#[test]
fn a_vjoy_is_lost_only_after_it_was_opened_and_taken() {
    let mut r = rig("lost");
    lock(&r.devices.taken).insert(1);
    assert!(!r.module.vjoy_lost(1));
    r.module.run_started(r.scope.clone());
    r.module.write_vjoy(1, VJoyWrite::Button(1, true));
    assert!(r.module.vjoy_lost(1));
    lock(&r.devices.taken).clear();
    assert!(!r.module.vjoy_lost(1));
}

// output._open_vjoy: a busy device is retried every 3 s, not on every write.
#[test]
fn a_busy_vjoy_is_tried_again_after_a_few_seconds() {
    let mut r = rig("busy");
    lock(&r.devices.busy).insert(1);
    assert!(r.module.run_started(r.scope.clone()).is_empty());
    assert!(r.module.vjoy_busy_told(1));
    lock(&r.devices.busy).clear();
    assert!(!r.module.write_vjoy(1, VJoyWrite::Button(1, true)));
    r.clock.step(Duration::from_secs(3));
    assert!(r.module.write_vjoy(1, VJoyWrite::Button(1, true)));
}

// test_xbox_pads.py::test_only_pads_that_are_on_are_sent_to
#[test]
fn only_pads_that_are_on_are_sent_to() {
    let mut r = rig("pads");
    r.module.run_started(r.scope.clone());
    assert_eq!(r.module.xbox_pads_on(), vec![1]);
    assert!(!r
        .module
        .write_xbox(2, XboxTarget::A, XboxValue::Button(true)));
    write_module(
        &r.folder,
        "Xbox 360 2",
        json!({"device": "Xbox 360 2", "direction": "dest"}),
        None,
    );
    r.module.refresh();
    assert_eq!(r.module.xbox_pads_on(), vec![1, 2]);
    assert!(r
        .module
        .write_xbox(2, XboxTarget::A, XboxValue::Button(true)));
}

// output.xbox_pad_label (the "Not sent: <pad> is off in Xbox Setup" line names the pad
// so): the pad's Xbox output module's name, else its name to be.
#[test]
fn a_pad_is_named_by_its_module_else_by_its_name_to_be() {
    let r = rig("pad-label");
    assert_eq!(r.module.xbox_pad_label(1), "Xbox 360 Controller");
    assert_eq!(r.module.xbox_pad_label(3), "Xbox 360 3");
    write_module(
        &r.folder,
        "Xbox Pad 2",
        json!({"device": "Xbox Pad 2", "direction": "dest"}),
        None,
    );
    r.module.refresh();
    assert_eq!(r.module.xbox_pad_label(2), "Xbox Pad 2");
    assert_eq!(r.module.xbox_pads_on(), vec![1, 2]);
}

// test_vjoy_keep_alive_option.py: off arms nothing and never resets; on, an idle held
// vJoy is reset after 60 s; the option applies at the next Run.
#[test]
fn the_keep_alive_follows_the_option() {
    let r = rig("keep-off");
    r.module.run_started(r.scope.clone());
    assert!(r.module.keep_alive_armed().is_empty());
    assert!(lock(&r.host.delays).is_empty());
    r.module.set_keep_alive(true);
    assert!(
        r.module.keep_alive_armed().is_empty(),
        "applies at the next Run"
    );
    r.module.run_stopped();
    r.scope.stop();
    r.scope.begin();
    r.module.run_started(r.scope.clone());
    assert_eq!(r.module.keep_alive_armed(), vec![1]);
    assert_eq!(*lock(&r.host.delays), vec![KEEP_ALIVE]);
}

#[test]
fn an_idle_held_vjoy_is_reset_after_60_s() {
    let mut r = rig("keep-on");
    r.module.set_keep_alive(true);
    r.module.run_started(r.scope.clone());
    let token = lock(&r.module.state).keep_alive[&1].0;
    // Written 20 s in: the check at 60 s waits until 60 s after that write.
    r.clock.step(Duration::from_secs(20));
    r.module.write_vjoy(1, VJoyWrite::Button(1, true));
    r.clock.step(Duration::from_secs(40));
    r.module.keep_alive_check(1, token);
    assert!(lock(&r.devices.refreshed).is_empty());
    assert_eq!(lock(&r.host.delays)[1], Duration::from_secs(20));
    let token = lock(&r.module.state).keep_alive[&1].0;
    r.clock.step(Duration::from_secs(20));
    r.module.keep_alive_check(1, token);
    assert_eq!(*lock(&r.devices.refreshed), vec![1]);
    assert_eq!(lock(&r.host.delays)[2], KEEP_ALIVE);
    assert_eq!(r.module.last_write_age(), Some(Duration::ZERO));
    // Released: the check arms nothing more.
    let token = lock(&r.module.state).keep_alive[&1].0;
    r.module.run_stopped();
    r.module.keep_alive_check(1, token);
    assert_eq!(lock(&r.host.delays).len(), 3);
    assert!(r.module.keep_alive_armed().is_empty());
}

// ---- Device folder lookup (store.device_dir) ----

const OTHER: &str = "11111111-a8f5-11f1-8003-444553540000";

fn put_folder(base: &Path, folder: &str, id: &str, shown: &str, module: Option<Value>) {
    let dir = base.join(folder);
    fs::create_dir_all(&dir).unwrap();
    if !id.is_empty() {
        fs::write(
            dir.join(ID_FILE),
            json!({"format": 1, "id": id, "name": shown}).to_string(),
        )
        .unwrap();
    }
    if let Some(module) = module {
        fs::write(dir.join(MODULE_FILE), module.to_string()).unwrap();
    }
}

fn dir_name(found: DeviceDir<'_>) -> String {
    match found {
        DeviceDir::Existing(f) => f.name.clone(),
        DeviceDir::New(name) => format!("(new) {name}"),
    }
}

fn connected(name: &str, guid: &str) -> ConnectedDevice {
    ConnectedDevice {
        guid: guid.to_owned(),
        name: name.to_owned(),
    }
}

/// Stores a stick's real numbers in a folder's id file, as the program does.
fn store_controls(base: &Path, folder: &str, id: &str, shown: &str, counts: (u64, u64, u64)) {
    fs::write(
        base.join(folder).join(ID_FILE),
        json!({"format": 1, "id": id, "name": shown,
               "controls": {"buttons": counts.0, "axes": counts.1, "hats": counts.2}})
        .to_string(),
    )
    .unwrap();
}

fn dir_for(base: &Path, ctx: &DeviceContext, name: &str, guid: &str) -> String {
    dir_name(find_device_dir(&read_folders(base), ctx, name, guid))
}

/// 03 S151: the controls of a stick that isn't plugged in, from its folder. The stored axis
/// ids win; without them the list is whole only when no other axes are possible; with no
/// numbers at all it is what the module file ticks and names, never more.
#[test]
fn an_unplugged_sticks_controls_come_from_its_folder() {
    let base = temp_folder("known");
    let a = stored_guid_key(STICK);
    let doc = json!({"device": "Stick", "claim": {"buttons": [1, 4], "axes": [1, 7],
                     "hats": [], "friendly": {"button:9": "Eject"}}});
    put_folder(&base, "Stick", &a, "Stick", Some(doc));
    let folder = base.join("Stick");
    let only = known_controls(&folder);
    assert_eq!(
        (only.axes, only.buttons, only.hats, only.complete),
        (vec![1, 7], vec![1, 4, 9], vec![], false)
    );
    // Three axes, two ticked: which the third is isn't known.
    store_controls(&base, "Stick", &a, "Stick", (12, 3, 1));
    let part = known_controls(&folder);
    assert_eq!((part.axes, part.complete), (vec![1, 7], false));
    assert_eq!((part.buttons.len(), part.hats), (12, vec![1]));
    // As many as are ticked, or all eight: no doubt.
    store_controls(&base, "Stick", &a, "Stick", (12, 2, 1));
    assert_eq!(
        known_controls(&folder),
        KnownControls::full(vec![1, 7], 12, 1)
    );
    store_controls(&base, "Stick", &a, "Stick", (12, 8, 1));
    assert_eq!(
        known_controls(&folder),
        KnownControls::full((1..=8).collect(), 12, 1)
    );
    // Stored ids.
    fs::write(
        folder.join(ID_FILE),
        json!({"format": 1, "id": a, "name": "Stick", "controls":
               {"buttons": 12, "axes": 3, "hats": 1, "axisIds": [1, 2, 7]}})
        .to_string(),
    )
    .unwrap();
    assert_eq!(
        known_controls(&folder),
        KnownControls::full(vec![1, 2, 7], 12, 1)
    );
    // A ticked or named control the stored numbers leave out is listed all the same.
    store_controls(&base, "Stick", &a, "Stick", (3, 8, 1));
    assert_eq!(known_controls(&folder).buttons, vec![1, 2, 3, 4, 9]);
}

/// 03 S150: an edit of a stick that isn't plugged in never goes to the folder of a connected
/// stick of the same name: by the numbered name its windows use, and by the plain name with
/// its twin name kept.
#[test]
fn an_unplugged_twins_folder_is_never_the_connected_twins() {
    let base = temp_folder("dir-off-twin");
    let here = stored_guid_key(STICK);
    let away = stored_guid_key(OTHER);
    let doc = || Some(json!({"device": "Pilot", "claim": {"buttons": [1]}}));
    put_folder(&base, "Pilot", &here, "Pilot", doc());
    put_folder(&base, "Pilot (2)", &away, "Pilot (2)", doc());
    let mut ctx = DeviceContext {
        sticks: vec![connected("Pilot", &here)],
        ..DeviceContext::default()
    };
    assert_eq!(dir_for(&base, &ctx, "Pilot (2)", &away), "Pilot (2)");
    let folders = read_folders(&base);
    assert_eq!(
        numbered_folder_name(&folders, &away, "Pilot").as_deref(),
        Some("Pilot (2)")
    );
    ctx.twins.insert(away.clone(), "Pilot (2)".into());
    assert_eq!(dir_for(&base, &ctx, "Pilot (2)", &away), "Pilot (2)");
    assert_eq!(dir_for(&base, &ctx, "Pilot", &away), "Pilot (2)");
}

/// GC-MODULES-2-1 (list 10, 03 S109), through `find_device_dir`: a stick with a new id takes
/// a folder by its name only when the folder's own stick is unplugged and its real numbers
/// of buttons, axes and hats are the same; a folder that stored none is refused only for a
/// control it claims or names that the stick doesn't have.
#[test]
fn a_folder_of_another_stick_is_taken_by_name_only_when_it_fits() {
    let base = temp_folder("dir-fits");
    let a = stored_guid_key(STICK);
    let new = stored_guid_key(OTHER);
    // The leftover folder of a 64-button stick, with its numbers stored.
    let big =
        json!({"device": "Test Stick", "claim": {"buttons": [1, 64], "axes": [1], "hats": []}});
    put_folder(&base, "Test Stick", &a, "Test Stick", Some(big));
    store_controls(&base, "Test Stick", &a, "Test Stick", (64, 6, 2));
    let mut ctx = DeviceContext {
        sticks: vec![connected("Test Stick", &new)],
        ..DeviceContext::default()
    };
    // A new 4-button stick of the same name: not its folder.
    ctx.counts.insert(guid_key(&new), (4, 1, 0));
    assert_eq!(
        dir_for(&base, &ctx, "Test Stick", &new),
        "(new) Test Stick (2)"
    );
    // A new 64-button stick: the same numbers take the folder.
    ctx.counts.insert(guid_key(&new), (64, 6, 2));
    assert_eq!(dir_for(&base, &ctx, "Test Stick", &new), "Test Stick");
    // The folder's own stick plugged in: never taken, whatever the numbers.
    ctx.sticks.push(connected("Test Stick", &a));
    assert_eq!(
        dir_for(&base, &ctx, "Test Stick", &new),
        "(new) Test Stick (2)"
    );
}

/// The same stick comes back with a new id and the user had unticked controls in its
/// module file: its numbers are the stored ones, so it keeps its folder.
#[test]
fn a_stick_with_a_new_id_and_unticked_controls_keeps_its_folder() {
    let base = temp_folder("dir-unticked");
    let a = stored_guid_key(STICK);
    let new = stored_guid_key(OTHER);
    let few =
        json!({"device": "Test Stick", "claim": {"buttons": [1, 2], "axes": [1], "hats": []}});
    put_folder(&base, "Test Stick", &a, "Test Stick", Some(few));
    store_controls(&base, "Test Stick", &a, "Test Stick", (12, 4, 1));
    let mut ctx = DeviceContext {
        sticks: vec![connected("Test Stick", &new)],
        ..DeviceContext::default()
    };
    ctx.counts.insert(guid_key(&new), (12, 4, 1));
    assert_eq!(dir_for(&base, &ctx, "Test Stick", &new), "Test Stick");
}

/// Two identical sticks plugged in: the second one doesn't take the first one's folder.
#[test]
fn two_identical_sticks_each_get_their_own_folder() {
    let base = temp_folder("dir-identical");
    let a = stored_guid_key(STICK);
    let b = stored_guid_key(OTHER);
    put_folder(&base, "Test Stick", &a, "Test Stick", None);
    store_controls(&base, "Test Stick", &a, "Test Stick", (12, 4, 1));
    let mut ctx = DeviceContext {
        sticks: vec![connected("Test Stick", &a), connected("Test Stick", &b)],
        ..DeviceContext::default()
    };
    ctx.counts.insert(guid_key(&a), (12, 4, 1));
    ctx.counts.insert(guid_key(&b), (12, 4, 1));
    assert_eq!(dir_for(&base, &ctx, "Test Stick", &a), "Test Stick");
    assert_eq!(
        dir_for(&base, &ctx, "Test Stick", &b),
        "(new) Test Stick (2)"
    );
}

/// A folder that stored no numbers: it fits unless it claims or names a control the stick
/// doesn't have; one with no id of its own always fits; a stick whose numbers aren't known
/// can't contradict.
#[test]
fn a_folder_without_stored_numbers_is_refused_only_for_a_missing_control() {
    let base = temp_folder("dir-claims");
    let a = stored_guid_key(STICK);
    let new = stored_guid_key(OTHER);
    let claim = json!({"device": "Test Stick", "claim": {"buttons": [1, 64]}});
    put_folder(&base, "Test Stick", &a, "Test Stick", Some(claim));
    put_folder(
        &base,
        "Named",
        &stored_guid_key(UUID_OSC),
        "Named",
        Some(json!({"claim": {"friendly": {"hat:2": "Top"}}})),
    );
    put_folder(&base, "Idless", "", "Idless", None);
    let folders = read_folders(&base);
    let by = |name: &str| folders.iter().find(|f| f.name == name).unwrap();
    let mut ctx = DeviceContext::default();
    ctx.counts.insert(guid_key(&new), (4, 1, 1));
    assert!(
        !fits_stick(by("Test Stick"), &ctx, &new),
        "claims Button 64"
    );
    assert!(!fits_stick(by("Named"), &ctx, &new), "names Hat 2");
    assert!(fits_stick(by("Idless"), &ctx, &new));
    ctx.counts.insert(guid_key(&new), (64, 1, 2));
    assert!(fits_stick(by("Test Stick"), &ctx, &new));
    assert!(fits_stick(by("Named"), &ctx, &new));
    assert!(fits_stick(
        by("Test Stick"),
        &DeviceContext::default(),
        &new
    ));
}

// test_module_lookup_device_first.py: renamed_device_finds_its_folder_by_id,
// stale_id_does_not_pull_in_another_devices_folder,
// no_id_match_falls_back_to_the_shown_name,
// a_folder_of_the_name_holding_another_id_is_not_taken.
#[test]
fn a_devices_folder_is_found_by_its_id_then_its_name() {
    let base = temp_folder("dir-first");
    let a = stored_guid_key(STICK);
    let b = stored_guid_key(OTHER);
    put_folder(&base, "VKB EVO OT L", &a, "VKB EVO OT L", None);
    let folders = read_folders(&base);
    let none = DeviceContext::default();
    // Saved under the old name; Windows now reports a new name.
    assert_eq!(
        dir_name(find_device_dir(
            &folders,
            &none,
            "VKBsim Gladiator EVO OT L",
            &a
        )),
        "VKB EVO OT L"
    );
    fs::remove_dir_all(base.join("VKB EVO OT L")).unwrap();

    // Stick A's folder still holds the name Windows gave it before (so the id match is
    // not the device's "own": its name differs, as after a Windows rename).
    put_folder(&base, "Stick A", &a, "Old Stick A", None);
    put_folder(&base, "Stick B", &b, "Stick B", None);
    let folders = read_folders(&base);
    let both = DeviceContext {
        sticks: vec![connected("Stick A", &a), connected("Stick B", &b)],
        ..DeviceContext::default()
    };
    // Stick B passed with Stick A's id: Stick B keeps its own folder.
    assert_eq!(
        dir_name(find_device_dir(&folders, &both, "Stick B", &a)),
        "Stick B"
    );
    assert_eq!(
        dir_name(find_device_dir(&folders, &both, "Stick A", &a)),
        "Stick A"
    );
    // No id: the folder named after the device.
    assert_eq!(
        dir_name(find_device_dir(&folders, &none, "Stick A", "")),
        "Stick A"
    );
    // A device with no folder yet: the name it would get, not made (S54).
    assert_eq!(
        dir_name(find_device_dir(
            &folders,
            &none,
            "New Stick",
            "22222222-a8f5-11f1-8003-444553540000"
        )),
        "(new) New Stick"
    );
    // S132: same shown name, another id -> "<name> (2)".
    assert_eq!(
        dir_name(find_device_dir(
            &folders,
            &none,
            "Stick A",
            "22222222-a8f5-11f1-8003-444553540000"
        )),
        "(new) Stick A (2)"
    );
    // The stale-id filter: another id while a device of this name is connected is
    // dropped, so the folder named after the device is used.
    let only_a = DeviceContext {
        sticks: vec![connected("Stick A", &a)],
        ..DeviceContext::default()
    };
    assert_eq!(
        dir_name(find_device_dir(
            &folders,
            &only_a,
            "Stick A",
            "99999999-0000-0000-0000-000000000000"
        )),
        "Stick A"
    );
    let _ = fs::remove_dir_all(&base);
}

// test_device_folders_devices.py: test_twins_get_their_own_folders,
// test_the_device_whose_id_the_folder_holds_keeps_the_plain_name.
#[test]
fn twins_find_their_own_folders() {
    let base = temp_folder("dir-twins");
    let a = stored_guid_key(STICK);
    let b = stored_guid_key(OTHER);
    put_folder(&base, "Test Stick", &a, "Test Stick", None);
    put_folder(&base, "Test Stick (2)", &b, "Test Stick (2)", None);
    let folders = read_folders(&base);
    let twins = HashMap::from([(b.clone(), "Test Stick (2)".to_owned())]);
    let both = DeviceContext {
        sticks: vec![
            connected("Test Stick", &STICK.to_uppercase()),
            connected("Test Stick", &b),
        ],
        twins: twins.clone(),
        ..DeviceContext::default()
    };
    assert_eq!(
        dir_name(find_device_dir(&folders, &both, "Test Stick", &a)),
        "Test Stick"
    );
    assert_eq!(
        dir_name(find_device_dir(&folders, &both, "Test Stick", &b)),
        "Test Stick (2)"
    );
    assert_eq!(both.shown_name_of("Test Stick", &b), "Test Stick (2)");
    // The unplugged twin finds its own folder, never the other's (10 S41).
    let one_left = DeviceContext {
        sticks: vec![connected("Test Stick", &a)],
        twins,
        ..DeviceContext::default()
    };
    assert_eq!(
        dir_name(find_device_dir(&folders, &one_left, "Test Stick", &b)),
        "Test Stick (2)"
    );
    // The twin name only counts while its base name still matches (02 S16).
    let renamed = DeviceContext {
        sticks: vec![connected("Other Name", &b)],
        twins: HashMap::from([(b.clone(), "Test Stick (2)".to_owned())]),
        ..DeviceContext::default()
    };
    assert_eq!(renamed.shown_name_of("Other Name", &b), "Other Name");
    let _ = fs::remove_dir_all(&base);
}

// test_device_folders_devices.py::test_a_scan_after_an_outside_name_change_syncs_the_folder:
// a folder named after the device's alias is used while it holds no id.
#[test]
fn an_alias_names_the_devices_folder() {
    let base = temp_folder("dir-alias");
    let a = stored_guid_key(STICK);
    put_folder(&base, "Renamed Outside", "", "", None);
    let folders = read_folders(&base);
    let plain = DeviceContext {
        sticks: vec![connected("Test Stick", &a)],
        ..DeviceContext::default()
    };
    assert_eq!(
        dir_name(find_device_dir(&folders, &plain, "Test Stick", &a)),
        "(new) Test Stick"
    );
    let aliased = DeviceContext {
        aliases: HashMap::from([(STICK.to_owned(), " Renamed Outside ".to_owned())]),
        ..plain
    };
    assert_eq!(aliased.shown_name_of("Test Stick", &a), "Renamed Outside");
    assert_eq!(
        dir_name(find_device_dir(&folders, &aliased, "Test Stick", &a)),
        "Renamed Outside"
    );
    let _ = fs::remove_dir_all(&base);
}

// test_device_folders (id_key / shown_name_of): the built-ins have fixed ids and names.
#[test]
fn built_in_devices_have_fixed_ids_and_names() {
    let ctx = DeviceContext::default();
    assert_eq!(ctx.id_key("Keyboard", ""), stored_guid_key(UUID_KEYBOARD));
    assert_eq!(ctx.id_key("osc", ""), stored_guid_key(UUID_OSC));
    assert_eq!(
        ctx.id_key("Logical Device", ""),
        stored_guid_key(UUID_LOGICAL_DEVICE)
    );
    assert_eq!(ctx.id_key("vJoy 1", ""), "name:vjoy_1");
    assert_eq!(
        ctx.id_key("Xbox 360 Controller", ""),
        stored_guid_key(UUID_XBOX_TAB)
    );
    assert_eq!(ctx.id_key("Test Stick", STICK), stored_guid_key(STICK));
    assert_eq!(ctx.id_key("Test Stick", ""), "name:test_stick");
    assert_eq!(ctx.shown_name_of("keyboard", ""), "Keyboard");
    assert_eq!(ctx.shown_name_of("vJoy 2", ""), "vJoy 2");
    assert_eq!(folder_name_for("CON"), "CON_");
    assert_eq!(folder_name_for("Cache"), "Cache_");
    assert_eq!(folder_name_for("a:b."), "a_b_");
    assert_eq!(numbered("Stick", 2), "Stick (2)");
}

// The gate and the curves find a stick's module through the same lookup.
#[test]
fn the_gate_uses_twin_names_and_aliases() {
    let base = temp_folder("gate-lookup");
    let a = stored_guid_key(STICK);
    put_folder(
        &base,
        "Pilot Stick",
        &a,
        "Pilot Stick",
        Some(json!({"device": "Pilot Stick", "boundGuidLocal": a,
                    "claim": {"buttons": [4]}, "calibration": {"1": [0, 10, 10, 100, true]}})),
    );
    let sources = GateSources {
        sticks: vec![connected("Test Stick", STICK)],
        aliases: HashMap::from([(a.clone(), "Pilot Stick".to_owned())]),
        ..GateSources::default()
    };
    let modules = InputModules::new();
    modules.reload(&base, &sources, None);
    assert!(modules.allows(STICK, InputType::JoystickButton, &InputId::Index(4)));
    assert_eq!(modules.calibrate(STICK, 1, 100), 1.0);
    let _ = fs::remove_dir_all(&base);
}

// calibration._as_tuple / values_for_device: the module's curve, else the older data's,
// else the default; a curve is looked up as str(int(axis)).
// HANG-FIX: the older data's curve is read once per (device, axis), not per event or per
// watch poll (Python `calibration.py` caches them; its reach is any device and axis).
// Fails on the old code: `curve` called the fallback on every call (one Config read each).
#[test]
fn the_older_data_is_read_once_per_device_and_axis() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&calls);
    let older: CalibrationFallback = Arc::new(move |_, axis| {
        counted.fetch_add(1, Ordering::SeqCst);
        (axis == 1).then_some(Curve {
            low: 0,
            center_low: 0,
            center_high: 0,
            high: 100,
            with_center: false,
        })
    });
    let base = temp_folder("cal-once");
    let inputs = InputModules::new();
    inputs.reload(
        &base,
        &GateSources {
            sticks: vec![stick()],
            ..GateSources::default()
        },
        Some(older),
    );
    let other = "7e570001-0001-7e57-7e57-0000000000ff";
    assert_eq!(calls.load(Ordering::SeqCst), 0, "nothing is read at build");
    for _ in 0..50 {
        assert_eq!(inputs.calibrate(STICK, 1, 50), 0.0);
        assert_eq!(inputs.calibrated(STICK, 1, 100), 1.0);
        assert_eq!(inputs.calibrated(STICK, 2, 32767), 1.0);
        // A device that is not a connected stick has the fallback too (Python's reach).
        assert_eq!(inputs.calibrated(other, 1, 100), 1.0);
    }
    assert_eq!(
        calls.load(Ordering::SeqCst),
        3,
        "one call per (device, axis)"
    );
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn calibration_order_is_module_then_older_data_then_default() {
    let base = temp_folder("cal-order");
    write_module(
        &base,
        "Test Stick",
        json!({"device": "Test Stick", "boundGuidLocal": stored_guid_key(STICK),
               "calibration": {"01": [0, 10, 10, 100, true], "2": [0, 10, 10, 100, true],
                               "3": [0, 10, 10, 100, "x"], "4": [0, 200, 200, 100, true]}}),
        Some(&stored_guid_key(STICK)),
    );
    let older: CalibrationFallback = Arc::new(|_, axis| {
        (axis != 6).then_some(Curve {
            low: 0,
            center_low: 0,
            center_high: 0,
            high: 1000,
            with_center: false,
        })
    });
    let curves = Calibrations::build(&read_modules(&base), &[stick()], Some(older));
    // "01" is not axis 1: the older data's curve.
    assert_eq!(curves.apply(STICK, 1, 500), 0.0);
    assert_eq!(curves.apply(STICK, 2, 100), 1.0);
    // A truthy "x" is with centre; an unusable curve (centre outside) is dropped.
    assert_eq!(curves.apply(STICK, 3, 100), 1.0);
    assert_eq!(curves.apply(STICK, 4, 500), 0.0);
    // No usable curve anywhere: the default.
    assert_eq!(curves.apply(STICK, 6, 32767), 1.0);
    let _ = fs::remove_dir_all(&base);
}

// The gate and curves reload on config, profile and device changes (the signals).
#[test]
fn the_reload_triggers_read_the_files_and_devices_again() {
    let base = temp_folder("triggers");
    write_module(
        &base,
        "Test Stick",
        json!({"device": "Test Stick", "claim": {"buttons": [2]}}),
        Some(&stored_guid_key(STICK)),
    );
    let modules = InputModules::new();
    assert!(
        !modules.on_config_changed(),
        "nothing to read before configure"
    );
    let plugged = Arc::new(Mutex::new(Vec::<ConnectedDevice>::new()));
    let seen = plugged.clone();
    modules.configure(
        &base,
        Arc::new(move || GateSources {
            sticks: lock(&seen).clone(),
            ..GateSources::default()
        }),
        None,
    );
    let button = InputId::Index(2);
    assert!(!modules.allows(STICK, InputType::JoystickButton, &button));
    lock(&plugged).push(stick());
    assert!(modules.on_device_change());
    assert!(modules.allows(STICK, InputType::JoystickButton, &button));
    write_module(
        &base,
        "Test Stick",
        json!({"device": "Test Stick", "claim": {"buttons": [3]}}),
        Some(&stored_guid_key(STICK)),
    );
    assert!(modules.on_config_changed());
    assert!(!modules.allows(STICK, InputType::JoystickButton, &button));
    assert!(modules.allows(STICK, InputType::JoystickButton, &InputId::Index(3)));
    assert!(modules.on_profile_changed());
    let _ = fs::remove_dir_all(&base);
}

// event_handler.axis_value (D-02-Q7): an axis that hasn't moved is read from the driver
// once; one that has is not.
#[test]
fn an_axis_that_has_not_moved_is_read_from_the_driver_once() {
    let modules = InputModules::new();
    assert!(!modules.axis_seen(STICK, 1));
    assert_eq!(modules.first_axis_read(STICK, 1, || 32767), Some(1.0));
    assert_eq!(
        modules.first_axis_read(STICK, 1, || panic!("asked twice")),
        None
    );
    assert_eq!(modules.calibrate(STICK, 2, 0), 0.0);
    assert_eq!(
        modules.first_axis_read(STICK, 2, || panic!("moved already")),
        None
    );
    modules.forget_seen();
    assert!(!modules.axis_seen(STICK, 1));
}

// claim.claim_friendly: OSC's names are by input uid.
#[test]
fn osc_names_are_by_input_uid() {
    let osc = Claim::read(&doc(json!({"claim": {"buttons": [1],
        "friendly": {"osc:u-1": " Fire ", "button:1": "Wrong"}}})));
    let uid_of = |kind: Kind, id: u32| (kind == Kind::Button && id == 1).then(|| "u-1".to_owned());
    assert_eq!(osc.friendly_with(Kind::Button, 1, &uid_of), "Fire");
    assert_eq!(osc.friendly_with(Kind::Button, 2, &uid_of), "");
    assert_eq!(osc.friendly(Kind::Button, 1), "");
    let plain = Claim::read(&doc(json!({"claim": {"friendly": {"axis:2": " Roll "}}})));
    assert_eq!(plain.friendly_with(Kind::Axis, 2, &uid_of), "Roll");
    assert_eq!(plain.friendly(Kind::Axis, 2), "Roll");
}

// ---- Notices, trace lines, linear axis ----

fn collect_notices(r: &Rig) -> Arc<Mutex<Vec<Notice>>> {
    let notices = Arc::new(Mutex::new(Vec::new()));
    let sink = notices.clone();
    r.module
        .set_notice_sink(Arc::new(move |n: &Notice| lock(&sink).push(n.clone())));
    notices
}

fn errors(notices: &Arc<Mutex<Vec<Notice>>>) -> Vec<(String, String)> {
    lock(notices)
        .iter()
        .filter_map(|n| match n {
            Notice::Error { title, detail } => Some((title.clone(), detail.clone())),
            Notice::CantSendChanged => None,
        })
        .collect()
}

// test_device_fixes.py: test_busy_vjoy_is_told_once_and_retried_every_few_seconds,
// test_a_new_run_tells_again.
#[test]
fn a_busy_vjoy_is_told_once_per_run() {
    let mut r = rig("busy-notice");
    let notices = collect_notices(&r);
    lock(&r.devices.busy).insert(1);
    r.module.run_started(r.scope.clone());
    for _ in 0..50 {
        assert!(!r.module.write_vjoy(1, VJoyWrite::Button(1, true)));
    }
    let told = errors(&notices);
    assert_eq!(
        told,
        vec![(
            "vJoy 1 is in use by another program.".to_owned(),
            "Its outputs won't move until that program lets it go.".to_owned()
        )]
    );
    r.module.run_stopped();
    r.scope.stop();
    r.scope.begin();
    r.module.run_started(r.scope.clone());
    assert_eq!(errors(&notices).len(), 2, "a new Run tells again");
}

// test_device_fixes.py::test_other_vjoy_failures_are_not_called_in_use: no window notice.
#[test]
fn other_failures_send_no_error_notice() {
    let r = rig("fail-notice");
    let notices = collect_notices(&r);
    r.module.run_started(r.scope.clone());
    assert!(errors(&notices).is_empty());
}

// output._open_vjoy / clear_blocked_log (06 S47): a vJoy the driver turned off sends the
// can't-send notice once, again when it is back on, and at Stop.
#[test]
fn a_turned_off_vjoy_sends_the_cant_send_notice() {
    let mut r = rig("off-notice");
    r.module.run_started(r.scope.clone());
    lock(&r.devices.driver_off).insert(2);
    let notices = collect_notices(&r);
    r.module.run_started(r.scope.clone());
    r.module.run_stopped();
    lock(&notices).clear();
    // vJoy 1: claimed, the driver turns it off before the first write of this Run.
    r.scope.stop();
    r.scope.begin();
    r.module.run_started(r.scope.clone());
    r.module.run_stopped();
    r.module.run_started(r.scope.clone());
    lock(&r.devices.driver_off).insert(1);
    r.module.run_stopped();
    lock(&notices).clear();
    r.module.run_started(r.scope.clone());
    let count = |notices: &Arc<Mutex<Vec<Notice>>>| {
        lock(notices)
            .iter()
            .filter(|n| **n == Notice::CantSendChanged)
            .count()
    };
    // run_started refreshes (one notice) and finds vJoy 1 off (one more, once).
    assert_eq!(count(&notices), 2);
    r.module.write_vjoy(1, VJoyWrite::Button(1, true));
    assert_eq!(count(&notices), 2, "said once");
    assert!(matches!(
        r.module.write_vjoy_outcome(1, VJoyWrite::Button(1, true)),
        WriteOutcome::Missing(m) if m == "vJoy 1 is not available"
    ));
    lock(&r.devices.driver_off).clear();
    r.module.write_vjoy(1, VJoyWrite::Button(1, true));
    assert_eq!(count(&notices), 3, "back on");
    lock(&r.devices.driver_off).insert(1);
    r.module.run_stopped();
    r.clock.step(Duration::from_secs(10));
}

// output.refresh / notify_cant_send: the claim cache is dropped and the notice goes out.
#[test]
fn refresh_and_notify_send_the_cant_send_notice() {
    let r = rig("refresh-notice");
    let notices = collect_notices(&r);
    r.module.refresh();
    r.module.notify_cant_send();
    assert_eq!(
        *lock(&notices),
        vec![Notice::CantSendChanged, Notice::CantSendChanged]
    );
    // A read never sends one.
    r.module.vjoy_claim(1);
    assert_eq!(lock(&notices).len(), 2);
}

fn tracing_rig(tag: &str) -> (Rig, Tracer, trace::DeviceKey) {
    let r = rig(tag);
    let tracer = Tracer::new(Arc::new(r.clock.clone()), None);
    r.module.trace_tap().set_tracer(tracer.clone());
    let device = trace::parse_uuid(STICK).unwrap();
    tracer.set_tick(device, trace::Kind::Button, 5, true);
    tracer.set_enabled(true);
    (r, tracer, device)
}

fn lines_of(tracer: &Tracer, point: &str) -> Vec<(String, String)> {
    tracer
        .lines()
        .into_iter()
        .filter(|l| l.point == point)
        .map(|l| (l.control, l.detail))
        .collect()
}

// test_trace_taps_in.py / trace.output: the OUTPUT and BLOCKED lines follow a ticked input.
#[test]
fn a_vjoy_write_is_traced_for_a_ticked_input() {
    let (mut r, tracer, device) = tracing_rig("trace-output");
    r.module.run_started(r.scope.clone());
    trace::begin_input(device, trace::Kind::Button, 5);
    r.module.write_vjoy(1, VJoyWrite::Axis(1, 0.5));
    r.module.write_vjoy(1, VJoyWrite::Axis(6, 0.5));
    r.module.write_vjoy(1, VJoyWrite::Button(2, true));
    r.module.write_vjoy(1, VJoyWrite::Button(7, true));
    r.module
        .write_vjoy(1, VJoyWrite::Hat(5, HatDirection::North));
    trace::end_input();
    assert_eq!(
        lines_of(&tracer, trace::OUTPUT),
        vec![
            (
                format!("{STICK} Button 5"),
                "vJoy 1 axis X = +0.500 · written".to_owned()
            ),
            (
                format!("{STICK} Button 5"),
                "vJoy 1 Button 2 = True · written".to_owned()
            ),
        ]
    );
    assert_eq!(
        lines_of(&tracer, trace::BLOCKED),
        vec![
            (
                format!("{STICK} Button 5"),
                "vJoy 1 axis Z Rotation = +0.500 · blocked (not claimed by the vJoy 1 module)"
                    .to_owned()
            ),
            (
                format!("{STICK} Button 5"),
                "vJoy 1 Button 7 = True · blocked (not claimed by the vJoy 1 module)".to_owned()
            ),
            (
                format!("{STICK} Button 5"),
                "vJoy 1 Hat 5 = HatDirection.North · missing (vJoy 1 has no hat 5)".to_owned()
            ),
        ]
    );
    // No input being handled: nothing is traced.
    let before = tracer.lines().len();
    r.module.write_vjoy(1, VJoyWrite::Axis(1, 0.25));
    assert_eq!(tracer.lines().len(), before);
    // The app's names for the control column.
    r.module
        .trace_tap()
        .set_labeler(Arc::new(|_, kind, n| format!("Stick {} {n}", kind.text())));
    trace::begin_input(device, trace::Kind::Button, 5);
    r.module.write_vjoy(1, VJoyWrite::Button(1, false));
    trace::end_input();
    assert_eq!(
        lines_of(&tracer, trace::OUTPUT).last().unwrap().0,
        "Stick Button 5"
    );
}

// 01 S179: the first output write after an event's dispatch ends its end-to-end time;
// the next writes of the same event add nothing.
#[test]
fn the_first_output_write_ends_the_end_to_end_hop() {
    use crate::event::{Event, InputId, InputType, InputValue};
    use crate::trace_timing::{counter, RxStamp};
    let (mut r, tracer, _) = tracing_rig("timing-output");
    tracer.set_timing(true);
    r.module.run_started(r.scope.clone());
    let mut e = Event::new(
        InputType::JoystickButton,
        InputId::Index(5),
        STICK,
        InputValue::Button(true),
    );
    let t0 = counter();
    e.t_rx = Some(RxStamp(t0, t0 + 1_000));
    tracer.timing_dispatch(&e);
    tracer.timing_begin(&e);
    r.module.write_vjoy(1, VJoyWrite::Axis(1, 0.5));
    r.module.write_vjoy(1, VJoyWrite::Button(2, true));
    tracer.timing_end();
    r.clock.step(Duration::from_secs(10));
    let line = lines_of(&tracer, trace::TIMING).remove(0).1;
    assert!(line.contains("end to end median"), "{line}");
    assert!(line.contains("1 events"), "{line}");
}

// test_trace_additions.py::test_a_keep_alive_reset_writes_an_output_trace_line.
#[test]
fn a_keep_alive_reset_is_traced() {
    let (r, tracer, _) = tracing_rig("trace-keep-alive");
    r.module.set_keep_alive(true);
    r.module.run_started(r.scope.clone());
    let token = lock(&r.module.state).keep_alive[&1].0;
    r.clock.step(Duration::from_secs(60));
    r.module.keep_alive_check(1, token);
    assert_eq!(
        lines_of(&tracer, trace::OUTPUT),
        vec![(
            "vjoy 1".to_owned(),
            "vJoy 1 keep-alive reset (idle 60 s)".to_owned()
        )]
    );
}

// test_trace_rest_on_stop.py::test_stop_rest_is_not_out_of_step: the rest on Stop counts
// as written.
#[test]
fn stop_rests_the_trace_of_released_devices() {
    let (mut r, tracer, device) = tracing_rig("trace-rested");
    r.module.run_started(r.scope.clone());
    trace::begin_input(device, trace::Kind::Button, 5);
    r.module.write_vjoy(1, VJoyWrite::Axis(1, 0.913));
    trace::end_input();
    assert_eq!(
        tracer.last_written(1, trace::Kind::Axis, 1).unwrap().0,
        0.913
    );
    r.module.run_stopped();
    assert_eq!(tracer.last_written(1, trace::Kind::Axis, 1).unwrap().0, 0.0);
}

// test_trace_taps_in.py::test_an_unclaimed_ticked_input_is_traced_as_dropped.
#[test]
fn an_unclaimed_ticked_input_is_traced_as_dropped() {
    let base = temp_folder("trace-dropped");
    let modules = InputModules::new();
    modules.reload(&base, &GateSources::default(), None);
    let tracer = Tracer::new(
        Arc::new(VirtualClock::new(
            SystemTime::UNIX_EPOCH,
            Duration::from_secs(1000),
        )),
        None,
    );
    modules.trace_tap().set_tracer(tracer.clone());
    let device = trace::parse_uuid(STICK).unwrap();
    tracer.set_tick(device, trace::Kind::Button, 5, true);
    tracer.set_enabled(true);
    let button = |n| InputId::Index(n);
    assert!(!modules.forward_joystick(STICK, InputType::JoystickButton, &button(5)));
    assert!(!modules.forward_joystick(STICK, InputType::JoystickButton, &button(6)));
    assert!(modules.forward_joystick(UUID_OSC, InputType::JoystickButton, &button(5)));
    assert_eq!(
        lines_of(&tracer, trace::WIRING),
        vec![(
            format!("{STICK} Button 5"),
            "not claimed, dropped".to_owned()
        )]
    );
    let _ = fs::remove_dir_all(&base);
}

// test_output_guards.py: test_linear_axis_write_unclaimed_opens_no_device,
// test_linear_axis_write_claimed_is_sent.
#[test]
fn a_linear_axis_write_opens_a_device_only_for_a_claimed_axis() {
    let r = rig("linear");
    r.module.run_started(r.scope.clone());
    let opened = *lock(&r.devices.acquired);
    assert!(
        !r.module.write_vjoy_axis_linear(2, 1, 0.5),
        "vJoy 2 claims nothing"
    );
    assert_eq!(*lock(&r.devices.acquired), opened);
    assert_eq!(r.module.linear_axis_id(2, 1), None);
    // vJoy 1 claims axis 1 only; its axes are 1, 2, 6.
    assert_eq!(r.module.linear_axis_id(1, 3), Some(6));
    assert_eq!(r.module.linear_axis_id(1, 4), None);
    assert!(r.module.write_vjoy_axis_linear(1, 1, 0.5));
    assert!(
        !r.module.write_vjoy_axis_linear(1, 3, 0.5),
        "axis 6 is not claimed"
    );
    assert_eq!(*lock(&r.devices.writes), vec![(1, VJoyWrite::Axis(1, 0.5))]);
}

// test_vjoy_keep_alive_option.py: a device held when the option is turned on arms its
// keep-alive at its next write (Python re-arms on every open call).
#[test]
fn the_option_turned_on_mid_run_arms_at_the_next_write() {
    let mut r = rig("keep-mid");
    r.module.run_started(r.scope.clone());
    r.module.set_keep_alive(true);
    assert!(r.module.keep_alive_armed().is_empty());
    r.module.write_vjoy(1, VJoyWrite::Button(1, true));
    assert_eq!(r.module.keep_alive_armed(), vec![1]);
    r.module.write_vjoy(1, VJoyWrite::Button(1, false));
    assert_eq!(lock(&r.host.delays).len(), 1, "one timer per device");
}

// test_output_guards.py: test_script_axis_lookup_unclaimed_opens_no_device,
// test_linear_axis_write_claimed_is_sent; ScriptVJoy reads and writes go through the
// output module.
#[test]
fn the_script_vjoy_goes_through_the_output_module() {
    let r = rig("script-vjoy");
    let (vjoy, failures) = script_vjoy(&r);
    // Not running: a write is blocked and a read is neutral.
    let button = vjoy.device(1).button(1);
    button.set_pressed(true);
    assert!(!button.is_pressed());
    assert!(lock(&r.devices.writes).is_empty());
    r.module.run_started(r.scope.clone());
    button.set_pressed(true);
    assert!(button.is_pressed());
    // Unclaimed: blocked; the linear lookup of an unclaimed device opens nothing.
    vjoy.device(1).button(7).set_pressed(true);
    assert!(!vjoy.device(1).button(7).is_pressed());
    let opened = *lock(&r.devices.acquired);
    let axis = vjoy.device(2).axis(None, Some(1));
    axis.set_value(0.5);
    assert_eq!(axis.value(), 0.0);
    assert_eq!(*lock(&r.devices.acquired), opened);
    // By place in the axis list: the first axis is id 1, claimed.
    let first = vjoy.device(1).axis(None, Some(1));
    first.set_value(0.5);
    assert_eq!(
        *lock(&r.devices.writes).last().unwrap(),
        (1, VJoyWrite::Axis(1, 0.5))
    );
    // The third place is axis 6, not claimed: blocked.
    vjoy.device(1).axis(None, Some(3)).set_value(0.5);
    assert_eq!(lock(&r.devices.writes).len(), 2);
    vjoy.device(1).hat(1).set_direction(HatDirection::North);
    assert_eq!(vjoy.device(1).hat(1).direction(), HatDirection::Center);
    assert!(
        lock(&failures).is_empty(),
        "blocked or missing is no driver failure"
    );
}

type Failures = Arc<Mutex<Vec<String>>>;

/// A script's vJoy object and the driver failures it told.
fn script_vjoy(r: &Rig) -> (ScriptVJoy, Failures) {
    let failures = Failures::default();
    let sink = Arc::clone(&failures);
    let vjoy = ScriptVJoy::new(
        r.module.clone(),
        Arc::new(move |reason| lock(&sink).push(reason)),
    );
    (vjoy, failures)
}

// 114 (06 Q10): a script's read or write tells a driver that can't open the device or
// refuses a write; a device in use by another program, one the driver doesn't list and an
// unclaimed output don't.
#[test]
fn a_script_is_told_only_of_a_failing_vjoy_driver() {
    let button = InputType::JoystickButton;
    let mut r = rig("script-failure");
    let (vjoy, failures) = script_vjoy(&r);
    let told = || std::mem::take(&mut *lock(&failures));
    *lock(&r.devices.failing) = Some("broken".into());
    r.module.run_started(r.scope.clone());
    let reason = "vJoy 1 unavailable: broken".to_owned();
    assert!(!vjoy.device(1).button(1).is_pressed());
    assert_eq!(told(), std::slice::from_ref(&reason), "a read");
    vjoy.device(1).button(1).set_pressed(true);
    assert_eq!(told(), std::slice::from_ref(&reason), "a write");
    vjoy.device(1).axis(None, Some(1));
    assert_eq!(
        told(),
        std::slice::from_ref(&reason),
        "an axis by its place"
    );
    assert_eq!(r.module.vjoy_failure(1, button, 1), Some(reason));
    assert_eq!(r.module.vjoy_failure(1, button, 7), None, "not claimed");
    vjoy.device(1).button(7).set_pressed(true);
    // Turned off in the vJoy configuration: missing.
    lock(&r.devices.driver_off).insert(1);
    assert_eq!(r.module.vjoy_failure(1, button, 1), None);
    vjoy.device(1).button(1).set_pressed(true);
    lock(&r.devices.driver_off).clear();
    assert!(told().is_empty());
    // It opens again: nothing to tell; then the driver refuses a write.
    *lock(&r.devices.failing) = None;
    r.clock.step(Duration::from_secs(60));
    assert!(r.module.write_vjoy(1, VJoyWrite::Button(1, true)));
    assert!(vjoy.device(1).button(1).is_pressed());
    assert!(told().is_empty());
    *lock(&r.devices.failing) = Some("refused".into());
    vjoy.device(1).button(1).set_pressed(false);
    assert_eq!(told(), ["refused".to_owned()]);
    // Turned off in the vJoy configuration while the program holds it: the refused write
    // is a missing device, not a failing driver.
    lock(&r.devices.driver_off).insert(1);
    vjoy.device(1).button(1).set_pressed(true);
    assert!(told().is_empty(), "turned off while held");
    lock(&r.devices.driver_off).clear();
    r.module.run_stopped();
    // A failed open, then another program takes the device: in use, not failing.
    *lock(&r.devices.failing) = Some("broken".into());
    r.module.run_started(r.scope.clone());
    r.clock.step(Duration::from_secs(60));
    vjoy.device(1).button(1).set_pressed(true);
    assert_eq!(told().len(), 1, "a failed open is told");
    lock(&r.devices.busy).insert(1);
    assert_eq!(r.module.vjoy_failure(1, button, 1), None, "held elsewhere");
    lock(&r.devices.busy).clear();
    r.module.run_stopped();
    // In use by another program: it keeps its own message.
    *lock(&r.devices.failing) = None;
    lock(&r.devices.busy).insert(1);
    r.module.run_started(r.scope.clone());
    vjoy.device(1).button(1).set_pressed(true);
    assert!(!vjoy.device(1).button(1).is_pressed());
    assert!(told().is_empty());
    assert!(r.module.vjoy_busy_told(1));
}

// D1: the output module counts who holds a button; a script's release lets go at once and
// a holder's later release then changes nothing; no hold outlives the devices' release.
#[test]
fn a_held_button_lets_go_with_its_last_holder_or_a_script() {
    let mut r = rig("button-holds");
    let (vjoy, _) = script_vjoy(&r);
    r.module.run_started(r.scope.clone());
    let script = vjoy.device(1).button(1);
    assert!(r.module.hold_vjoy_button(1, 1, 10, true));
    assert!(r.module.hold_vjoy_button(1, 1, 11, true));
    assert!(r.module.hold_vjoy_button(1, 2, 10, true), "its own count");
    assert!(r.module.hold_vjoy_button(1, 1, 10, false));
    assert!(script.is_pressed(), "11 still holds it");
    assert!(r.module.hold_vjoy_button(1, 1, 11, false));
    assert!(!script.is_pressed());
    assert!(vjoy.device(1).button(2).is_pressed());
    // The script lets go, then presses: the holder's release is past.
    r.module.hold_vjoy_button(1, 1, 10, true);
    script.set_pressed(false);
    assert!(!script.is_pressed());
    script.set_pressed(true);
    r.module.hold_vjoy_button(1, 1, 10, false);
    assert!(script.is_pressed());
    // A press that wasn't written holds nothing.
    *lock(&r.devices.failing) = Some("refused".into());
    assert!(!r.module.hold_vjoy_button(1, 1, 12, true));
    *lock(&r.devices.failing) = None;
    r.module.hold_vjoy_button(1, 1, 10, true);
    r.module.hold_vjoy_button(1, 1, 10, false);
    assert!(!script.is_pressed());
    // The vJoy devices changed: released, with every hold.
    r.module.hold_vjoy_button(1, 1, 10, true);
    r.module.reset_vjoy();
    r.module.hold_vjoy_button(1, 1, 11, true);
    r.module.hold_vjoy_button(1, 1, 11, false);
    assert!(!script.is_pressed());
}

// 05 S185, S186, 06 S195: the output module holds hat directions and axis ends from
// buttons: two cardinal neighbours give the diagonal, a release returns to what is still
// held, a script's write overrules, and no hold outlives Stop's forgetting.
#[test]
fn hat_directions_and_axis_ends_held_by_buttons() {
    let mut r = rig("value-holds");
    let (vjoy, _) = script_vjoy(&r);
    r.module.run_started(r.scope.clone());
    // The fake device lists no hats, so a hat reads centred: check what is written.
    let hat = vjoy.device(1).hat(1);
    let last = |r: &Rig| lock(&r.devices.writes).last().cloned();
    let wrote = |d: HatDirection| Some((1, VJoyWrite::Hat(1, d)));
    let north = VJoyHold::Hat(1, HatDirection::North);
    let east = VJoyHold::Hat(1, HatDirection::East);
    assert!(r.module.hold_vjoy_value(1, north, 10, true));
    assert_eq!(last(&r), wrote(HatDirection::North));
    assert!(r.module.hold_vjoy_value(1, east, 11, true));
    assert_eq!(last(&r), wrote(HatDirection::NorthEast));
    assert!(r.module.hold_vjoy_value(1, north, 10, false));
    assert_eq!(last(&r), wrote(HatDirection::East));
    assert!(r.module.hold_vjoy_value(1, east, 11, false));
    assert_eq!(last(&r), wrote(HatDirection::Center));
    // A script's write overrules: the holder's release changes nothing.
    r.module.hold_vjoy_value(1, north, 10, true);
    hat.set_direction(HatDirection::South);
    assert_eq!(last(&r), wrote(HatDirection::South));
    let writes = lock(&r.devices.writes).len();
    r.module.hold_vjoy_value(1, north, 10, false);
    assert_eq!(
        lock(&r.devices.writes).len(),
        writes,
        "the release wrote nothing"
    );
    // An axis end; Stop (and Pause) forget the holds: the forgotten one is not returned to.
    // (Checked by what is written, as for the hat: the fake device reads nothing back.)
    let axis_at = |r: &Rig| match lock(&r.devices.writes).last() {
        Some((1, VJoyWrite::Axis(1, v))) => Some(*v),
        _ => None,
    };
    r.module
        .hold_vjoy_value(1, VJoyHold::Axis(1, 1.0), 10, true);
    assert_eq!(axis_at(&r), Some(1.0));
    r.module.forget_vjoy_holds();
    r.module
        .hold_vjoy_value(1, VJoyHold::Axis(1, -1.0), 11, true);
    assert_eq!(axis_at(&r), Some(-1.0));
    r.module
        .hold_vjoy_value(1, VJoyHold::Axis(1, -1.0), 11, false);
    assert_eq!(
        axis_at(&r),
        Some(0.0),
        "back to the middle, not to the forgotten +1"
    );
}

// trace.output: the last value written is kept for buttons too (a bool is a number in
// Python), not for hats.
#[test]
fn the_trace_keeps_the_last_button_written() {
    let (mut r, tracer, _) = tracing_rig("trace-button-last");
    r.module.run_started(r.scope.clone());
    r.module.write_vjoy(1, VJoyWrite::Button(2, true));
    assert_eq!(
        tracer.last_written(1, trace::Kind::Button, 2).unwrap().0,
        1.0
    );
    r.module.write_vjoy(1, VJoyWrite::Button(2, false));
    assert_eq!(
        tracer.last_written(1, trace::Kind::Button, 2).unwrap().0,
        0.0
    );
    r.module
        .write_vjoy(1, VJoyWrite::Hat(1, HatDirection::North));
    assert!(tracer.last_written(1, trace::Kind::Hat, 1).is_none());
}
