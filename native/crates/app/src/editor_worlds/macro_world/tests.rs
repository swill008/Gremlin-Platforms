// SPDX-License-Identifier: GPL-3.0-only

//! Macro's world over the test-mode runtime: the Logical Device and OSC rows, the engine's
//! output module, the settings, the key table; the recorder over the engine's input path (the
//! fake Test Stick), a fake hook feed and fake OSC recorders. No hook, no real device.

use std::sync::atomic::AtomicBool;

use gremlin_core::event::InputId;
use gremlin_drivers::events::INPUT_BUTTON;
use serde_json::Map;

use super::*;
use crate::editor_worlds::claims::{AppOutputClaims, EngineClaims};
use crate::editor_worlds::testkit::{kit, Kit};

const STICK: &str = "11111111-1111-4111-8111-111111111111";

#[derive(Default)]
struct Hooks {
    calls: Mutex<Vec<String>>,
    mouse: AtomicBool,
}

impl RecorderHooks for Hooks {
    fn mouse_hook(&self, acquire: bool) {
        self.mouse.store(acquire, Ordering::SeqCst);
        self.calls.lock().unwrap().push(format!("mouse {acquire}"));
    }

    fn highlight(&self, hold: bool, holder: &str) {
        self.calls
            .lock()
            .unwrap()
            .push(format!("highlight {hold} {holder}"));
    }
}

#[derive(Default)]
struct Osc {
    sinks: Mutex<Vec<(u64, OscSink)>>,
    removed: Mutex<Vec<u64>>,
}

impl OscRecording for Osc {
    fn add(&self, sink: OscSink) -> u64 {
        let mut sinks = self.sinks.lock().unwrap();
        let id = sinks.len() as u64 + 1;
        sinks.push((id, sink));
        id
    }

    fn remove(&self, id: u64) {
        self.removed.lock().unwrap().push(id);
    }
}

struct World {
    kit: Kit,
    world: Arc<AppMacroWorld>,
    /// Keeps the tag alive: the world holds it weakly.
    _tag: Arc<MacroTag>,
    bus: Arc<ProgramBus>,
    hooks: Arc<Hooks>,
    osc: Arc<Osc>,
}

fn world(tag: &str) -> World {
    let hooks = Arc::new(Hooks::default());
    world_over(tag, Arc::clone(&hooks), hooks as _)
}

/// The world with `used` as its recorder hooks; `hooks` is only what the fake notes.
fn world_over(tag: &str, hooks: Arc<Hooks>, used: Arc<dyn RecorderHooks>) -> World {
    let kit = kit(tag, |_| {});
    let engine = kit.engine();
    let bus = engine.program_bus();
    let osc = Arc::new(Osc::default());
    let world = Arc::new(AppMacroWorld::new(MacroSources {
        logical: Arc::clone(&kit.owners.logical),
        osc: Arc::clone(&kit.owners.osc),
        claims: Arc::new(AppOutputClaims::new(Arc::new(EngineClaims::new(engine)))),
        facts: engine.program_facts(),
        keys: Arc::clone(&kit.owners.keys),
        layout: Arc::clone(&kit.owners.key_layout),
        config: Arc::clone(&kit.config) as _,
        clock: Arc::clone(&kit.clock),
        objects: Arc::clone(&kit.objects) as _,
        bus: Arc::clone(&bus),
        osc_recording: Arc::clone(&osc) as _,
        hooks: used,
    }));
    let macro_tag = Arc::new(MacroTag::new(Arc::clone(&world) as Arc<dyn MacroWorld>));
    world.bind(&macro_tag);
    World {
        kit,
        world,
        _tag: macro_tag,
        bus,
        hooks,
        osc,
    }
}

