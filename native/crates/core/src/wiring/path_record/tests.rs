// SPDX-License-Identifier: GPL-3.0-only

//! The reason record and the run observers (06 S196, S201, S203; 13 S147; 16 S108).

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use super::{note_step_begin, note_step_end, note_taken, records_built, PathStep, TakenConnection};
use crate::clock::VirtualClock;
use crate::error::Result;
use crate::event::{Event, InputId, InputType, InputValue, Value};
use crate::flow::OUT;
use crate::input_thread::InputThread;
use crate::modules::TraceTap;
use crate::output::{Outputs, VJoyWrite};
use crate::profile_xml::{read, Element, Profile};
use crate::run_scope::AtStop;
use crate::sync::lock;
use crate::trace::{self, Row, Tracer};
use crate::wiring::actions::{property_text, Explain};
use crate::wiring::context::BoxIndex;
use crate::wiring::observe::Observers;
use crate::wiring::{
    note_reason, observers, Action, ActionContext, ActionFactory, BindingId, BuildContext,
    ClaimStep, EventSeen, InputState, LogicalDevice, ObserverSet, PathRecord, Reason, RunObserver,
    Wiring,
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

// ---- The boxes -------------------------------------------------------------------------------

const STICK: &str = "22222222-2222-4222-8222-222222222222";
/// The observer test's own stick, so other tests' wirings are told apart.
const WATCHED: &str = "33333333-3333-4333-8333-333333333333";
/// The stick of a wiring with observers of its own.
const OWN: &str = "8c8c8c8c-8c8c-4c8c-8c8c-8c8c8c8c8c8c";

/// Map to vJoy's stand-in: writes vJoy 1 button 1 with the button's state (the record reads
/// where it sends from the profile). A leaf: nothing leaves it.
struct Press;

impl Action for Press {
    fn process(&mut self, _: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        if let InputValue::Button(pressed) = value.current {
            ctx.outputs.write_vjoy(1, VJoyWrite::Button(1, pressed));
        }
        true
    }
}

/// A Condition whose test is false and that has nothing on false: it says so while a record is
/// built, and to `explain`.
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

    fn explain(&self, _: &Value, _: &dyn InputState, _: &str) -> Explain {
        Explain::Stop(button_9())
    }
}

/// A Condition whose test is true: it sends on from `true`.
struct TrueCondition;

impl Action for TrueCondition {
    fn process(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        ctx.emit("true", event, value);
        true
    }

    fn explain(&self, _: &Value, _: &dyn InputState, _: &str) -> Explain {
        Explain::Points(vec!["true".into()])
    }
}

/// A Tempo held long: it sends on from `long` at once.
struct LongTempo;

impl Action for LongTempo {
    fn process(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        ctx.emit("long", event, value);
        true
    }

