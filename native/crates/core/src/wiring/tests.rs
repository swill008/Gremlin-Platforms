use super::*;
use crate::profile_xml::read;
use std::cell::RefCell;

const STICK: &str = "11111111-1111-4111-8111-111111111111";

/// The new modes of drained mode-change records.
fn modes_of(changes: Vec<mode_notice::ModeChange>) -> Vec<String> {
    changes.into_iter().map(|c| c.mode).collect()
}

thread_local! {
    static SEEN: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

thread_local! {
    /// The input the Trace tab holds as current each time a recorder runs.
    static SEEN_INPUT: RefCell<Vec<Option<(trace::DeviceKey, trace::Kind, u32)>>> =
        const { RefCell::new(Vec::new()) };
}

fn seen_input() -> Vec<Option<(trace::DeviceKey, trace::Kind, u32)>> {
    SEEN_INPUT.with(|s| std::mem::take(&mut *s.borrow_mut()))
}

fn seen() -> Vec<String> {
    SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()))
}

/// Records "label value mode-type" for every value its activation lets through.
struct Recorder {
    label: String,
    activation: Activation,
    always: bool,
}

impl Action for Recorder {
    fn process(&mut self, _: &Event, value: &mut Value, _: &mut ActionContext<'_>) -> bool {
        if !self.activation.should_execute(value, false) {
            return false;
        }
        let text = match value.current {
            InputValue::Axis(v) => format!("{v}"),
            InputValue::Button(p) => format!("{p}"),
            InputValue::Hat(d) => d.name().to_owned(),
        };
        let line = format!("{} {text} {:?}", self.label, value.mode_type());
        SEEN.with(|s| s.borrow_mut().push(line));
        SEEN_INPUT.with(|s| s.borrow_mut().push(trace::current_input()));
        true
    }

    fn waits_for_end(&self) -> bool {
        self.activation.awaiting_end()
    }

    fn always_execute(&self) -> bool {
        self.always
    }
}

fn build_recorder(e: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Ok(Some(Box::new(Recorder {
        label: property_text(e, "label").unwrap_or_default(),
        activation: Activation::from_element(e)?,
        always: property_text(e, "always").as_deref() == Some("True"),
    })))
}

fn build_unfinished(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Ok(None)
}

/// Doubles the value for the actions after it.
struct Doubler;

impl Action for Doubler {
    fn process(&mut self, _: &Event, value: &mut Value, _: &mut ActionContext<'_>) -> bool {
        if let InputValue::Axis(v) = value.current {
            value.current = InputValue::Axis(v * 2.0);
        }
        true
    }
}

fn build_doubler(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Ok(Some(Box::new(Doubler)))
}

/// Asks for a switch to its mode on press (a stand-in for Change Mode).
struct Switcher {
    mode: String,
    requests: Requests,
}

impl Action for Switcher {
    fn process(&mut self, _: &Event, value: &mut Value, _: &mut ActionContext<'_>) -> bool {
        if value.current == InputValue::Button(true) {
            self.requests.push(Request::SwitchMode(self.mode.clone()));
        }
        true
    }
}

fn build_switcher(e: &Element, ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Ok(Some(Box::new(Switcher {
        mode: property_text(e, "mode").unwrap_or_default(),
        requests: ctx.requests(),
    })))
}

fn factory() -> ActionFactory {
    let mut f = ActionFactory::new();
    f.register("recorder", build_recorder);
    f.register("unfinished", build_unfinished);
    f.register("doubler", build_doubler);
    f.register("switcher", build_switcher);
    f
}

fn prop(name: &str, value: &str) -> String {
    format!("<property type=\"string\"><name>{name}</name><value>{value}</value></property>")
}

/// A library action of `tag` with these properties.
fn action(id: &str, tag: &str, props: &[(&str, &str)]) -> String {
    let body: String = props.iter().map(|(n, v)| prop(n, v)).collect();
    format!("<action id=\"{id}\" type=\"{tag}\">{body}</action>")
}

fn recorder(id: &str, label: &str, activation: &str) -> String {
    action(
        id,
        "recorder",
        &[("label", label), ("activation-mode", activation)],
    )
}

fn root(id: &str, children: &[&str]) -> String {
    let ids: String = children
        .iter()
        .map(|c| format!("<action-id>{c}</action-id>"))
        .collect();
    format!(
        "<action id=\"{id}\" type=\"root\"><actions>{ids}</actions>{}</action>",
        prop("activation-mode", "disallowed")
    )
}

/// One input: (type, mode, id, root id, virtual-button XML or "").
type In<'a> = (&'a str, &'a str, &'a str, &'a str, &'a str);

fn profile(inputs: &[In<'_>], library: &[String], modes: &str) -> Profile {
    let mut xml = String::from("<profile version=\"16\"><inputs>");
    for (kind, mode, id, root, vb) in inputs {
        let behavior = if vb.is_empty() { kind } else { &"button" };
        xml.push_str(&format!(
            "<input><device-id>{STICK}</device-id><input-type>{kind}</input-type>\
             <mode>{mode}</mode><input-id>{id}</input-id><action-configuration>\
             <root-action>{root}</root-action><behavior>{behavior}</behavior>{vb}\
             </action-configuration></input>"
        ));
    }
    xml.push_str("</inputs><library>");
    for a in library {
        xml.push_str(a);
    }
    xml.push_str(&format!("</library><modes>{modes}</modes></profile>"));
    read(&xml).unwrap()
}

fn wiring(p: &Profile, mode: &str) -> Wiring {
    let mut w = Wiring::build(p, &factory()).unwrap();
    w.start(mode);
    w
}

fn button(id: u32, pressed: bool) -> Event {
    Event::new(
        InputType::JoystickButton,
        InputId::Index(id),
        STICK,
        InputValue::Button(pressed),
    )
}

fn axis(id: u32, v: f64) -> Event {
    Event::new(
        InputType::JoystickAxis,
        InputId::Index(id),
        STICK,
        InputValue::Axis(v),
    )
}

fn hat(id: u32, d: HatDirection) -> Event {
    Event::new(
        InputType::JoystickHat,
        InputId::Index(id),
        STICK,
        InputValue::Hat(d),
    )
}

const MODES: &str = "<mode>Default</mode><mode parent=\"Default\">Child</mode>\
                     <mode parent=\"Child\">Grandchild</mode><mode>Other</mode>";

/// Button 1: "parent" in Default, "own" in Child. Button 2: "base" in Default only.
fn two_mode_profile() -> Profile {
    profile(
        &[
            ("button", "Default", "1", "r1", ""),
            ("button", "Child", "1", "r2", ""),
            ("button", "Default", "2", "r3", ""),
        ],
        &[
            root("r1", &["a1"]),
            root("r2", &["a2"]),
            root("r3", &["a3"]),
            recorder("a1", "parent", "both"),
            recorder("a2", "own", "both"),
            recorder("a3", "base", "both"),
        ],
        MODES,
    )
}

#[test]
fn dispatch_reaches_the_binding_of_the_current_mode() {
    let mut w = wiring(&two_mode_profile(), "Default");
    w.process_event(button(1, true));
    w.process_event(button(1, false));
    assert_eq!(seen(), ["parent true Native", "parent false Native"]);
    w.process_event(button(9, true));
    assert!(seen().is_empty());
}

/// 01 S179: an event the pump stamped, handled by the wiring, gives the driver-to-emit,
/// queue-wait, gate-to-wiring and actions hops in the 10 s TIMING line; an unstamped
/// event counts nowhere.
#[test]
fn process_event_feeds_the_timing_probes() {
    use crate::trace_timing::{counter, RxStamp};
    let clock = crate::clock::VirtualClock::new(
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000),
        Duration::from_secs(1000),
    );
    let tracer = Tracer::new(Arc::new(clock.clone()), None);
    tracer.set_timing(true);
    tracer.set_enabled(true);
    let mut w = wiring(&two_mode_profile(), "Default");
    w.set_tracer(tracer.clone());
    let mut stamped = button(1, true);
    let t0 = counter();
    stamped.t_rx = Some(RxStamp(t0, t0 + 500_000));
    w.process_event(stamped);
    w.process_event(button(2, true)); // not stamped by the pump
    assert_eq!(seen(), ["parent true Native", "base true Native"]);
    clock.step(Duration::from_secs(10));
    let lines: Vec<String> = tracer
        .lines()
        .into_iter()
        .filter(|l| l.point == trace::TIMING)
        .map(|l| l.detail)
        .collect();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains(" 10 s: 1 events (1 devices) · driver to emit median 0.50 ms"));
    for hop in ["hand-over", "gate to wiring", "actions"] {
        assert!(lines[0].contains(hop), "{hop}: {}", lines[0]);
    }
    // Timing off: the same call leaves no trace.
    tracer.set_timing(false);
    let before = tracer.lines().len();
    w.process_event(button(1, false));
    clock.step(Duration::from_secs(20));
    assert_eq!(tracer.lines().len(), before);
}

/// The Input Monitor tap's records: (event, bindings, paused).
#[derive(Default)]
struct Tap(Mutex<Vec<(Event, Vec<MonitorBinding>, bool)>>, bool);

impl MonitorTap for Tap {
    fn enabled(&self) -> bool {
        self.1
    }

    fn record(&self, event: &Event, callbacks: &[MonitorBinding], paused: bool) {
        lock(&self.0).push((event.clone(), callbacks.to_vec(), paused));
    }
}

/// A wiring over `two_mode_profile` whose Trace tab is on, with `ticked` buttons ticked.
fn traced(ticked: &[u32]) -> (Wiring, Tracer) {
    let clock = crate::clock::VirtualClock::new(
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000),
        Duration::from_secs(1000),
    );
    let tracer = Tracer::new(Arc::new(clock), None);
    let device = trace::parse_uuid(STICK).unwrap();
    for &id in ticked {
        tracer.set_tick(device, trace::Kind::Button, id, true);
    }
    tracer.set_enabled(true);
    let tap = TraceTap::default();
    tap.set_tracer(tracer.clone());
    let mut w = wiring(&two_mode_profile(), "Default");
    w.set_trace_tap(tap);
    (w, tracer)
}