// `_plain(event)`: the editor's view of a queued event, as Python's `_plain` writes it.
#[test]
fn a_queued_event_is_plain_as_the_editor_reads_it() {
    let event = |t, id, value| Event::new(t, id, STICK, value);
    assert_eq!(
        plain_event(&event(
            InputType::JoystickButton,
            InputId::Index(3),
            InputValue::Button(true)
        )),
        json!({"kind": "button", "guid": STICK, "synthetic": false, "id": 3, "pressed": true})
    );
    assert_eq!(
        plain_event(&event(
            InputType::JoystickAxis,
            InputId::Index(2),
            InputValue::Axis(0.5)
        )),
        json!({"kind": "axis", "guid": STICK, "synthetic": false, "id": 2, "value": 0.5})
    );
    assert_eq!(
        plain_event(&event(
            InputType::JoystickHat,
            InputId::Index(1),
            InputValue::Hat(HatDirection::North)
        )),
        json!({"kind": "hat", "guid": STICK, "synthetic": false, "id": 1, "value": HatDirection::North.name()})
    );
    assert_eq!(
        plain_event(&event(
            InputType::Keyboard,
            InputId::Key {
                scan_code: 30,
                extended: true
            },
            InputValue::Button(false)
        )),
        json!({"kind": "key", "guid": STICK, "synthetic": false, "scan": 30, "ext": true, "pressed": false})
    );
    assert_eq!(
        plain_event(&event(
            InputType::Mouse,
            InputId::Index(11),
            InputValue::Button(true)
        ))["button"],
        "Wheel Down"
    );
    let mut synthetic = event(
        InputType::JoystickButton,
        InputId::Index(1),
        InputValue::Button(true),
    );
    synthetic.synthetic = true;
    assert_eq!(plain_event(&synthetic)["synthetic"], true);
}

// `_world`: "label", "logical_uid", "logical_ident", "logical_first", "osc_rows",
// "first_claimed".
#[test]
fn the_step_rules_read_labels_the_logical_device_osc_and_the_first_output() {
    let w = world("macro-reads");
    let stick = crate::test_mode::guid_text(&gremlin_drivers::fakes::stick_guid());
    assert_eq!(
        w.world.joystick_label(&stick, "axis", 1),
        "Test Stick - X Axis"
    );
    assert_eq!(
        w.world.joystick_label(&stick, "button", 3),
        "Test Stick - Button 3"
    );
    assert_eq!(
        w.world.joystick_label(&stick, "hat", 1),
        "Test Stick - Hat 1"
    );
    assert_eq!(
        w.world.joystick_label("nope", "button", 1),
        "nope - Button 1"
    );

    assert_eq!(w.world.logical_first(), None);
    w.kit
        .owners
        .logical
        .edit(|rows| rows.create(InputType::JoystickButton, None, None, "", "", None))
        .unwrap();
    let uid = w.world.logical_uid("button", 1).unwrap();
    assert_eq!(w.world.logical_ident(&uid), Some(("button".to_owned(), 1)));
    assert_eq!(w.world.logical_uid("hat", 9), None);
    assert_eq!(
        w.world.logical_first(),
        Some(("button".to_owned(), 1, json!(true))),
        "a button's start value is pressed"
    );
    w.kit
        .owners
        .logical
        .edit(|rows| rows.create(InputType::JoystickAxis, None, None, "", "", None))
        .unwrap();
    // Sorted by type name then label: the axis is first, at rest.
    let (kind, id, value) = w.world.logical_first().unwrap();
    assert_eq!((kind.as_str(), id), ("axis", 1));
    assert_eq!(value, json!(0.0));

    assert!(w.world.osc_rows().is_empty());
    w.kit
        .owners
        .osc
        .with_rows(|rows| rows.create(InputType::JoystickButton, "/a", None, None, &Map::new()))
        .unwrap();
    let rows = w.world.osc_rows();
    assert_eq!((rows[0].1.as_str(), rows[0].2.as_str()), ("/a", "button"));

    assert_eq!(w.world.first_claimed(), Some((1, "button".to_owned(), 1)));
    w.kit.finish();
}

#[test]
fn keys_are_looked_up_in_the_programs_one_table() {
    let w = world("macro-keys");
    let known = KeyTables::new()
        .static_keys()
        .next()
        .map(|(_, key)| (key.name().to_owned(), key.scan_code(), key.is_extended()))
        .unwrap();
    assert_eq!(w.world.key(known.1, known.2), Ok(known.0));
    // Test mode keeps this PC's layout (D-J3-TEST-KEY-LAYOUT): key 30 (A) is not in the table.
    assert!(
        w.world.key(30, false).is_ok(),
        "{:?}",
        w.world.key(30, false)
    );
    // (The error text for 0xFF is core's own tests': a real layout answers 0 for an unknown code.)
    w.kit.finish();
}

