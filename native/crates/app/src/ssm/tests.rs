// SPDX-License-Identifier: GPL-3.0-only

//! Screen Saver Mode's one instance: what a test gets (always the fakes), the runtime's start
//! and quit calls, and the device-change slots under concurrent use. The program's calls
//! themselves (`start`, `shutdown`, the hooks, the tray) are golden-tested over the old program in
//! `gremlin_ui::backends::screen_saver::program`.

use std::sync::atomic::AtomicUsize;
use std::time::Duration;

use gremlin_core::clock::VirtualClock;
use gremlin_core::sync::Event;

use super::*;
use crate::runtime::main_jobs::MainJobs;

const KEYS: [&str; 29] = [
    "enabled",
    "listening",
    "idle_s",
    "windows_idle_s",
    "saver_wait_s",
    "saver_windows_wait_s",
    "saver_from_windows",
    "saver_fired",
    "saver_remaining_s",
    "saver_problem",
    "off_wait_s",
    "off_windows_wait_s",
    "off_from_windows",
    "off_fired",
    "off_remaining_s",
    "off_problem",
    "keeping_off",
    "wakes",
    "wake_count",
    "waiting_for_devices",
    "last_away",
    "hold",
    "hold_program",
    "hold_device",
    "problem",
    "last_reset_by",
    "last_reset_kind",
    "last_reset_age_s",
    "program_input_per_min",
];