fn wiring_lines(tracer: &Tracer) -> Vec<(String, String)> {
    tracer
        .lines()
        .into_iter()
        .filter(|l| l.point == trace::WIRING)
        .map(|l| (l.control, l.detail))
        .collect()
}

/// 02 S95, 01 S147 (TRACE-WIRING-TAP): a ticked control's event writes one WIRING line
/// ("claimed · mode M · ran <actions>") and its actions run with that input current; the
/// input is let go after. Fails on the old code: no line, no current input.
#[test]
fn a_ticked_input_writes_the_wiring_line_and_is_current_while_it_runs() {
    let (mut w, tracer) = traced(&[1]);
    w.process_event(button(1, true));
    let device = trace::parse_uuid(STICK).unwrap();
    assert_eq!(seen_input(), [Some((device, trace::Kind::Button, 1))]);
    assert_eq!(trace::current_input(), None);
    let ran = crate::health::action_name("recorder");
    assert_eq!(
        wiring_lines(&tracer),
        [(
            format!("{STICK} Button 1"),
            format!("claimed · mode Default · ran {ran}")
        )]
    );
}

/// An unticked control writes no WIRING line and no input is current while it runs.
/// (Passes on the old code too: the guard against a line for every input.)
#[test]
fn an_unticked_input_writes_no_wiring_line_and_is_not_current() {
    let (mut w, tracer) = traced(&[1]);
    w.process_event(button(2, true));
    assert_eq!(seen_input(), [None]);
    assert!(wiring_lines(&tracer).is_empty());
    // Tracing off: a ticked control writes nothing either.
    tracer.set_enabled(false);
    w.process_event(button(1, true));
    assert_eq!(seen_input(), [None]);
    assert!(wiring_lines(&tracer).is_empty());
}

/// With no binding the line says so, and a paused Run says "paused" (Python's wording).
/// Fails on the old code: no line.
#[test]
fn the_wiring_line_names_no_actions_and_paused() {
    let (mut w, tracer) = traced(&[7]);
    w.process_event(button(7, true));
    w.apply(Request::Pause);
    w.process_event(button(7, false));
    assert_eq!(
        wiring_lines(&tracer)
            .into_iter()
            .map(|(_, detail)| detail)
            .collect::<Vec<_>>(),
        [
            "claimed · mode Default · no actions",
            "claimed · mode Default · paused"
        ]
    );
}

#[test]
fn the_input_monitor_sees_each_event_with_its_bindings_actions() {
    let p = profile(
        &[("button", "Default", "1", "r1", "")],
        &[
            root("r1", &["a1", "v1", "x1"]),
            recorder("a1", "rec", "both"),
            action(
                "v1",
                "map-to-vjoy",
                &[
                    ("vjoy-device-id", "2"),
                    ("vjoy-input-type", "axis"),
                    ("vjoy-input-id", "3"),
                ],
            ),
            action(
                "x1",
                "map-to-xbox",
                &[("xbox-device-id", "1"), ("xbox-target", "Left-Trigger")],
            ),
        ],
        MODES,
    );
    let mut w = wiring(&p, "Default");
    let tap = Arc::new(Tap(Mutex::default(), true));
    w.set_monitor(Arc::clone(&tap) as Arc<dyn MonitorTap>);
    w.process_event(button(1, true));
    w.process_event(button(9, true));
    let _ = seen();
    let got = lock(&tap.0);
    assert_eq!(got.len(), 2);
    assert_eq!(
        got[0].1,
        vec![MonitorBinding::Actions(vec![
            MonitorAction {
                tag: "recorder".into(),
                vjoy: None,
                xbox: None
            },
            MonitorAction {
                tag: "map-to-vjoy".into(),
                vjoy: Some((2, 2, 3)),
                xbox: None
            },
            MonitorAction {
                tag: "map-to-xbox".into(),
                vjoy: None,
                xbox: Some((1, "left_trigger".into()))
            },
        ])]
    );
    assert!(!got[0].2, "not paused");
    assert_eq!(got[1].1, Vec::new(), "no bindings");
    // The event is recorded in the current mode.
    assert_eq!(got[0].0.mode, "Default");
}

#[test]
fn the_input_monitor_costs_one_check_while_off() {
    let mut w = wiring(&two_mode_profile(), "Default");
    let tap = Arc::new(Tap(Mutex::default(), false));
    w.set_monitor(Arc::clone(&tap) as Arc<dyn MonitorTap>);
    w.process_event(button(1, true));
    let _ = seen();
    assert!(lock(&tap.0).is_empty());
}

#[test]
fn a_child_mode_inherits_what_it_leaves_empty() {
    let mut w = wiring(&two_mode_profile(), "Child");
    w.process_event(button(2, true));
    assert_eq!(seen(), ["base true Native"]);
    let mut w = wiring(&two_mode_profile(), "Grandchild");
    w.process_event(button(2, true));
    assert_eq!(seen(), ["base true Native"]);
}

#[test]
fn a_childs_own_binding_wins() {
    let mut w = wiring(&two_mode_profile(), "Child");
    w.process_event(button(1, true));
    assert_eq!(seen(), ["own true Native"]);
    // Grandchild inherits from its nearest parent, Child.
    let mut w = wiring(&two_mode_profile(), "Grandchild");
    w.process_event(button(1, true));
    assert_eq!(seen(), ["own true Native"]);
}

#[test]
fn a_top_level_mode_inherits_nothing() {
    let mut w = wiring(&two_mode_profile(), "Other");
    w.process_event(button(1, true));
    w.process_event(button(2, true));
    assert!(seen().is_empty());
}

#[test]
fn same_binding_follows_inheritance() {
    let w = wiring(&two_mode_profile(), "Default");
    let b2 = button(2, true).key();
    let b1 = button(1, true).key();
    assert!(w.is_same_binding(&b2, "Default", "Grandchild"));
    assert!(!w.is_same_binding(&b1, "Default", "Child"));
    assert!(!w.is_same_binding(&b2, "Default", "Other"));
}

#[test]
fn a_mode_switch_changes_which_binding_runs() {
    let mut w = wiring(&two_mode_profile(), "Default");
    w.apply(Request::SwitchMode("Child".into()));
    assert_eq!(w.current_mode(), "Child");
    w.process_event(button(1, true));
    assert_eq!(seen(), ["own true Native"]);
    w.apply(Request::PreviousMode);
    assert_eq!(w.current_mode(), "Default");
    w.process_event(button(1, true));
    assert_eq!(seen(), ["parent true Native"]);
    assert_eq!(
        modes_of(w.drain_mode_changes()),
        ["Default", "Child", "Default"]
    );
}

#[test]
fn an_action_request_switches_mode_after_its_binding() {
    let p = profile(
        &[
            ("button", "Default", "1", "r1", ""),
            ("button", "Child", "2", "r2", ""),
        ],
        &[
            root("r1", &["s"]),
            root("r2", &["a"]),
            action("s", "switcher", &[("mode", "Child")]),
            recorder("a", "child", "both"),
        ],
        MODES,
    );
    let mut w = wiring(&p, "Default");
    w.process_event(button(1, true));
    assert_eq!(w.current_mode(), "Child");
    w.process_event(button(2, true));
    assert_eq!(seen(), ["child true Native"]);
}

/// 04 S101: Run start is a record with no previous mode and no cause (no pill); a mode
/// request with no cause before it carries none (scripts name themselves, scripts.rs);
/// the Mode box gives its own cause; Stop's own change has none.
#[test]
fn mode_change_records_carry_previous_mode_and_cause() {
    let p = profile(
        &[("button", "Default", "1", "r1", "")],
        &[
            root("r1", &["s"]),
            action("s", "switcher", &[("mode", "Child")]),
        ],
        MODES,
    );
    let mut w = wiring(&p, "Default");
    let start = w.drain_mode_changes();
    assert_eq!(start.len(), 1);
    assert_eq!(
        (start[0].mode.as_str(), start[0].previous.as_str()),
        ("Default", "")
    );
    assert_eq!(start[0].cause, None);
    assert!(mode_notice::pill_text(&start[0], &|_, n| n.to_owned()).is_none());

    w.process_event(button(1, true));
    let script = w.drain_mode_changes();
    assert_eq!(script.len(), 1);
    assert_eq!(
        (script[0].previous.as_str(), script[0].mode.as_str()),
        ("Default", "Child")
    );
    assert_eq!(script[0].cause, None);
    assert!(!script[0].held);

    w.apply_with_cause(Request::SwitchMode("Other".into()), ModeCause::ModeList);
    let list = w.drain_mode_changes();
    assert_eq!(list[0].cause, Some(ModeCause::ModeList));
    assert_eq!(
        mode_notice::pill_text(&list[0], &|_, n| n.to_owned()).as_deref(),
        Some("Child → Other · Mode list")
    );

    w.apply(Request::TemporaryMode("Child".into()));
    let held = w.drain_mode_changes();
    assert!(held[0].held);
    assert_eq!(held[0].cause, None);
    w.stop();
    let stop = w.drain_mode_changes();
    assert_eq!(
        (stop[0].previous.as_str(), stop[0].mode.as_str()),
        ("Child", "Other")
    );
    assert!(!stop[0].held);
    assert_eq!(stop[0].cause, None);
}

/// A cause waits only for the next mode request: one that changes nothing (a mode the
/// profile doesn't have) uses it up.
#[test]
fn a_cause_is_used_by_the_next_mode_request_only() {
    let mut w = wiring(&two_mode_profile(), "Default");
    w.drain_mode_changes();
    w.apply_with_cause(Request::SwitchMode("Missing".into()), ModeCause::ModeList);
    assert!(w.drain_mode_changes().is_empty());
    w.apply(Request::SwitchMode("Child".into()));
    assert_eq!(w.drain_mode_changes()[0].cause, None);
}

#[test]
fn a_release_after_a_mode_change_reaches_the_press_mode() {
    // 06 S38: the press mode's binding gets the release as Foreign; the new mode's
    // binding gets it as Native.
    let mut w = wiring(&two_mode_profile(), "Default");
    w.process_event(button(1, true));
    w.apply(Request::SwitchMode("Child".into()));
    w.process_event(button(1, false));
    assert_eq!(
        seen(),
        [
            "parent true Native",
            "parent false Foreign",
            "own false Native"
        ]
    );
    // Spent: the next release goes only to the current mode.
    w.process_event(button(1, false));
    assert_eq!(seen(), ["own false Native"]);
}