    fn explain(&self, _: &Value, _: &dyn InputState, _: &str) -> Explain {
        Explain::Points(vec!["long".into()])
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

/// A Wait box that repeats `ROUNDS` times: on a press from outside its loop it sends on from
/// `out` every 10 ms from its Run timer, one send each time (a round when it is in a loop; what
/// comes back round the loop starts nothing).
struct Rounds;

const ROUNDS: u32 = 3;
const ROUND_MS: u64 = 10;

fn arm(ctx: &ActionContext<'_>, from: BoxIndex, event: Event, value: Value, left: u32) {
    let _ = ctx.timer(
        "test-rounds",
        Duration::from_millis(ROUND_MS),
        AtStop::Cancel,
        move |ctx| {
            ctx.emit_from(from, OUT, &event, &value);
            if left > 1 {
                arm(ctx, from, event, value, left - 1);
            }
        },
    );
}

impl Action for Rounds {
    fn process(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        if value.current == InputValue::Button(true) && ctx.arrival().round.is_none() {
            arm(ctx, ctx.current_box(), event.clone(), *value, ROUNDS);
        }
        true
    }
}

/// A Wait box whose loop runs to its end (as a Count or Toggle loop does): a press from outside
/// its loop sends a press on from `out` `ROUNDS` times, every 10 ms, from its Run timer, and
/// then the loop's closing release. While its loop runs it waits for that end, and it acts on
/// what meets it there (the owner's release, what comes back round the loop) without starting
/// again.
struct HeldRounds(Arc<AtomicBool>);

fn arm_held(
    ctx: &ActionContext<'_>,
    from: BoxIndex,
    event: Event,
    value: Value,
    running: Arc<AtomicBool>,
    left: u32,
) {
    let _ = ctx.timer(
        "test-held-rounds",
        Duration::from_millis(ROUND_MS),
        AtStop::Cancel,
        move |ctx| {
            if left == 0 {
                running.store(false, Ordering::SeqCst);
                let mut release = value;
                release.current = InputValue::Button(false);
                ctx.emit_from(from, OUT, &event, &release);
                return;
            }
            ctx.emit_from(from, OUT, &event, &value);
            arm_held(ctx, from, event, value, running, left - 1);
        },
    );
}

impl Action for HeldRounds {
    fn process(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        if value.current == InputValue::Button(true) && !self.0.swap(true, Ordering::SeqCst) {
            let (from, running) = (ctx.current_box(), Arc::clone(&self.0));
            arm_held(ctx, from, event.clone(), *value, running, ROUNDS);
        }
        true
    }

    fn waits_for_end(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// A Wait box's Hold loop as far as the pause goes: a press keeps its control's release
/// reaching the box while paused (16 S39). It passes on what reaches it.
struct HoldLoop;

impl Action for HoldLoop {
    fn process(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        if value.current == InputValue::Button(true) {
            ctx.keep_release_while_paused();
        }
        ctx.emit(OUT, event, value);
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
    fn true_condition(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
        Ok(Some(Box::new(TrueCondition)))
    }
    fn long_tempo(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
        Ok(Some(Box::new(LongTempo)))
    }
    fn quiet(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
        Ok(Some(Box::new(Quiet)))
    }
    fn rounds(e: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
        if property_text(e, "test-runs-to-its-end").is_some() {
            return Ok(Some(Box::new(HeldRounds(Arc::default()))));
        }
        Ok(Some(Box::new(Rounds)))
    }
    fn hold(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
        Ok(Some(Box::new(HoldLoop)))
    }
    fn unfinished(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
        Ok(None)
    }
    let mut f = ActionFactory::new();
    f.register("map-to-vjoy", press);
    f.register("false-condition", false_condition);
    f.register("condition", true_condition);
    f.register("tempo", long_tempo);
    f.register("map-to-xbox", quiet);
    f.register("map-to-keyboard", quiet);
    f.register("wait", rounds);
    f.register("hold", hold);
    f.register("unfinished", unfinished);
    f
}

// ---- Profiles (version 17) -------------------------------------------------------------------

fn prop(name: &str, value: &str) -> String {
    format!("<property type=\"string\"><name>{name}</name><value>{value}</value></property>")
}

/// A box of `tag` with these settings, then its connections (`point`, connection id, to).
fn action(id: &str, tag: &str, props: &[(&str, &str)], connects: &[(&str, &str, &str)]) -> String {
    let settings: String = props.iter().map(|(n, v)| prop(n, v)).collect();
    let out: String = connects
        .iter()
        .map(|(point, c, to)| format!("<connect id=\"{c}\" point=\"{point}\" to=\"{to}\"/>"))
        .collect();
    format!("<action id=\"{id}\" type=\"{tag}\">{settings}{out}</action>")
}

/// Map to vJoy to vJoy 1 button 1.
fn vjoy_button(id: &str) -> String {
    action(
        id,
        "map-to-vjoy",
        &[
            ("vjoy-device-id", "1"),
            ("vjoy-input-type", "button"),
            ("vjoy-input-id", "1"),
        ],
        &[],
    )
}

/// One input of `stick`: (type, mode, id, its starts: (start id, [(connection id, box)])).
type In<'a> = (
    &'a str,
    &'a str,
    u32,
    &'a [(&'a str, &'a [(&'a str, &'a str)])],
);

fn profile(stick: &str, inputs: &[In<'_>], library: &[String]) -> Profile {
    let mut xml = String::from("<profile version=\"17\"><inputs>");
    for (kind, mode, id, starts) in inputs {
        xml.push_str(&format!(
            "<input><device-id>{stick}</device-id><input-type>{kind}</input-type>\
             <mode>{mode}</mode><input-id>{id}</input-id>"
        ));
        let behavior = if *kind == "axis" { "axis" } else { "button" };
        for (start, to) in *starts {
            xml.push_str(&format!(
                "<binding id=\"{start}\"><behavior>{behavior}</behavior>"
            ));
            for (c, b) in *to {
                xml.push_str(&format!("<connect id=\"{c}\" to=\"{b}\"/>"));
            }
            xml.push_str("</binding>");
        }
        xml.push_str("</input>");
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
            ("button", "Default", 1, &[("s1", &[("c1", "f1")])]),
            ("button", "Other", 1, &[("s2", &[("c2", "p1")])]),
            ("button", "Default", 2, &[("s3", &[("c3", "x1")])]),
        ],
        &[
            action("f1", "false-condition", &[], &[]),
            vjoy_button("p1"),
            action(
                "x1",
                "map-to-xbox",
                &[("xbox-device-id", "1"), ("xbox-target", "a")],
                &[],
            ),
        ],
    )
}

/// Button 1 of `stick`: its start into a Condition (true) into a Tempo (long) into Map to vJoy.
fn condition_tempo(stick: &str) -> Profile {
    profile(
        stick,
        &[("button", "Default", 1, &[("s1", &[("c1", "cond")])])],
        &[
            action("cond", "condition", &[], &[("true", "c2", "tempo")]),
            action("tempo", "tempo", &[], &[("long", "c3", "out")]),
            vjoy_button("out"),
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

fn axis(stick: &str, id: u32, v: f64) -> Event {
    Event::new(
        InputType::JoystickAxis,
        InputId::Index(id),
        stick,
        InputValue::Axis(v),
    )
}

/// A wiring in `mode` whose Trace tab is on with buttons 1 and 2 selected; the Path row as
/// `path` says.
fn traced(mode: &str, path: bool) -> (Wiring, Tracer) {
    traced_with(mode, path, ObserverSet::Run)
}

/// [`traced`] reporting to `set`: a test that listens gives the wiring a list of its own, so
/// the other tests' wirings on the same stick are never heard.
fn traced_with(mode: &str, path: bool, set: ObserverSet) -> (Wiring, Tracer) {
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
    let mut w =
        Wiring::build_with_observers(&test_profile(), &factory(), LogicalDevice::default(), set)
            .unwrap();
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
    /// It wants a reason record for every event.
    wants: bool,
    /// Its axis rate (06 S203).
    rate: Option<f64>,
    events: Mutex<Vec<EventSeen>>,
    ran: Mutex<Vec<BindingId>>,
    records: Mutex<Vec<PathRecord>>,
    stops: Mutex<u32>,
}

impl Watch {
    fn of(device: &str, wants: bool) -> Arc<Self> {
        Arc::new(Self {
            device: crate::event::normalize_guid(device),
            wants,
            ..Self::default()
        })
    }

    fn records(&self) -> Vec<PathRecord> {
        lock(&self.records).clone()
    }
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

    fn wants_path(&self) -> bool {
        self.wants
    }

    fn axis_rate(&self) -> Option<f64> {
        self.rate
    }
}

/// A wiring of `p` that reports only to `own`, started in Default, with its Run timers on a
/// started input thread under a virtual clock.
fn own_on_input_thread(
    p: &Profile,
    own: &Arc<Observers>,
) -> (Arc<Mutex<Wiring>>, VirtualClock, InputThread<u32>) {
    own_on_input_thread_with(p, own, &factory())
}

/// [`own_on_input_thread`] with these builders.
fn own_on_input_thread_with(
    p: &Profile,
    own: &Arc<Observers>,
    f: &ActionFactory,
) -> (Arc<Mutex<Wiring>>, VirtualClock, InputThread<u32>) {
    let clock = VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::from_secs(100));
    let t: InputThread<u32> = InputThread::new(Arc::new(clock.clone()));
    t.start().unwrap();
    let mut w = Wiring::build_with_observers(
        p,
        f,
        LogicalDevice::default(),
        ObserverSet::Own(Arc::clone(own)),
    )
    .unwrap();
    w.start("Default");
    let scope = w.run_scope().clone();
    let w = Arc::new(Mutex::new(w));
    scope.set_host(Arc::new(t.clone()));
    let weak = Arc::downgrade(&w);
    scope.set_runner(Arc::new(move || {
        if let Some(w) = weak.upgrade() {
            lock(&w).run_due_timers();
        }
    }));
    (w, clock, t)
}

const LONG: Duration = Duration::from_secs(5);

// ---- 06 S196: the Path row -----------------------------------------------------------------

/// 06 S196: with the Path row and the control selected, a button whose binding's condition is
/// false writes one PATH line, and its record says "condition false" for that binding, with the
/// Condition as the box where the press stopped, and "another mode" for the binding in the
/// other mode; the control column is the device's name. Fails on the old code: the record had
/// no boxes (`steps`), and its words for another mode named the mode again.
#[test]
fn a_false_condition_gives_condition_false_in_the_path_record() {
    let own = Arc::new(Observers::new());
    let watch = Watch::of(STICK, false);
    own.add(Arc::clone(&watch) as Arc<dyn RunObserver>);
    let (mut w, tracer) = traced_with("Default", true, ObserverSet::Own(own));
    w.process_event(button(STICK, 1, true));
    let records = watch.records();
    assert_eq!(records.len(), 1, "{records:?}");
    let record = &records[0];
    assert_eq!(record.control, "button 1");
    assert_eq!(record.device_name, "Test Stick");
    assert_eq!(record.mode, "Default");
    assert_eq!(record.raw, 1.0);
    assert_eq!(record.round, None);
    let why: Vec<(String, Reason)> = record
        .bindings
        .iter()
        .map(|b| (b.binding.mode.clone(), b.why.clone()))
        .collect();
    assert_eq!(
        why,
        [
            ("Default".to_owned(), button_9()),
            (
                "Other".to_owned(),
                Reason::AnotherMode {
                    mode: "Other".into()
                }
            ),
        ]
    );
    assert!(record.bindings.iter().all(|b| !b.ran));
    let stopped: Vec<(&str, Option<&Reason>)> = record
        .steps
        .iter()
        .map(|s| (s.box_id.as_str(), s.stop.as_ref()))
        .collect();
    assert_eq!(stopped, [("f1", Some(&button_9()))]);
    assert!(record.outputs.is_empty(), "{:?}", record.outputs);
    assert!(record.steps_us.iter().any(|(step, _)| step == "total"));
    let lines = path_lines(&tracer);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0].0, "Test Stick");
    let detail = &lines[0].1;
    assert!(
        detail.starts_with(
            "button 1 = 1 · claim free · mode Default · binding 1 (Default) not run: button 9 is \
             pressed · binding 1 (Other) not run: another mode · "
        ),
        "{detail}"
    );
    assert!(
        detail.contains("false-condition (stopped here: button 9 is pressed (nothing on false))"),
        "{detail}"
    );
}

/// 13 S147, 06 S196: a press through a Map to vJoy and a Map to Keyboard lists both outputs in
/// the order the boxes ran. Fails on the old code: the list named vJoy and Xbox outputs only,
/// so the key was left out (`["vJoy 1 button 1"]`).
#[test]
fn the_outputs_list_every_output_box_that_ran_in_walk_order() {
    let key = "<action id=\"kb\" type=\"map-to-keyboard\"><input>\
        <property type=\"int\"><name>scan-code</name><value>118</value></property>\
        <property type=\"bool\"><name>is-extended</name><value>False</value></property>\
        </input></action>";
    let p = profile(
        OWN,
        &[(
            "button",
            "Default",
            1,
            &[("s1", &[("c1", "out"), ("c2", "kb")])],
        )],
        &[vjoy_button("out"), key.to_owned()],
    );
    let own = Arc::new(Observers::new());
    let watch = Watch::of(OWN, true);
    own.add(Arc::clone(&watch) as Arc<dyn RunObserver>);
    let (w, _clock, t) = own_on_input_thread(&p, &own);
    lock(&w).process_event(button(OWN, 1, true));
    let records = watch.records();
    assert_eq!(records.len(), 1, "{records:?}");
    assert_eq!(records[0].outputs, ["vJoy 1 button 1", "Keyboard F24"]);
    let explained = lock(&w).explain(OWN, "button 1", None).unwrap();
    assert_eq!(explained.outputs, ["vJoy 1 button 1", "Keyboard F24"]);
    assert!(t.stop(LONG).unwrap());
}

/// 06 S196: a binding that sends to an Xbox pad has no claim step (Xbox outputs have no
/// claims); its record lists the box and the output it sends to. Fails on the old code: the
/// record had no boxes (`steps`).
#[test]
fn an_xbox_output_has_no_claim_step() {
    let (mut w, tracer) = traced("Default", true);
    w.process_event(button(STICK, 2, true));
    let lines = path_lines(&tracer);
    assert_eq!(lines.len(), 1, "{lines:?}");
    let detail = &lines[0].1;
    assert!(
        detail.starts_with(
            "button 2 = 1 · no claim step · mode Default · binding 1 (Default) ran · Map to Xbox · \
             Xbox 1 a"
        ),
        "{detail}"
    );
    let record = w.explain(STICK, "button 2", None).unwrap();
    assert_eq!(record.claim, ClaimStep::NoClaimStep);
    assert_eq!(record.outputs, ["Xbox 1 a"]);
    assert_eq!(record.steps.len(), 1);
    assert_eq!(
        (
            record.steps[0].box_id.as_str(),
            record.steps[0].kind.as_str(),
            record.steps[0].name.as_str()
        ),
        ("x1", "map-to-xbox", "Map to Xbox")
    );
}

/// 06 S196, kept pin: with the Path row cleared (tracing on, the control selected) the wiring's
/// check allocates nothing and no record is built for an event; selected, one is. The engine's
/// box notes are one check each while no record is built and allocate nothing.
#[test]
fn unticked_the_path_row_builds_nothing_and_allocates_nothing() {
    let (mut w, tracer) = traced("Default", false);
    let device = trace::parse_uuid(STICK).unwrap();
    let ticked = Some((device, trace::Kind::Button, 2));
    let pressed = button(STICK, 2, true);
    assert!(w.dispatch.path_begin(ticked, &pressed).is_none());
    let made = allocations(|| {
        let none = w.dispatch.path_begin(ticked, &pressed);
        assert!(none.is_none());
        note_step_begin("x1", Some("c3"), Some(0.5));
        note_taken("true", "c4");
        note_step_end(Some(0.25), 7);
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

/// 06 S196, 16 S109, 13 S147: a press through a Condition and a Tempo records each box that
/// ran, in run order, with the connection it came in on (the start's own for the first box) and
/// the one it took out ("Condition → true", "Tempo → long"), the output written, and each box's
/// count; `binding.explain` gives the same boxes and connections. Fails on the old code: the
/// record was flat strings (the actions' names), with no box, connection or point; and on
/// 202e7924a the first box came in on no connection.
#[test]
fn a_press_through_condition_and_tempo_records_each_box_with_its_connections() {
    let own = Arc::new(Observers::new());
    let watch = Watch::of(OWN, true);
    own.add(Arc::clone(&watch) as Arc<dyn RunObserver>);
    let (w, _clock, t) = own_on_input_thread(&condition_tempo(OWN), &own);
    lock(&w).process_event(button(OWN, 1, true));
    let records = watch.records();
    assert_eq!(records.len(), 1, "{records:?}");
    let record = &records[0];
    let taken = |connection: &str, point: &str| TakenConnection {
        connection: connection.into(),
        point: point.into(),
    };
    // Box id, name, the connection it came in on, what it took, binding, runs.
    type Step<'a> = (
        &'a str,
        &'a str,
        Option<&'a str>,
        Vec<TakenConnection>,
        u32,
        u32,
    );
    let steps: Vec<Step> = record
        .steps
        .iter()
        .map(|s: &PathStep| {
            (
                s.box_id.as_str(),
                s.name.as_str(),
                s.came_in_on.as_deref(),
                s.took.clone(),
                s.binding,
                s.runs,
            )
        })
        .collect();
    assert_eq!(
        steps,
        [
            (
                "cond",
                "Condition",
                Some("c1"),
                vec![taken("c2", "true")],
                1,
                1
            ),
            (
                "tempo",
                "Tempo",
                Some("c2"),
                vec![taken("c3", "long")],
                1,
                1
            ),
            ("out", "Map to vJoy", Some("c3"), Vec::new(), 1, 1),
        ]
    );
    assert!(record.steps.iter().all(|s| s.stop.is_none()));
    assert_eq!(record.actions, ["Condition", "Tempo", "Map to vJoy"]);
    assert_eq!(record.outputs, ["vJoy 1 button 1"]);
    assert!(record.bindings[0].ran);
    assert!(
        record
            .line_text()
            .contains("binding 1 (Default) ran · Condition → true, Tempo → long, Map to vJoy · vJoy 1 button 1"),
        "{}",
        record.line_text()
    );
    let explained = lock(&w).explain(OWN, "button 1", None).unwrap();
    let walked: Vec<(&str, Option<&str>, Vec<TakenConnection>)> = explained
        .steps
        .iter()
        .map(|s| (s.box_id.as_str(), s.came_in_on.as_deref(), s.took.clone()))
        .collect();
    assert_eq!(
        walked,
        [
            ("cond", Some("c1"), vec![taken("c2", "true")]),
            ("tempo", Some("c2"), vec![taken("c3", "long")]),
            ("out", Some("c3"), Vec::new()),
        ]
    );
    assert!(explained.steps.iter().all(|s| s.us == 0));
    assert_eq!(explained.outputs, ["vJoy 1 button 1"]);
    assert!(t.stop(LONG).unwrap());
}

/// The boxes of each record after the first: (box, the connections it took).
fn later_boxes(records: &[PathRecord]) -> Vec<Vec<(String, Vec<String>)>> {
    records[1..]
        .iter()
        .map(|record| {
            record
                .steps
                .iter()
                .map(|s| {
                    (
                        s.box_id.clone(),
                        s.took.iter().map(|c| c.connection.clone()).collect(),
                    )
                })
                .collect()
        })
        .collect()
}

/// Presses button 1 of `p` and lets `sends` sends of its Wait box go, 10 ms apart, letting go
/// of the button right after send `release_after`; what the observer got.
fn press_and_play(p: &Profile, sends: u32, release_after: Option<u32>) -> Vec<PathRecord> {
    let own = Arc::new(Observers::new());
    let watch = Watch::of(OWN, true);
    own.add(Arc::clone(&watch) as Arc<dyn RunObserver>);
    let (w, clock, t) = own_on_input_thread(p, &own);
    lock(&w).process_event(button(OWN, 1, true));
    for sent in 1..=sends {
        clock.step(Duration::from_millis(ROUND_MS));
        assert!(t.wait_idle(LONG));
        if release_after == Some(sent) {
            lock(&w).process_event(button(OWN, 1, false));
        }
    }
    assert!(t.stop(LONG).unwrap());
    watch.records()
}

/// Button 1 of `OWN` into a Wait box with these settings in a loop: the Wait box sends on to a
/// Condition (true) that sends back to the Wait box and on to Map to vJoy.
fn wait_loop(settings: &[(&str, &str)]) -> Profile {
    profile(
        OWN,
        &[("button", "Default", 1, &[("s1", &[("c1", "wait")])])],
        &[
            action("wait", "wait", settings, &[("out", "c2", "back")]),
            action(
                "back",
                "condition",
                &[],
                &[("true", "c3", "wait"), ("true", "c4", "out")],
            ),
            vjoy_button("out"),
        ],
    )
}

/// The round each record is marked with.
fn rounds_of(records: &[PathRecord]) -> Vec<Option<u32>> {
    records.iter().map(|r| r.round).collect()
}

/// 06 S196, 16 S108, S79: each round of a Wait loop (a Wait box a connection leaving it comes
/// back to) is its own record, marked "round N", counting on from 1, for the binding the loop
/// belongs to, with the Wait box sending on, the boxes of the loop and the box after it; the
/// press itself is a record with no round. Fails on today's code: the round coming back to
/// the Wait box set its count back, so every round was "round 1".
#[test]
fn a_wait_loop_gives_one_record_per_round() {
    let records = press_and_play(&wait_loop(&[]), ROUNDS, None);
    let rounds = rounds_of(&records);
    assert_eq!(rounds, [None, Some(1), Some(2), Some(3)], "{records:?}");
    let one_round = vec![
        ("wait".to_owned(), vec!["c2".to_owned()]),
        ("back".to_owned(), vec!["c3".to_owned(), "c4".to_owned()]),
        ("wait".to_owned(), Vec::new()),
        ("out".to_owned(), Vec::new()),
    ];
    assert_eq!(later_boxes(&records), vec![one_round; 3]);
    for record in &records[1..] {
        assert_eq!(record.bindings.len(), 1, "{record:?}");
        assert_eq!(record.bindings[0].binding.n, 1);
        assert!(
            record.line_text().contains(" · round "),
            "{}",
            record.line_text()
        );
    }
}

/// 06 S196, 16 S31, S108: a Wait box with no loop through it is a plain delay: each later send
/// is a record of its own, for the binding it belongs to, with no round number. Fails on
/// today's code: every send of a Wait box was numbered as a round ("round 1").
#[test]
fn a_plain_delays_later_send_is_its_own_record_with_no_round() {
    let p = profile(
        OWN,
        &[("button", "Default", 1, &[("s1", &[("c1", "wait")])])],
        &[
            action("wait", "wait", &[], &[("out", "c2", "out")]),
            vjoy_button("out"),
        ],
    );
    let records = press_and_play(&p, ROUNDS, None);
    assert_eq!(rounds_of(&records), [None; 4], "{records:?}");
    let one_send = vec![
        ("wait".to_owned(), vec!["c2".to_owned()]),
        ("out".to_owned(), Vec::new()),
    ];
    assert_eq!(later_boxes(&records), vec![one_send; 3]);
    for record in &records[1..] {
        assert_eq!(record.bindings.len(), 1, "{record:?}");
        assert!(record.bindings[0].ran, "{record:?}");
        assert!(
            !record.line_text().contains(" · round "),
            "{}",
            record.line_text()
        );
    }
}

/// 06 S196, 16 S108 (A-5, A-11): a Wait loop that runs to its end closes with a release, and
/// that release is the loop's end, not a round: a record of its own with no round number, after
/// rounds 1 to 3. Fails on 89d73cbb5's code, where every Wait send was numbered (the release
/// read "round 1", as every round did), and on a count that numbered releases too ("round 4").
#[test]
fn a_wait_loops_closing_release_is_its_own_record_with_no_round() {
    let p = wait_loop(&[("test-runs-to-its-end", "1")]);
    let records = press_and_play(&p, ROUNDS + 1, None);
    assert_eq!(
        rounds_of(&records),
        [None, Some(1), Some(2), Some(3), None],
        "{records:?}"
    );
    let closing = &records[4];
    assert_eq!(closing.bindings.len(), 1, "{closing:?}");
    assert_eq!(closing.steps[0].box_id, "wait");
    assert!(
        !closing.line_text().contains(" · round "),
        "{}",
        closing.line_text()
    );
}

/// 16 S108 (A-5, A-11): an arrival with no round that meets a running Wait loop (here the
/// owner's release under a loop that runs to its end) is acted on but does not start the count
/// again: the rounds go on 2, 3 after it, and the release itself is a record with no round.
/// Fails on 89d73cbb5's code, where every round read "round 1", and on a count that any acted-on
/// arrival from outside the loop set back (the rounds after the release read 1, 2).
#[test]
fn a_release_that_meets_a_running_wait_loop_keeps_its_count() {
    let p = wait_loop(&[("test-runs-to-its-end", "1")]);
    let records = press_and_play(&p, ROUNDS + 1, Some(1));
    assert_eq!(
        rounds_of(&records),
        [None, Some(1), None, Some(2), Some(3), None],
        "{records:?}"
    );
}

/// 16 S26, S109, 05 S99: a press that reaches an unfinished box stops there: the live record
/// marks the box "left out" with its name, the binding did not run for that reason, and
/// `binding.explain` says the same words. Fails on today's code: the live record knew only a
/// loop's left-out boxes, so the step had no stop and the binding "ran".
#[test]
fn an_unfinished_box_is_a_left_out_stop_in_the_live_record() {
    let p = profile(
        OWN,
        &[("button", "Default", 1, &[("s1", &[("c1", "u")])])],
        &[action("u", "unfinished", &[], &[])],
    );
    let own = Arc::new(Observers::new());
    let watch = Watch::of(OWN, true);
    own.add(Arc::clone(&watch) as Arc<dyn RunObserver>);
    let (w, _clock, t) = own_on_input_thread(&p, &own);
    lock(&w).process_event(button(OWN, 1, true));
    let records = watch.records();
    assert_eq!(records.len(), 1, "{records:?}");
    let left_out = Reason::LeftOut {
        boxes: vec![crate::action_registry::shown_name("unfinished")],
    };
    let stops: Vec<(&str, Option<&Reason>)> = records[0]
        .steps
        .iter()
        .map(|s| (s.box_id.as_str(), s.stop.as_ref()))
        .collect();
    assert_eq!(stops, [("u", Some(&left_out))]);
    assert!(!records[0].bindings[0].ran);
    assert_eq!(records[0].bindings[0].why, left_out);
    let explained = lock(&w).explain(OWN, "button 1", None).unwrap();
    assert_eq!(explained.bindings[0].why, left_out);
    assert_eq!(explained.steps[0].stop, Some(left_out));
    assert!(t.stop(LONG).unwrap());
}

// ---- 13 S147: binding.explain --------------------------------------------------------------

/// 13 S147: `explain` on a control whose binding is in another mode answers "another mode"
/// and changes no output; the device may be named by the profile's name; an unknown device or
/// control is an error. Kept pin, rewritten for the version 17 file.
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
    assert_eq!(record.outputs, ["vJoy 1 button 1"]);
    assert!(recorder.writes().is_empty(), "explain wrote an output");
    assert!(w.explain("No Such Stick", "button 1", None).is_err());
    assert!(w.explain(STICK, "lever 1", None).is_err());
}

/// 13 S147: a control of a known device that no mode of the running profile binds is refused,
/// as an unknown device is (the call answers `not_found`); a control bound only in another mode
/// is the profile's and is answered. Kept pin, rewritten for the version 17 file.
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

/// 13 S147 with 06 S196: `explain` asks each box what it would do, so a binding whose Condition
/// stops the press answers "not run: condition false" with the Condition's words, the Condition
/// as the box where it stopped and no output; a binding with no such box still answers "ran".
/// Fails on the old code: `Action::explain` answered an `Option<Reason>`, and the record had no
/// boxes.
#[test]
fn explain_asks_the_boxes_so_a_false_condition_does_not_run() {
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
    assert_eq!(record.steps.len(), 1, "{:?}", record.steps);
    assert_eq!(record.steps[0].stop, Some(button_9()));
    assert!(record.outputs.is_empty(), "{:?}", record.outputs);
    assert!(
        record
            .line_text()
            .contains("binding 1 (Default) not run: button 9 is pressed"),
        "{}",
        record.line_text()
    );
    let record = w.explain(STICK, "button 2", None).unwrap();
    assert_eq!(record.bindings[0].why, Reason::Ran);
}

/// 16 S39, S109, 13 S147: while the profile is paused, the release that ends a Hold loop still
/// reaches its Wait box, so `binding.explain` says the release runs (as the live walk lets it)
/// and a press does not. Fails on today's code: explain answered "not run: paused" from whether
/// the binding leads to a box that runs while paused, alone.
#[test]
fn explain_says_a_hold_loops_release_runs_while_paused() {
    let p = profile(
        OWN,
        &[("button", "Default", 1, &[("s1", &[("c1", "hold")])])],
        &[
            action("hold", "hold", &[], &[("out", "c2", "out")]),
            vjoy_button("out"),
        ],
    );
    let mut w = Wiring::build(&p, &factory()).unwrap();
    w.start("Default");
    w.process_event(button(OWN, 1, true));
    w.set_active(false);
    let press = w.explain(OWN, "button 1", Some(1.0)).unwrap();
    assert_eq!(press.bindings[0].why, Reason::Paused, "{press:?}");
    let release = w.explain(OWN, "button 1", Some(0.0)).unwrap();
    assert!(release.bindings[0].ran, "{release:?}");
    let walked: Vec<(&str, Vec<TakenConnection>)> = release
        .steps
        .iter()
        .map(|s| (s.box_id.as_str(), s.took.clone()))
        .collect();
    // The release reaches the Wait box; the box after it is not on the way the pause keeps.
    assert_eq!(
        walked,
        [(
            "hold",
            vec![TakenConnection {
                connection: "c2".into(),
                point: OUT.into(),
            }]
        )]
    );
}

/// 06 S196, S200, 16 S109, 05 S67 (A-19): `binding.explain` walks the Run's own boxes and
/// connections, so it names the boxes the live record names: a connection to a box the profile
/// doesn't have runs nothing in either. Fails on today's code: explain walked a graph of its own
/// and listed the missing box as a step "left out", which the live record has not.
#[test]
fn explain_walks_the_runs_own_connections_as_the_live_record_does() {
    let p = profile(
        OWN,
        &[(
            "button",
            "Default",
            1,
            &[("s1", &[("c1", "cond"), ("c9", "gone")])],
        )],
        &[
            action(
                "cond",
                "condition",
                &[],
                &[("true", "c2", "gone"), ("true", "c3", "out")],
            ),
            vjoy_button("out"),
        ],
    );
    let own = Arc::new(Observers::new());
    let watch = Watch::of(OWN, true);
    own.add(Arc::clone(&watch) as Arc<dyn RunObserver>);
    let (w, _clock, t) = own_on_input_thread(&p, &own);
    lock(&w).process_event(button(OWN, 1, true));
    let live = watch.records();
    let explained = lock(&w).explain(OWN, "button 1", None).unwrap();
    let walk = |record: &PathRecord| -> Vec<(String, Option<String>, Vec<TakenConnection>)> {
        record
            .steps
            .iter()
            .map(|s| (s.box_id.clone(), s.came_in_on.clone(), s.took.clone()))
            .collect()
    };
    let taken = |connection: &str| TakenConnection {
        connection: connection.into(),
        point: "true".into(),
    };
    let expected = vec![
        (
            "cond".to_owned(),
            Some("c1".to_owned()),
            vec![taken("c2"), taken("c3")],
        ),
        ("out".to_owned(), Some("c3".to_owned()), Vec::new()),
    ];
    assert_eq!(walk(&live[0]), expected);
    assert_eq!(walk(&explained), expected);
    assert_eq!(live[0].bindings[0].why, explained.bindings[0].why);
    assert!(t.stop(LONG).unwrap());
}

/// 13 S147 with 06 S196: the Run is given the program's device names when it is built, so
/// `explain` takes the name the screens show for a device the profile stores no name for, and
/// the record names the device so. Kept pin, rewritten for the version 17 file.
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

/// 06 S196 with 01 S225 ("Cleared means off") and 16 S109: an action's note while no record is
/// built makes no text and allocates nothing. A reason's words carry no "not run:" or "stopped
/// here:", so the Path row and the chart say the same words; a false condition with no words of
/// its own has no bracket. Fails on the old code: there was no `words` (the text had "not run:"
/// in it and named the other mode again), and no left-out or failed reason.
#[test]
fn a_note_makes_no_text_while_no_record_is_built() {
    let called = Cell::new(false);
    let made = allocations(|| {
        note_reason(|| {
            called.set(true);
            Reason::ConditionFalse {
                condition: "Throttle Button 3 isn't held".to_owned(),
            }
        });
    });
    assert_eq!(made, 0, "a note while no record is built allocated");
    assert!(
        !called.get(),
        "the note's text was made while no record is built"
    );
    let words = |reason: Reason| reason.words();
    assert_eq!(
        words(Reason::ConditionFalse {
            condition: String::new()
        }),
        "condition false"
    );
    assert_eq!(
        words(Reason::ConditionFalse {
            condition: "Throttle Button 3 isn't held".into()
        }),
        "Throttle Button 3 isn't held"
    );
    assert_eq!(
        words(Reason::AnotherMode {
            mode: "Other".into()
        }),
        "another mode"
    );
    assert_eq!(words(Reason::Paused), "paused");
    assert_eq!(
        words(Reason::LeftOut {
            boxes: vec!["Tempo".into(), "Smart Toggle".into()]
        }),
        "left out (Tempo, Smart Toggle)"
    );
    assert_eq!(
        words(Reason::Failed {
            text: "no vJoy device 3".into()
        }),
        "failed: no vJoy device 3"
    );
}

// ---- The run observers (06 S201, S203) -------------------------------------------------------

/// The Run's observers hear each event the wiring takes, each binding that ran and the Run's
/// stop; none is added at first, and one added does not ask for records. Kept pin, rewritten
/// for the version 17 file.
#[test]
fn observers_hear_events_bindings_and_the_stop() {
    let registry = Observers::new();
    assert!(!registry.active());
    let watch = Watch::of(WATCHED, false);
    let local = registry.add(Arc::clone(&watch) as Arc<dyn RunObserver>);
    assert!(registry.active());
    assert!(!registry.wants_path());
    registry.remove(local);
    assert!(!registry.active());

    let p = profile(
        WATCHED,
        &[("button", "Default", 1, &[("s1", &[("c1", "p1")])])],
        &[vjoy_button("p1")],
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
            device: crate::event::normalize_guid(WATCHED),
            control: "button 1".into(),
            mode: "Default".into(),
            n: 1,
        }]
    );
    assert!(*lock(&watch.stops) >= 1);
    assert!(watch.records().is_empty(), "no record without the Path row");
}

/// 06 S201: each run has its own observers. An observer added to a wiring's own list hears that
/// wiring and never the Run; the Run's observers never hear a wiring with a list of its own.
/// Both wirings here report to lists of their own, so the program-wide list (other tests' Runs)
/// is never heard or fed; that `Wiring::build` reports to the program-wide list and Preview never
/// does is checked by which list each wiring holds (every report goes through it). Fails on the
/// old code: every wiring reported to the one program-wide list (`Observers::new` was private
/// and there was no `ObserverSet`).
#[test]
fn an_observer_of_a_second_list_never_hears_the_run() {
    let p = profile(
        OWN,
        &[("button", "Default", 1, &[("s1", &[("c1", "p1")])])],
        &[vjoy_button("p1")],
    );
    let own = Arc::new(Observers::new());
    let mine = Watch::of(OWN, true);
    own.add(Arc::clone(&mine) as Arc<dyn RunObserver>);
    let mut preview = Wiring::build_with_observers(
        &p,
        &factory(),
        LogicalDevice::default(),
        ObserverSet::Own(Arc::clone(&own)),
    )
    .unwrap();
    preview.start("Default");
    // The Run's observer listens for the same stick.
    let run_list = Arc::new(Observers::new());
    let runs = Watch::of(OWN, true);
    run_list.add(Arc::clone(&runs) as Arc<dyn RunObserver>);
    preview.process_event(button(OWN, 1, true));
    preview.stop();
    // (The `runs` checks below hold on any code, as nothing reports to that fresh list: the
    // pointer checks at the end are what prove Preview never reports to the program-wide list.)
    // And a Run on another stick is never heard by the wiring's own list.
    let watched = profile(
        WATCHED,
        &[("button", "Default", 1, &[("s1", &[("c1", "p1")])])],
        &[vjoy_button("p1")],
    );
    let mut run = Wiring::build_with_observers(
        &watched,
        &factory(),
        LogicalDevice::default(),
        ObserverSet::Own(Arc::clone(&run_list)),
    )
    .unwrap();
    run.start("Default");
    let other = Watch::of(WATCHED, true);
    own.add(Arc::clone(&other) as Arc<dyn RunObserver>);
    run.process_event(button(WATCHED, 1, true));
    assert_eq!(lock(&mine.events).len(), 1);
    assert_eq!(mine.records().len(), 1);
    assert_eq!(lock(&mine.ran).len(), 1);
    assert!(*lock(&mine.stops) >= 1);
    assert!(
        lock(&runs.events).is_empty(),
        "the Run's list heard Preview"
    );
    assert!(
        runs.records().is_empty(),
        "the Run's list got Preview's record"
    );
    assert!(lock(&runs.ran).is_empty(), "the Run's list counted Preview");
    assert!(lock(&other.events).is_empty(), "the own list heard the Run");
    assert!(
        other.records().is_empty(),
        "the own list got the Run's record"
    );
    let plain = Wiring::build(&watched, &factory()).unwrap();
    assert!(std::ptr::eq(plain.observers(), observers()));
    assert!(std::ptr::eq(preview.observers(), &*own));
    assert!(!std::ptr::eq(preview.observers(), observers()));
}

/// 06 S203, 16 S110: a path observer with an axis rate of 10 a second gets at most one record
/// per 0.1 s however fast the axis moves, then, once the window ends with no newer move, one
/// record for the last value; a button event is never held back. Fails on the old code: a path
/// observer was given a record for every axis event, and `RunObserver` had no `axis_rate`.
#[test]
fn a_path_observer_with_an_axis_rate_gets_one_record_per_window_and_the_last_value() {
    let p = profile(
        OWN,
        &[
            ("axis", "Default", 1, &[("s1", &[("c1", "x1")])]),
            ("button", "Default", 1, &[("s2", &[("c2", "p1")])]),
        ],
        &[
            action(
                "x1",
                "map-to-xbox",
                &[("xbox-device-id", "1"), ("xbox-target", "left-x")],
                &[],
            ),
            vjoy_button("p1"),
        ],
    );
    let own = Arc::new(Observers::new());
    let watch = Arc::new(Watch {
        device: crate::event::normalize_guid(OWN),
        wants: true,
        rate: Some(10.0),
        ..Watch::default()
    });
    own.add(Arc::clone(&watch) as Arc<dyn RunObserver>);
    let (w, clock, t) = own_on_input_thread(&p, &own);
    // 300 moves 1 ms apart: 0.3 s at 1000 a second.
    let mut last = 0.0;
    for i in 0..300u32 {
        last = f64::from(i) / 300.0;
        lock(&w).process_event(axis(OWN, 1, last));
        clock.step(Duration::from_millis(1));
        assert!(t.wait_idle(LONG));
    }
    let during = watch.records().len();
    assert!(
        (1..=4).contains(&during),
        "{during} records for 0.3 s at 10 a second"
    );
    // The window ends with no newer move: the last value arrives.
    clock.step(Duration::from_millis(150));
    assert!(t.wait_idle(LONG));
    let records = watch.records();
    let newest = records.last().unwrap();
    assert_eq!(newest.control, "axis 1");
    assert!((newest.raw - last).abs() < 1e-9, "{} != {last}", newest.raw);
    assert!(records.len() <= during + 1, "{records:?}");
    // A button right after a move is never held back.
    lock(&w).process_event(axis(OWN, 1, 0.5));
    let before = watch.records().len();
    lock(&w).process_event(button(OWN, 1, true));
    let records = watch.records();
    assert!(
        records[before..].iter().any(|r| r.control == "button 1"),
        "the button's record was held back"
    );
    assert!(t.stop(LONG).unwrap());
}

mod axis_window;
mod gate_cut;
mod wait_rounds;

/// 16 S109 (PF fault 9): where a press stopped at a false Condition, the words name the empty
/// point; a binding that did not run says only its reason. Fails on the old code: no
/// `stop_words`, the stop read like the not-run reason.
#[test]
fn a_stop_at_a_false_condition_says_nothing_on_false() {
    let stop = Reason::ConditionFalse {
        condition: String::new(),
    };
    assert_eq!(stop.stop_words(), "condition false (nothing on false)");
    assert_eq!(stop.words(), "condition false");
    let named = Reason::ConditionFalse {
        condition: "Button 5 isn't held".into(),
    };
    assert_eq!(named.words(), "Button 5 isn't held");
    assert_eq!(named.stop_words(), "Button 5 isn't held (nothing on false)");
    assert_eq!(Reason::Paused.stop_words(), "paused");
}
