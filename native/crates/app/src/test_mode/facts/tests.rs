// SPDX-License-Identifier: GPL-3.0-only

//! WINDOW-SPEED (2026-12-21): one build's facts list the joysticks once, ask vJoy for its
//! devices once and each vJoy device's layout once, however many questions the build asks;
//! the next build sees a device plugged in. Counted on the test's own thread (the engine's
//! threads ask the drivers too, and are not counted).

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use gremlin_core::health::Facts;
use gremlin_core::usages::{AskOnce, UsageFacts};
use gremlin_drivers::abi::{DeviceSummary, Guid};
use gremlin_drivers::events::EventQueue;
use gremlin_drivers::fakes::{stick_guid, FakeJoystickSource, FakeVJoy};
use gremlin_drivers::hat::HatDirection;
use gremlin_drivers::source::JoystickSource;
use gremlin_drivers::vjoy_output::{VJoyDeviceState, VJoyOutput};

use crate::runtime::drivers::{Drivers, VJoyDriver};
use crate::runtime::main_jobs::MainJobs;
use crate::test_mode::{guid_text, Engine};
use gremlin_core::modules::Kind;

thread_local! {
    /// What this thread asked the drivers, by call.
    static ASKED: RefCell<BTreeMap<String, usize>> = RefCell::default();
}

fn count(call: String) {
    ASKED.with(|asked| *asked.borrow_mut().entry(call).or_default() += 1);
}

fn times(call: &str) -> usize {
    ASKED.with(|asked| asked.borrow().get(call).copied().unwrap_or_default())
}

fn forget() {
    ASKED.with(|asked| asked.borrow_mut().clear());
}

/// The fake joystick driver, counting `devices()`.
struct CountingSource(Arc<FakeJoystickSource>);

impl JoystickSource for CountingSource {
    fn devices(&self) -> Vec<DeviceSummary> {
        count("devices".to_owned());
        self.0.devices()
    }
    fn start(&self, queue: EventQueue) -> gremlin_core::Result<()> {
        self.0.start(queue)
    }
    fn stop(&self) {
        self.0.stop();
    }
    fn axis_raw(&self, guid: &Guid, index: u32) -> Option<i32> {
        self.0.axis_raw(guid, index)
    }
    fn device_name(&self, guid: &str) -> String {
        self.0.device_name(guid)
    }
}

/// The fake vJoy driver, counting `ids()` and each device's `button_count` (the real
/// driver's layout read).
struct CountingVJoy(Arc<FakeVJoy>);

impl VJoyOutput for CountingVJoy {
    fn acquire(&self, vjoy_id: u32) -> gremlin_core::Result<()> {
        self.0.acquire(vjoy_id)
    }
    fn relinquish(&self, vjoy_id: u32) {
        self.0.relinquish(vjoy_id);
    }
    fn set_axis(&self, vjoy_id: u32, axis: u32, value: f64) -> gremlin_core::Result<()> {
        self.0.set_axis(vjoy_id, axis, value)
    }
    fn set_button(&self, vjoy_id: u32, button: u32, pressed: bool) -> gremlin_core::Result<()> {
        self.0.set_button(vjoy_id, button, pressed)
    }
    fn set_hat(&self, vjoy_id: u32, hat: u32, direction: HatDirection) -> gremlin_core::Result<()> {
        self.0.set_hat(vjoy_id, hat, direction)
    }
    fn state(&self, vjoy_id: u32) -> Option<VJoyDeviceState> {
        self.0.state(vjoy_id)
    }
}

impl VJoyDriver for CountingVJoy {
    fn ids(&self) -> Vec<u32> {
        count("ids".to_owned());
        self.0.ids()
    }
    fn button_count(&self, vjoy_id: u32) -> u32 {
        count(format!("layout {vjoy_id}"));
        self.0.button_count(vjoy_id)
    }
}

