// SPDX-License-Identifier: GPL-3.0-only

//! The action context: writes, Logical Device sends and mode changes.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::logical::load_rows;
use super::run_timers::{on_input_thread, LONG};
use super::{
    action, axis, button, factory, hat, profile, root, seen, two_mode_profile, wiring, MODES, SEEN,
    STICK,
};
use crate::error::Result;
use crate::event::{Event, HatDirection, InputId, InputType, InputValue, Value, UUID_KEYBOARD};
use crate::output::{Outputs, Recorder as OutputLog, VJoyWrite, Write};
use crate::profile_xml::{Element, Profile};
use crate::run_scope::AtStop;
use crate::sync::lock;
use crate::wiring::dispatch::loop_text;
use crate::wiring::{
    property_text, Action, ActionContext, ActionFactory, BuildContext, ControlId, InputState,
    InputStateTable, LogicalControl, LogicalDevice, Request, Wiring, MAX_HOPS,
};

pub(super) fn number(e: &Element, name: &str) -> u32 {
    property_text(e, name)
        .and_then(|t| t.parse().ok())
        .unwrap_or(0)
}

/// Writes its value to vJoy 1 button `button`.
pub(super) struct VJoyButton(u32);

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
pub(super) struct LogicalSend(u32);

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
pub(super) struct Delayed {
    pub(super) button: u32,
    pub(super) ms: u64,
    pub(super) at_stop: AtStop,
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
pub(super) struct DelayedSend {
    target: u32,
    pub(super) ms: u64,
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

pub(super) fn context_factory() -> ActionFactory {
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

pub(super) fn recorded(p: &Profile) -> (Wiring, OutputLog) {
    recorded_with(p, &context_factory())
}

/// [`recorded`] with these builders.
pub(super) fn recorded_with(p: &Profile, f: &ActionFactory) -> (Wiring, OutputLog) {
    let mut w = Wiring::build(p, f).unwrap();
    let (outputs, r) = Outputs::recording();
    w.set_outputs(outputs);
    w.start("Default");
    (w, r)
}

pub(super) fn vjoy_buttons(r: &OutputLog) -> Vec<(u32, bool)> {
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
    // Button 5 writes 5 and sends to button 6, which writes 6. The old program order: the sent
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
    // The old program's Change Mode acts at once: button 5 is sent in Child (writes 8), not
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
    // The old program's chain travels with the event, however slowly (06 S94a): a macro step or a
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

/// Reads other inputs through the context into SEEN.
pub(super) struct Reader;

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

pub(super) fn build_reader(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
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
