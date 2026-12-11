// SPDX-License-Identifier: GPL-3.0-only

//! Map to vJoy: feeds a vJoy axis (Absolute, or Relative through a loop on Run timers),
//! button or hat. Python `action_plugins/map_to_vjoy/__init__.py`.

use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use gremlin_core::error::{GremlinError, Result};
use gremlin_core::event::{Event, HatDirection, InputType, InputValue, Value};
use gremlin_core::output::VJoyWrite;
use gremlin_core::profile_xml::Element;
use gremlin_core::run_scope::{ActionTimer, AtStop};
use gremlin_core::sync::lock;
use gremlin_core::wiring::{
    Action, ActionContext, ActionFactory, ActionProperty, Activation, BuildContext,
};

use crate::math::clamp;
use crate::props::{read_bool, read_float, read_int, read_named, truthy};

/// `RelativeAxisLoop.SCALING_MULTIPLIER` (action_plugins/common.py:39).
const SCALING_MULTIPLIER: f64 = 1.0 / 1000.0;
/// `THREAD_SLEEP_DURATION_S` (common.py:40): one loop step.
const STEP: Duration = Duration::from_millis(10);
/// The stick rests for over 1.0 s (common.py:154-157) on the Run's clock.
const REST: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AxisMode {
    Absolute,
    Relative,
}

impl AxisMode {
    /// `AxisMode.to_enum`: case-insensitive, unknown is an error (gremlin/types.py:362).
    fn lookup(text: &str) -> Result<Self> {
        match text.to_lowercase().as_str() {
            "absolute" => Ok(Self::Absolute),
            "relative" => Ok(Self::Relative),
            _ => Err(GremlinError::Profile(format!(
                "Failed parsing property value '{text}' which should be of type 'axis_mode"
            ))),
        }
    }
}

/// The relative axis loop's flags (`RelativeAxisLoop`, common.py:46-52, 99-122).
#[derive(Default)]
struct Loop {
    /// `thread_running`.
    running: bool,
    should_stop: bool,
    delta: f64,
    /// `thread_last_update`: `ctx.now()` of the last input.
    last_update: Option<SystemTime>,
    /// A newer loop replaced an older one (`_loop_token`).
    generation: u64,
    timer: Option<ActionTimer>,
}

/// What the action knows of its output; Python reads it back with `output.vjoy_value`
/// (not in the output traits yet), so the action keeps what it wrote.
#[derive(Default)]
struct State {
    /// `_release_on_end` and the output is on (`waits_for_end`, :66-79).
    button_held: bool,
    hat_off_centre: bool,
    /// The axis as last written by this action (`_relative_read`).
    axis: f64,
    relative: Loop,
}

/// Where the loop writes.
#[derive(Clone, Copy)]
struct Target {
    vjoy_id: u32,
    input_id: u32,
}

/// `MapToVjoyFunctor`.
struct MapToVjoy {
    target: Target,
    kind: InputType,
    axis_mode: AxisMode,
    scaling: f64,
    inverted: bool,
    activation: Activation,
    state: Arc<Mutex<State>>,
}

impl MapToVjoy {
    /// `_is_button`.
    fn is_button(&self) -> bool {
        matches!(self.kind, InputType::JoystickButton | InputType::Keyboard)
    }

    /// `_relative_input` (common.py:66-78).
    fn relative_input(&self, event: &Event, value: &Value, ctx: &mut ActionContext<'_>) {
        let current = match value.current {
            InputValue::Axis(v) => v,
            InputValue::Button(true) => 1.0,
            _ => 0.0,
        };
        let event_value = match event.value {
            InputValue::Axis(v) => v,
            _ => 0.0,
        };
        let start = {
            let mut st = lock(&self.state);
            let rel = &mut st.relative;
            rel.should_stop = event_value.abs() < 0.05;
            rel.delta = current * (self.scaling * SCALING_MULTIPLIER);
            rel.last_update = Some(ctx.now());
            // A pending step proves the loop belongs to this Run (Stop cancels it).
            let alive = rel.running && rel.timer.as_ref().is_some_and(ActionTimer::is_alive);
            if alive {
                None
            } else {
                rel.running = true;
                rel.generation += 1;
                Some((rel.generation, st.axis))
            }
        };
        if let Some((generation, axis)) = start {
            step(&self.state, self.target, generation, axis, ctx);
        }
    }
}

