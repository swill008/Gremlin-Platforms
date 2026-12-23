// SPDX-License-Identifier: GPL-3.0-only

//! The reason record and the run observers (06 S196, 13 S147).

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use super::records_built;
use crate::clock::VirtualClock;
use crate::error::Result;
use crate::event::{Event, InputId, InputType, InputValue, Value};
use crate::modules::TraceTap;
use crate::output::{Outputs, VJoyWrite};
use crate::profile_xml::{read, Element, Profile};
use crate::sync::lock;
use crate::trace::{self, Row, Tracer};
use crate::wiring::observe::Observers;
use crate::wiring::{
    note_reason, observers, Action, ActionContext, ActionFactory, BindingId, BuildContext,
    ClaimStep, EventSeen, InputState, PathRecord, Reason, RunObserver, Wiring,
};

// ---- Counting allocations on this thread ------------------------------------------------

struct Counting;

thread_local! {
    static COUNTING: Cell<bool> = const { Cell::new(false) };
    static ALLOCATIONS: Cell<u64> = const { Cell::new(0) };
}

#[allow(unsafe_code, reason = "a test allocator that forwards to the system's")]
// SAFETY: forwards every call to the system allocator unchanged.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if COUNTING.try_with(Cell::get).unwrap_or(false) {
            let _ = ALLOCATIONS.try_with(|n| n.set(n.get() + 1));
        }
        // SAFETY: the caller's layout, passed on.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: the caller's pointer and layout, passed on.
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static COUNTING_ALLOCATOR: Counting = Counting;

/// The allocations `f` makes on this thread.
fn allocations(f: impl FnOnce()) -> u64 {
    ALLOCATIONS.with(|n| n.set(0));
    COUNTING.with(|c| c.set(true));
    f();
    COUNTING.with(|c| c.set(false));
    ALLOCATIONS.with(Cell::get)
}

// ---- A profile on one stick --------------------------------------------------------------

const STICK: &str = "22222222-2222-4222-8222-222222222222";
/// The observer test's own stick, so other tests' wirings are told apart.
const WATCHED: &str = "33333333-3333-4333-8333-333333333333";

/// Writes vJoy 1 button 1 with the button's state (a stand-in for Map to vJoy).
struct Press;

impl Action for Press {
    fn process(&mut self, _: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        if let InputValue::Button(pressed) = value.current {
            ctx.outputs.write_vjoy(1, VJoyWrite::Button(1, pressed));
        }
        true
    }
}

/// A Condition whose test is false: it says so while a record is built, and to `explain`.
struct FalseCondition;

fn button_9() -> Reason {
    Reason::ConditionFalse {
        condition: "button 9 is pressed".into(),
    }
}

impl Action for FalseCondition {
    fn process(&mut self, _: &Event, _: &mut Value, _: &mut ActionContext<'_>) -> bool {
        note_reason(button_9);
        true
    }

    fn explain(&self, _: &Value, _: &dyn InputState) -> Option<Reason> {
        Some(button_9())
    }
}

/// Map to Xbox's stand-in: sends nothing here (the record reads where it sends from the
/// profile).
struct Quiet;

impl Action for Quiet {
    fn process(&mut self, _: &Event, _: &mut Value, _: &mut ActionContext<'_>) -> bool {
        true
    }
}

fn factory() -> ActionFactory {
    fn press(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
        Ok(Some(Box::new(Press)))
    }
    fn false_condition(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
        Ok(Some(Box::new(FalseCondition)))
    }
    fn quiet(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
        Ok(Some(Box::new(Quiet)))
    }
    let mut f = ActionFactory::new();
    f.register("press", press);
    f.register("false-condition", false_condition);
    f.register("map-to-xbox", quiet);
    f
}

fn prop(name: &str, value: &str) -> String {
    format!("<property type=\"string\"><name>{name}</name><value>{value}</value></property>")
}

fn action(id: &str, tag: &str, props: &[(&str, &str)]) -> String {
    let body: String = props.iter().map(|(n, v)| prop(n, v)).collect();
    format!("<action id=\"{id}\" type=\"{tag}\">{body}</action>")
}