#[test]
fn the_clock_the_settings_and_the_holders() {
    let w = world("macro-config");
    let (a, b) = (w.world.clock_monotonic(), w.world.clock_monotonic());
    assert!(b >= a);
    assert!(w.world.clock_monotonic_ns() > 0);
    // The record settings are numbers (their defaults), never an error.
    let (change, interval) = w.world.record_settings();
    assert!(change >= 0.0 && interval >= 0.0);
    // `record-event-types` and `record-timings` round trip through Configuration.
    w.world
        .config_set("record-event-types", json!(["axis", "button"]));
    w.world.config_set("record-timings", json!(true));
    assert_eq!(
        w.world.record_defaults(),
        (vec!["axis".to_owned(), "button".to_owned()], true)
    );
    w.world.config_set("record-timings", json!(false));
    assert!(!w.world.record_defaults().1);
    // `record-<n>`: numbers from 1, one per recorder.
    assert_eq!(w.world.new_holder(), "record-1");
    assert_eq!(w.world.new_holder(), "record-2");
    w.kit.finish();
}

// `_listener`: the joystick listener is the engine's input path; the others are the program's
// hook feeds; a disconnect that finds nothing is ignored.
#[test]
fn the_joystick_listener_follows_the_engines_input_path_until_disconnected() {
    let w = world("macro-joystick");
    let stick = gremlin_drivers::fakes::stick_guid();
    w.world.listener(true, "joystick", 9);
    assert!(w.kit.engine().deliver(stick, INPUT_BUTTON, 1, 1));
    // The event is queued to the main thread (`QTimer.singleShot(0)`).
    assert_eq!(w.kit.objects.posted_count(), 1);
    w.kit.objects.run_posted();
    w.world.listener(false, "joystick", 9);
    assert!(w.kit.engine().deliver(stick, INPUT_BUTTON, 1, 0));
    assert_eq!(
        w.kit.objects.posted_count(),
        0,
        "disconnected: nothing queued"
    );
    w.world.listener(false, "joystick", 9);
    w.kit.finish();
}

#[test]
fn an_event_the_program_made_itself_is_not_recorded() {
    let w = world("macro-synthetic");
    w.world.listener(true, "joystick", 9);
    let mut event = Event::new(
        InputType::JoystickButton,
        InputId::Index(1),
        STICK,
        InputValue::Button(true),
    );
    w.bus.emit_joystick(&event);
    assert_eq!(w.kit.objects.posted_count(), 1);
    w.kit.objects.run_posted();
    event.synthetic = true;
    w.bus.emit_joystick(&event);
    assert_eq!(
        w.kit.objects.posted_count(),
        0,
        "GL-244: only what the hardware does"
    );
    w.kit.finish();
}

// Keyboard and mouse reach the recorder through the program's one bus; the recorder has no
// feed for virtual buttons (Run's stream).
#[test]
fn the_keyboard_and_mouse_listeners_are_the_programs_bus_and_virtual_has_none() {
    let w = world("macro-hooks");
    w.world.listener(true, "keyboard", 9);
    w.world.listener(true, "mouse", 9);
    w.world.listener(true, "virtual", 9);
    let key = Event::new(
        InputType::Keyboard,
        InputId::Key {
            scan_code: 30,
            extended: false,
        },
        gremlin_core::event::UUID_KEYBOARD,
        InputValue::Button(true),
    );
    w.bus.emit_keyboard(&key);
    assert_eq!(w.kit.objects.posted_count(), 1);
    w.kit.objects.run_posted();
    let click = Event::new(
        InputType::Mouse,
        InputId::Index(1),
        gremlin_core::event::UUID_KEYBOARD,
        InputValue::Button(true),
    );
    w.bus.emit_mouse(&click);
    assert_eq!(w.kit.objects.posted_count(), 1);
    w.kit.objects.run_posted();
    w.bus.emit_virtual(&click);
    assert_eq!(
        w.kit.objects.posted_count(),
        0,
        "no recorder feed for virtual buttons"
    );
    w.world.listener(false, "keyboard", 9);
    w.world.listener(false, "mouse", 9);
    w.world.listener(false, "virtual", 9);
    w.bus.emit_keyboard(&key);
    w.bus.emit_mouse(&click);
    assert_eq!(w.kit.objects.posted_count(), 0, "disconnected");
    w.world.mouse_hook(true);
    w.world.highlight(true, "record-1");
    w.world.highlight(false, "record-1");
    assert!(w.hooks.mouse.load(Ordering::SeqCst));
    assert_eq!(
        *w.hooks.calls.lock().unwrap(),
        [
            "mouse true",
            "highlight true record-1",
            "highlight false record-1"
        ]
    );
    w.kit.finish();
}