/// One step of `relative_axis_thread` (common.py:124-160), then the next one in 10 ms.
fn step(
    state: &Arc<Mutex<State>>,
    target: Target,
    generation: u64,
    value: f64,
    ctx: &mut ActionContext<'_>,
) {
    let value = {
        let st = lock(state);
        if !(st.relative.running && st.relative.generation == generation) {
            return;
        }
        // The axis was changed by something else (:140-142): the loop cannot see that
        // yet, see the report (`read_vjoy` is not an output trait).
        clamp(value + st.relative.delta, -1.0, 1.0)
    };
    let sent = ctx
        .outputs
        .write_vjoy(target.vjoy_id, VJoyWrite::Axis(target.input_id, value));
    let mut st = lock(state);
    if !sent {
        // `_relative_write` false: nothing to drive (:150-152).
        st.relative.running = false;
        return;
    }
    st.axis = value;
    let rested = st
        .relative
        .last_update
        .is_some_and(|last| last + REST < ctx.now());
    if st.relative.should_stop && rested {
        st.relative.running = false;
        return;
    }
    drop(st);
    let next = Arc::clone(state);
    let timer = ctx.timer("vJoy relative axis", STEP, AtStop::Cancel, move |ctx| {
        step(&next, target, generation, value, ctx);
    });
    let mut st = lock(state);
    if st.relative.generation == generation {
        st.relative.timer = Some(timer);
    } else {
        timer.cancel();
    }
}

impl Action for MapToVjoy {
    fn process(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        // An inverted button ends on a press (06 S38; :88-92).
        if !self
            .activation
            .should_execute(value, self.is_button() && self.inverted)
        {
            return false;
        }
        let Target { vjoy_id, input_id } = self.target;
        match self.kind {
            InputType::JoystickAxis => {
                if self.axis_mode == AxisMode::Absolute {
                    if let InputValue::Axis(v) = value.current {
                        if ctx
                            .outputs
                            .write_vjoy(vjoy_id, VJoyWrite::Axis(input_id, v))
                        {
                            lock(&self.state).axis = v;
                        }
                    }
                } else {
                    self.relative_input(event, value, ctx);
                }
            }
            InputType::JoystickButton | InputType::Keyboard => {
                let mut pressed = truthy(value.current);
                if self.inverted {
                    pressed = !pressed;
                }
                if ctx
                    .outputs
                    .write_vjoy(vjoy_id, VJoyWrite::Button(input_id, pressed))
                {
                    // `_release_on_end`: not when a parent holds it (DisableAutoRelease).
                    lock(&self.state).button_held =
                        pressed && !ctx.has_property(ActionProperty::DisableAutoRelease);
                }
            }
            InputType::JoystickHat => {
                if let InputValue::Hat(direction) = value.current {
                    if ctx
                        .outputs
                        .write_vjoy(vjoy_id, VJoyWrite::Hat(input_id, direction))
                    {
                        lock(&self.state).hat_off_centre = direction != HatDirection::Center;
                    }
                }
            }
            _ => {}
        }
        true
    }

    /// True while the output is held: a button on or a hat off centre (:66-79). Python does
    /// not add the activation's own wait here.
    fn waits_for_end(&self) -> bool {
        let st = lock(&self.state);
        if self.is_button() {
            st.button_held
        } else {
            self.kind == InputType::JoystickHat && st.hat_off_centre
        }
    }

    /// `RelativeAxisLoop.reset`: the loop stops. Also at Stop, when the outputs are let go,
    /// so what was written is forgotten.
    fn reset(&mut self) {
        let mut st = lock(&self.state);
        st.relative.running = false;
        if let Some(timer) = st.relative.timer.take() {
            timer.cancel();
        }
        st.button_held = false;
        st.hat_off_centre = false;
        st.axis = 0.0;
    }
}

fn to_id(value: i64) -> u32 {
    u32::try_from(value).unwrap_or(0)
}