fn root(id: &str, child: &str) -> String {
    format!(
        "<action id=\"{id}\" type=\"root\"><actions><action-id>{child}</action-id></actions>{}</action>",
        prop("activation-mode", "disallowed")
    )
}

/// Bindings on `stick`: (mode, button, root id).
fn profile(stick: &str, inputs: &[(&str, u32, &str)], library: &[String]) -> Profile {
    let mut xml = String::from("<profile version=\"16\"><inputs>");
    for (mode, id, root) in inputs {
        xml.push_str(&format!(
            "<input><device-id>{stick}</device-id><input-type>button</input-type>\
             <mode>{mode}</mode><input-id>{id}</input-id><action-configuration>\
             <root-action>{root}</root-action><behavior>button</behavior>\
             </action-configuration></input>"
        ));
    }
    xml.push_str("</inputs><library>");
    for a in library {
        xml.push_str(a);
    }
    xml.push_str(&format!(
        "</library><modes><mode>Default</mode><mode>Other</mode></modes><devices><device>\
         <device-id>{stick}</device-id><device-name>Test Stick</device-name></device></devices>\
         </profile>"
    ));
    read(&xml).unwrap()
}

/// Button 1: a false condition in Default, a press in Other. Button 2: Map to Xbox pad 1's A.
fn test_profile() -> Profile {
    profile(
        STICK,
        &[
            ("Default", 1, "r1"),
            ("Other", 1, "r2"),
            ("Default", 2, "r3"),
        ],
        &[
            root("r1", "c1"),
            root("r2", "p1"),
            root("r3", "x1"),
            action("c1", "false-condition", &[]),
            action("p1", "press", &[]),
            action(
                "x1",
                "map-to-xbox",
                &[("xbox-device-id", "1"), ("xbox-target", "a")],
            ),
        ],
    )
}

fn button(stick: &str, id: u32, pressed: bool) -> Event {
    Event::new(
        InputType::JoystickButton,
        InputId::Index(id),
        stick,
        InputValue::Button(pressed),
    )
}

/// A wiring in `mode` whose Trace tab is on with buttons 1 and 2 selected; the Path row as
/// `path` says.
fn traced(mode: &str, path: bool) -> (Wiring, Tracer) {
    let clock = VirtualClock::new(
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000),
        Duration::from_secs(1000),
    );
    let tracer = Tracer::new(Arc::new(clock), None);
    let device = trace::parse_uuid(STICK).unwrap();
    tracer.set_tick(device, trace::Kind::Button, 1, true);
    tracer.set_tick(device, trace::Kind::Button, 2, true);
    tracer.set_enabled(true);
    tracer.set_row(Row::Path, path);
    let tap = TraceTap::default();
    tap.set_tracer(tracer.clone());
    let mut w = Wiring::build(&test_profile(), &factory()).unwrap();
    w.start(mode);
    w.set_trace_tap(tap);
    (w, tracer)
}

fn path_lines(tracer: &Tracer) -> Vec<(String, String)> {
    tracer
        .lines()
        .into_iter()
        .filter(|l| l.point == trace::PATH)
        .map(|l| (l.control, l.detail))
        .collect()
}

/// Keeps what the run observers hear of one stick.
#[derive(Default)]
struct Watch {
    device: String,
    events: Mutex<Vec<EventSeen>>,
    ran: Mutex<Vec<BindingId>>,
    records: Mutex<Vec<PathRecord>>,
    stops: Mutex<u32>,
}

impl RunObserver for Watch {
    fn event(&self, seen: &EventSeen) {
        if seen.device == self.device {
            lock(&self.events).push(seen.clone());
        }
    }

    fn binding_ran(&self, binding: &BindingId) {
        if binding.device == self.device {
            lock(&self.ran).push(binding.clone());
        }
    }

    fn path(&self, record: &PathRecord) {
        if record.device == self.device {
            lock(&self.records).push(record.clone());
        }
    }

    fn run_stopped(&self) {
        *lock(&self.stops) += 1;
    }
}

// ---- 06 S196: the Path row -----------------------------------------------------------------