#[test]
fn a_press_only_action_does_not_wait_for_the_release() {
    let p = profile(
        &[
            ("button", "Default", "1", "r1", ""),
            ("button", "Other", "1", "r2", ""),
        ],
        &[
            root("r1", &["a1"]),
            root("r2", &["a2"]),
            recorder("a1", "press", "press"),
            recorder("a2", "other", "both"),
        ],
        MODES,
    );
    let mut w = wiring(&p, "Default");
    w.process_event(button(1, true));
    w.apply(Request::SwitchMode("Other".into()));
    w.process_event(button(1, false));
    assert_eq!(seen(), ["press true Native", "other false Native"]);
}

#[test]
fn axis_as_button_presses_inside_the_range() {
    let vb = "<virtual-button><lower-limit>0.5</lower-limit><upper-limit>1.0</upper-limit>\
              <axis-button-direction>anywhere</axis-button-direction></virtual-button>";
    let p = profile(
        &[("axis", "Default", "1", "r1", vb)],
        &[root("r1", &["a1"]), recorder("a1", "vb", "both")],
        MODES,
    );
    let mut w = wiring(&p, "Default");
    w.process_event(axis(1, 0.0)); // first value: nothing
    w.process_event(axis(1, 0.7)); // enters
    w.process_event(axis(1, 0.8)); // still inside
    w.process_event(axis(1, 0.1)); // leaves
    w.process_event(axis(1, -1.0));
    assert_eq!(seen(), ["vb true Native", "vb false Native"]);
}

#[test]
fn axis_inside_the_range_at_run_gives_no_press() {
    let mut b = VirtualAxisButton::new(-0.1, 0.1, AxisButtonDirection::Anywhere);
    assert!(b.update(0.0).is_empty());
    assert!(b.update(0.05).is_empty());
    assert!(b.update(0.5).is_empty());
    assert_eq!(b.update(0.0), [true]);
    assert_eq!(b.update(0.9), [false]);
    // A jump across the range presses and releases.
    assert_eq!(b.update(-0.9), [true, false]);
}

#[test]
fn axis_button_direction_limits_the_press() {
    let mut b = VirtualAxisButton::new(0.0, 0.5, AxisButtonDirection::Below);
    b.update(1.0);
    assert!(b.update(0.2).is_empty()); // moving down: "above" in Python's naming
    b.update(-1.0);
    assert_eq!(b.update(0.2), [true]); // moving up
}

#[test]
fn hat_as_button_and_its_release_after_a_mode_change() {
    let vb = "<virtual-button><hat-direction>north</hat-direction>\
              <hat-direction>north-east</hat-direction></virtual-button>";
    let p = profile(
        &[("hat", "Default", "1", "r1", vb)],
        &[root("r1", &["a1"]), recorder("a1", "hb", "both")],
        MODES,
    );
    let mut w = wiring(&p, "Default");
    w.process_event(hat(1, HatDirection::North));
    w.process_event(hat(1, HatDirection::NorthEast)); // still pressed
    w.apply(Request::SwitchMode("Other".into()));
    // 06 S38c/S38d: the old mode's hat button lets go though Other binds nothing.
    w.process_event(hat(1, HatDirection::East));
    assert_eq!(seen(), ["hb true Native", "hb false Foreign"]);
    w.process_event(hat(1, HatDirection::North));
    assert!(seen().is_empty());
}

#[test]
fn axis_values_pass_through_and_actions_change_them_for_the_next() {
    let p = profile(
        &[("axis", "Default", "1", "r1", "")],
        &[
            root("r1", &["a1", "d", "a2"]),
            recorder("a1", "before", "both"),
            action("d", "doubler", &[]),
            recorder("a2", "after", "both"),
        ],
        MODES,
    );
    let mut w = wiring(&p, "Default");
    w.process_event(axis(1, 0.25));
    assert_eq!(seen(), ["before 0.25 Native", "after 0.5 Native"]);
}

#[test]
fn unknown_and_unfinished_actions_are_skipped() {
    let p = profile(
        &[("button", "Default", "1", "r1", "")],
        &[
            root("r1", &["u", "n", "a1"]),
            "<action id=\"u\" type=\"from-the-future\"><actions>\
             <action-id>a2</action-id></actions></action>"
                .to_owned(),
            action("n", "unfinished", &[]),
            recorder("a1", "known", "both"),
            recorder("a2", "inside-unknown", "both"),
        ],
        MODES,
    );
    let mut w = wiring(&p, "Default");
    w.process_event(button(1, true));
    assert_eq!(seen(), ["known true Native"]);
}

#[test]
fn a_missing_child_action_is_left_out_of_the_build() {
    // 05 S67 (list 25): the link to the missing action is left out; the one beside it runs.
    let p = profile(
        &[("button", "Default", "1", "r1", "")],
        &[
            root("r1", &["gone", "known"]),
            recorder("known", "known", "both"),
        ],
        MODES,
    );
    assert!(
        Wiring::build(&p, &factory()).is_ok(),
        "a missing child doesn't fail the build"
    );
    let mut w = wiring(&p, "Default");
    w.process_event(button(1, true));
    assert_eq!(seen(), ["known true Native"]);
}

#[test]
fn a_library_loop_fails_the_build() {
    let p = profile(
        &[("button", "Default", "1", "r1", "")],
        &[root("r1", &["r1"])],
        MODES,
    );
    assert!(Wiring::build(&p, &factory()).is_err());
}

#[test]
fn paused_runs_only_always_execute_bindings() {
    let p = profile(
        &[
            ("button", "Default", "1", "r1", ""),
            ("button", "Default", "2", "r2", ""),
        ],
        &[
            root("r1", &["a1"]),
            root("r2", &["a2"]),
            recorder("a1", "normal", "both"),
            action(
                "a2",
                "recorder",
                &[
                    ("label", "resume"),
                    ("activation-mode", "both"),
                    ("always", "True"),
                ],
            ),
        ],
        MODES,
    );
    let mut w = wiring(&p, "Default");
    w.apply(Request::Pause);
    w.process_event(button(1, true));
    w.process_event(button(2, true));
    assert_eq!(seen(), ["resume true Native"]);
    w.apply(Request::Resume);
    w.process_event(button(1, true));
    assert_eq!(seen(), ["normal true Native"]);
}

#[test]
fn a_panicking_action_does_not_stop_the_others() {
    struct Boom;
    impl Action for Boom {
        fn process(&mut self, _: &Event, _: &mut Value, _: &mut ActionContext<'_>) -> bool {
            panic!("boom");
        }
    }
    fn build_boom(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
        Ok(Some(Box::new(Boom)))
    }
    let p = profile(
        &[
            ("button", "Default", "1", "r1", ""),
            ("button", "Default", "1", "r2", ""),
        ],
        &[
            root("r1", &["b"]),
            root("r2", &["a"]),
            action("b", "boom", &[]),
            recorder("a", "after", "both"),
        ],
        MODES,
    );
    let mut f = factory();
    f.register("boom", build_boom);
    let mut w = Wiring::build(&p, &f).unwrap();
    w.start("Default");
    w.process_event(button(1, true));
    assert_eq!(seen(), ["after true Native"]);
}

#[test]
fn mode_stack_loops_resolve_to_the_oldest_or_newest() {
    let known: HashSet<String> = ["A", "B", "C"].iter().map(|s| s.to_string()).collect();
    let mut s = ModeStack::new(known.clone());
    s.start_run("A");
    assert!(s.switch_to(Mode::new("B", Some("A"))));
    assert!(s.switch_to(Mode::new("C", Some("B"))));
    // B again with the same previous: Oldest cuts back to before it.
    s.switch_to(Mode::new("B", Some("A")));
    let names: Vec<&str> = s.stack().iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["A", "B"]);

    let mut s = ModeStack::new(known.clone());
    s.resolution = ResolutionMode::Newest;
    s.start_run("A");
    s.switch_to(Mode::new("B", Some("A")));
    s.switch_to(Mode::new("C", Some("B")));
    s.switch_to(Mode::new("B", Some("A")));
    let names: Vec<&str> = s.stack().iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["C", "B"]);

    assert!(!s.switch_to(Mode::new("Nowhere", None)));
    assert_eq!(s.current(), "B");
}

#[test]
fn mode_stack_previous_unwind_cycle_and_end_run() {
    let known: HashSet<String> = ["A", "B", "C"].iter().map(|s| s.to_string()).collect();
    let mut s = ModeStack::new(known);
    s.start_run("A");
    assert!(!s.previous());
    assert!(!s.unwind());
    let cycle: Vec<String> = ["A", "Gone", "C"].iter().map(|s| s.to_string()).collect();
    assert!(s.cycle(&cycle));
    assert_eq!(s.current(), "C"); // "Gone" is stepped over
    assert!(s.cycle(&cycle));
    assert_eq!(s.current(), "A");
    assert!(s.temporary(Mode::new("B", Some("A"))));
    assert!(s.unwind());
    assert_eq!(s.current(), "A");
    s.temporary(Mode::new("B", Some("A")));
    assert!(s.end_run());
    assert_eq!(s.current(), "A");
    assert_eq!(s.stack().len(), 1);
}

#[test]
fn release_temporary_unwinds_only_its_own_temporary_mode() {
    let known: HashSet<String> = ["A", "B", "C"].iter().map(|s| s.to_string()).collect();
    let mut s = ModeStack::new(known);
    s.start_run("A");
    s.switch_to(Mode::new("B", Some("A")));
    // B is current but not temporary.
    assert!(!s.release_temporary("B"));
    s.temporary(Mode::new("C", Some("B")));
    assert!(!s.release_temporary("B"));
    assert_eq!(s.current(), "C");
    assert!(s.release_temporary("C"));
    assert_eq!(s.current(), "B");
}