/// `MapToVjoyData._from_xml` (:246-265).
fn build(element: &Element, _ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    let activation = Activation::from_element(element)?;
    let vjoy_id = read_int(element, "vjoy-device-id")?;
    let input_id = read_int(element, "vjoy-input-id")?;
    let type_text = read_named(element, "vjoy-input-type", "input_type")?;
    let kind = InputType::from_name(&type_text).map_err(|_| {
        GremlinError::Profile(format!(
            "Failed parsing property value '{type_text}' which should be of type 'input_type"
        ))
    })?;
    let (mut axis_mode, mut scaling, mut inverted) = (AxisMode::Absolute, 1.0, false);
    if kind == InputType::JoystickAxis {
        axis_mode = AxisMode::lookup(&read_named(element, "axis-mode", "axis_mode")?)?;
        scaling = read_float(element, "axis-scaling")?;
    }
    if kind == InputType::JoystickButton {
        inverted = read_bool(element, "button-inverted")?;
    }
    Ok(Some(Box::new(MapToVjoy {
        target: Target {
            vjoy_id: to_id(vjoy_id),
            input_id: to_id(input_id),
        },
        kind,
        axis_mode,
        scaling,
        inverted,
        activation,
        state: Arc::new(Mutex::new(State::default())),
    })))
}