/// 06 S196: with the Path row and the control selected, a button whose binding's condition is
/// false writes one PATH line, and its record says "condition false" for that binding and
/// "another mode" for the binding in the other mode; the control column is the device's
/// name. Fails on the old code: there is no Path row, no PATH point and no record.
#[test]
fn a_false_condition_gives_condition_false_in_the_path_record() {
    let (mut w, tracer) = traced("Default", true);
    let watch = Arc::new(Watch {
        device: STICK.to_owned(),
        ..Watch::default()
    });
    let id = observers().add(Arc::clone(&watch) as Arc<dyn RunObserver>);
    w.process_event(button(STICK, 1, true));
    observers().remove(id);
    let records = lock(&watch.records).clone();
    assert_eq!(records.len(), 1, "{records:?}");
    let record = &records[0];
    assert_eq!(record.control, "button 1");
    assert_eq!(record.device_name, "Test Stick");
    assert_eq!(record.mode, "Default");
    assert_eq!(record.raw, 1.0);
    let why: Vec<(String, Reason)> = record
        .bindings
        .iter()
        .map(|b| (b.binding.mode.clone(), b.why.clone()))
        .collect();
    assert_eq!(
        why,
        [
            (
                "Default".to_owned(),
                Reason::ConditionFalse {
                    condition: "button 9 is pressed".into()
                }
            ),
            (
                "Other".to_owned(),
                Reason::AnotherMode {
                    mode: "Other".into()
                }
            ),
        ]
    );
    assert!(record.bindings.iter().all(|b| !b.ran));
    assert!(record.steps_us.iter().any(|(step, _)| step == "total"));
    let lines = path_lines(&tracer);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0].0, "Test Stick");
    assert!(
        lines[0]
            .1
            .starts_with("button 1 = 1 · claim free · mode Default · binding 1 (Default) not run: condition false (button 9 is pressed)"),
        "{}",
        lines[0].1
    );
}

/// 06 S196: a binding that sends to an Xbox pad has no claim step (Xbox outputs have no
/// claims); its record lists the action and the output it sends to. Fails on the old code:
/// no record.
#[test]
fn an_xbox_output_has_no_claim_step() {
    let (mut w, tracer) = traced("Default", true);
    w.process_event(button(STICK, 2, true));
    let lines = path_lines(&tracer);
    assert_eq!(lines.len(), 1, "{lines:?}");
    let detail = &lines[0].1;
    assert!(
        detail.starts_with("button 2 = 1 · no claim step · mode Default · binding 1 (Default) ran"),
        "{detail}"
    );
    assert!(detail.contains("Xbox 1 a"), "{detail}");
    let record = w.explain(STICK, "button 2", None).unwrap();
    assert_eq!(record.claim, ClaimStep::NoClaimStep);
    assert_eq!(record.outputs, ["Xbox 1 a"]);
}

/// 06 S196: with the Path row cleared (tracing on, the control selected) the wiring's check
/// allocates nothing and no record is built for an event; selected, one is. Fails on the old
/// code: there is no Path row or record to count.
#[test]
fn unticked_the_path_row_builds_nothing_and_allocates_nothing() {
    let (mut w, tracer) = traced("Default", false);
    let device = trace::parse_uuid(STICK).unwrap();
    let ticked = Some((device, trace::Kind::Button, 2));
    assert!(w.dispatch.path_begin(ticked).is_none());
    let made = allocations(|| {
        let none = w.dispatch.path_begin(ticked);
        assert!(none.is_none());
    });
    assert_eq!(made, 0, "the cleared check allocated");
    let before = records_built();
    w.process_event(button(STICK, 2, true));
    w.process_event(button(STICK, 2, false));
    assert_eq!(records_built(), before, "a record was built while cleared");
    assert!(path_lines(&tracer).is_empty());
    tracer.set_row(Row::Path, true);
    w.process_event(button(STICK, 2, true));
    assert_eq!(records_built(), before + 1);
    assert_eq!(path_lines(&tracer).len(), 1);
}

// ---- 13 S147: binding.explain --------------------------------------------------------------