/// An engine over the counting drivers (vJoy 1 and 2), its fake joystick driver and its
/// user folder.
fn counting_engine(tag: &str) -> (Arc<Engine>, Arc<FakeJoystickSource>, PathBuf) {
    let dir = std::env::temp_dir().join(format!("gremlin-app-facts-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let mut drivers = Drivers::fakes(&[1, 2]);
    let fakes = drivers.fakes.as_ref().unwrap();
    let source = Arc::clone(&fakes.source);
    drivers.source = Arc::new(CountingSource(Arc::clone(&fakes.source)));
    drivers.vjoy = Arc::new(CountingVJoy(Arc::clone(&fakes.vjoy)));
    let engine = Engine::over(drivers, &dir, Arc::new(MainJobs::default()), None, None).unwrap();
    (engine, source, dir)
}

/// Every device question a build asks, several times over, about three devices and three
/// vJoy devices (vJoy 3 isn't there).
fn ask_a_build(facts: &dyn UsageFacts, guids: &[String]) {
    for _ in 0..3 {
        for guid in guids {
            facts.plugged(guid, "");
            facts.device_name(guid, "");
            facts.device_ids(guid);
        }
        for vjoy_id in 1..=3 {
            facts.vjoy_off(vjoy_id);
            for kind in [Kind::Axis, Kind::Button, Kind::Hat] {
                facts.vjoy_driver_ids(vjoy_id, kind);
            }
        }
    }
}

fn the_guids() -> Vec<String> {
    vec![
        guid_text(&stick_guid()),
        guid_text(&gremlin_drivers::fakes::test_guid(77, false)),
        "{00000000-0000-0000-0000-00000000abcd}".to_owned(),
    ]
}

fn assert_asked_once(how: &str) {
    assert_eq!(
        times("devices"),
        1,
        "{how}: the joysticks listed per question"
    );
    assert_eq!(times("ids"), 1, "{how}: vJoy's devices asked per question");
    for vjoy_id in 1..=2 {
        assert_eq!(
            times(&format!("layout {vjoy_id}")),
            1,
            "{how}: vJoy {vjoy_id}'s layout read per question"
        );
    }
    assert_eq!(times("layout 3"), 0, "{how}: vJoy 3 isn't there");
}

/// Fails on the old code: there was no `Engine::build_facts` (nor a public `AskOnce`), and
/// the program's facts (`EngineFacts`) made a fresh `TestFacts` for every question, which
/// listed every joystick each time (`health_facts`), asked vJoy for its ids on every
/// `vjoy_off` and `vjoy_driver_ids`, and read the layout on every button question: this build
/// listed the joysticks and asked vJoy's ids dozens of times each, and each layout 3 times.
#[test]
fn one_build_lists_the_joysticks_once_and_asks_vjoy_once() {
    let (engine, _source, dir) = counting_engine("once");
    let guids = the_guids();
    forget();
    ask_a_build(&engine.build_facts(), &guids);
    assert_asked_once("Engine::build_facts");
    // The windows' path: the program's facts, through one AskOnce per build.
    let program = engine.program_facts();
    forget();
    ask_a_build(&AskOnce::new(&*program), &guids);
    assert_asked_once("AskOnce over the program's facts");
    // A live question still asks now, and lists nothing it doesn't need.
    forget();
    assert!(!program.vjoy_off(1));
    assert_eq!(times("devices"), 0, "a vJoy question listed the joysticks");
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// A device plugged in after one build is seen by the next build, through either path. Fails
/// on the old code by not compiling (no `Engine::build_facts`, `AskOnce` private); the old
/// code made fresh answers per question, so it saw the change too: this guards the new
/// snapshot against being kept past its build.
#[test]
fn the_next_build_sees_a_device_plugged_in() {
    let (engine, source, dir) = counting_engine("plug");
    let guid = guid_text(&gremlin_drivers::fakes::test_guid(78, false));
    let program = engine.program_facts();
    {
        let first = engine.build_facts();
        assert!(!first.plugged(&guid, ""));
        assert_eq!(first.device_ids(&guid), None);
        let walk = AskOnce::new(&*program);
        assert!(!walk.plugged(&guid, ""));
        source.plug("Throttle", 78, 2, 8, 0);
        assert!(!first.plugged(&guid, ""), "one build gives one answer");
        assert!(!walk.plugged(&guid, ""), "one build gives one answer");
    }
    let second = engine.build_facts();
    assert!(second.plugged(&guid, ""));
    assert!(second.device_ids(&guid).is_some());
    assert!(AskOnce::new(&*program).plugged(&guid, ""));
    drop(second);
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// The control API's `state` counts Health over one snapshot. Fails on the old code (it
/// compiles there): `state` asked a `TestFacts` that asked vJoy for its ids on each of the
/// profile's five Map to vJoy rows (`vjoy_off`, `vjoy_driver_ids`), so `ids` was asked about
/// ten times, not once.
///
/// The output module's claims are read before counting: they are that module's own cache,
/// read again at most once a second (`CLAIM_TTL`; the test clock doesn't move) and after a
/// module file changes, and its read lists vJoy's devices to match each module to its vJoy.
/// The first `vjoy_claim` after the profile opens would fill it inside `state`; that read is
/// the module's, not the build's.
#[test]
fn state_counts_health_over_one_snapshot() {
    const PROFILE: &str =
        include_str!("../../../../../../test/behaviour/profiles/avjoy_map_to_vjoy.xml");
    const VJOY_1: &str = include_str!(
        "../../../../../../test/behaviour/user/Gremlin Platforms/modules/vJoy 1/module.json"
    );
    const VJOY_1_DEVICE: &str = include_str!(
        "../../../../../../test/behaviour/user/Gremlin Platforms/modules/vJoy 1/device.json"
    );
    let (engine, _source, dir) = counting_engine("state");
    let module = dir.join("modules").join("vJoy 1");
    fs::create_dir_all(&module).unwrap();
    fs::write(module.join("module.json"), VJOY_1).unwrap();
    fs::write(module.join("device.json"), VJOY_1_DEVICE).unwrap();
    let path = dir.join("p.xml");
    fs::write(&path, PROFILE).unwrap();
    engine.open_here(path.to_str().unwrap()).unwrap();
    // The output module's claims, read as `state` reads them (`refresh_output` would drop
    // them again: a refresh sends the can't-send notice, which empties the cache).
    let _ = engine.output.vjoy_claim(1);
    forget();
    let state = engine.state();
    assert_eq!(
        state["health"],
        serde_json::json!(0),
        "every output is there"
    );
    assert!(times("devices") <= 1, "{} joystick lists", times("devices"));
    assert!(times("ids") <= 1, "{} vJoy id lists", times("ids"));
    assert!(times("layout 1") <= 1, "{} layout reads", times("layout 1"));
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}
