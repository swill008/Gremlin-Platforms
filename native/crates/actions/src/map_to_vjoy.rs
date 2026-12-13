// SPDX-License-Identifier: GPL-3.0-only

//! Map to vJoy: feeds a vJoy axis (Absolute, or Relative through a loop on Run timers),
//! button or hat. Python `action_plugins/map_to_vjoy/__init__.py`.

use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use gremlin_core::error::{GremlinError, Result};
use gremlin_core::event::{Event, HatDirection, InputType, InputValue, Value};
use gremlin_core::output::{VJoyReader, VJoyWrite};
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
            _ => {
                // Python's `AxisMode.to_enum` raises (and logs) a GremlinError inside
                // `read_property`, which then raises the ProfileError (util.py:585).
                drop(GremlinError::gremlin("Invalid AxisMode in lookup"));
                Err(GremlinError::profile(format!(
                    "Failed parsing property value '{text}' which should be of type 'PropertyType.AxisMode"
                )))
            }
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

/// What the action keeps of its own; the output's values are read back from the output
/// module (`output.vjoy_value`), as Python does, never remembered.
#[derive(Default)]
struct State {
    /// `_release_on_end`: the last button write turned the output on (`waits_for_end`,
    /// :66-79). Python leaves it alone at Stop.
    button_held: bool,
    relative: Loop,
}

/// Where the loop writes, and where it reads the output back from.
#[derive(Clone)]
struct Target {
    vjoy_id: u32,
    input_id: u32,
    /// The output module's read-back; none (a bare factory) reads the context's input
    /// state, which is the same module in the app.
    reader: Option<Arc<dyn VJoyReader>>,
}

impl Target {
    /// `output.vjoy_value(vjoy_id, kind, input_id)`.
    fn read(&self, kind: InputType, ctx: &ActionContext<'_>) -> InputValue {
        match &self.reader {
            Some(reader) => reader.vjoy_value(self.vjoy_id, kind, self.input_id),
            None => ctx.inputs().vjoy_value(self.vjoy_id, kind, self.input_id),
        }
    }

    /// `_relative_ok` is false: `output.vjoy_lost` (Gremlin held the device and lost it).
    fn lost(&self) -> bool {
        self.reader
            .as_ref()
            .is_some_and(|reader| reader.vjoy_lost(self.vjoy_id))
    }

    /// `_relative_read`.
    fn read_axis(&self, ctx: &ActionContext<'_>) -> f64 {
        match self.read(InputType::JoystickAxis, ctx) {
            InputValue::Axis(v) => v,
            _ => 0.0,
        }
    }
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
                Some(rel.generation)
            }
        };
        if let Some(generation) = start {
            // The loop starts from the output's value now (`relative_axis_thread`, :119).
            let axis = self.target.read_axis(ctx);
            step(&self.state, &self.target, generation, axis, ctx);
        }
    }
}