#[test]
fn activation_foreign_runs_only_the_ending_value_of_both() {
    let mut a = Activation::new(ActivationMode::Both);
    assert!(a.should_execute(
        &Value::new(InputValue::Button(true), ModeType::Native),
        false
    ));
    assert!(a.awaiting_end());
    let release = Value::new(InputValue::Button(false), ModeType::Foreign);
    assert!(a.should_execute(&release, false));
    assert!(!a.awaiting_end());
    let press = Value::new(InputValue::Button(true), ModeType::Foreign);
    assert!(!a.should_execute(&press, false));
    let axis = Value::new(InputValue::Axis(0.3), ModeType::Foreign);
    assert!(!a.should_execute(&axis, false));
    let mut r = Activation::new(ActivationMode::Release);
    assert!(!r.should_execute(&release, false));
}

#[test]
fn golden_profiles_build_with_every_action_unknown() {
    for text in [
        include_str!("../../../../../test/golden_files/profile/actions_all.xml"),
        include_str!("../../../../../test/golden_files/profile/devices_mixed.xml"),
    ] {
        let p = read(text).unwrap();
        let mut w = Wiring::build(&p, &ActionFactory::new()).unwrap();
        w.start("Default");
        w.process_event(button(1, true));
    }
}

// ---- The action context: outputs, Logical Device sends, Run timers ----------------

use crate::clock::VirtualClock;
use crate::input_thread::InputThread;
use crate::output::{Recorder as OutputLog, VJoyWrite, Write};
use std::time::SystemTime;

fn number(e: &Element, name: &str) -> u32 {
    property_text(e, name)
        .and_then(|t| t.parse().ok())
        .unwrap_or(0)
}

/// Writes its value to vJoy 1 button `button`.
struct VJoyButton(u32);

impl Action for VJoyButton {
    fn process(&mut self, _: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        let InputValue::Button(pressed) = value.current else {
            return false;
        };
        ctx.outputs
            .write_vjoy(1, VJoyWrite::Button(self.0, pressed))
    }
}

/// Sends its value to button `target` of the stick (a stand-in for Map to Logical Device).
struct LogicalSend(u32);

impl Action for LogicalSend {
    fn process(&mut self, _: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        ctx.send_logical(Event::new(
            InputType::JoystickButton,
            InputId::Index(self.0),
            STICK,
            value.current,
        ));
        true
    }
}

/// On press, writes vJoy button `button` after `ms` (a Run timer).
struct Delayed {
    button: u32,
    ms: u64,
    at_stop: AtStop,
}

impl Action for Delayed {
    fn process(&mut self, _: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        if value.current != InputValue::Button(true) {
            return false;
        }
        let button = self.button;
        ctx.timer(
            "delayed",
            Duration::from_millis(self.ms),
            self.at_stop,
            move |ctx| {
                let on_input = std::thread::current()
                    .name()
                    .is_some_and(|n| n.ends_with(crate::input_thread::NAME));
                ctx.outputs
                    .write_vjoy(1, VJoyWrite::Button(button, on_input));
            },
        );
        true
    }
}

/// On press, sends button `target` of the stick to the Logical Device after `ms`, from a
/// Run timer (a macro's step is one).
struct DelayedSend {
    target: u32,
    ms: u64,
}

impl Action for DelayedSend {
    fn process(&mut self, _: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        if value.current != InputValue::Button(true) {
            return false;
        }
        let target = self.target;
        ctx.timer(
            "delayed send",
            Duration::from_millis(self.ms),
            AtStop::Cancel,
            move |ctx| {
                ctx.send_logical(Event::new(
                    InputType::JoystickButton,
                    InputId::Index(target),
                    STICK,
                    InputValue::Button(true),
                ));
            },
        );
        true
    }
}

fn context_factory() -> ActionFactory {
    fn vjoy(e: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
        Ok(Some(Box::new(VJoyButton(number(e, "button")))))
    }
    fn ld(e: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
        Ok(Some(Box::new(LogicalSend(number(e, "target")))))
    }
    fn dsend(e: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
        Ok(Some(Box::new(DelayedSend {
            target: number(e, "target"),
            ms: u64::from(number(e, "ms")),
        })))
    }
    fn delayed(e: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
        let at_stop = match property_text(e, "at-stop").as_deref() {
            Some("fire") => AtStop::Fire,
            _ => AtStop::Cancel,
        };
        Ok(Some(Box::new(Delayed {
            button: number(e, "button"),
            ms: u64::from(number(e, "ms")),
            at_stop,
        })))
    }
    let mut f = factory();
    f.register("vjoy", vjoy);
    f.register("ld", ld);
    f.register("delayed", delayed);
    f.register("dsend", dsend);
    f
}

fn recorded(p: &Profile) -> (Wiring, OutputLog) {
    let mut w = Wiring::build(p, &context_factory()).unwrap();
    let (outputs, r) = Outputs::recording();
    w.set_outputs(outputs);
    w.start("Default");
    (w, r)
}

fn vjoy_buttons(r: &OutputLog) -> Vec<(u32, bool)> {
    r.take()
        .into_iter()
        .map(|w| match w {
            Write::VJoy(1, VJoyWrite::Button(b, p)) => (b, p),
            other => panic!("unexpected write {other:?}"),
        })
        .collect()
}

#[test]
fn actions_write_outputs_through_the_context() {
    let p = profile(
        &[("button", "Default", "1", "r1", "")],
        &[root("r1", &["v"]), action("v", "vjoy", &[("button", "7")])],
        MODES,
    );
    let (mut w, r) = recorded(&p);
    w.process_event(button(1, true));
    w.process_event(button(1, false));
    assert_eq!(vjoy_buttons(&r), [(7, true), (7, false)]);
}

#[test]
fn a_logical_device_send_runs_at_once_inside_the_sending_action() {
    // Button 1: binding A sends to button 5, then writes 1; binding B writes 2.
    // Button 5 writes 5 and sends to button 6, which writes 6. Python order: the sent
    // input's bindings run inside the send, before the sender's next action.
    let p = profile(
        &[
            ("button", "Default", "1", "ra", ""),
            ("button", "Default", "1", "rb", ""),
            ("button", "Default", "5", "r5", ""),
            ("button", "Default", "6", "r6", ""),
        ],
        &[
            root("ra", &["send5", "v1"]),
            root("rb", &["v2"]),
            root("r5", &["v5", "send6"]),
            root("r6", &["v6"]),
            action("send5", "ld", &[("target", "5")]),
            action("send6", "ld", &[("target", "6")]),
            action("v1", "vjoy", &[("button", "1")]),
            action("v2", "vjoy", &[("button", "2")]),
            action("v5", "vjoy", &[("button", "5")]),
            action("v6", "vjoy", &[("button", "6")]),
        ],
        MODES,
    );
    let (mut w, r) = recorded(&p);
    w.process_event(button(1, true));
    assert_eq!(
        vjoy_buttons(&r),
        [(5, true), (6, true), (1, true), (2, true)]
    );
}

#[test]
fn nested_logical_device_sends_return_to_the_action_after_each_send() {
    // 1: v1, send 5, v3.  5: v5, send 6, v7.  6: v6.
    let p = profile(
        &[
            ("button", "Default", "1", "r1", ""),
            ("button", "Default", "5", "r5", ""),
            ("button", "Default", "6", "r6", ""),
        ],
        &[
            root("r1", &["v1", "send5", "v3"]),
            root("r5", &["v5", "send6", "v7"]),
            root("r6", &["v6"]),
            action("send5", "ld", &[("target", "5")]),
            action("send6", "ld", &[("target", "6")]),
            action("v1", "vjoy", &[("button", "1")]),
            action("v3", "vjoy", &[("button", "3")]),
            action("v5", "vjoy", &[("button", "5")]),
            action("v6", "vjoy", &[("button", "6")]),
            action("v7", "vjoy", &[("button", "7")]),
        ],
        MODES,
    );
    let (mut w, r) = recorded(&p);
    w.process_event(button(1, true));
    assert_eq!(
        vjoy_buttons(&r),
        [(1, true), (5, true), (6, true), (7, true), (3, true)]
    );
}

#[test]
fn a_mode_change_before_a_send_holds_for_the_sent_input() {
    // Python's Change Mode acts at once: button 5 is sent in Child (writes 8), not
    // Default (writes 5).
    let p = profile(
        &[
            ("button", "Default", "1", "r1", ""),
            ("button", "Default", "5", "r5", ""),
            ("button", "Child", "5", "r8", ""),
        ],
        &[
            root("r1", &["s", "send5"]),
            root("r5", &["v5"]),
            root("r8", &["v8"]),
            action("s", "switcher", &[("mode", "Child")]),
            action("send5", "ld", &[("target", "5")]),
            action("v5", "vjoy", &[("button", "5")]),
            action("v8", "vjoy", &[("button", "8")]),
        ],
        MODES,
    );
    let (mut w, r) = recorded(&p);
    w.process_event(button(1, true));
    assert_eq!(vjoy_buttons(&r), [(8, true)]);
    assert_eq!(w.current_mode(), "Child");
}

#[test]
fn a_logical_device_loop_stops_after_max_hops() {
    let p = profile(
        &[("button", "Default", "5", "r5", "")],
        &[
            root("r5", &["v5", "send5"]),
            action("send5", "ld", &[("target", "5")]),
            action("v5", "vjoy", &[("button", "5")]),
        ],
        MODES,
    );
    let (mut w, r) = recorded(&p);
    w.process_event(button(5, true));
    assert_eq!(vjoy_buttons(&r).len(), 1 + MAX_HOPS);
    // A fresh press starts a new chain.
    w.process_event(button(5, true));
    assert_eq!(vjoy_buttons(&r).len(), 1 + MAX_HOPS);
}

#[test]
fn a_loop_between_two_controls_counts_every_hop() {
    // 1 sends to 2, 2 back to 1 (06 S94): the first press and MAX_HOPS sends run.
    let p = profile(
        &[
            ("button", "Default", "1", "r1", ""),
            ("button", "Default", "2", "r2", ""),
        ],
        &[
            root("r1", &["v1", "send2"]),
            root("r2", &["v2", "send1"]),
            action("send1", "ld", &[("target", "1")]),
            action("send2", "ld", &[("target", "2")]),
            action("v1", "vjoy", &[("button", "1")]),
            action("v2", "vjoy", &[("button", "2")]),
        ],
        MODES,
    );
    let (mut w, r) = recorded(&p);
    w.process_event(button(1, true));
    let written: Vec<u32> = vjoy_buttons(&r).into_iter().map(|(b, _)| b).collect();
    assert_eq!(written, [1, 2, 1, 2, 1, 2, 1, 2, 1]);
}