/// 13 S147: `explain` on a control whose binding is in another mode answers "another mode"
/// and changes no output; the device may be named by the profile's name; an unknown device or
/// control is an error. Fails on the old code: there is no `explain`.
#[test]
fn explain_answers_another_mode_and_changes_no_output() {
    let (outputs, recorder) = Outputs::recording();
    let mut w = Wiring::build(&test_profile(), &factory()).unwrap();
    w.set_outputs(outputs);
    w.start("Default");
    w.apply(crate::wiring::Request::SwitchMode("Default".into()));
    // In Default, button 1's press binding lives in Other.
    let record = w.explain("Test Stick", "button 1", Some(1.0)).unwrap();
    let other = record
        .bindings
        .iter()
        .find(|b| b.binding.mode == "Other")
        .unwrap();
    assert!(!other.ran);
    assert_eq!(
        other.why,
        Reason::AnotherMode {
            mode: "Other".into()
        }
    );
    assert!(record.steps_us.is_empty());
    assert!(recorder.writes().is_empty(), "explain wrote an output");
    // In Other the press would run; still nothing is written.
    w.apply(crate::wiring::Request::SwitchMode("Other".into()));
    let record = w.explain(STICK, "button 1", None).unwrap();
    let own = record
        .bindings
        .iter()
        .find(|b| b.binding.mode == "Other")
        .unwrap();
    assert!(own.ran);
    assert_eq!(own.why, Reason::Ran);
    assert!(recorder.writes().is_empty(), "explain wrote an output");
    assert!(w.explain("No Such Stick", "button 1", None).is_err());
    assert!(w.explain(STICK, "lever 1", None).is_err());
}

/// 13 S147: a control of a known device that no mode of the running profile binds is refused,
/// as an unknown device is (the call answers `not_found`); a control bound only in another mode
/// is the profile's and is answered. Fails on the old code: `explain` answered a record with no
/// bindings for button 77.
#[test]
fn explain_refuses_a_control_no_mode_binds() {
    let mut w = Wiring::build(&test_profile(), &factory()).unwrap();
    w.start("Default");
    let refused = w.explain("Test Stick", "button 77", None).unwrap_err();
    assert!(
        refused.contains("'button 77'") && refused.contains("'Test Stick'"),
        "{refused}"
    );
    assert!(w.explain(STICK, "axis 1", None).is_err());
    w.apply(crate::wiring::Request::SwitchMode("Other".into()));
    let record = w.explain(STICK, "button 2", None).unwrap();
    assert_eq!(
        record.bindings[0].why,
        Reason::AnotherMode {
            mode: "Default".into()
        }
    );
}

/// 13 S147 with 06 S196 (FT-PATH-REASONS 2): `explain` asks the binding's actions, so a binding
/// whose Condition is false answers "not run: condition false" with the Condition's words, and
/// lists no action; a binding with no such action still answers "ran". Fails on the old code:
/// `Action` has no `explain`, and `explain` answered "ran" for the conditional binding.
#[test]
fn explain_asks_the_actions_so_a_false_condition_does_not_run() {
    let mut w = Wiring::build(&test_profile(), &factory()).unwrap();
    w.start("Default");
    let record = w.explain(STICK, "button 1", None).unwrap();
    let own = record
        .bindings
        .iter()
        .find(|b| b.binding.mode == "Default")
        .unwrap();
    assert!(!own.ran);
    assert_eq!(own.why, button_9());
    assert!(record.actions.is_empty(), "{:?}", record.actions);
    assert!(
        record
            .line_text()
            .contains("binding 1 (Default) not run: condition false (button 9 is pressed)"),
        "{}",
        record.line_text()
    );
    let record = w.explain(STICK, "button 2", None).unwrap();
    assert_eq!(record.bindings[0].why, Reason::Ran);
}