#[test]
fn osc_messages_reach_the_editor_until_the_recorder_is_removed() {
    let w = world("macro-osc");
    w.world.osc_recorder(true, 9);
    let sink = Arc::clone(&w.osc.sinks.lock().unwrap()[0].1);
    sink("u1", "axis", json!(0.25));
    assert_eq!(w.kit.objects.posted_count(), 1);
    w.world.osc_recorder(false, 9);
    assert_eq!(*w.osc.removed.lock().unwrap(), [1]);
    // A second remove finds nothing.
    w.world.osc_recorder(false, 9);
    assert_eq!(w.osc.removed.lock().unwrap().len(), 1);
    w.kit.finish();
}

// The recorder calls the editor's slots on the Qt thread; an editor that is gone says so.
#[test]
fn the_editors_slots_are_called_and_a_deleted_editor_answers_false() {
    let w = world("macro-editor");
    w.kit.objects.add_editor(4, 400);
    assert!(w
        .world
        .invoke_editor(4, "recordEvent", vec![json!(1), json!({"kind": "key"})]));
    assert_eq!(
        w.kit.objects.invoked(),
        [(
            400,
            "recordEvent".to_owned(),
            vec![json!(1), json!({"kind": "key"})]
        )]
    );
    w.kit.objects.drop_editor(4);
    assert!(!w.world.invoke_editor(4, "recordEvent", vec![json!(2)]));
    w.world.orphan_record(4, "event", json!({"kind": "key"}));
    assert_eq!(w.kit.objects.orphans().len(), 1);
    w.kit.finish();
}

#[test]
fn identifiers_of_the_logical_devices_controls_are_made_and_read() {
    let w = world("macro-ident");
    let address = w.world.identifier_make(77, "axis", Some(2));
    assert_eq!(w.kit.objects.parent_of(address), Some(77));
    assert_eq!(
        w.world.identifier_fields(address),
        Some(("axis".to_owned(), 2))
    );
    let none = w.world.identifier_make(77, "button", None);
    assert_eq!(w.world.identifier_fields(none), None, "no number yet");
    assert_eq!(w.world.identifier_fields(9), None);
    w.kit.finish();
}

// Record Inputs with the mouse wanted, through the real `ProgramRecorderHooks` over the one
// host (fake hooks): the mouse hook starts when the recorder asks and stops when it is done,
// and the recorder's highlight hold pauses input highlighting (S65).
#[test]
fn the_world_over_the_program_hooks_acquires_the_mouse_hook_and_holds_highlighting() {
    use crate::hook_host::{FakeHooks, HookHost, ProgramRecorderHooks};
    use crate::listener_host::{Highlight, HighlightHolds};
    let fake = FakeHooks::default();
    let host = HookHost::new(
        Box::new(fake.clone()),
        ProgramBus::new() as Arc<dyn crate::hook_host::MouseFeed>,
        false,
        Arc::new(|| {}),
    );
    let holds = Arc::new(HighlightHolds::new(Arc::new(
        gremlin_core::clock::VirtualClock::new(
            std::time::SystemTime::UNIX_EPOCH,
            std::time::Duration::from_secs(10),
        ),
    )));
    let used = Arc::new(ProgramRecorderHooks::over(
        Arc::clone(&host),
        Arc::clone(&holds) as Arc<dyn Highlight>,
    ));
    let w = world_over("hooks-real", Arc::new(Hooks::default()), used);
    w.world.mouse_hook(true);
    w.world.highlight(true, "record-1");
    assert_eq!(fake.calls(), ["mouse_acquire"]);
    assert!(holds.suspended());
    w.world.highlight(false, "record-1");
    w.world.mouse_hook(false);
    assert_eq!(fake.calls(), ["mouse_acquire", "mouse_release"]);
    assert!(!holds.suspended());
    w.kit.finish();
}