#[test]
fn the_loop_notice_names_the_controls_from_the_dropped_ones_earlier_hop() {
    // `logical_loop._loop_text`.
    let b = |id| (InputType::JoystickButton, id);
    let path = [b(9), b(1), b(2), b(1), b(2)];
    let name = |(_, id): (InputType, u32)| format!("Button {id}");
    assert_eq!(
        loop_text(&path, b(1), name),
        "Button 1 → Button 2 → Button 1"
    );
    assert_eq!(
        loop_text(&path, b(7), name),
        "Button 9 → Button 1 → Button 2 → Button 1 → Button 2 → Button 7"
    );
}

#[test]
fn the_choice_label_is_pythons_with_the_users_name_and_the_hide_flag() {
    use InputType::JoystickButton as B;
    let (ld, _) = load_rows(serde_json::json!([
        {"type": "button", "id": 1},
        {"type": "button", "id": 2, "user-label": " Fire "},
        {"type": "button", "id": 3, "user-label": "Jump", "hide-system": true},
        {"type": "button", "id": 4, "user-label": "Button 4", "hide-system": true},
        {"type": "axis", "id": 1, "user-label": "Throttle"},
    ]));
    assert_eq!(ld.choice_label(B, 1), "Button 1");
    assert_eq!(ld.choice_label(B, 2), "Button 2 — Fire");
    assert_eq!(ld.choice_label(B, 3), "Jump");
    assert_eq!(ld.choice_label(B, 4), "Button 4");
    assert_eq!(
        ld.choice_label(InputType::JoystickAxis, 1),
        "Axis 1 — Throttle"
    );
}

#[test]
fn the_loop_notice_is_shown_once_per_run_and_stop_resets_it() {
    let p = profile(
        &[("button", "Default", "5", "r5", "")],
        &[
            root("r5", &["send5"]),
            action("send5", "ld", &[("target", "5")]),
        ],
        MODES,
    );
    let (mut w, _r) = recorded(&p);
    let seen: Arc<Mutex<Vec<(String, String)>>> = Arc::default();
    let sink = seen.clone();
    w.set_notice_sink(Arc::new(move |title, text| {
        lock(&sink).push((title.to_owned(), text.to_owned()));
    }));
    w.process_event(button(5, true));
    w.process_event(button(5, true));
    assert_eq!(
        *lock(&seen),
        [(
            "Logical Device Loop".to_owned(),
            "Logical Device: a loop between controls was stopped (Button 5 → Button 5)".to_owned()
        )]
    );
    w.stop();
    w.start("Default");
    w.process_event(button(5, true));
    assert_eq!(lock(&seen).len(), 2);
}

#[test]
fn a_loop_through_a_run_timer_keeps_its_chain() {
    // Python's chain travels with the event, however slowly (06 S94a): a macro step or a
    // delayed send continues the chain of the event that started it, so a loop that
    // goes through a pause is stopped too.
    let p = profile(
        &[("button", "Default", "5", "r5", "")],
        &[
            root("r5", &["v5", "d5"]),
            action("d5", "dsend", &[("target", "5"), ("ms", "10")]),
            action("v5", "vjoy", &[("button", "5")]),
        ],
        MODES,
    );
    let (w, clock, t, r) = on_input_thread(&p);
    lock(&w).process_event(button(5, true));
    for _ in 0..40 {
        assert!(t.wait_idle(LONG));
        clock.step(Duration::from_millis(10));
    }
    assert!(t.wait_idle(LONG));
    assert_eq!(vjoy_buttons(&r).len(), 1 + MAX_HOPS);
    lock(&w).stop();
    assert!(t.stop(LONG).unwrap());
}

const LONG: Duration = Duration::from_secs(5);

/// The wiring on a started input thread under a virtual clock, its Run timers there.
fn on_input_thread(
    p: &Profile,
) -> (
    Arc<Mutex<Wiring>>,
    VirtualClock,
    InputThread<u32>,
    OutputLog,
) {
    let clock = VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::from_secs(100));
    let t: InputThread<u32> = InputThread::new(Arc::new(clock.clone()));
    t.start().unwrap();
    let (w, r) = recorded(p);
    let scope = w.run_scope().clone();
    let w = Arc::new(Mutex::new(w));
    scope.set_host(Arc::new(t.clone()));
    let weak = Arc::downgrade(&w);
    scope.set_runner(Arc::new(move || {
        if let Some(w) = weak.upgrade() {
            lock(&w).run_due_timers();
        }
    }));
    (w, clock, t, r)
}

fn delayed(id: &str, button: &str, ms: &str, at_stop: &str) -> String {
    action(
        id,
        "delayed",
        &[("button", button), ("ms", ms), ("at-stop", at_stop)],
    )
}

#[test]
fn run_timers_fire_on_the_input_thread_in_time_order() {
    let p = profile(
        &[
            ("button", "Default", "1", "r1", ""),
            ("button", "Default", "2", "r2", ""),
            ("button", "Default", "3", "r3", ""),
        ],
        &[
            root("r1", &["d1"]),
            root("r2", &["d2"]),
            root("r3", &["d3"]),
            delayed("d1", "1", "30", "cancel"),
            delayed("d2", "2", "10", "cancel"),
            delayed("d3", "3", "20", "cancel"),
        ],
        MODES,
    );
    let (w, clock, t, r) = on_input_thread(&p);
    for id in 1..=3 {
        lock(&w).process_event(button(id, true));
    }
    assert_eq!(lock(&w).run_scope().pending(), 3);
    assert_eq!(clock.step(Duration::from_millis(25)).fired, 2);
    // The flag is "ran on the input thread".
    assert_eq!(vjoy_buttons(&r), [(2, true), (3, true)]);
    clock.step(Duration::from_millis(10));
    assert_eq!(vjoy_buttons(&r), [(1, true)]);
    assert_eq!(lock(&w).run_scope().pending(), 0);
    assert!(t.stop(LONG).unwrap());
}

#[test]
fn stop_cancels_every_run_timer_and_fires_the_fire_at_stop_ones() {
    let p = profile(
        &[
            ("button", "Default", "1", "r1", ""),
            ("button", "Default", "2", "r2", ""),
        ],
        &[
            root("r1", &["d1"]),
            root("r2", &["d2"]),
            delayed("d1", "1", "10", "cancel"),
            delayed("d2", "2", "10", "fire"),
        ],
        MODES,
    );
    let (w, clock, t, r) = on_input_thread(&p);
    lock(&w).process_event(button(1, true));
    lock(&w).process_event(button(2, true));
    lock(&w).stop();
    // The pulse release ran at Stop (here, on the test thread), the other never.
    assert_eq!(vjoy_buttons(&r), [(2, false)]);
    assert_eq!(lock(&w).run_scope().pending(), 0);
    clock.step(Duration::from_millis(50));
    assert!(vjoy_buttons(&r).is_empty());
    assert!(t.stop(LONG).unwrap());
}

#[test]
fn a_cancelled_run_timer_never_runs() {
    let scope = RunScope::new();
    let clock = VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::from_secs(100));
    let t: InputThread<u32> = InputThread::new(Arc::new(clock.clone()));
    t.start().unwrap();
    scope.set_host(Arc::new(t.clone()));
    scope.begin();
    let timer = scope.timer("x", Duration::from_millis(10), AtStop::Cancel, |_| {
        panic!("cancelled timer ran")
    });
    assert!(timer.is_alive());
    timer.cancel();
    assert!(!timer.is_alive());
    assert_eq!(clock.step(Duration::from_millis(20)).fired, 0);
    assert!(scope.take_due().is_empty());
    assert!(t.stop(LONG).unwrap());
}

/// Reads other inputs through the context into SEEN.
struct Reader;

impl Action for Reader {
    fn process(&mut self, _: &Event, _: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        let i = ctx.inputs();
        let line = format!(
            "{} {} {} {}",
            i.button_pressed(STICK, &ControlId::Index(2)),
            i.axis_value(STICK, &ControlId::Index(1)),
            i.hat_direction(STICK, &ControlId::Index(1)).name(),
            i.key_pressed(30, false)
        );
        SEEN.with(|s| s.borrow_mut().push(line));
        true
    }
}

fn build_reader(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Ok(Some(Box::new(Reader)))
}

#[test]
fn actions_read_other_inputs_through_the_context() {
    let p = profile(
        &[("button", "Default", "1", "r1", "")],
        &[root("r1", &["a"]), action("a", "reader", &[])],
        MODES,
    );
    let mut f = factory();
    f.register("reader", build_reader);
    let mut w = Wiring::build(&p, &f).unwrap();
    w.start("Default");
    // Before the app sets the state everything reads neutral.
    w.process_event(button(1, true));
    assert_eq!(seen(), ["false 0 center false"]);
    let table = InputStateTable::new();
    w.set_input_state(Box::new(table.clone()));
    table.set(&button(2, true));
    table.set(&axis(1, 0.5));
    table.set(&hat(1, HatDirection::East));
    table.set(&Event::new(
        InputType::Keyboard,
        InputId::Key {
            scan_code: 30,
            extended: false,
        },
        UUID_KEYBOARD,
        InputValue::Button(true),
    ));
    w.process_event(button(1, true));
    assert_eq!(seen(), ["true 0.5 east true"]);
    assert!(table.device_connected(&STICK.to_uppercase()));
    table.set_connected(STICK, false);
    assert!(!table.device_connected(STICK));
    assert_eq!(
        table.vjoy_value(1, InputType::JoystickHat, 1),
        InputValue::Hat(HatDirection::Center)
    );
}

