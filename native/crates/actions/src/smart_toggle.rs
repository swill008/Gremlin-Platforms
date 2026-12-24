// SPDX-License-Identifier: GPL-3.0-only

//! Smart Toggle: a short press toggles what its `out` point leads to on and off, a press held
//! past the delay holds it while held.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use gremlin_core::error::Result;
use gremlin_core::event::{Event, ModeType, Value};
use gremlin_core::profile_xml::Element;
use gremlin_core::run_scope::{ActionTimer, AtStop};
use gremlin_core::sync::lock;
use gremlin_core::wiring::{Action, ActionContext, ActionFactory, ActionProperty, BuildContext};

use crate::action_state::{self, StateSource};
use crate::tempo::{read_activation, required_float, seconds, sequence_value, truthy};

/// The one point a Smart Toggle sends along.
const OUT: &str = gremlin_core::flow::OUT;

/// The FSM's states.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Wait,
    Down,
    Held,
    Toggle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Press,
    Release,
    Timeout,
}

/// `SmartToggleFunctor.feedback_state` (09 S157): on while the FSM is not waiting, that
/// is while the children are held. Read from other threads, so outside the lock.
#[derive(Default)]
struct HeldFlag(AtomicBool);

impl StateSource for HeldFlag {
    fn feedback_state(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// What the timer and the action share (the functor's fields and its FSM). One box has one of
/// these, however many controls feed it: a press of either flips the same toggle (16 S11).
struct Inner {
    held: Arc<HeldFlag>,
    delay: Duration,
    state: State,
    timer: Option<ActionTimer>,
    /// The press that started the sequence under way (06 S38).
    value_press: Option<Value>,
}

/// The action's functor.
struct SmartToggle {
    shared: Arc<Mutex<Inner>>,
}

impl Inner {
    /// Takes the transition for `step`; false when there is no
    /// transition.
    fn perform(
        &mut self,
        me: &Arc<Mutex<Inner>>,
        step: Step,
        input: Option<(&Event, &mut Value)>,
        ctx: &mut ActionContext<'_>,
    ) -> bool {
        use State::{Down, Held, Toggle, Wait};
        let next = match (self.state, step) {
            (Wait, Step::Press) => {
                if let Some((event, value)) = input {
                    ctx.emit(OUT, event, value);
                }
                self.start_timer(me, ctx);
                Down
            }
            (Wait, Step::Timeout | Step::Release) => Wait,
            (Down, Step::Release) => Toggle,
            (Down, Step::Timeout) => Held,
            (Held | Toggle, Step::Release) => {
                if let Some((event, value)) = input {
                    ctx.emit(OUT, event, value);
                }
                Wait
            }
            (Toggle, Step::Press | Step::Timeout) => Toggle,
            _ => return false,
        };
        self.state = next;
        self.held.0.store(next != Wait, Ordering::SeqCst);
        true
    }

    /// Starts the delay timer, cancelling a running one.
    fn start_timer(&mut self, me: &Arc<Mutex<Inner>>, ctx: &mut ActionContext<'_>) {
        if let Some(timer) = self.timer.take() {
            timer.cancel();
        }
        let me = Arc::clone(me);
        self.timer = Some(
            ctx.timer("smart toggle", self.delay, AtStop::Cancel, move |ctx| {
                // The delay passed: the transition runs and logs a missing transition.
                let mut inner = lock(&me);
                let state = inner.state;
                if !inner.perform(&me, Step::Timeout, None, ctx) {
                    log::error!(target: "system", "Missing transition: ({state:?}, timeout)");
                }
            }),
        );
    }
}

impl Action for SmartToggle {
    /// Runs the box for one arrival (16 S12).
    fn process(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        let me = &self.shared;
        let mut inner = lock(me);
        let mut sequence = None;
        if value.mode_type() == ModeType::Foreign {
            // A latch only ends with a tap in its own mode (06 S38; upstream 188a44d6).
            if inner.state == State::Toggle {
                return false;
            }
            // No sequence runs: only inverted outputs waiting for the event act on it.
            if inner.state == State::Wait {
                return ctx.emit(OUT, event, value);
            }
        }
        if inner.state == State::Wait {
            if !truthy(value.current) {
                return false;
            }
            inner.value_press = Some(*value);
        } else if let Some(press) = &inner.value_press {
            // A sequence belongs to the mode of the press that started it, also its events
            // after a mode change.
            sequence = Some(sequence_value(value, press));
        }
        let value = match sequence.as_mut() {
            Some(sequence) => sequence,
            None => value,
        };
        // The children get DisableAutoRelease: this action holds them, so their
        // outputs do not keep the binding pending themselves.
        let step = if truthy(value.current) {
            Step::Press
        } else {
            Step::Release
        };
        let state = inner.state;
        let done = ctx.with_property(ActionProperty::DisableAutoRelease, |ctx| {
            inner.perform(me, step, Some((event, value)), ctx)
        });
        if !done && step == Step::Release {
            log::error!(target: "system", "Missing transition: ({state:?}, release)");
        }
        true
    }

    /// A press still down (waiting or held) waits for its release, also after a mode
    /// change; a latched toggle ignores other modes (06 S38).
    fn waits_for_end(&self) -> bool {
        matches!(lock(&self.shared).state, State::Down | State::Held)
    }
}

/// The data read from XML: the "delay". What leaves `out` is the engine's (the box's `<connect>`s).
fn build(element: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    read_activation(element)?;
    let delay = seconds(required_float(element, "delay")?);
    // Registered for Feedback under the action's id.
    let held = Arc::new(HeldFlag::default());
    if let Some(id) = element.attribute("id") {
        let source: Weak<dyn StateSource> = Arc::downgrade(&held) as Weak<HeldFlag>;
        action_state::register(id, source);
    }
    Ok(Some(Box::new(SmartToggle {
        shared: Arc::new(Mutex::new(Inner {
            held,
            delay,
            state: State::Wait,
            timer: None,
            value_press: None,
        })),
    })))
}

pub fn register(factory: &mut ActionFactory) {
    factory.register("smart-toggle", build);
}

/// The registry's facts about this kind (16 S47-S50).
pub fn declaration() -> gremlin_core::action_registry::ActionDeclaration {
    use gremlin_core::action_registry::{ActionDeclaration, Heading, Points};
    use gremlin_core::event::InputType;
    ActionDeclaration {
        tag: "smart-toggle",
        name: "Smart Toggle",
        heading: Heading::LogicAndTiming,
        inputs: &[InputType::JoystickButton, InputType::Keyboard],
        points: Points::Out,
        point_type: Some(InputType::JoystickButton),
        changes_value: false,
        runs_while_paused: false,
        keeps_memory: true,
        has_feedback_state: true,
        is_timing_box: false,
        what_it_does: "Switches between on and off, and holds on a long press.",
        form: "action_plugins/smart_toggle/SmartToggleAction.qml",
        icon: "\u{f41e}",
        modes: None,
    }
}

#[cfg(test)]
mod tests {
    use crate::tempo::test_util::*;
    use gremlin_core::profile_xml::Profile;

    const NONE: [u32; 0] = [];

    fn smart(delay: &str, extra: &[(u32, &str, &str)], more: Vec<String>, modes: &str) -> Profile {
        let mut library = vec![
            vjoy("v1", 1),
            action(
                "s",
                "smart-toggle",
                &[("delay", delay)],
                &connects("out", &["v1"]),
            ),
            start("r", &["s"]),
        ];
        library.extend(more);
        let mut inputs = vec![(1, "Default", "r")];
        inputs.extend_from_slice(extra);
        profile(&inputs, &library, modes)
    }

    /// test/behaviour/profiles/smart_toggle.xml: delay 0.2 s, vJoy 1.
    fn smart_toggle_profile() -> Profile {
        smart("0.2", &[], Vec::new(), ONE_MODE)
    }

    /// Smart Toggle reports on until its second release
    /// (09 S157): off before any press, on while pressed, on after the toggling release,
    /// off after the second release; the text is "on" / "off".
    #[test]
    fn it_reports_on_until_its_second_release() {
        use crate::action_state::{read, read_text};
        let p = profile(
            &[(1, "Default", "r-fb")],
            &[
                vjoy("v1", 1),
                action(
                    "fb-smart",
                    "smart-toggle",
                    &[("delay", "5.0")],
                    &connects("out", &["v1"]),
                ),
                start("r-fb", &["fb-smart"]),
            ],
            ONE_MODE,
        );
        let mut g = Run::new(&p);
        assert_eq!(read("fb-smart"), Some(false));
        g.press(1);
        assert_eq!(read("fb-smart"), Some(true));
        g.release(1); // a quick release toggles: stays on
        assert_eq!(read("fb-smart"), Some(true));
        assert_eq!(read_text("fb-smart").as_deref(), Some("on"));
        g.press(1);
        assert_eq!(read("fb-smart"), Some(true));
        g.release(1); // the second release: off
        assert_eq!(read("fb-smart"), Some(false));
        assert_eq!(read_text("FB-SMART").as_deref(), Some("off"));
        drop(g);
        // A dropped action leaves the registry by itself (weak references).
        assert_eq!(read("fb-smart"), None);
    }

    /// Short press.
    #[test]
    fn short_press() {
        let mut g = Run::new(&smart_toggle_profile());
        assert_eq!(g.buttons(), NONE);
        g.press(1);
        assert_eq!(g.buttons(), [1]);
        g.release(1);
        assert_eq!(g.buttons(), [1]);
        g.press(1);
        assert_eq!(g.buttons(), [1]);
        g.release(1);
        assert_eq!(g.buttons(), NONE);

        // A short hold doesn't trigger the held behaviour: toggled on.
        g.press(1);
        g.step(100);
        g.release(1);
        assert_eq!(g.buttons(), [1]);
        assert_eq!(g.watch(500), [vec![1]]);
    }

    /// Long press.
    #[test]
    fn long_press() {
        let mut g = Run::new(&smart_toggle_profile());
        assert_eq!(g.buttons(), NONE);
        g.press(1);
        assert_eq!(g.watch(250), [vec![1]]);
        g.release(1);
        assert_eq!(g.buttons(), NONE);
        assert_eq!(g.watch(500), [vec![] as Vec<u32>]);
    }

    /// D3 (06 S38, upstream 188a44d6): a latched Smart Toggle ignores events of another
    /// mode and ends only with a tap in its own mode.
    #[test]
    fn a_latched_toggle_ignores_other_modes() {
        let mut inputs = Vec::new();
        inputs.extend(SWITCH_INPUTS);
        let p = smart("0.5", &inputs, switchers(), TWO_MODES);
        let mut g = Plain::new(&p);
        // A press in Other: unbound there and nothing pending.
        g.send(9, true);
        g.send(1, true);
        g.send(8, true);
        assert!(g.writes().is_empty());

        g.send(1, true);
        g.send(1, false); // short press: toggled on
        g.send(9, true);
        g.send(1, true);
        g.send(1, false);
        // The press and release in Other don't let go of the latch.
        assert_eq!(g.writes(), [(1, true)]);
        g.send(8, true);
        g.send(1, true);
        g.send(1, false); // a tap in its own mode ends it
        assert_eq!(g.writes(), [(1, false)]);
    }

    /// A toggle held past its delay when the mode changes still gets its release (06 S38):
    /// the press is held (not a latch), so the release in the other mode reaches the child.
    /// (The old test let go before the delay, so it only proved a quick press toggles.)
    #[test]
    fn a_held_toggle_gets_its_release_after_a_mode_change() {
        let mut inputs = Vec::new();
        inputs.extend(SWITCH_INPUTS);
        let p = smart("0.5", &inputs, switchers(), TWO_MODES);
        let mut g = Run::new(&p);
        g.press(1);
        g.step(600); // held past the delay
        g.press(9); // to Other while it is held
        g.release(1);
        assert_eq!(g.writes(), [(1, true), (1, false)]);
    }

    /// `test_smart_toggle_native_release_still_lets_go_when_held`.
    #[test]
    fn native_release_still_lets_go_when_held() {
        let mut g = Run::new(&smart_toggle_profile());
        g.press(1);
        g.step(250); // held past the delay
        g.release(1);
        assert_eq!(g.writes(), [(1, true), (1, false)]);
    }

    #[test]
    fn a_missing_delay_fails_the_build() {
        let p = profile(
            &[(1, "Default", "r")],
            &[action("s", "smart-toggle", &[], ""), start("r", &["s"])],
            ONE_MODE,
        );
        assert!(build(&p).is_err());
    }

    /// Writes vJoy 1 button 7: on when DisableAutoRelease reached it.
    struct PropertyProbe;

    impl gremlin_core::wiring::Action for PropertyProbe {
        fn process(
            &mut self,
            _: &gremlin_core::event::Event,
            _: &mut gremlin_core::event::Value,
            ctx: &mut gremlin_core::wiring::ActionContext<'_>,
        ) -> bool {
            let held = ctx.has_property(gremlin_core::wiring::ActionProperty::DisableAutoRelease);
            ctx.outputs
                .write_vjoy(1, gremlin_core::output::VJoyWrite::Button(7, held))
        }
    }

    fn build_probe(
        _: &gremlin_core::profile_xml::Element,
        _: &gremlin_core::wiring::BuildContext<'_>,
    ) -> gremlin_core::error::Result<Option<Box<dyn gremlin_core::wiring::Action>>> {
        Ok(Some(Box::new(PropertyProbe)))
    }

    /// Smart Toggle passes DisableAutoRelease to its actions; an action beside it
    /// does not get it.
    #[test]
    fn the_children_get_disable_auto_release() {
        use gremlin_core::output::{Outputs, VJoyWrite, Write};
        let p = profile(
            &[(1, "Default", "r")],
            &[
                action("p1", "prop-probe", &[], ""),
                action("p2", "prop-probe", &[], ""),
                action(
                    "s",
                    "smart-toggle",
                    &[("delay", "0.2")],
                    &connects("out", &["p1"]),
                ),
                start("r", &["s", "p2"]),
            ],
            ONE_MODE,
        );
        let mut f = factory();
        f.register("prop-probe", build_probe);
        let mut w = gremlin_core::wiring::Wiring::build(&p, &f).unwrap();
        let (outputs, rec) = Outputs::recording();
        w.set_outputs(outputs);
        w.start("Default");
        w.process_event(gremlin_core::event::Event::new(
            gremlin_core::event::InputType::JoystickButton,
            gremlin_core::event::InputId::Index(1),
            STICK,
            gremlin_core::event::InputValue::Button(true),
        ));
        assert_eq!(
            rec.take(),
            [
                Write::VJoy(1, VJoyWrite::Button(7, true)),
                Write::VJoy(1, VJoyWrite::Button(7, false))
            ]
        );
    }

    /// The reason records of [`TAPPED`] (each event's, 06 S196), for the live view's tests.
    struct TapRecords(std::sync::Mutex<Vec<gremlin_core::wiring::PathRecord>>);

    /// The stick of the tap test, so the tests running beside it add none of its records.
    const TAPPED: &str = "7e570016-0107-4e57-8e57-000000000107";

    impl gremlin_core::wiring::RunObserver for TapRecords {
        fn path(&self, record: &gremlin_core::wiring::PathRecord) {
            if record
                .device
                .trim_matches(['{', '}'])
                .eq_ignore_ascii_case(TAPPED)
            {
                gremlin_core::sync::lock(&self.0).push(record.clone());
            }
        }

        fn wants_path(&self) -> bool {
            true
        }
    }

    /// Each record's boxes (in run order) with the points they sent on, and its outputs.
    fn tap_steps(
        record: &gremlin_core::wiring::PathRecord,
    ) -> (Vec<(String, Vec<String>)>, Vec<String>) {
        let steps = record
            .steps
            .iter()
            .map(|s| {
                let took = s.took.iter().map(|t| t.point.clone()).collect();
                (s.box_id.clone(), took)
            })
            .collect();
        (steps, record.outputs.clone())
    }

    /// 16 S107, S112 (trial 2 live view, TAPLIGHT): Button 3 -> Tempo (on press) -> Smart Toggle
    /// -> Map to vJoy Button 5, tapped twice. The record of each event names the boxes it ran and
    /// the output only on the event that sends it: the tap that switches the toggle on sends its
    /// press to Map to vJoy (vJoy 1 button 5 on) and its release stops at the Smart Toggle, which
    /// holds the output and sends nothing on; the tap that switches it off sends only its release
    /// on. So the record is right on both taps; the live view keeps a quick tap's press lit
    /// beside its release (16 S107, S112; `ui::flow_editor_window::lights::tests::
    /// a_quick_tap_keeps_the_presss_path_lit_beside_the_releases`), so the switch-on tap shows
    /// Map to vJoy too.
    #[test]
    fn a_smart_toggle_tap_records_the_output_on_the_event_that_sends_it() {
        use gremlin_core::event::{Event, InputId, InputType, InputValue};
        use gremlin_core::output::{Outputs, VJoyWrite, Write};
        use gremlin_core::wiring::{observers, RunObserver, Wiring};
        use std::sync::{Arc, Mutex};
        let map = crate::testkit::action(
            "v5",
            "map-to-vjoy",
            &[
                crate::testkit::prop("int", "vjoy-device-id", "1"),
                crate::testkit::prop("int", "vjoy-input-id", "5"),
                crate::testkit::prop("input_type", "vjoy-input-type", "button"),
                crate::testkit::prop("bool", "button-inverted", "False"),
                crate::testkit::prop("activation-mode", "activation-mode", "both"),
            ]
            .concat(),
        );
        let p = profile_on(
            &[(TAPPED, 3, "Default", "r")],
            &[
                map,
                tempo_box("t", "press", "0.3", &["s"], &[]),
                action(
                    "s",
                    "smart-toggle",
                    &[("delay", "0.5")],
                    &connects("out", &["v5"]),
                ),
                start("r", &["t"]),
            ],
            ONE_MODE,
        );
        let mut f = factory();
        crate::map_to_vjoy::register(&mut f);
        let mut w = Wiring::build(&p, &f).unwrap();
        let (outputs, rec) = Outputs::recording();
        w.set_outputs(outputs);
        w.start("Default");
        let button = |pressed: bool| {
            Event::new(
                InputType::JoystickButton,
                InputId::Index(3),
                TAPPED,
                InputValue::Button(pressed),
            )
        };
        let watch = Arc::new(TapRecords(Mutex::default()));
        let id = observers().add(Arc::clone(&watch) as Arc<dyn RunObserver>);
        let mut taps = Vec::new();
        for _ in 0..2 {
            w.process_event(button(true));
            w.process_event(button(false));
            taps.push(rec.take());
        }
        observers().remove(id);
        assert_eq!(
            taps,
            [
                vec![Write::VJoy(1, VJoyWrite::Button(5, true))],
                vec![Write::VJoy(1, VJoyWrite::Button(5, false))]
            ]
        );
        let records: Vec<_> = gremlin_core::sync::lock(&watch.0)
            .iter()
            .map(tap_steps)
            .collect();
        let step = |id: &str, took: &[&str]| -> (String, Vec<String>) {
            (
                id.to_owned(),
                took.iter().map(|t| (*t).to_owned()).collect(),
            )
        };
        let to_the_output = (
            vec![step("t", &["short"]), step("s", &["out"]), step("v5", &[])],
            vec!["vJoy 1 button 5".to_owned()],
        );
        let held_at_the_toggle = (vec![step("t", &["short"]), step("s", &[])], Vec::new());
        assert_eq!(
            records,
            [
                to_the_output.clone(),
                held_at_the_toggle.clone(),
                held_at_the_toggle,
                to_the_output
            ],
            "switch on: press, release; switch off: press, release"
        );
    }

    /// 16 S11: two controls feed one Smart Toggle: a press of either flips the same toggle. Two
    /// copies (one a place, as before) would each toggle on, and the second control would never
    /// let go. With the real Map to vJoy (06 S191, D-06-HOLDER): the toggle holds the button, so
    /// the switch-off from the other control lets go (it held by the start of the control that
    /// switched on, so the release through the other start found no hold: button stuck on).
    #[test]
    fn two_controls_flip_one_smart_toggle() {
        let p = profile(
            &[(1, "Default", "r1"), (2, "Default", "r2")],
            &[
                map_vjoy("v1", 1),
                action(
                    "s",
                    "smart-toggle",
                    &[("delay", "0.2")],
                    &connects("out", &["v1"]),
                ),
                start("r1", &["s"]),
                start("r2", &["s"]),
            ],
            ONE_MODE,
        );
        let mut g = Run::new(&p);
        g.tap(1);
        assert_eq!(g.buttons(), [1]);
        g.tap(2);
        assert_eq!(g.buttons(), NONE);
        g.tap(2);
        assert_eq!(g.buttons(), [1]);
        g.tap(1);
        assert_eq!(g.buttons(), NONE);
    }

    /// 06 S196, D-06-TIMER-RECORD: Button 3 -> Tempo (on release) -> Smart Toggle -> Map to vJoy
    /// button 5, tapped twice. The off tap's pulse press meets the latched toggle and sends
    /// nothing on; the vJoy release comes from the pulse's release 50 ms later, sent from a Run
    /// timer. That later send is a record of its own (as a Wait's is), starting with the Tempo
    /// box, and it names the output. Fails on the old code: only a Wait box's timer send made a
    /// record, so the release reached Map to vJoy with no record and the last record had no output.
    #[test]
    fn a_tempo_pulse_that_switches_the_toggle_off_records_its_output() {
        use gremlin_core::wiring::{observers, RunObserver};
        use std::sync::{Arc, Mutex};
        let p = profile_on(
            &[(TAPPED, 3, "Default", "r")],
            &[
                map_vjoy("v5", 5),
                tempo_box("t", "release", "0.3", &["s"], &[]),
                action(
                    "s",
                    "smart-toggle",
                    &[("delay", "0.5")],
                    &connects("out", &["v5"]),
                ),
                start("r", &["t"]),
            ],
            ONE_MODE,
        );
        let mut run = Run::new(&p).on(TAPPED);
        let watch = Arc::new(TapRecords(Mutex::default()));
        let id = observers().add(Arc::clone(&watch) as Arc<dyn RunObserver>);
        for _ in 0..2 {
            run.press(3);
            run.step(100);
            run.release(3);
            run.step(100);
            run.step(10);
        }
        observers().remove(id);
        assert_eq!(run.buttons(), NONE, "the second tap switched it off");
        let records = gremlin_core::sync::lock(&watch.0).clone();
        let last = records.last().expect("records were made");
        assert_eq!(last.outputs, ["vJoy 1 button 5"], "{last:?}");
        let first = &last.steps[0];
        assert_eq!(first.box_id, "t");
        assert_eq!(first.came_in_on, None, "a later send has no connection in");
        assert_eq!(last.round, None);
    }
}