/// 13 S147 with 06 S196: the Run is given the program's device names when it is built, so
/// `explain` takes the name the screens show for a device the profile stores no name for, and
/// the record names the device so. Fails on the old code: the Run knew only the names the
/// profile stores, so with none `explain` answered "No device 'Program Stick'".
#[test]
fn explain_takes_the_programs_name_for_a_device_the_profile_does_not_name() {
    let mut p = test_profile();
    p.devices.clear();
    let mut f = factory();
    f.set_device_namer(Arc::new(|guid: &str, held: &str| {
        if crate::event::normalize_guid(guid) == crate::event::normalize_guid(STICK) {
            "Program Stick".to_owned()
        } else {
            held.to_owned()
        }
    }));
    let mut w = Wiring::build(&p, &f).unwrap();
    w.start("Default");
    let record = w.explain("Program Stick", "button 2", None).unwrap();
    assert_eq!(record.device_name, "Program Stick");
    assert_eq!(record.bindings[0].why, Reason::Ran);
    let by_id = w.explain(STICK, "button 2", None).unwrap();
    assert_eq!(by_id.device_name, "Program Stick");
    // Without the program's names, a device the profile does not name keeps its id.
    let mut w = Wiring::build(&p, &factory()).unwrap();
    w.start("Default");
    assert!(w.explain("Program Stick", "button 2", None).is_err());
    assert_eq!(
        w.explain(STICK, "button 2", None).unwrap().device_name,
        crate::event::normalize_guid(STICK)
    );
}

/// 06 S196 with 01 S225 ("Cleared means off"): an action's note while no record is built
/// makes no text and allocates nothing; while one is built it is kept. A false condition with
/// no words of its own has no bracket. Fails on the old code: `note_reason` took a ready
/// `Reason`, so the action made its text before the check, and an empty condition gave "()".
#[test]
fn a_note_makes_no_text_while_no_record_is_built() {
    let called = Cell::new(false);
    let made = allocations(|| {
        note_reason(|| {
            called.set(true);
            Reason::ConditionFalse {
                condition: "Condition: Throttle Button 3".to_owned(),
            }
        });
    });
    assert_eq!(made, 0, "a note while no record is built allocated");
    assert!(
        !called.get(),
        "the note's text was made while no record is built"
    );
    assert_eq!(
        Reason::ConditionFalse {
            condition: String::new()
        }
        .text(),
        "not run: condition false"
    );
    assert_eq!(
        Reason::ConditionFalse {
            condition: "Condition: Throttle Button 3".into()
        }
        .text(),
        "not run: condition false (Condition: Throttle Button 3)"
    );
}

// ---- The run observers ---------------------------------------------------------------------

/// The observers hear each event the wiring takes, each binding that ran and the Run's stop;
/// none is added at first, and one added does not ask for records. Fails on the old code:
/// there are no run observers.
#[test]
fn observers_hear_events_bindings_and_the_stop() {
    let registry = Observers::new();
    assert!(!registry.active());
    let watch = Arc::new(Watch {
        device: WATCHED.to_owned(),
        ..Watch::default()
    });
    let local = registry.add(Arc::clone(&watch) as Arc<dyn RunObserver>);
    assert!(registry.active());
    assert!(!registry.wants_path());
    registry.remove(local);
    assert!(!registry.active());

    let p = profile(
        WATCHED,
        &[("Default", 1, "r1")],
        &[root("r1", "p1"), action("p1", "press", &[])],
    );
    let mut w = Wiring::build(&p, &factory()).unwrap();
    w.start("Default");
    let id = observers().add(Arc::clone(&watch) as Arc<dyn RunObserver>);
    w.process_event(button(WATCHED, 1, true));
    w.stop();
    observers().remove(id);
    let events = lock(&watch.events).clone();
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(
        (events[0].kind.as_str(), events[0].index, events[0].value),
        ("button", 1, 1.0)
    );
    assert_eq!(events[0].device_name, "Test Stick");
    assert!(!events[0].keyboard);
    assert_eq!(
        lock(&watch.ran).clone(),
        [BindingId {
            device: WATCHED.to_owned(),
            control: "button 1".into(),
            mode: "Default".into(),
            n: 1,
        }]
    );
    assert!(*lock(&watch.stops) >= 1);
    assert!(
        lock(&watch.records).is_empty(),
        "no record without the Path row"
    );
}