/// 02 S41a (`Button.update`, `Keyboard.update`, `reset_switched`): a press flips the
/// Switched on state only while a Run is on; a release, a press without a release
/// before it and an axis flip nothing; the Run start switches every one off.
#[test]
fn a_press_switches_a_button_or_key_only_while_a_run_is_on() {
    let table = InputStateTable::new();
    let key = |pressed: bool| {
        Event::new(
            InputType::Keyboard,
            InputId::Key {
                scan_code: 30,
                extended: false,
            },
            UUID_KEYBOARD,
            InputValue::Button(pressed),
        )
    };
    let on = |t: &InputStateTable| t.button_switched_on(STICK, &ControlId::Index(2));
    // No Run: nothing switches.
    table.set(&button(2, true));
    table.set(&button(2, false));
    assert!(!on(&table));
    table.run_started();
    table.set(&button(2, true));
    assert!(on(&table), "a press switches it on");
    table.set(&button(2, true));
    assert!(
        on(&table),
        "a press with no release before it is not a new press"
    );
    table.set(&button(2, false));
    assert!(on(&table), "a release switches nothing");
    table.set(&button(2, true));
    assert!(!on(&table), "the next press switches it off");
    table.set(&button(2, false));
    table.set(&key(true));
    assert!(table.key_switched_on(30, false));
    table.set(&key(false));
    table.set(&axis(1, 0.5));
    table.set(&button(2, true));
    assert!(on(&table));
    // Stop: presses switch nothing; the states stay.
    table.run_stopped();
    table.set(&button(2, false));
    table.set(&button(2, true));
    assert!(on(&table) && table.key_switched_on(30, false));
    // The next Run starts with every one off.
    table.run_started();
    assert!(!on(&table) && !table.key_switched_on(30, false));
}

#[test]
fn set_value_keeps_a_value_and_leaves_connected_alone() {
    let table = InputStateTable::new();
    table.set_value(&axis(1, 0.25));
    assert_eq!(table.axis_value(STICK, &ControlId::Index(1)), 0.25);
    assert!(!table.device_connected(STICK), "a value is not a plug-in");
    table.set_connected(STICK, true);
    table.set_value(&axis(1, -0.5));
    assert!(table.device_connected(STICK), "and does not unplug either");
    assert_eq!(table.axis_value(STICK, &ControlId::Index(1)), -0.5);
}

#[test]
fn logical_device_resolves_by_uid_then_number_and_resets_at_stop() {
    let ld = LogicalDevice::new(vec![
        LogicalControl {
            input_type: InputType::JoystickButton,
            id: 1,
            uid: "u1".into(),
        },
        LogicalControl {
            input_type: InputType::JoystickAxis,
            id: 2,
            uid: "u2".into(),
        },
    ]);
    // A uid wins over the number; one the device lacks is missing (D-04-LD-FILE).
    assert_eq!(
        ld.resolve("u2", InputType::JoystickButton, 1),
        Some((InputType::JoystickAxis, 2))
    );
    assert_eq!(ld.resolve("gone", InputType::JoystickButton, 1), None);
    assert_eq!(
        ld.resolve("", InputType::JoystickButton, 1),
        Some((InputType::JoystickButton, 1))
    );
    assert_eq!(ld.resolve("", InputType::JoystickButton, 9), None);
    assert_eq!(
        ld.value(InputType::JoystickAxis, 2),
        Some(InputValue::Axis(0.0))
    );
    assert_eq!(ld.value(InputType::JoystickHat, 1), None);

    let p = two_mode_profile();
    let mut w = Wiring::build_with_logical_device(&p, &factory(), ld.clone()).unwrap();
    w.start("Default");
    w.logical_device()
        .update(InputType::JoystickAxis, 2, InputValue::Axis(0.7));
    assert_eq!(
        ld.value(InputType::JoystickAxis, 2),
        Some(InputValue::Axis(0.7))
    );
    w.stop();
    assert_eq!(
        ld.value(InputType::JoystickAxis, 2),
        Some(InputValue::Axis(0.0))
    );
}

#[test]
fn a_load_profile_request_waits_for_the_app_and_stop_drops_it() {
    let mut w = wiring(&two_mode_profile(), "Default");
    // Applied after the binding that asked (here any binding).
    w.requests().push(Request::LoadProfile("b.xml".into()));
    w.process_event(button(1, true));
    seen();
    assert_eq!(w.take_profile_loads(), ["b.xml"]);
    assert!(w.take_profile_loads().is_empty());
    w.apply(Request::LoadProfile("c.xml".into()));
    w.stop();
    assert!(w.take_profile_loads().is_empty());
}

/// On a press, watches mode changes under its label and records each; done on "Other".
/// A release stops the watch.
struct Watcher {
    label: String,
}

impl Action for Watcher {
    fn process(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        let key = (self.label.clone(), event.key());
        if value.current != InputValue::Button(true) {
            ctx.unwatch_mode_change(&key);
            return false;
        }
        let label = self.label.clone();
        let input = event.key();
        let started_in = event.mode.clone();
        ctx.watch_mode_change(key, move |change| {
            let same = change.is_same_binding(&input, &started_in, change.new_mode);
            let line = format!("{label} {}>{} {same}", change.old_mode, change.new_mode);
            SEEN.with(|s| s.borrow_mut().push(line));
            change.new_mode == "Other"
        });
        true
    }
}

fn build_watcher(e: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Ok(Some(Box::new(Watcher {
        label: property_text(e, "label").unwrap_or_default(),
    })))
}

fn watcher_wiring() -> Wiring {
    let p = profile(
        &[("button", "Default", "1", "r1", "")],
        &[
            root("r1", &["a"]),
            action("a", "watcher", &[("label", "w")]),
        ],
        MODES,
    );
    let mut f = factory();
    f.register("watcher", build_watcher);
    let mut w = Wiring::build(&p, &f).unwrap();
    w.start("Default");
    w
}

/// 06 S88, `ModeChangeActions`: a watch sees each change, with the binding test, until
/// it is done; a repeated press replaces it rather than adding one.
#[test]
fn mode_watches_run_at_each_change_until_done() {
    let mut w = watcher_wiring();
    w.process_event(button(1, true));
    w.process_event(button(1, true));
    w.apply(Request::SwitchMode("Child".into()));
    w.apply(Request::SwitchMode("Other".into()));
    w.apply(Request::SwitchMode("Default".into()));
    assert_eq!(seen(), ["w Default>Child true", "w Child>Other false"]);
}

#[test]
fn a_mode_watch_can_be_dropped() {
    let mut w = watcher_wiring();
    w.process_event(button(1, true));
    w.process_event(button(1, false));
    w.apply(Request::SwitchMode("Child".into()));
    assert!(seen().is_empty());
}

/// `ModeChangeActions().reset()` at Stop and start: Stop's own mode change calls none.
#[test]
fn stop_and_start_forget_the_mode_watches() {
    let mut w = watcher_wiring();
    w.process_event(button(1, true));
    w.apply(Request::TemporaryMode("Child".into()));
    assert_eq!(seen(), ["w Default>Child true"]);
    w.stop();
    assert!(modes_of(w.drain_mode_changes()).contains(&"Default".to_owned()));
    w.start("Default");
    w.apply(Request::SwitchMode("Child".into()));
    assert!(seen().is_empty());
}

/// Records whether DisableAutoRelease reached it.
struct PropertyProbe;

impl Action for PropertyProbe {
    fn process(&mut self, _: &Event, _: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        let line = format!(
            "{} {}",
            ctx.has_property(ActionProperty::DisableAutoRelease),
            ctx.properties().len()
        );
        SEEN.with(|s| s.borrow_mut().push(line));
        true
    }
}

/// Runs its children with DisableAutoRelease added (as Smart Toggle does).
struct Holder(ActionSequence);

impl Action for Holder {
    fn process(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        ctx.with_property(ActionProperty::DisableAutoRelease, |ctx| {
            self.0.process(event, value, ctx)
        })
    }
}

fn build_probe(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Ok(Some(Box::new(PropertyProbe)))
}

fn build_holder(e: &Element, ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    let ids = e.child("actions").map(action_ids).unwrap_or_default();
    Ok(Some(Box::new(Holder(ActionSequence::new(
        ctx.build_ids(&ids)?,
    )))))
}

/// Python's `properties` argument: what a parent adds reaches every action below it,
/// nested parents add up, and the actions after the parent see none of it.
#[test]
fn properties_pass_down_to_the_children_only() {
    let holder = |id: &str, children: &str| {
        format!(
            "<action id=\"{id}\" type=\"holder\"><actions>{children}</actions>{}</action>",
            prop("activation-mode", "disallowed")
        )
    };
    let p = profile(
        &[("button", "Default", "1", "r1", "")],
        &[
            root("r1", &["h", "p3"]),
            holder("h", "<action-id>p1</action-id><action-id>h2</action-id>"),
            holder("h2", "<action-id>p2</action-id>"),
            action("p1", "probe", &[]),
            action("p2", "probe", &[]),
            action("p3", "probe", &[]),
        ],
        MODES,
    );
    let mut f = factory();
    f.register("probe", build_probe);
    f.register("holder", build_holder);
    let mut w = Wiring::build(&p, &f).unwrap();
    w.start("Default");
    w.process_event(button(1, true));
    assert_eq!(seen(), ["true 1", "true 2", "false 0"]);
}

/// Reads Logical Device controls by uid and by number through the context.
struct LogicalReader;

const LD_AXIS_UID: &str = "aaaaaaaa-0000-4000-8000-000000000001";
const LD_BUTTON_UID: &str = "aaaaaaaa-0000-4000-8000-000000000002";

impl Action for LogicalReader {
    fn process(&mut self, _: &Event, _: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        let i = ctx.inputs();
        let ld = UUID_LOGICAL_DEVICE;
        let braced = format!("{{{}}}", LD_AXIS_UID.to_uppercase());
        let line = format!(
            "{} {} {} {} {} {}",
            i.axis_value(ld, &ControlId::Uuid(braced)),
            i.axis_value(ld, &ControlId::Index(1)),
            i.button_pressed(ld, &ControlId::Uuid(LD_BUTTON_UID.into())),
            i.button_switched_on(ld, &ControlId::Index(1)),
            i.hat_direction(ld, &ControlId::Index(1)).name(),
            i.axis_value(ld, &ControlId::Uuid(LD_BUTTON_UID.into())),
        );
        SEEN.with(|s| s.borrow_mut().push(line));
        true
    }
}