fn folder(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("ssm_app_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    dir
}

fn no_feeds() -> Feeds {
    Feeds {
        output: Arc::new(gremlin_core::screen_saver::NoOutput),
        describe: Box::new(|_| None),
    }
}

fn build(live: Option<bool>, tag: &str) -> Arc<Ssm> {
    Ssm::build(
        Arc::new(VirtualClock::starting_now()),
        Arc::new(MainJobs::default()),
        live,
        &folder(tag),
        no_feeds(),
    )
}

#[test]
fn state_has_pythons_keys_in_order_and_the_mode_is_off() {
    let ssm = build(None, "state");
    let v = ssm.state();
    let keys: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(keys, KEYS.to_vec());
    assert_eq!(v["enabled"], false);
    assert_eq!(v["listening"], false);
    assert_eq!(v["last_away"], Value::Null);
}

/// The safety proof: whatever a test asks for, it gets the fakes. Normal mode's request
/// (`live`, with or without hooks) under a cargo test builds no `WinApi`, no `RawListener` and
/// no `RealDisablerSeams`: no display can be turned off, no screen saver started, no raw input
/// registered and no elevated helper launched.
#[test]
fn a_test_never_gets_the_real_windows_layer() {
    assert!(under_test());
    for live in [None, Some(false), Some(true)] {
        let ssm = build(live, "layer");
        assert_eq!(ssm.layer(), Layer::Fakes, "{live:?}");
        // The fakes' answers: nothing in front, no screen saver, a listener that never listens.
        assert!(!ssm.windows().foreground_is_own());
        assert_eq!(ssm.windows().screen_saver_path(), Ok(String::new()));
        assert_eq!(ssm.windows().start_screen_saver("x.scr"), Ok(false));
        // The helper is never launched: its start is refused at once.
        let got: Arc<Mutex<Option<(bool, String)>>> = Arc::default();
        let done = Arc::new(Event::new());
        let (g, d) = (Arc::clone(&got), Arc::clone(&done));
        ssm.disabler().start_helper(Box::new(move |ok, error| {
            *lock(&g) = Some((ok, error.to_owned()));
            d.set();
        }));
        assert!(done.wait_timeout(Duration::from_secs(10)));
        let (ok, error) = lock(&got).clone().expect("answered");
        assert!(!ok);
        assert!(error.contains(NO_HELPER), "{error}");
        assert!(!ssm.disabler().helper_running());
        ssm.stop_helper();
    }
}

#[derive(Default)]
struct Program {
    calls: Mutex<Vec<&'static str>>,
}

impl SsmProgram for Program {
    fn start(&self) {
        lock(&self.calls).push("start");
    }
    fn shutdown(&self) {
        lock(&self.calls).push("shutdown");
    }
}

#[test]
fn the_runtime_part_starts_and_ends_the_programs_calls() {
    let ssm = build(None, "part");
    let part = part(&ssm);
    // Without the program's calls (the headless test mode) start does nothing, stop ends the mode.
    part.start().expect("start");
    part.stop(Duration::from_secs(1)).expect("stop");
    let program = Arc::new(Program::default());
    ssm.set_program(Arc::clone(&program) as Arc<dyn SsmProgram>);
    part.start().expect("start");
    part.stop(Duration::from_secs(1)).expect("stop");
    assert_eq!(*lock(&program.calls), vec!["start", "shutdown"]);
}

#[test]
fn device_change_calls_the_connected_slots_in_order_until_disconnected() {
    let ssm = build(None, "slots");
    let seen: Arc<Mutex<Vec<u8>>> = Arc::default();
    let (a, b) = (Arc::clone(&seen), Arc::clone(&seen));
    let first = ssm.connect_device_change(Arc::new(move || lock(&a).push(1)));
    let _second = ssm.connect_device_change(Arc::new(move || lock(&b).push(2)));
    ssm.device_change();
    ssm.disconnect_device_change(first);
    ssm.device_change();
    assert_eq!(*lock(&seen), vec![1, 2, 2]);
}

/// Race: device changes arrive (the hot-plug timer thread) while slots connect and disconnect
/// (start and quit on the main thread). Nothing deadlocks, a slot may run itself (a slot that
/// connects another one), and once disconnected a slot is never called again.
#[test]
fn device_changes_during_connect_and_disconnect_never_deadlock() {
    let ssm = build(None, "race");
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let fired = Arc::new(AtomicUsize::new(0));
    let emitter = {
        let (ssm, stop) = (Arc::clone(&ssm), Arc::clone(&stop));
        threads::start(
            "test device changes",
            move || {
                while !stop.load(Ordering::SeqCst) {
                    ssm.device_change();
                }
            },
            None,
        )
        .expect("thread")
    };
    for _ in 0..200 {
        let f = Arc::clone(&fired);
        let inner = Arc::clone(&ssm);
        let id = ssm.connect_device_change(Arc::new(move || {
            f.fetch_add(1, Ordering::SeqCst);
            // A slot that touches the slots itself (connect then disconnect) does not deadlock.
            let nested = inner.connect_device_change(Arc::new(|| {}));
            inner.disconnect_device_change(nested);
        }));
        ssm.disconnect_device_change(id);
    }
    stop.store(true, Ordering::SeqCst);
    assert!(emitter.wait(Duration::from_secs(10)), "the emitter ended");
    let after = fired.load(Ordering::SeqCst);
    ssm.device_change();
    assert_eq!(
        fired.load(Ordering::SeqCst),
        after,
        "no slot after disconnect"
    );
}

// ---- The controller feed (RUST-SSM-CONTROLLER-FEED) over fakes ----

use gremlin_core::event::{Event as JoyEvent, InputId};
use gremlin_core::screen_saver::Settings;
use gremlin_drivers::abi::Guid;
use gremlin_drivers::fakes::{stick_guid, vjoy_guid, FakeJoystickSource, STICK_NAME};
use gremlin_drivers::source::JoystickSource;

const XBOX_VENDOR: u32 = 0x045E;
const XBOX_PRODUCT: u32 = 0x028E;

/// A device list that tests change: the fake driver's Test Stick and vJoy 1, plus a "real" Xbox
/// pad and Gremlin's own Xbox pad (both with the Xbox 360 hardware id).
struct Rig {
    clock: VirtualClock,
    ssm: Arc<Ssm>,
    devices: Arc<Mutex<Vec<DeviceSummary>>>,
    pads: Arc<OwnPads>,
    real_pad: String,
    own_pad: String,
}

fn pad(guid: Guid, name: &str) -> DeviceSummary {
    let mut summary = FakeJoystickSource::new().devices()[0];
    summary.device_guid = guid;
    summary.vendor_id = XBOX_VENDOR;
    summary.product_id = XBOX_PRODUCT;
    summary.name = [0; 260];
    for (slot, byte) in summary.name.iter_mut().zip(name.bytes()) {
        *slot = byte as std::ffi::c_char;
    }
    summary
}

fn rig(tag: &str) -> Rig {
    let clock = VirtualClock::new(std::time::UNIX_EPOCH, Duration::from_secs(1000));
    let source = FakeJoystickSource::with_vjoy(&[1]);
    let real = pad(gremlin_drivers::fakes::test_guid(0x50, false), "Real Pad");
    let own = pad(
        gremlin_drivers::fakes::test_guid(0x51, false),
        "Xbox 360 Controller",
    );
    let mut list = source.devices();
    list.push(real);
    list.push(own);
    let devices = Arc::new(Mutex::new(list));
    let present_list = Arc::clone(&devices);
    let own_key = crate::test_mode::guid_text(&own.device_guid);
    let real_key = crate::test_mode::guid_text(&real.device_guid);
    // Gremlin's pad was plugged in before this run and the settings remember it.
    let pads = Arc::new(OwnPads::new(
        Arc::new(clock.clone()),
        [own_key.clone()],
        Box::new(move || {
            lock(&present_list)
                .iter()
                .filter(|d| gremlin_drivers::xbox_own_pads::has_xbox_id(d.vendor_id, d.product_id))
                .map(|d| {
                    gremlin_drivers::xbox_own_pads::key(&crate::test_mode::guid_text(
                        &d.device_guid,
                    ))
                })
                .collect()
        }),
        Box::new(|_| {}),
    ));
    let list_for_describe = Arc::clone(&devices);
    let feeds = Feeds {
        output: Arc::new(gremlin_core::screen_saver::NoOutput),
        describe: describer(
            Arc::new(move || lock(&list_for_describe).clone()),
            Some(Arc::clone(&pads)),
            None,
        ),
    };
    let ssm = Ssm::build(
        Arc::new(clock.clone()),
        Arc::new(MainJobs::default()),
        None,
        &folder(tag),
        feeds,
    );
    Rig {
        clock,
        ssm,
        devices,
        pads,
        real_pad: real_key,
        own_pad: own_key,
    }
}

fn on(hold_s: i64, hold_controller: bool) -> Settings {
    Settings {
        enabled: true,
        hold_controller,
        controller_hold_s: hold_s,
        ..Settings::default()
    }
}

fn press(guid: &str) -> JoyEvent {
    JoyEvent::new(
        InputType::JoystickButton,
        InputId::Index(1),
        guid,
        InputValue::Button(true),
    )
}

fn axis(guid: &str, value: f64) -> JoyEvent {
    JoyEvent::new(
        InputType::JoystickAxis,
        InputId::Index(1),
        guid,
        InputValue::Axis(value),
    )
}

fn hold(r: &Rig) -> (String, String) {
    r.ssm.mode().tick();
    r.ssm.mode().hold_now()
}

fn stick() -> String {
    crate::test_mode::guid_text(&stick_guid())
}

fn vjoy() -> String {
    crate::test_mode::guid_text(&vjoy_guid(1))
}

#[test]
fn a_controller_press_holds_until_hold_for_has_passed() {
    let r = rig("hold");
    r.ssm.mode().apply(&on(60, true));
    assert!(r.ssm.activity().attached());
    assert_eq!(hold(&r), (String::new(), String::new()), "no use yet");
    r.ssm.joystick_event(&press(&stick()));
    assert_eq!(hold(&r), ("controller".into(), STICK_NAME.into()));
    r.clock.step(Duration::from_secs(59));
    assert_eq!(hold(&r).0, "controller", "59 s after the press");
    r.clock.step(Duration::from_secs(1));
    assert_eq!(hold(&r).0, "", "60 s after: the hold ends");
    r.ssm.end();
}

#[test]
fn nothing_is_fed_while_the_hold_is_off_or_the_mode_is_off() {
    let r = rig("off");
    // Mode off: the slot is not connected.
    r.ssm.joystick_event(&press(&stick()));
    assert!(!r.ssm.activity().attached());
    assert!(!r.ssm.activity().in_use().0);
    // Mode on, hold off: not connected either.
    r.ssm.mode().apply(&on(60, false));
    r.ssm.joystick_event(&press(&stick()));
    assert!(!r.ssm.activity().in_use().0);
    // Hold turned on: connected; turned off again: disconnected and cleared.
    r.ssm.mode().apply(&on(60, true));
    r.ssm.joystick_event(&press(&stick()));
    assert!(r.ssm.activity().in_use().0);
    r.ssm.mode().apply(&on(60, false));
    assert!(!r.ssm.activity().attached());
    assert!(
        !r.ssm.activity().in_use().0,
        "cleared when the hold goes off"
    );
    r.ssm.end();
}

#[test]
fn own_vjoy_and_own_xbox_pads_never_hold_but_a_real_pad_does() {
    let r = rig("own");
    r.ssm.mode().apply(&on(60, true));
    r.ssm.joystick_event(&press(&vjoy()));
    r.ssm.joystick_event(&press(&r.own_pad));
    assert_eq!(
        hold(&r).0,
        "",
        "Gremlin's own outputs are not a controller in use"
    );
    r.ssm.joystick_event(&press(&r.real_pad));
    assert_eq!(hold(&r), ("controller".into(), "Real Pad".into()));
    r.ssm.end();
}

#[test]
fn a_pad_gremlin_plugs_in_just_now_is_its_own() {
    let r = rig("plugging");
    r.ssm.mode().apply(&on(60, true));
    // The real pad appeared right after Gremlin said it was about to plug one in, and it was
    // not there before: it is Gremlin's (the old program's `own_pads.note_device`), so it never holds.
    lock(&r.devices).retain(|d| crate::test_mode::guid_text(&d.device_guid) != r.real_pad);
    r.pads.before_plug();
    let real = pad(gremlin_drivers::fakes::test_guid(0x50, false), "Real Pad");
    lock(&r.devices).push(real);
    r.ssm.joystick_event(&press(&r.real_pad));
    assert_eq!(hold(&r).0, "");
    r.ssm.end();
}

/// 33h: the describer hands the tracker each stick's own HID instance id, so two sticks of
/// one model (same vendor and product id) are told apart. Fails on the old code, whose
/// `ControllerInfo` carried no instance id.
#[test]
fn the_describer_reads_each_sticks_own_instance_id() {
    let first = FakeJoystickSource::new().devices()[0];
    let mut twin = first;
    twin.device_guid = gremlin_drivers::fakes::test_guid(0x60, false);
    let list = vec![first, twin];
    let reader: HidReader = Arc::new(move |guid: Guid| {
        if guid == first.device_guid {
            "HID\\VID_231D&PID_0200\\7&AAA&0&0000".to_owned()
        } else {
            "HID\\VID_231D&PID_0200\\7&BBB&0&0000".to_owned()
        }
    });
    let describe = describer(Arc::new(move || list.clone()), None, Some(reader));
    let a = describe(&crate::test_mode::guid_text(&first.device_guid)).unwrap();
    let b = describe(&crate::test_mode::guid_text(&twin.device_guid)).unwrap();
    assert_eq!((a.vendor_id, a.product_id), (b.vendor_id, b.product_id));
    assert_eq!(a.instance_id, "HID\\VID_231D&PID_0200\\7&AAA&0&0000");
    assert_eq!(b.instance_id, "HID\\VID_231D&PID_0200\\7&BBB&0&0000");
}

#[test]
fn devices_tab_controllers_never_hold() {
    let r = rig("ignored");
    r.ssm.mode().apply(&on(60, true));
    r.ssm
        .mode()
        .set_controller_ignored(&["HID\\VID_7E57&PID_0001&MI_00\\7&1".to_owned()]);
    r.ssm.joystick_event(&press(&stick()));
    assert_eq!(hold(&r).0, "");
    r.ssm.mode().set_controller_ignored(&[]);
    r.ssm.joystick_event(&press(&stick()));
    assert_eq!(hold(&r).0, "controller");
    r.ssm.end();
}

#[test]
fn axis_movement_counts_only_when_big_and_quick_and_a_resting_axis_never() {
    let r = rig("axis");
    r.ssm.mode().apply(&on(60, true));
    let id = stick();
    r.ssm.joystick_event(&axis(&id, 0.0));
    r.clock.step(Duration::from_millis(500));
    r.ssm.joystick_event(&axis(&id, 0.05)); // 2.5 % of the range: under Movement needed (5 %)
    assert_eq!(hold(&r).0, "");
    r.ssm.joystick_event(&axis(&id, 0.2)); // 10 % from the anchor, inside 1 s
    assert_eq!(hold(&r).0, "controller");
    r.ssm.end();
}

#[test]
fn a_hat_off_centre_counts_and_a_release_or_centred_hat_does_not() {
    let r = rig("hat");
    r.ssm.mode().apply(&on(60, true));
    let id = stick();
    let hat = |direction| {
        JoyEvent::new(
            InputType::JoystickHat,
            InputId::Index(1),
            &id,
            InputValue::Hat(direction),
        )
    };
    let mut release = press(&id);
    release.value = InputValue::Button(false);
    r.ssm.joystick_event(&release);
    r.ssm.joystick_event(&hat(HatDirection::Center));
    assert_eq!(hold(&r).0, "");
    r.ssm.joystick_event(&hat(HatDirection::North));
    assert_eq!(hold(&r).0, "controller");
    r.ssm.end();
}

/// Race: events arrive on the pump thread while the settings change on the main thread
/// (attach, detach, clear, Movement needed, Hold for, the ignored list). No deadlock, and once
/// the settings settle on "hold on" the next press holds and a device-wait hold ends on time.
#[test]
fn events_arriving_while_settings_change_never_deadlock_and_settle() {
    let r = rig("race");
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let fed = Arc::new(AtomicUsize::new(0));
    let started = Arc::new(Event::new());
    let feeder = {
        let started = Arc::clone(&started);
        let (ssm, stop, fed, id) = (
            Arc::clone(&r.ssm),
            Arc::clone(&stop),
            Arc::clone(&fed),
            stick(),
        );
        threads::start(
            "test joystick feed",
            move || {
                let mut value = 0.0;
                while !stop.load(Ordering::SeqCst) {
                    value = if value > 0.5 { -0.5 } else { value + 0.3 };
                    ssm.joystick_event(&axis(&id, value));
                    ssm.joystick_event(&press(&id));
                    fed.fetch_add(1, Ordering::SeqCst);
                    started.set();
                }
            },
            None,
        )
        .expect("thread")
    };
    // The feeder is running before the settings start to change (bounded wait).
    assert!(
        started.wait_timeout(Duration::from_secs(10)),
        "the feeder started"
    );

    for round in 0..300_i64 {
        r.ssm.mode().apply(&on(60 + round % 100, round % 3 != 0));
        r.ssm
            .mode()
            .set_controller_ignored(&[format!("HID\\VID_7E57&PID_{:04X}\\1", round % 4)]);
    }
    stop.store(true, Ordering::SeqCst);
    assert!(feeder.wait(Duration::from_secs(10)), "the feeder ended");
    assert!(fed.load(Ordering::SeqCst) > 0, "events were fed");
    r.ssm.mode().set_controller_ignored(&[]);
    r.ssm.mode().apply(&on(60, true));
    r.ssm.activity().clear();
    r.ssm.joystick_event(&press(&stick()));
    assert_eq!(hold(&r).0, "controller");
    r.clock.step(Duration::from_secs(60));
    assert_eq!(hold(&r).0, "");
    r.ssm.end();
}

// ---- The window's Refresh buttons in test mode (SSM-FIX) ----

/// The safety proof for the window's three Refresh buttons and the Ignore switch: on the
/// fakes layer (test mode, every cargo test) the window's backend runs on [`fakes::FakeScans`],
/// so a press reaches only the rows `test.set_scans` set. The real scans (HID reads,
/// `powercfg` through the elevation seam, which would raise a UAC prompt) are never built, so
/// no process starts; the real ones refuse under a cargo test with an error, the fakes answer.
#[cfg(feature = "qt")]
#[test]
fn the_refresh_buttons_in_test_mode_reach_only_the_fake_scans() {
    use gremlin_core::clock::Clock;
    use gremlin_core::config::Config;
    use gremlin_ui::screen_saver_state::ScreenSaverBackend;
    use gremlin_ui::screen_saver_window::{DevicesResult, RequestsResult, PROGRAMS, SYSTEM};
    for live in [None, Some(false), Some(true)] {
        let ssm = build(live, "scans");
        assert!(ssm.fakes().is_some(), "{live:?}");
        let dir = folder("scans_config");
        let clock: Arc<dyn Clock> = Arc::new(VirtualClock::starting_now());
        let config = Arc::new(Config::open(
            dir.join("configuration.json"),
            Arc::clone(&clock),
        ));
        let backend = window::make_backend(&ssm, &config, &clock);
        // Nothing set: the scans find nothing and say nothing (the real ones would read Windows).
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        assert!(
            matches!(backend.scan_devices(stop.clone()), DevicesResult::Found(rows) if rows.is_empty())
        );
        assert!(
            matches!(backend.list_requests(PROGRAMS), RequestsResult::Rows(rows) if rows.is_empty())
        );
        assert!(
            matches!(backend.list_requests(SYSTEM), RequestsResult::Rows(rows) if rows.is_empty())
        );
        // Ignore: refused by the fake, the elevated change is never run.
        assert_eq!(
            backend.set_ignored("RustDesk.exe", true, "PROCESS"),
            (false, "Windows didn't get administrator permission. Try again and choose Yes when Windows asks.".to_owned())
        );
        // What a test sets is what the buttons show.
        let fakes = ssm.fakes().unwrap();
        let set = serde_json::json!({
            "devices": [{"name": "PD200X", "rate": 18}],
            "requests": [
                {"name": "chrome.exe", "kind": "PROCESS", "display": true},
                {"name": "USB Audio", "kind": "DRIVER", "system": true},
            ],
            "set_ignored": "accepted",
        });
        fakes.scans.set(set.as_object().unwrap()).expect("set");
        match backend.scan_devices(stop) {
            DevicesResult::Found(rows) => {
                assert_eq!(rows.len(), 1);
                assert_eq!((rows[0].0.as_str(), rows[0].2), ("PD200X", 18.0));
            }
            _ => panic!("a scan"),
        }
        match backend.list_requests(PROGRAMS) {
            RequestsResult::Rows(rows) => {
                assert_eq!(
                    rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(),
                    ["chrome.exe"]
                );
            }
            _ => panic!("programs"),
        }
        match backend.list_requests(SYSTEM) {
            RequestsResult::Rows(rows) => {
                assert_eq!(
                    rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(),
                    ["USB Audio"]
                );
            }
            _ => panic!("system"),
        }
        assert_eq!(
            backend.set_ignored("chrome.exe", true, "PROCESS"),
            (true, String::new())
        );
        // R30: an ignored row that asks for the display is in the Programs list, after the rows
        // not ignored (`power_requests.split`); a test that read the list before Refresh
        // Programs had filled it saw no row, the program did not drop it.
        let set = serde_json::json!({"requests": [
            {"name": "chrome.exe", "kind": "PROCESS", "display": true, "ignored": true},
            {"name": "RustDesk.exe", "kind": "PROCESS", "display": true},
        ]});
        fakes.scans.set(set.as_object().unwrap()).expect("set");
        match backend.list_requests(PROGRAMS) {
            RequestsResult::Rows(rows) => {
                let seen: Vec<_> = rows.iter().map(|r| (r.name.as_str(), r.ignored)).collect();
                assert_eq!(seen, [("RustDesk.exe", false), ("chrome.exe", true)]);
            }
            _ => panic!("programs"),
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// A hub that only records who subscribed to what (no notice is delivered).
#[cfg(feature = "qt")]
#[derive(Default)]
struct RecordingHub {
    topics: std::sync::Mutex<Vec<gremlin_core::notices::Topic>>,
}

#[cfg(feature = "qt")]
impl gremlin_core::notices::NoticeHub for RecordingHub {
    fn subscribe(
        &self,
        topic: gremlin_core::notices::Topic,
        _delivery: gremlin_core::notices::Delivery,
        _handler: gremlin_core::notices::Handler,
    ) -> gremlin_core::notices::SubscriptionId {
        let mut topics = self.topics.lock().unwrap();
        topics.push(topic);
        gremlin_core::notices::SubscriptionId(topics.len() as u64)
    }
    fn unsubscribe(&self, _id: gremlin_core::notices::SubscriptionId) {}
    fn send(&self, _notice: gremlin_core::notices::Notice, _origin: gremlin_core::notices::Origin) {
    }
}

/// D51: the window's models follow the config only after the mode has its settings, as
/// The old program's model connected when the window opened: installing the window subscribes to
/// nothing; the program's start (which applies the saved settings first) subscribes the mode's
/// own follower and then the models', in that order.
#[cfg(feature = "qt")]
#[test]
fn the_windows_models_follow_the_config_only_after_the_mode_has_its_settings() {
    use gremlin_core::clock::Clock;
    use gremlin_core::config::Config;
    use gremlin_core::notices::Topic;
    let ssm = build(None, "d51");
    let dir = folder("d51_config");
    let clock: Arc<dyn Clock> = Arc::new(VirtualClock::starting_now());
    let config = Arc::new(Config::open(
        dir.join("configuration.json"),
        Arc::clone(&clock),
    ));
    let hub = Arc::new(RecordingHub::default());
    window::install(
        &ssm,
        &config,
        &(Arc::clone(&hub) as Arc<dyn gremlin_core::notices::NoticeHub>),
        &clock,
    );
    let config_follows = || {
        hub.topics
            .lock()
            .unwrap()
            .iter()
            .filter(|t| **t == Topic::ConfigChanged)
            .count()
    };
    assert_eq!(config_follows(), 0, "nothing follows before the start");
    ssm.start();
    assert_eq!(config_follows(), 2, "the mode's follower, then the models'");
    ssm.shutdown();
}