pub fn register(factory: &mut ActionFactory) {
    factory.register("map-to-vjoy", build);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::props::testkit::{axis, button, hat, recorded, single, Live};
    use gremlin_core::output::Write;
    use gremlin_core::wiring::Request;

    const AXIS_ABS: &[(&str, &str, &str)] = &[
        ("vjoy-device-id", "int", "1"),
        ("vjoy-input-id", "int", "3"),
        ("vjoy-input-type", "input_type", "axis"),
        ("axis-mode", "axis_mode", "absolute"),
        ("axis-scaling", "float", "1.0"),
    ];
    const AXIS_REL: &[(&str, &str, &str)] = &[
        ("vjoy-device-id", "int", "1"),
        ("vjoy-input-id", "int", "2"),
        ("vjoy-input-type", "input_type", "axis"),
        ("axis-mode", "axis_mode", "relative"),
        ("axis-scaling", "float", "10.0"),
    ];

    fn button_props(input: &str, inverted: &str) -> Vec<(&'static str, &'static str, String)> {
        vec![
            ("vjoy-device-id", "int", "1".to_owned()),
            ("vjoy-input-id", "int", input.to_owned()),
            ("vjoy-input-type", "input_type", "button".to_owned()),
            ("button-inverted", "bool", inverted.to_owned()),
        ]
    }

    fn button_profile(input: &str, inverted: &str) -> gremlin_core::profile_xml::Profile {
        let owned = button_props(input, inverted);
        let props: Vec<(&str, &str, &str)> =
            owned.iter().map(|(a, b, c)| (*a, *b, c.as_str())).collect();
        single("button", "1", "map-to-vjoy", &props)
    }

    fn axes(rec: &gremlin_core::output::Recorder) -> Vec<f64> {
        rec.take()
            .into_iter()
            .map(|w| match w {
                Write::VJoy(1, VJoyWrite::Axis(_, v)) => v,
                other => panic!("not an axis write: {other:?}"),
            })
            .collect()
    }

    /// Mirrors test_map_to_vjoy.py `test_axis_absolute_follows_the_stick`.
    #[test]
    fn axis_absolute_follows_the_stick() {
        let (mut w, rec) = recorded(&single("axis", "1", "map-to-vjoy", AXIS_ABS), register);
        for v in [1.0, 0.4, -0.7, -1.0, 0.0] {
            w.process_event(axis(1, v));
        }
        assert_eq!(axes(&rec), [1.0, 0.4, -0.7, -1.0, 0.0]);
    }

    /// Mirrors `test_axis_absolute_leaves_other_outputs_alone`.
    #[test]
    fn axis_absolute_writes_only_its_axis() {
        let (mut w, rec) = recorded(&single("axis", "1", "map-to-vjoy", AXIS_ABS), register);
        w.process_event(axis(1, 0.6));
        assert_eq!(rec.take(), [Write::VJoy(1, VJoyWrite::Axis(3, 0.6))]);
    }

    /// Mirrors `test_axis_relative_moves_the_output_while_the_stick_is_off_center`:
    /// 05 S83, it moves at Speed 10 (0.01 per step at full deflection), not to the value.
    #[test]
    fn axis_relative_moves_while_off_centre() {
        let live = Live::new(&single("axis", "2", "map-to-vjoy", AXIS_REL), register);
        live.send(axis(2, 1.0));
        live.advance(500);
        let first = *axes(&live.rec).last().unwrap();
        live.advance(500);
        let second = *axes(&live.rec).last().unwrap();
        assert!(0.0 < first && first < 1.0, "{first}");
        assert!(second > first);
        // Speed 10: 0.01 a 10 ms step at full deflection, the first step at once.
        assert!((first - 0.51).abs() < 0.02, "{first}");
        assert!(second > 0.99, "{second}");
    }

    /// Mirrors `test_axis_relative_goes_the_other_way_for_a_negative_stick`.
    #[test]
    fn axis_relative_goes_the_other_way() {
        let live = Live::new(&single("axis", "2", "map-to-vjoy", AXIS_REL), register);
        live.send(axis(2, -1.0));
        live.advance(500);
        let last = *axes(&live.rec).last().unwrap();
        assert!(-1.0 < last && last < 0.0, "{last}");
    }

    /// Mirrors `test_axis_relative_stays_where_it_is_when_the_stick_rests`: at rest the
    /// step is 0, and the loop ends after 1 s without input.
    #[test]
    fn axis_relative_stays_when_the_stick_rests() {
        let live = Live::new(&single("axis", "2", "map-to-vjoy", AXIS_REL), register);
        live.send(axis(2, 1.0));
        live.advance(500);
        live.send(axis(2, 0.0));
        live.advance(100);
        let held = *axes(&live.rec).last().unwrap();
        live.advance(2000);
        let later = axes(&live.rec);
        assert!(held > 0.0);
        assert!(later.iter().all(|v| (v - held).abs() < 0.001), "{later:?}");
        // The loop ended (no timer left) after the rest second.
        assert_eq!(live.wiring.lock().unwrap().run_scope().pending(), 0);
    }

    /// 06 RB20: a deflection after the loop ended starts a new loop.
    #[test]
    fn axis_relative_starts_again_after_it_ended() {
        let live = Live::new(&single("axis", "2", "map-to-vjoy", AXIS_REL), register);
        live.send(axis(2, 1.0));
        live.send(axis(2, 0.0));
        live.advance(1500);
        assert_eq!(live.wiring.lock().unwrap().run_scope().pending(), 0);
        live.rec.take();
        live.send(axis(2, 1.0));
        live.advance(100);
        assert!(!live.rec.take().is_empty());
    }

    /// Stop ends the loop (it belongs to the Run, 06 Q17) and a new Run starts a new one.
    #[test]
    fn axis_relative_loop_belongs_to_the_run() {
        let live = Live::new(&single("axis", "2", "map-to-vjoy", AXIS_REL), register);
        live.send(axis(2, 1.0));
        live.advance(100);
        live.stop();
        live.rec.take();
        live.advance(200);
        assert!(live.rec.take().is_empty());
        live.wiring.lock().unwrap().start("Default");
        live.send(axis(2, 1.0));
        live.advance(100);
        assert!(!live.rec.take().is_empty());
    }

    /// The value stays within -1..1 (`util.clamp`, :144).
    #[test]
    fn axis_relative_stops_at_the_end_of_the_range() {
        let live = Live::new(&single("axis", "2", "map-to-vjoy", AXIS_REL), register);
        live.send(axis(2, 1.0));
        live.advance(1500);
        assert_eq!(*axes(&live.rec).last().unwrap(), 1.0);
    }

    /// Mirrors `test_button_follows_the_press_and_release`.
    #[test]
    fn button_follows_press_and_release() {
        let (mut w, rec) = recorded(&button_profile("5", "False"), register);
        w.process_event(button(1, true));
        w.process_event(button(1, false));
        assert_eq!(
            rec.take(),
            [
                Write::VJoy(1, VJoyWrite::Button(5, true)),
                Write::VJoy(1, VJoyWrite::Button(5, false))
            ]
        );
    }

    /// Mirrors `test_inverted_button_is_on_after_a_release_and_off_on_a_press` (06 S38).
    #[test]
    fn inverted_button_is_on_after_a_release() {
        let (mut w, rec) = recorded(&button_profile("6", "True"), register);
        w.process_event(button(1, true));
        w.process_event(button(1, false));
        w.process_event(button(1, true));
        assert_eq!(
            rec.take(),
            [
                Write::VJoy(1, VJoyWrite::Button(6, false)),
                Write::VJoy(1, VJoyWrite::Button(6, true)),
                Write::VJoy(1, VJoyWrite::Button(6, false))
            ]
        );
    }

    /// 06 S38: a held output keeps the binding pending, so the release in another mode
    /// still lets it go (`waits_for_end`); a released one is not pending.
    #[test]
    fn a_held_button_is_let_go_by_a_release_in_another_mode() {
        let (mut w, rec) = recorded(&button_profile("5", "False"), register);
        w.process_event(button(1, true));
        w.apply(Request::SwitchMode("Other".into()));
        w.process_event(button(1, false));
        assert_eq!(
            rec.take(),
            [
                Write::VJoy(1, VJoyWrite::Button(5, true)),
                Write::VJoy(1, VJoyWrite::Button(5, false))
            ]
        );
        // Released before the change: nothing is pending, so no second release.
        let (mut w, rec) = recorded(&button_profile("5", "False"), register);
        w.process_event(button(1, true));
        w.process_event(button(1, false));
        rec.take();
        w.apply(Request::SwitchMode("Other".into()));
        w.process_event(button(1, false));
        assert!(rec.take().is_empty());
    }

    /// Inverted: the release turns it on and the press in another mode ends it.
    #[test]
    fn an_inverted_button_is_ended_by_a_press_in_another_mode() {
        let (mut w, rec) = recorded(&button_profile("6", "True"), register);
        w.process_event(button(1, false));
        w.apply(Request::SwitchMode("Other".into()));
        w.process_event(button(1, true));
        assert_eq!(
            rec.take(),
            [
                Write::VJoy(1, VJoyWrite::Button(6, true)),
                Write::VJoy(1, VJoyWrite::Button(6, false))
            ]
        );
    }

    /// Mirrors `test_hat_follows_the_direction`.
    #[test]
    fn hat_follows_the_direction() {
        let props = [
            ("vjoy-device-id", "int", "1"),
            ("vjoy-input-id", "int", "1"),
            ("vjoy-input-type", "input_type", "hat"),
        ];
        let (mut w, rec) = recorded(&single("hat", "1", "map-to-vjoy", &props), register);
        for d in [
            HatDirection::North,
            HatDirection::East,
            HatDirection::South,
            HatDirection::West,
            HatDirection::NorthWest,
            HatDirection::SouthEast,
            HatDirection::Center,
        ] {
            w.process_event(hat(1, d));
        }
        let got: Vec<HatDirection> = rec
            .take()
            .into_iter()
            .map(|w| match w {
                Write::VJoy(1, VJoyWrite::Hat(1, d)) => d,
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(got.len(), 7);
        assert_eq!(got[0], HatDirection::North);
        assert_eq!(got[6], HatDirection::Center);
    }

    #[test]
    fn a_hat_off_centre_is_centred_by_the_end_in_another_mode() {
        let props = [
            ("vjoy-device-id", "int", "1"),
            ("vjoy-input-id", "int", "1"),
            ("vjoy-input-type", "input_type", "hat"),
        ];
        let (mut w, rec) = recorded(&single("hat", "1", "map-to-vjoy", &props), register);
        w.process_event(hat(1, HatDirection::East));
        w.apply(Request::SwitchMode("Other".into()));
        w.process_event(hat(1, HatDirection::Center));
        assert_eq!(
            rec.take(),
            [
                Write::VJoy(1, VJoyWrite::Hat(1, HatDirection::East)),
                Write::VJoy(1, VJoyWrite::Hat(1, HatDirection::Center))
            ]
        );
    }

    #[test]
    fn a_missing_property_fails_the_build() {
        let props = [("vjoy-device-id", "int", "1")];
        let p = single("button", "1", "map-to-vjoy", &props);
        assert!(
            gremlin_core::wiring::Wiring::build(&p, &crate::props::testkit::factory(register))
                .is_err()
        );
    }

    fn register_with_holder(factory: &mut gremlin_core::wiring::ActionFactory) {
        register(factory);
        crate::props::testkit::register_holder(factory);
    }

    /// `_release_on_end` is off under a parent that passes DisableAutoRelease (Smart Toggle,
    /// :114-117): the held button does not keep the binding pending, so a release in
    /// another mode does not reach it.
    #[test]
    fn disable_auto_release_from_a_parent_keeps_the_binding_from_waiting() {
        use crate::props::testkit::{action, holder, profile, root};
        let owned = button_props("5", "False");
        let props: Vec<(&str, &str, &str)> =
            owned.iter().map(|(a, b, c)| (*a, *b, c.as_str())).collect();
        let p = profile(
            &[("button", "1", "r")],
            &[
                root("r", "h"),
                holder("h", &["a"]),
                action("a", "map-to-vjoy", &props),
            ],
        );
        let (mut w, rec) = recorded(&p, register_with_holder);
        w.process_event(button(1, true));
        w.apply(Request::SwitchMode("Other".into()));
        w.process_event(button(1, false));
        assert_eq!(rec.take(), [Write::VJoy(1, VJoyWrite::Button(5, true))]);
    }
}