fn build_logical_reader(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Ok(Some(Box::new(LogicalReader)))
}

/// `inputs.axis_value(guid, id)` takes a number or a UUID; a Logical Device control
/// reads the Run's Logical Device (it read centred before); a uid of another type reads
/// neutral; a Logical Device button has no "Switched on".
#[test]
fn logical_device_controls_read_by_uid_or_number() {
    let p = profile(
        &[("button", "Default", "1", "r1", "")],
        &[root("r1", &["a"]), action("a", "ld-reader", &[])],
        MODES,
    );
    let mut f = factory();
    f.register("ld-reader", build_logical_reader);
    let ld = LogicalDevice::new(vec![
        LogicalControl {
            input_type: InputType::JoystickAxis,
            id: 1,
            uid: LD_AXIS_UID.into(),
        },
        LogicalControl {
            input_type: InputType::JoystickButton,
            id: 1,
            uid: LD_BUTTON_UID.into(),
        },
        LogicalControl {
            input_type: InputType::JoystickHat,
            id: 1,
            uid: "aaaaaaaa-0000-4000-8000-000000000003".into(),
        },
    ]);
    let mut w = Wiring::build_with_logical_device(&p, &f, ld.clone()).unwrap();
    w.set_input_state(Box::new(InputStateTable::new()));
    w.start("Default");
    ld.update(InputType::JoystickAxis, 1, InputValue::Axis(0.25));
    ld.update(InputType::JoystickButton, 1, InputValue::Button(true));
    ld.update(
        InputType::JoystickHat,
        1,
        InputValue::Hat(HatDirection::North),
    );
    w.process_event(button(1, true));
    assert_eq!(seen(), ["0.25 0.25 true false north 0"]);
}

/// `ModeSequence.next`: from the current mode (the first when it is not in the list),
/// else from its own position; deleted modes are stepped over.
#[test]
fn mode_sequence_steps_as_python() {
    let names = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    let known: HashSet<String> = names(&["A", "C"]).into_iter().collect();
    let mut seq = ModeSequence::new(names(&["A", "B", "C"]));
    assert_eq!(seq.position(), None);
    assert_eq!(seq.next(None, &HashSet::new()).as_deref(), Some("A"));
    assert_eq!(seq.next(None, &HashSet::new()).as_deref(), Some("B"));
    assert_eq!(seq.next(Some("A"), &known).as_deref(), Some("C"));
    assert_eq!(seq.position(), Some(2));
    assert_eq!(seq.next(Some("X"), &known).as_deref(), Some("A"));
    assert_eq!(seq.next(None, &known).as_deref(), Some("C"));
    assert_eq!(ModeSequence::new(Vec::new()).next(Some("A"), &known), None);
}

/// `ModeManager.cycle(sequence)` through a [`Request::Cycle`]: the action's sequence
/// keeps its position; a cycle left with only the current mode stays put.
#[test]
fn a_cycle_request_steps_the_actions_own_sequence() {
    let mut w = wiring(&two_mode_profile(), "Default");
    let seq = SharedModeSequence::new(vec!["Child".into(), "Other".into()]);
    w.apply(Request::Cycle(seq.clone()));
    assert_eq!(w.current_mode(), "Child");
    assert_eq!(lock(&seq.0).position(), Some(0));
    w.apply(Request::Cycle(seq.clone()));
    assert_eq!(w.current_mode(), "Other");
    assert_eq!(lock(&seq.0).position(), Some(1));
    let one = SharedModeSequence::new(vec!["Other".into()]);
    w.drain_mode_changes();
    w.apply(Request::Cycle(one.clone()));
    assert!(w.drain_mode_changes().is_empty());
    assert_eq!(Request::Cycle(one.clone()), Request::Cycle(one));
    assert_ne!(
        Request::Cycle(seq.clone()),
        Request::Cycle(SharedModeSequence::default())
    );
}