/// One step of `relative_axis_thread` (common.py:124-160), then the next one in 10 ms.
fn step(
    state: &Arc<Mutex<State>>,
    target: &Target,
    generation: u64,
    value: f64,
    ctx: &mut ActionContext<'_>,
) {
    // `_relative_ok`: a device Gremlin held and lost ends the loop (common.py:131-133).
    if target.lost() {
        let mut st = lock(state);
        if st.relative.running && st.relative.generation == generation {
            st.relative.running = false;
        }
        return;
    }
    // The axis was changed by something else since the last step (:140-142): the loop ends.
    let now = target.read_axis(ctx);
    let value = {
        let mut st = lock(state);
        if !(st.relative.running && st.relative.generation == generation) {
            return;
        }
        if (now - value).abs() > 0.0001 {
            st.relative.running = false;
            st.relative.should_stop = true;
            return;
        }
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
    let target = target.clone();
    let timer = ctx.timer("vJoy relative axis", STEP, AtStop::Cancel, move |ctx| {
        step(&next, &target, generation, value, ctx);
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
        let (vjoy_id, input_id) = (self.target.vjoy_id, self.target.input_id);
        match self.kind {
            InputType::JoystickAxis => {
                if self.axis_mode == AxisMode::Absolute {
                    if let InputValue::Axis(v) = value.current {
                        ctx.outputs
                            .write_vjoy(vjoy_id, VJoyWrite::Axis(input_id, v));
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
                    ctx.outputs
                        .write_vjoy(vjoy_id, VJoyWrite::Hat(input_id, direction));
                }
            }
            _ => {}
        }
        true
    }

    /// True while the output is held: a button on (the last write turned it on and the
    /// output module still reads it on) or a hat off centre, read back (:66-79).
    fn waits_for_end(&self) -> bool {
        if self.is_button() {
            let held = lock(&self.state).button_held;
            return held && self.read_now(InputType::JoystickButton) == InputValue::Button(true);
        }
        self.kind == InputType::JoystickHat
            && self.read_now(InputType::JoystickHat) != InputValue::Hat(HatDirection::Center)
    }

    /// `RelativeAxisLoop.reset`: the loop stops (`_ask_to_stop`, common.py:88). Nothing
    /// else is cleared: Python remembers no output, it reads the module, and Stop lets
    /// the vJoy device go there.
    fn reset(&mut self) {
        let mut st = lock(&self.state);
        st.relative.running = false;
        if let Some(timer) = st.relative.timer.take() {
            timer.cancel();
        }
    }
}

impl MapToVjoy {
    /// A read with no context: only through the output module's reader (`waits_for_end`
    /// has none). Neutral without one.
    fn read_now(&self, kind: InputType) -> InputValue {
        match &self.target.reader {
            Some(reader) => reader.vjoy_value(self.target.vjoy_id, kind, self.target.input_id),
            None => gremlin_core::wiring::neutral(kind),
        }
    }
}

fn to_id(value: i64) -> u32 {
    u32::try_from(value).unwrap_or(0)
}

/// `MapToVjoyData._from_xml` (:246-265).
fn build(element: &Element, ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    let activation = Activation::from_element(element)?;
    let vjoy_id = read_int(element, "vjoy-device-id")?;
    let input_id = read_int(element, "vjoy-input-id")?;
    let type_text = read_named(element, "vjoy-input-type", "input_type")?;
    let kind = InputType::from_name(&type_text).map_err(|_| {
        GremlinError::profile(format!(
            "Failed parsing property value '{type_text}' which should be of type 'PropertyType.InputType"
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
            reader: ctx.vjoy_reader(),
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

    /// `_relative_ok` (`output.vjoy_lost`): a device the program lost ends the loop, with
    /// no more writes.
    #[test]
    fn a_relative_loop_ends_when_the_vjoy_device_is_lost() {
        let live = Live::new(&single("axis", "2", "map-to-vjoy", AXIS_REL), register);
        live.send(axis(2, 1.0));
        live.advance(100);
        live.rec.take();
        live.rec.set_vjoy_lost(1, true);
        live.advance(200);
        assert!(live.rec.take().is_empty());
        assert_eq!(live.wiring.lock().unwrap().run_scope().pending(), 0);
    }

    /// RUST-VJOY-READBACK, `relative_axis_thread` (common.py:140-142): the axis was changed
    /// by something else since the last step, so the loop ends.
    #[test]
    fn a_relative_loop_ends_when_the_axis_was_changed_by_something_else() {
        let live = Live::new(&single("axis", "2", "map-to-vjoy", AXIS_REL), register);
        live.send(axis(2, 1.0));
        live.advance(100);
        live.rec.take();
        live.rec
            .set_vjoy_value(1, InputType::JoystickAxis, 2, InputValue::Axis(-0.9));
        live.advance(200);
        assert!(live.rec.take().is_empty());
        assert_eq!(live.wiring.lock().unwrap().run_scope().pending(), 0);
    }

    /// The loop starts from the output's value now (`_relative_read`), not from what this
    /// action wrote before: another writer's value is the start.
    #[test]
    fn a_relative_loop_starts_from_the_value_the_output_has() {
        let live = Live::new(&single("axis", "2", "map-to-vjoy", AXIS_REL), register);
        live.rec
            .set_vjoy_value(1, InputType::JoystickAxis, 2, InputValue::Axis(0.5));
        live.send(axis(2, 1.0));
        let first = axes(&live.rec)[0];
        assert!((first - 0.51).abs() < 1e-9, "{first}");
    }

    fn action_on(kind: InputType, held: bool, rec: &gremlin_core::output::Recorder) -> MapToVjoy {
        MapToVjoy {
            target: Target {
                vjoy_id: 1,
                input_id: 5,
                reader: Some(std::sync::Arc::new(rec.clone())),
            },
            kind,
            axis_mode: AxisMode::Absolute,
            scaling: 1.0,
            inverted: false,
            activation: Activation::new(gremlin_core::wiring::ActivationMode::Both),
            state: Arc::new(Mutex::new(State {
                button_held: held,
                ..State::default()
            })),
        }
    }

    /// RUST-VJOY-READBACK, `waits_for_end` (:66-79): a button is held while the last
    /// write turned it on AND the output module still reads it on; one the driver took
    /// back is not held, and a button never turned on by this action is not either.
    #[test]
    fn a_button_waits_while_the_output_reads_it_on() {
        let rec = gremlin_core::output::Recorder::new();
        let action = action_on(InputType::JoystickButton, true, &rec);
        assert!(!action.waits_for_end());
        rec.set_vjoy_value(1, InputType::JoystickButton, 5, InputValue::Button(true));
        assert!(action.waits_for_end());
        rec.set_vjoy_value(1, InputType::JoystickButton, 5, InputValue::Button(false));
        assert!(!action.waits_for_end());
        rec.set_vjoy_value(1, InputType::JoystickButton, 5, InputValue::Button(true));
        let not_ours = action_on(InputType::JoystickButton, false, &rec);
        assert!(!not_ours.waits_for_end());
    }

    /// The same for a hat: held while it reads off centre.
    #[test]
    fn a_hat_waits_while_the_output_reads_off_centre() {
        let rec = gremlin_core::output::Recorder::new();
        let action = action_on(InputType::JoystickHat, false, &rec);
        assert!(!action.waits_for_end());
        rec.set_vjoy_value(
            1,
            InputType::JoystickHat,
            5,
            InputValue::Hat(HatDirection::East),
        );
        assert!(action.waits_for_end());
        rec.set_vjoy_value(
            1,
            InputType::JoystickHat,
            5,
            InputValue::Hat(HatDirection::Center),
        );
        assert!(!action.waits_for_end());
    }

    /// RUST-VJOY-STOP-MEMORY: Python keeps no copy of the output and `reset` only stops the
    /// loop, so a Condition branch change (`reset`) leaves `_release_on_end` alone: the
    /// held button still keeps the binding waiting.
    #[test]
    fn reset_leaves_a_held_button_waiting() {
        let rec = gremlin_core::output::Recorder::new();
        let mut action = action_on(InputType::JoystickButton, true, &rec);
        rec.set_vjoy_value(1, InputType::JoystickButton, 5, InputValue::Button(true));
        action.reset();
        assert!(action.waits_for_end());
    }
    /// A vJoy writer that refuses every write and counts the tries (`output.write_vjoy`
    /// answering False).
    struct Refusing(Arc<Mutex<u32>>);

    impl gremlin_core::output::VJoyWriter for Refusing {
        fn write_vjoy(&mut self, _: u32, _: VJoyWrite) -> bool {
            *lock(&self.0) += 1;
            false
        }
    }

    /// RUST-LOG-ONCE-VJOY. Python's `except VJoyError` + `log_once("event", ("map-to-vjoy",
    /// id, error))` (map_to_vjoy:121-131) never fires from `output.write_vjoy`, which catches
    /// every driver error itself and answers False. The once-per-Run lines ("vJoy write
    /// failed", "vJoy N has no axis M", "not claimed", "unavailable") belong to the output
    /// module (modules.rs `log_once`, cleared at Run start, keys as Python's). So the action
    /// logs nothing itself: a refused write is tried again on every input, and a button
    /// that was never sent is not held.
    #[test]
    fn a_refused_write_is_the_output_modules_to_log_not_the_actions() {
        let tries = Arc::new(Mutex::new(0));
        let rec = gremlin_core::output::Recorder::new();
        let outputs = gremlin_core::output::Outputs::new(
            Box::new(Refusing(Arc::clone(&tries))),
            Box::new(rec.clone()),
            Box::new(rec.clone()),
            Box::new(rec.clone()),
        );
        let mut f = crate::props::testkit::factory(register);
        f.set_vjoy_reader(Arc::new(rec.clone()));
        let mut w = gremlin_core::wiring::Wiring::build(&button_profile("5", "false"), &f).unwrap();
        w.set_outputs(outputs);
        w.start("Default");
        for _ in 0..20 {
            w.process_event(button(1, true));
            w.process_event(button(1, false));
        }
        assert_eq!(*lock(&tries), 40);
        assert!(rec.take().is_empty());
        let action = action_on(InputType::JoystickButton, false, &rec);
        assert!(!action.waits_for_end());
    }
}