thread_local! {
    static BUILT: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Records "<id>:<behaviour>" as it is built, then builds its own `<actions>`.
fn build_typed(e: &Element, ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    let id = e.attribute("id").unwrap_or("?");
    BUILT.with(|b| {
        b.borrow_mut()
            .push(format!("{id}:{}", ctx.behavior().name()))
    });
    let ids = e.child("actions").map(action_ids).unwrap_or_default();
    Ok(Some(Box::new(ActionSequence::new(ctx.build_ids(&ids)?))))
}

/// Like `build_typed`, but its children are buttons (`child_behavior`).
fn build_button_holder(e: &Element, ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    let id = e.attribute("id").unwrap_or("?");
    BUILT.with(|b| {
        b.borrow_mut()
            .push(format!("{id}:{}", ctx.behavior().name()))
    });
    let ids = e.child("actions").map(action_ids).unwrap_or_default();
    let kids = ctx.build_ids_as(&ids, InputType::JoystickButton)?;
    BUILT.with(|b| {
        b.borrow_mut()
            .push(format!("after {id}:{}", ctx.behavior().name()))
    });
    Ok(Some(Box::new(ActionSequence::new(kids))))
}

fn typed_wiring(inputs: &[In<'_>], library: &[String]) -> Vec<String> {
    BUILT.with(|b| b.borrow_mut().clear());
    let p = profile(inputs, library, MODES);
    let mut f = factory();
    f.register("typed", build_typed);
    f.register("holder", build_button_holder);
    Wiring::build(&p, &f).unwrap();
    BUILT.with(|b| b.borrow().clone())
}

fn typed(id: &str, children: &[&str]) -> String {
    let ids: String = children
        .iter()
        .map(|c| format!("<action-id>{c}</action-id>"))
        .collect();
    format!("<action id=\"{id}\" type=\"typed\"><actions>{ids}</actions></action>")
}

fn holder(id: &str, children: &[&str]) -> String {
    typed(id, children).replace("type=\"typed\"", "type=\"holder\"")
}

/// 05 S164: the binding's behaviour reaches the root's children, and a container's
/// `build_ids_as` gives its children another type and restores this one.
#[test]
fn actions_are_built_as_their_bindings_behavior() {
    let built = typed_wiring(
        &[("axis", "Default", "1", "r", "")],
        &[
            root("r", &["h", "t"]),
            holder("h", &["k"]),
            typed("k", &[]),
            typed("t", &[]),
        ],
    );
    assert_eq!(built, ["h:axis", "k:button", "after h:axis", "t:axis"]);
}

/// An action two bindings of different types share keeps the first type
/// (`Library.bind_behavior`), also for what it holds.
#[test]
fn a_shared_action_keeps_the_first_bindings_type() {
    let built = typed_wiring(
        &[
            ("axis", "Default", "1", "r1", ""),
            ("hat", "Default", "1", "r2", ""),
        ],
        &[
            root("r1", &["t"]),
            root("r2", &["t"]),
            typed("t", &["k"]),
            typed("k", &[]),
        ],
    );
    assert_eq!(built, ["t:axis", "k:axis", "t:axis", "k:axis"]);
}

/// A virtual-button binding on an axis works as a button.
#[test]
fn a_virtual_button_binding_builds_its_actions_as_buttons() {
    let vb = "<virtual-button><lower-limit>0.2</lower-limit><upper-limit>1.0</upper-limit>                  <axis-button-direction>anywhere</axis-button-direction></virtual-button>";
    let built = typed_wiring(
        &[("axis", "Default", "1", "r", vb)],
        &[root("r", &["t"]), typed("t", &[])],
    );
    assert_eq!(built, ["t:button"]);
}

/// `inputs.axis_value(guid, uid)`: an input named by its uid (OSC, Logical Device) reads
/// back what was set; another uid or type reads neutral.
#[test]
fn the_state_table_holds_inputs_named_by_uid() {
    let table = InputStateTable::new();
    let osc = "{AAAAAAAA-0000-0000-0000-000000000001}";
    let uid = ControlId::Uuid("{11111111-2222-3333-4444-555555555555}".to_owned());
    assert_eq!(table.axis_value(osc, &uid), 0.0);
    table.set_uuid(
        osc,
        InputType::JoystickAxis,
        "{11111111-2222-3333-4444-555555555555}",
        InputValue::Axis(0.4),
    );
    table.set_uuid(
        osc,
        InputType::JoystickButton,
        "{11111111-2222-3333-4444-555555555555}",
        InputValue::Button(true),
    );
    assert_eq!(table.axis_value(osc, &uid), 0.4);
    assert!(table.button_pressed(osc, &uid));
    assert!(table.device_connected(osc));
    let other = ControlId::Uuid("{11111111-2222-3333-4444-555555555556}".to_owned());
    assert_eq!(table.axis_value(osc, &other), 0.0);
    assert_eq!(table.hat_direction(osc, &uid), HatDirection::Center);
}

/// Python's `OscState` is keyed by uid, the number tables by number: the two never answer
/// for each other, a uid matches in any case and with or without braces, and an input read
/// by uid has no "Switched on".
#[test]
fn a_uid_and_a_number_are_separate_and_a_uid_matches_in_any_spelling() {
    let table = InputStateTable::new();
    let osc = "{AAAAAAAA-0000-0000-0000-000000000001}";
    table.set_uuid(
        osc,
        InputType::JoystickButton,
        "{ABCDEF00-2222-3333-4444-555555555555}",
        InputValue::Button(true),
    );
    let spelled = ControlId::Uuid("abcdef00-2222-3333-4444-555555555555".to_owned());
    assert!(table.button_pressed(osc, &spelled));
    assert!(!table.button_switched_on(osc, &spelled));
    // The numbered input 1 of the same device is another input.
    assert!(!table.button_pressed(osc, &ControlId::Index(1)));
    table.set_value(&Event::new(
        InputType::JoystickButton,
        InputId::Index(1),
        osc,
        InputValue::Button(true),
    ));
    assert!(table.button_pressed(osc, &ControlId::Index(1)));
    let other = ControlId::Uuid("{ABCDEF00-2222-3333-4444-555555555556}".to_owned());
    assert!(!table.button_pressed(osc, &other), "a uid nobody set is up");
    // A uid set on one device is not on another.
    assert!(!table.button_pressed(STICK, &spelled));
    // Unplugging keeps the value, as Python's OSC state does.
    table.set_connected(osc, false);
    assert!(table.button_pressed(osc, &spelled));
}

// --- Logical Device file loading (gremlin/logical_device.py load_dict, _load_entry,
// create); expected values are what Python prints for the same rows.

fn load_rows(rows: serde_json::Value) -> (LogicalDevice, Vec<String>) {
    LogicalDevice::from_rows(rows.as_array().expect("rows"))
}

fn kept(ld: &LogicalDevice) -> Vec<(InputType, u32)> {
    ld.controls().iter().map(|c| (c.input_type, c.id)).collect()
}

/// ERR-G1 (D-14-ERRORS-LOG-WHEN-MADE): a refused Logical Device row's `GremlinError` writes
/// exactly one ERROR line with Python's text (the hand-written copy is gone, the made text
/// logs it). A second copy would make this two.
#[test]
fn a_refused_logical_row_logs_its_error_once() {
    let _ = crate::log::tests::test_log();
    let _ = crate::error::LOGGED.with(|l| std::mem::take(&mut *l.borrow_mut()));
    let _ = load_rows(serde_json::json!([
        {"type": "button", "id": 1, "label": "errg1-dup-label"},
        {"type": "button", "id": 2, "label": "errg1-dup-label"}
    ]));
    let lines = crate::error::LOGGED.with(|l| std::mem::take(&mut *l.borrow_mut()));
    assert_eq!(
        lines,
        ["ERROR: An input named errg1-dup-label already exists"]
    );
}

#[test]
fn load_refuses_duplicate_labels_and_uids_and_renumbers_used_numbers() {
    use InputType::JoystickButton as B;
    let (ld, warnings) = load_rows(serde_json::json!([
        {"type": "button", "id": 3, "label": "Fire", "uid": "a"},
        {"type": "button", "id": 3, "label": "Fire"},
        {"type": "button", "id": 3, "uid": "a"},
        {"type": "button", "id": 3},
        {"type": "button", "id": 3},
        {"type": "button", "id": 1, "label": "Button 3"}
    ]));
    assert_eq!(kept(&ld), vec![(B, 3), (B, 1), (B, 2), (B, 4)]);
    assert_eq!(ld.by_label("Fire"), Some((B, 3)));
    assert_eq!(ld.by_label("Button 1"), Some((B, 1)));
    assert_eq!(ld.by_label("Button 2"), Some((B, 2)));
    assert_eq!(ld.by_label("Button 3"), Some((B, 4)));
    assert_eq!(
        warnings,
        vec![
            "Logical Device control 2 skipped ({'type': 'button', 'id': 3, 'label': 'Fire'}): 'An input named Fire already exists'. It is kept in the file as it is.",
            "Logical Device control 3 skipped ({'type': 'button', 'id': 3, 'uid': 'a'}): a control with the same uid is already there. It is kept in the file as it is.",
        ]
    );
}

#[test]
fn load_skips_unreadable_rows_with_pythons_reasons() {
    use InputType::{JoystickAxis as A, JoystickHat as H};
    let (ld, warnings) = load_rows(serde_json::json!([
        {"type": "Axis", "id": "2"},
        {"type": "axis", "id": 2.0},
        {"type": "axis", "id": 2.5},
        {"type": "axis", "id": 0},
        {"type": "axis", "id": true},
        {"type": "key", "id": 1},
        {"type": "bogus", "id": 1},
        {"type": "hat"},
        5,
        {"type": "hat", "id": 1, "label": 7},
        {"type": "hat", "id": " 4 ", "label": "it's", "group": "g", "uid": "u1",
         "extra": null, "z": [1, 2.0, "x"]}
    ]));
    assert_eq!(kept(&ld), vec![(A, 2), (A, 1), (H, 4)]);
    assert_eq!(ld.by_label("Axis 2"), Some((A, 2)));
    assert_eq!(ld.by_label("Axis 1"), Some((A, 1)));
    assert_eq!(ld.by_label("it's"), Some((H, 4)));
    let tail = " It is kept in the file as it is.";
    let expected = [
        (
            "3",
            "{'type': 'axis', 'id': 2.5}",
            "the control number isn't a whole number from 1",
        ),
        (
            "4",
            "{'type': 'axis', 'id': 0}",
            "the control number isn't a whole number from 1",
        ),
        ("5", "{'type': 'axis', 'id': True}", "no control number"),
        ("6", "{'type': 'key', 'id': 1}", "unknown control type"),
        (
            "7",
            "{'type': 'bogus', 'id': 1}",
            "'Invalid type in lookup'",
        ),
        ("8", "{'type': 'hat'}", "no control number"),
        ("9", "5", "not a control"),
        (
            "10",
            "{'type': 'hat', 'id': 1, 'label': 7}",
            "label isn't text",
        ),
    ];
    let want: Vec<String> = expected
        .iter()
        .map(|(n, row, why)| format!("Logical Device control {n} skipped ({row}): {why}.{tail}"))
        .collect();
    assert_eq!(warnings, want);
}

#[test]
fn load_names_a_control_after_the_lowest_free_copy_and_number() {
    use InputType::JoystickButton as B;
    let (ld, warnings) = load_rows(serde_json::json!([
        {"type": "button", "id": 2, "label": "Button 1"},
        {"type": "button", "id": 1},
        {"type": "button", "id": 1, "label": ""}
    ]));
    assert!(warnings.is_empty());
    assert_eq!(kept(&ld), vec![(B, 2), (B, 1), (B, 3)]);
    assert_eq!(ld.by_label("Button 1"), Some((B, 2)));
    assert_eq!(ld.by_label("Button 1 (2)"), Some((B, 1)));
    assert_eq!(ld.by_label("Button 3"), Some((B, 3)));
}

#[test]
fn load_cuts_a_long_row_in_the_warning_to_eighty_characters() {
    let long = "x".repeat(100);
    let (_, warnings) = load_rows(serde_json::json!([{"type": "hat", "id": 0, "label": long}]));
    let shown = warnings[0]
        .strip_prefix("Logical Device control 1 skipped (")
        .and_then(|r| r.split_once("): "))
        .map(|(row, _)| row.to_owned())
        .expect("warning shape");
    assert_eq!(shown.chars().count(), 80);
    assert!(shown.ends_with("..."));
}

#[test]
fn number_text_reads_as_pythons_float_does() {
    // Python 3.13 `float(text)`; None is its ValueError.
    let cases: [(&str, Option<f64>); 46] = [
        ("1_0", Some(10.0)),
        (" 7 ", Some(7.0)),
        ("\t7\n", Some(7.0)),
        ("\u{a0}7\u{a0}", Some(7.0)),
        ("\u{2003}7\u{2003}", Some(7.0)),
        ("+3", Some(3.0)),
        ("-3", Some(-3.0)),
        ("3.", Some(3.0)),
        ("3.0", Some(3.0)),
        (".5", Some(0.5)),
        ("1e2", Some(100.0)),
        ("1E2", Some(100.0)),
        ("1e+2", Some(100.0)),
        ("1e-0", Some(1.0)),
        ("1_0e1_0", Some(1e11)),
        ("1__0", None),
        ("_1", None),
        ("1_", None),
        ("1_.0", None),
        ("1._0", None),
        ("1.0_1", Some(1.01)),
        ("inf", Some(f64::INFINITY)),
        ("-inf", Some(f64::NEG_INFINITY)),
        ("Infinity", Some(f64::INFINITY)),
        ("0x10", None),
        ("1,0", None),
        ("", None),
        ("  ", None),
        ("\u{663}", Some(3.0)),
        ("\u{661}\u{662}", Some(12.0)),
        ("1\u{a0}", Some(1.0)),
        ("1 0", None),
        ("+ 3", None),
        ("++3", None),
        ("1e", None),
        ("e1", None),
        ("1e2.5", None),
        ("2e0_1", Some(20.0)),
        ("1_0.0_0", Some(10.0)),
        ("\u{1c}7", None),
        ("\u{180e}7", None),
        ("\u{200b}7", None),
        ("\u{feff}7", None),
        ("1d2", None),
        ("00012", Some(12.0)),
        ("4294967296", Some(4_294_967_296.0)),
    ];
    for (text, want) in cases {
        assert_eq!(python_float(text), want, "{text:?}");
    }
    assert!(python_float("nan").is_some_and(f64::is_nan));
    assert_eq!(python_float("1e400"), Some(f64::INFINITY));
}

#[test]
fn load_reads_number_text_and_skips_numbers_a_u32_cannot_hold() {
    use InputType::JoystickAxis as A;
    let (ld, warnings) = load_rows(serde_json::json!([
        {"type": "axis", "id": " 1_0 "},
        {"type": "axis", "id": "4294967296"},
        {"type": "axis", "id": "1__0"}
    ]));
    assert_eq!(kept(&ld), vec![(A, 10)]);
    assert_eq!(warnings.len(), 2);
    assert!(warnings[0].ends_with(
        ": the control number is too large for this program. It is kept in the file as it is."
    ));
    assert!(warnings[1].contains(": the control number isn't a number."));
}

/// 21: the table gives back each axis's last value of one device (the vJoy Viewer's bars
/// start there); another device's axes and a device's buttons are not in it.
#[test]
fn the_table_gives_the_last_axis_positions_of_a_device() {
    let table = InputStateTable::new();
    let put = |guid: &str, kind: InputType, index: u32, value: InputValue| {
        table.set(&Event::new(kind, InputId::Index(index), guid, value));
    };
    put("{AAAA}", InputType::JoystickAxis, 1, InputValue::Axis(0.5));
    put("{AAAA}", InputType::JoystickAxis, 1, InputValue::Axis(0.75));
    put("{AAAA}", InputType::JoystickAxis, 2, InputValue::Axis(-1.0));
    put(
        "{AAAA}",
        InputType::JoystickButton,
        1,
        InputValue::Button(true),
    );
    put("{BBBB}", InputType::JoystickAxis, 1, InputValue::Axis(0.1));
    let mut got = table.axes_of("aaaa");
    got.sort_by_key(|(index, _)| *index);
    assert_eq!(got, vec![(1, 0.75), (2, -1.0)]);
}
