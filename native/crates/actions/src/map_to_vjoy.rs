// SPDX-License-Identifier: GPL-3.0-only

//! Map to vJoy: feeds a vJoy axis (Absolute, or Relative through a loop on Run timers),
//! button or hat. Python `action_plugins/map_to_vjoy/__init__.py`. From a button it also
//! holds a hat direction (`vjoy-hat-direction`, 05 S185) or an axis end in Absolute mode
//! (`axis-button-end`, 05 S186) through the output module's holds, let go at Stop and
//! after a mode change (06 S195).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use gremlin_core::error::{GremlinError, Result};
use gremlin_core::event::{Event, HatDirection, InputType, InputValue, Value};
use gremlin_core::output::{VJoyHold, VJoyReader, VJoyWrite};
use gremlin_core::profile_xml::Element;
use gremlin_core::run_scope::{ActionTimer, AtStop};
use gremlin_core::sync::lock;
use gremlin_core::wiring::{
    Action, ActionContext, ActionFactory, ActionProperty, Activation, ActivationMode, BuildContext,
};

use crate::math::clamp;
use crate::props::{find, hat_pressed, read_bool, read_float, read_int, read_named, read_string};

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
    /// The last write held a hat direction or an axis end from a button (05 S185, S186),
    /// so the binding waits for the release across a mode change (06 S195).
    value_held: bool,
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
    /// `vjoy-hat-direction`: a hat output set from a button (05 S185); None: from a hat.
    hat_direction: Option<HatDirection>,
    /// `axis-button-end`: +1 or -1, an Absolute axis output held from a button (05 S186).
    axis_end: Option<f64>,
    activation: Activation,
    /// Who holds the button for the output module: this action on this input (each input
    /// that shares a library action builds its own).
    source: u64,
    state: Arc<Mutex<State>>,
}

/// The next [`MapToVjoy::source`].
static SOURCES: AtomicU64 = AtomicU64::new(0);

impl MapToVjoy {
    /// `_is_button`.
    fn is_button(&self) -> bool {
        matches!(self.kind, InputType::JoystickButton | InputType::Keyboard)
    }

    /// Writes the button, counting who holds it: it stays down until the last input that
    /// holds it lets go. An axis, and an action that never sees its release, only set it.
    fn write_button(
        &self,
        current: InputValue,
        pressed: bool,
        ctx: &mut ActionContext<'_>,
    ) -> bool {
        let (vjoy_id, button) = (self.target.vjoy_id, self.target.input_id);
        let only_sets = match current {
            // A hat's value (only from a hand-edited file) is no press that a release ends.
            InputValue::Axis(_) | InputValue::Hat(_) => true,
            _ => {
                pressed
                    && (self.activation.mode != ActivationMode::Both
                        || ctx.has_property(ActionProperty::OneEnd))
            }
        };
        if only_sets {
            ctx.outputs
                .write_vjoy(vjoy_id, VJoyWrite::Button(button, pressed))
        } else {
            ctx.outputs
                .hold_vjoy_button(vjoy_id, button, self.source, pressed)
        }
    }

    /// A hat direction or axis end from a button (05 S185, S186): held through the output
    /// module, so several buttons on one control combine and the last release lets go. As
    /// a button: an action that never sees its release only sets it.
    fn write_value(&self, hold: VJoyHold, pressed: bool, ctx: &mut ActionContext<'_>) {
        let vjoy_id = self.target.vjoy_id;
        let only_sets = pressed
            && (self.activation.mode != ActivationMode::Both
                || ctx.has_property(ActionProperty::OneEnd));
        let written = if only_sets {
            ctx.outputs.write_vjoy(vjoy_id, hold.write())
        } else {
            ctx.outputs
                .hold_vjoy_value(vjoy_id, hold, self.source, pressed)
        };
        if written {
            lock(&self.state).value_held =
                pressed && !ctx.has_property(ActionProperty::DisableAutoRelease);
        }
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
                    match (value.current, self.axis_end) {
                        (InputValue::Axis(v), _) => {
                            ctx.outputs
                                .write_vjoy(vjoy_id, VJoyWrite::Axis(input_id, v));
                        }
                        (InputValue::Button(pressed), Some(end)) => {
                            self.write_value(VJoyHold::Axis(input_id, end), pressed, ctx);
                        }
                        _ => {}
                    }
                } else {
                    self.relative_input(event, value, ctx);
                }
            }
            InputType::JoystickButton | InputType::Keyboard => {
                let mut pressed = hat_pressed(value.current);
                if self.inverted {
                    pressed = !pressed;
                }
                if self.write_button(value.current, pressed, ctx) {
                    // `_release_on_end`: not when a parent holds it (DisableAutoRelease).
                    lock(&self.state).button_held =
                        pressed && !ctx.has_property(ActionProperty::DisableAutoRelease);
                }
            }
            InputType::JoystickHat => match (value.current, self.hat_direction) {
                (InputValue::Hat(direction), _) => {
                    ctx.outputs
                        .write_vjoy(vjoy_id, VJoyWrite::Hat(input_id, direction));
                }
                (InputValue::Button(pressed), Some(direction)) => {
                    self.write_value(VJoyHold::Hat(input_id, direction), pressed, ctx);
                }
                _ => {}
            },
            _ => {}
        }
        true
    }

    /// True while the output is held: a button on (the last write turned it on and the
    /// output module still reads it on) or a hat off centre, read back (:66-79); a hat
    /// direction or axis end held from a button while the control still reads off its
    /// rest (06 S195).
    fn waits_for_end(&self) -> bool {
        if self.is_button() {
            let held = lock(&self.state).button_held;
            return held && self.read_now(InputType::JoystickButton) == InputValue::Button(true);
        }
        if lock(&self.state).value_held {
            return self.read_now(self.kind) != gremlin_core::wiring::neutral(self.kind);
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

/// An optional string property's value; absent or empty is None.
fn optional_string(element: &Element, name: &str) -> Result<Option<String>> {
    if find(element, name).is_none() {
        return Ok(None);
    }
    let text = read_string(element, name)?;
    let text = text.trim();
    Ok((!text.is_empty()).then(|| text.to_lowercase()))
}

/// `vjoy-hat-direction` (05 S185): one of the eight directions; the centre or another
/// name is a profile error.
fn hat_direction(element: &Element) -> Result<Option<HatDirection>> {
    let Some(text) = optional_string(element, "vjoy-hat-direction")? else {
        return Ok(None);
    };
    match HatDirection::from_name(&text) {
        Ok(direction) if direction != HatDirection::Center => Ok(Some(direction)),
        _ => Err(GremlinError::profile(format!(
            "Failed parsing property value '{text}' which should be a hat direction"
        ))),
    }
}

/// `axis-button-end` (05 S186): `upper` is +1, `lower` -1; another name is a profile error.
fn axis_end(element: &Element) -> Result<Option<f64>> {
    match optional_string(element, "axis-button-end")?.as_deref() {
        None => Ok(None),
        Some("upper") => Ok(Some(1.0)),
        Some("lower") => Ok(Some(-1.0)),
        Some(text) => Err(GremlinError::profile(format!(
            "Failed parsing property value '{text}' which should be 'upper' or 'lower'"
        ))),
    }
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
    let (mut direction, mut end) = (None, None);
    if kind == InputType::JoystickAxis {
        axis_mode = AxisMode::lookup(&read_named(element, "axis-mode", "axis_mode")?)?;
        scaling = read_float(element, "axis-scaling")?;
        end = axis_end(element)?;
    }
    if kind == InputType::JoystickButton {
        inverted = read_bool(element, "button-inverted")?;
    }
    if kind == InputType::JoystickHat {
        direction = hat_direction(element)?;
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
        hat_direction: direction,
        axis_end: end,
        activation,
        source: SOURCES.fetch_add(1, Ordering::Relaxed),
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
            hat_direction: None,
            axis_end: None,
            activation: Activation::new(ActivationMode::Both),
            source: 0,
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

    // ---- D1: one vJoy button held from several inputs ------------------------------------

    fn register_containers(f: &mut ActionFactory) {
        register(f);
        crate::smart_toggle::register(f);
        crate::tempo::register(f);
        crate::double_tap::register(f);
        crate::chain::register(f);
        crate::condition::register(f);
    }

    /// Map to vJoy 1 Button 5.
    fn map(id: &str, inverted: &str, activation: &str) -> String {
        use crate::testkit::prop;
        crate::testkit::action(
            id,
            "map-to-vjoy",
            &format!(
                "{}{}{}{}{}",
                prop("int", "vjoy-device-id", "1"),
                prop("int", "vjoy-input-id", "5"),
                prop("input_type", "vjoy-input-type", "button"),
                prop("bool", "button-inverted", inverted),
                prop("activation-mode", "activation-mode", activation),
            ),
        )
    }

    /// Stick button 1 runs `first`, button 2 a plain Map to vJoy, both to vJoy 1 Button 5.
    /// `library` holds `first` and what it needs; "plain" is there.
    fn two_inputs(first: &str, library: &[String]) -> gremlin_core::profile_xml::Profile {
        use crate::props::testkit::{profile, root};
        let mut all = vec![root("r1", first), root("r2", "plain")];
        all.push(map("plain", "False", "both"));
        all.extend_from_slice(library);
        profile(&[("button", "1", "r1"), ("button", "2", "r2")], &all)
    }

    fn on(rec: &gremlin_core::output::Recorder) -> bool {
        rec.vjoy_value(1, InputType::JoystickButton, 5) == InputValue::Button(true)
    }

    /// The button stays pressed until the last input lets go, whichever was first, also when
    /// both inputs share one library action.
    #[test]
    fn a_button_held_by_two_inputs_lets_go_with_the_last() {
        for (first, library) in [
            ("own", vec![map("own", "False", "both")]),
            ("plain", Vec::new()),
        ] {
            let (mut w, rec) = recorded(&two_inputs(first, &library), register);
            for (one, two) in [(1, 2), (2, 1)] {
                w.process_event(button(one, true));
                w.process_event(button(two, true));
                w.process_event(button(one, false));
                assert!(on(&rec), "{first}: {two} still holds it");
                w.process_event(button(two, false));
                assert!(!on(&rec), "{first}: nobody holds it");
            }
        }
    }

    /// A release after a mode change still ends its own hold, and only that (06 S38).
    #[test]
    fn a_hold_ends_with_its_release_after_a_mode_change() {
        let (mut w, rec) = recorded(&two_inputs("plain", &[]), register);
        w.process_event(button(1, true));
        w.process_event(button(2, true));
        w.apply(Request::SwitchMode("Other".to_owned()));
        w.process_event(button(1, false));
        assert!(on(&rec));
        w.process_event(button(2, false));
        assert!(!on(&rec));
    }

    /// A macro step's release lets go at once; the holder's own release then changes nothing.
    #[test]
    fn a_direct_release_lets_go_and_forgets_the_holds() {
        use gremlin_core::output::VJoyWriter;
        let (mut w, rec) = recorded(&two_inputs("plain", &[]), register);
        let mut step = rec.clone();
        w.process_event(button(1, true));
        step.write_vjoy(1, VJoyWrite::Button(5, false));
        assert!(!on(&rec));
        step.write_vjoy(1, VJoyWrite::Button(5, true));
        w.process_event(button(1, false));
        assert!(on(&rec), "the macro's press stays");
        w.process_event(button(1, true));
        w.process_event(button(1, false));
        assert!(!on(&rec));
    }

    /// An inverted Map to vJoy holds while its output is on.
    #[test]
    fn an_inverted_action_holds_while_its_output_is_on() {
        let library = [map("inverted", "True", "both")];
        let (mut w, rec) = recorded(&two_inputs("inverted", &library), register);
        w.process_event(button(1, true));
        w.process_event(button(1, false));
        assert!(on(&rec));
        w.process_event(button(2, true));
        w.process_event(button(2, false));
        assert!(on(&rec), "the inverted input is up: it holds");
        w.process_event(button(2, true));
        w.process_event(button(1, true));
        assert!(on(&rec), "button 2 holds");
        w.process_event(button(2, false));
        assert!(!on(&rec));
    }

    /// A latched Smart Toggle holds the button over another input's press and release.
    #[test]
    fn a_latched_smart_toggle_holds_the_button() {
        use crate::testkit::{action, ids, prop};
        let activation = prop("activation-mode", "activation-mode", "disallowed");
        let toggle = action(
            "t",
            "smart-toggle",
            &format!(
                "{}{}{activation}",
                ids("actions", &["own"]),
                prop("float", "delay", "5.0")
            ),
        );
        let library = [map("own", "False", "both"), toggle];
        let live = Live::new(&two_inputs("t", &library), register_containers);
        let tap = |id: u32| {
            live.send(button(id, true));
            live.send(button(id, false));
        };
        tap(1);
        tap(2);
        assert!(on(&live.rec), "latched");
        tap(1);
        assert!(!on(&live.rec));
    }

    /// Tempo (held past its threshold), Double Tap and Chain let go of every hold they made:
    /// another input's tap afterwards leaves the button up.
    #[test]
    fn the_timed_containers_leave_no_hold_behind() {
        use crate::testkit::{action, ids, prop};
        let activation = prop("activation-mode", "activation-mode", "disallowed");
        let tempo = format!(
            "{}{}{}{}",
            ids("short-actions", &["own"]),
            ids("long-actions", &["own2"]),
            prop("float", "threshold", "0.1"),
            prop("string", "activate-on", "press"),
        );
        let double = format!(
            "{}{}{}{}",
            ids("single-actions", &["own"]),
            ids("double-actions", &["own2"]),
            prop("float", "threshold", "0.1"),
            prop("string", "activate-on", "combined"),
        );
        let chain = format!(
            "{}{}{}",
            ids("chain-1", &["own"]),
            ids("chain-2", &["own2"]),
            prop("float", "timeout", "0.0"),
        );
        for (tag, body) in [("tempo", tempo), ("double-tap", double), ("chain", chain)] {
            let library = [
                map("own", "False", "both"),
                map("own2", "False", "both"),
                action("c", tag, &format!("{body}{activation}")),
            ];
            let live = Live::new(&two_inputs("c", &library), register_containers);
            for hold_ms in [0, 200] {
                for _ in 0..2 {
                    live.send(button(1, true));
                    live.advance(hold_ms);
                    live.send(button(2, true));
                    live.send(button(2, false));
                    assert!(on(&live.rec), "{tag}: button 1 holds it");
                    live.send(button(1, false));
                    assert!(!on(&live.rec), "{tag}: nobody holds it");
                }
                live.advance(300);
            }
            live.send(button(2, true));
            live.send(button(2, false));
            assert!(!on(&live.rec), "{tag}: no hold was left behind");
        }
    }

    /// What never sees its release (an action, or the Condition around it, that acts on the
    /// press only) sets the button and holds nothing: another input's release lets go.
    #[test]
    fn a_press_only_action_sets_the_button_without_a_hold() {
        use crate::testkit::{action, ids, prop};
        let condition = action(
            "c",
            "condition",
            &format!(
                "{}{}{}{}",
                prop("string", "logical-operator", "all"),
                ids("true-actions", &["own"]),
                ids("false-actions", &[]),
                prop("activation-mode", "activation-mode", "press"),
            ),
        );
        for (first, library) in [
            ("own", vec![map("own", "False", "press")]),
            ("c", vec![map("own", "False", "both"), condition]),
        ] {
            let (mut w, rec) = recorded(&two_inputs(first, &library), register_containers);
            w.process_event(button(1, true));
            w.process_event(button(1, false));
            assert!(on(&rec), "{first}: set");
            w.process_event(button(2, true));
            w.process_event(button(2, false));
            assert!(!on(&rec), "{first}: no hold left behind");
        }
    }

    /// A release while paused reaches no binding, and Stop gives none: neither leaves a hold
    /// that would keep the button down for the next input.
    #[test]
    fn no_hold_outlives_a_pause_or_the_run() {
        let (mut w, rec) = recorded(&two_inputs("plain", &[]), register);
        w.process_event(button(1, true));
        w.apply(Request::Pause);
        w.process_event(button(1, false));
        w.apply(Request::Resume);
        w.process_event(button(2, true));
        w.process_event(button(2, false));
        assert!(!on(&rec), "after a pause");
        w.process_event(button(1, true));
        w.stop();
        w.start("Default");
        w.process_event(button(2, true));
        w.process_event(button(2, false));
        assert!(!on(&rec), "in the next Run");
    }

    /// The tempo and double tap bodies of the tests below, each with its own slots.
    fn with_timers(tag: &str) -> Vec<String> {
        use crate::testkit::{action, ids, prop};
        let body = if tag == "tempo" {
            format!(
                "{}{}{}{}",
                ids("short-actions", &["own"]),
                ids("long-actions", &["own2"]),
                prop("float", "threshold", "0.1"),
                prop("string", "activate-on", "press"),
            )
        } else {
            format!(
                "{}{}{}{}",
                ids("single-actions", &["own"]),
                ids("double-actions", &["own2"]),
                prop("float", "threshold", "0.1"),
                prop("string", "activate-on", "combined"),
            )
        };
        let activation = prop("activation-mode", "activation-mode", "disallowed");
        vec![
            map("own", "False", "both"),
            map("own2", "False", "both"),
            action("c", tag, &format!("{body}{activation}")),
        ]
    }

    /// A timer that presses during a Pause (Tempo's long action) leaves no hold after the
    /// Resume: a pause forgets who holds a button, on the way in and on the way out.
    #[test]
    fn a_press_by_a_timer_during_a_pause_leaves_no_hold() {
        let live = Live::new(&two_inputs("c", &with_timers("tempo")), register_containers);
        live.send(button(1, true));
        lock(&live.wiring).apply(Request::Pause);
        live.advance(200);
        live.send(button(1, false));
        lock(&live.wiring).apply(Request::Resume);
        live.send(button(2, true));
        live.send(button(2, false));
        assert!(!on(&live.rec));
    }

    /// A press that finds the sequence still under way (its release was dropped in a Pause)
    /// resets it and only sets the buttons: nothing is left that no release would end.
    #[test]
    fn a_reset_after_a_dropped_release_holds_nothing() {
        for tag in ["tempo", "double-tap"] {
            let live = Live::new(&two_inputs("c", &with_timers(tag)), register_containers);
            live.send(button(1, true));
            lock(&live.wiring).apply(Request::Pause);
            live.send(button(1, false));
            lock(&live.wiring).apply(Request::Resume);
            live.send(button(1, true));
            live.advance(300);
            live.send(button(2, true));
            live.send(button(2, false));
            assert!(!on(&live.rec), "{tag}");
        }
    }

    /// A Tempo inside a press-only Condition: its timer's press is one-end too.
    #[test]
    fn a_timer_under_a_press_only_condition_holds_nothing() {
        use crate::testkit::{action, ids, prop};
        let mut library = with_timers("tempo");
        library.push(action(
            "k",
            "condition",
            &format!(
                "{}{}{}{}",
                prop("string", "logical-operator", "all"),
                ids("true-actions", &["c"]),
                ids("false-actions", &[]),
                prop("activation-mode", "activation-mode", "press"),
            ),
        ));
        let live = Live::new(&two_inputs("k", &library), register_containers);
        live.send(button(1, true));
        live.advance(300);
        assert!(on(&live.rec), "the long press set it");
        live.send(button(1, false));
        live.send(button(2, true));
        live.send(button(2, false));
        assert!(!on(&live.rec));
    }

    /// A hat's value reaching a button map writes the button directly: a centred hat is no
    /// press, and nothing is held.
    #[test]
    fn a_hat_value_in_a_button_map_holds_nothing() {
        use crate::props::testkit::{profile, root};
        let all = [
            root("r1", "plain"),
            root("r2", "plain"),
            map("plain", "False", "both"),
        ];
        let p = profile(&[("hat", "1", "r1"), ("button", "2", "r2")], &all);
        let (mut w, rec) = recorded(&p, register);
        w.process_event(hat(1, HatDirection::North));
        assert!(on(&rec));
        w.process_event(hat(1, HatDirection::Center));
        assert!(!on(&rec), "centred");
        w.process_event(hat(1, HatDirection::North));
        w.process_event(button(2, true));
        w.process_event(button(2, false));
        assert!(!on(&rec), "no hold left");
    }

    // ---- Unplug of a stick whose axis works as a button ----------------------------------

    /// Axis 1 as a button (0.5 to 1.0) and buttons 2 and 3 all Map to vJoy 1 Button 5.
    fn axis_button_inputs() -> gremlin_core::profile_xml::Profile {
        use crate::props::testkit::{root, STICK};
        let vb = "<virtual-button><lower-limit>0.5</lower-limit><upper-limit>1.0</upper-limit>\
                  <axis-button-direction>anywhere</axis-button-direction></virtual-button>";
        let mut xml = String::from("<profile version=\"16\"><inputs>");
        for (kind, id, rt, vb, behavior) in [
            ("axis", "1", "r1", vb, "button"),
            ("button", "2", "r2", "", "button"),
            ("button", "3", "r3", "", "button"),
        ] {
            xml.push_str(&format!(
                "<input><device-id>{STICK}</device-id><input-type>{kind}</input-type>\
                 <mode>Default</mode><input-id>{id}</input-id><action-configuration>\
                 <root-action>{rt}</root-action><behavior>{behavior}</behavior>{vb}\
                 </action-configuration></input>"
            ));
        }
        xml.push_str("</inputs><library>");
        for a in [
            root("r1", "plain"),
            root("r2", "plain"),
            root("r3", "plain"),
            map("plain", "False", "both"),
        ] {
            xml.push_str(&a);
        }
        xml.push_str("</library><modes><mode>Default</mode></modes></profile>");
        gremlin_core::profile_xml::read(&xml).unwrap()
    }

    /// An axis used as a button is inside its range when its stick is unplugged: it sends no
    /// release (02 S28), so its hold would keep the vJoy button down for good. The unplug
    /// forgets the holds; the button stays down, and another input's release lets it go.
    #[test]
    fn an_unplug_inside_an_axis_button_range_forgets_the_holds() {
        use crate::props::testkit::STICK;
        let (mut w, rec) = recorded(&axis_button_inputs(), register);
        w.process_event(axis(1, 0.0));
        w.process_event(axis(1, 0.8));
        w.process_event(button(2, true));
        assert!(on(&rec));
        w.centre_readers(STICK);
        assert!(on(&rec), "the button stays as it is");
        w.process_event(button(2, false));
        assert!(
            !on(&rec),
            "the axis button's hold is gone: the release lets go"
        );
    }

    /// No such button is pressed: no hold is touched.
    #[test]
    fn an_unplug_with_no_axis_button_pressed_touches_no_hold() {
        use crate::props::testkit::STICK;
        let (mut w, rec) = recorded(&axis_button_inputs(), register);
        w.process_event(axis(1, 0.0));
        w.process_event(axis(1, 0.1));
        w.process_event(button(3, true));
        w.process_event(button(2, true));
        w.centre_readers(STICK);
        w.process_event(button(2, false));
        assert!(on(&rec), "button 3 still holds it");
        w.process_event(button(3, false));
        assert!(!on(&rec));
    }

    /// Another stick's unplug leaves the holds alone.
    #[test]
    fn another_sticks_unplug_touches_no_hold() {
        let (mut w, rec) = recorded(&axis_button_inputs(), register);
        w.process_event(axis(1, 0.0));
        w.process_event(axis(1, 0.8));
        w.process_event(button(2, true));
        w.centre_readers("7e570001-0001-7e57-7e57-0000000000ff");
        w.process_event(button(2, false));
        assert!(on(&rec), "the axis button still holds it");
    }

    // ---- 05 S185, S186, 06 S195: a hat direction or half an axis from a button ----------

    /// Map to vJoy 1 Hat 1, pointing `direction` from a button.
    fn hat_from_button(id: &str, direction: &str) -> String {
        use crate::testkit::prop;
        crate::testkit::action(
            id,
            "map-to-vjoy",
            &format!(
                "{}{}{}{}{}",
                prop("int", "vjoy-device-id", "1"),
                prop("int", "vjoy-input-id", "1"),
                prop("input_type", "vjoy-input-type", "hat"),
                prop("string", "vjoy-hat-direction", direction),
                prop("activation-mode", "activation-mode", "both"),
            ),
        )
    }

    /// Map to vJoy 1 Axis 3 in `mode`, moved to `end` by a button ("" = no end).
    fn axis_from_button(id: &str, mode: &str, end: &str) -> String {
        use crate::testkit::prop;
        let end = if end.is_empty() {
            String::new()
        } else {
            prop("string", "axis-button-end", end)
        };
        crate::testkit::action(
            id,
            "map-to-vjoy",
            &format!(
                "{}{}{}{}{}{end}{}",
                prop("int", "vjoy-device-id", "1"),
                prop("int", "vjoy-input-id", "3"),
                prop("input_type", "vjoy-input-type", "axis"),
                prop("axis_mode", "axis-mode", mode),
                prop("float", "axis-scaling", "1.0"),
                prop("activation-mode", "activation-mode", "both"),
            ),
        )
    }

    /// Stick button N runs the N-th action of `actions` (each under its own root).
    fn buttons_on(actions: &[String]) -> gremlin_core::profile_xml::Profile {
        use crate::props::testkit::{profile, root};
        let mut library = Vec::new();
        let mut roots = Vec::new();
        for (n, action) in actions.iter().enumerate() {
            // `<action id="ID" ...`: the id is the first quoted text.
            let child = action.split('"').nth(1).unwrap_or_default();
            let rt = format!("r{}", n + 1);
            library.push(root(&rt, child));
            library.push(action.clone());
            roots.push(((n + 1).to_string(), rt));
        }
        let inputs: Vec<(&str, &str, &str)> = roots
            .iter()
            .map(|(input, rt)| ("button", input.as_str(), rt.as_str()))
            .collect();
        profile(&inputs, &library)
    }

    fn hat_now(rec: &gremlin_core::output::Recorder) -> HatDirection {
        match rec.vjoy_value(1, InputType::JoystickHat, 1) {
            InputValue::Hat(d) => d,
            other => panic!("{other:?}"),
        }
    }

    fn axis_now(rec: &gremlin_core::output::Recorder) -> f64 {
        match rec.vjoy_value(1, InputType::JoystickAxis, 3) {
            InputValue::Axis(v) => v,
            other => panic!("{other:?}"),
        }
    }

    /// S185: a button points the hat while held and centres it on release.
    #[test]
    fn a_button_points_the_hat_while_held() {
        let p = buttons_on(&[hat_from_button("n", "north-west")]);
        let (mut w, rec) = recorded(&p, register);
        w.process_event(button(1, true));
        assert_eq!(hat_now(&rec), HatDirection::NorthWest);
        w.process_event(button(1, false));
        assert_eq!(hat_now(&rec), HatDirection::Center);
        assert_eq!(
            rec.take(),
            [
                Write::VJoy(1, VJoyWrite::Hat(1, HatDirection::NorthWest)),
                Write::VJoy(1, VJoyWrite::Hat(1, HatDirection::Center))
            ]
        );
    }

    /// S185: two buttons on neighbouring directions held together give the diagonal;
    /// releasing one returns to the other, in either order.
    #[test]
    fn two_neighbouring_directions_give_the_diagonal() {
        let p = buttons_on(&[
            hat_from_button("n", "north"),
            hat_from_button("e", "east"),
            hat_from_button("s", "south"),
            hat_from_button("w", "west"),
        ]);
        let (mut w, rec) = recorded(&p, register);
        for (a, b, both, left) in [
            (1, 2, HatDirection::NorthEast, HatDirection::East),
            (2, 3, HatDirection::SouthEast, HatDirection::South),
            (4, 3, HatDirection::SouthWest, HatDirection::South),
            (1, 4, HatDirection::NorthWest, HatDirection::West),
        ] {
            w.process_event(button(a, true));
            w.process_event(button(b, true));
            assert_eq!(hat_now(&rec), both, "{a}+{b}");
            w.process_event(button(a, false));
            assert_eq!(hat_now(&rec), left, "{a} let go");
            w.process_event(button(b, false));
            assert_eq!(hat_now(&rec), HatDirection::Center);
        }
    }

    /// S185: other directions together: the last pressed wins, and releasing it returns
    /// to the one still held.
    #[test]
    fn otherwise_the_last_pressed_wins() {
        let p = buttons_on(&[
            hat_from_button("n", "north"),
            hat_from_button("s", "south"),
            hat_from_button("ne", "north-east"),
        ]);
        let (mut w, rec) = recorded(&p, register);
        w.process_event(button(1, true));
        w.process_event(button(2, true));
        assert_eq!(hat_now(&rec), HatDirection::South, "opposites: the last");
        w.process_event(button(3, true));
        assert_eq!(
            hat_now(&rec),
            HatDirection::NorthEast,
            "a diagonal: the last"
        );
        w.process_event(button(3, false));
        assert_eq!(
            hat_now(&rec),
            HatDirection::South,
            "back to the newest held"
        );
        w.process_event(button(2, false));
        assert_eq!(hat_now(&rec), HatDirection::North);
        w.process_event(button(1, false));
        assert_eq!(hat_now(&rec), HatDirection::Center);
    }

    /// Without a direction a button on a hat output does nothing (as before S185), and a
    /// hat input on a hat output with a direction still follows the hat.
    #[test]
    fn a_hat_input_still_follows_the_hat() {
        let props = [
            ("vjoy-device-id", "int", "1"),
            ("vjoy-input-id", "int", "1"),
            ("vjoy-input-type", "input_type", "hat"),
        ];
        let (mut w, rec) = recorded(&single("button", "1", "map-to-vjoy", &props), register);
        w.process_event(button(1, true));
        w.process_event(button(1, false));
        assert!(rec.take().is_empty());
        let with = [
            ("vjoy-device-id", "int", "1"),
            ("vjoy-input-id", "int", "1"),
            ("vjoy-input-type", "input_type", "hat"),
            ("vjoy-hat-direction", "string", "north"),
        ];
        let (mut w, rec) = recorded(&single("hat", "1", "map-to-vjoy", &with), register);
        w.process_event(hat(1, HatDirection::South));
        assert_eq!(hat_now(&rec), HatDirection::South);
        w.process_event(hat(1, HatDirection::Center));
        assert_eq!(hat_now(&rec), HatDirection::Center);
    }

    /// The centre or an unknown name is not a direction: the profile does not load.
    #[test]
    fn a_wrong_direction_fails_the_build() {
        for bad in ["center", "up"] {
            let p = buttons_on(&[hat_from_button("n", bad)]);
            let f = crate::props::testkit::factory(register);
            assert!(
                gremlin_core::wiring::Wiring::build(&p, &f).is_err(),
                "{bad}"
            );
        }
        let p = buttons_on(&[axis_from_button("a", "absolute", "middle")]);
        let f = crate::props::testkit::factory(register);
        assert!(gremlin_core::wiring::Wiring::build(&p, &f).is_err());
    }

    /// S186: a button holds the axis at its end while held, back in the middle on release.
    #[test]
    fn a_button_holds_half_an_axis() {
        for (end, value) in [("upper", 1.0), ("lower", -1.0)] {
            let p = buttons_on(&[axis_from_button("a", "absolute", end)]);
            let (mut w, rec) = recorded(&p, register);
            w.process_event(button(1, true));
            assert_eq!(axis_now(&rec), value, "{end}");
            w.process_event(button(1, false));
            assert_eq!(axis_now(&rec), 0.0, "{end}");
            assert_eq!(axes(&rec), [value, 0.0]);
        }
    }

    /// S186: the two ends on two buttons: the last pressed wins, its release returns to
    /// the other one still held.
    #[test]
    fn two_ends_of_an_axis_the_last_pressed_wins() {
        let p = buttons_on(&[
            axis_from_button("u", "absolute", "upper"),
            axis_from_button("l", "absolute", "lower"),
        ]);
        let (mut w, rec) = recorded(&p, register);
        w.process_event(button(1, true));
        w.process_event(button(2, true));
        assert_eq!(axis_now(&rec), -1.0);
        w.process_event(button(2, false));
        assert_eq!(axis_now(&rec), 1.0);
        w.process_event(button(1, false));
        assert_eq!(axis_now(&rec), 0.0);
    }

    /// S186: a real axis and a button on the same vJoy axis: the last change wins; the
    /// button's release after the stick moved leaves the stick's value.
    #[test]
    fn a_real_axis_and_a_button_the_last_change_wins() {
        use crate::props::testkit::{profile, root};
        let library = [
            root("r1", "b"),
            root("r2", "s"),
            axis_from_button("b", "absolute", "upper"),
            axis_from_button("s", "absolute", ""),
        ];
        let p = profile(&[("button", "1", "r1"), ("axis", "2", "r2")], &library);
        let (mut w, rec) = recorded(&p, register);
        w.process_event(button(1, true));
        assert_eq!(axis_now(&rec), 1.0);
        w.process_event(axis(2, 0.3));
        assert_eq!(axis_now(&rec), 0.3, "the stick moved last");
        w.process_event(button(1, false));
        assert_eq!(axis_now(&rec), 0.3, "the release changes nothing");
        w.process_event(button(1, true));
        assert_eq!(axis_now(&rec), 1.0, "the button pressed last");
        w.process_event(button(1, false));
        assert_eq!(axis_now(&rec), 0.0);
    }

    /// S186: Relative mode is unchanged: a button still moves the axis step by step.
    #[test]
    fn relative_mode_still_ramps_from_a_button() {
        let p = buttons_on(&[axis_from_button("a", "relative", "upper")]);
        let live = Live::new(&p, register);
        live.send(button(1, true));
        let first = axes(&live.rec);
        assert!(
            !first.is_empty() && first.iter().all(|v| *v < 0.5),
            "{first:?}"
        );
    }

    /// 06 S195: a direction or half axis held by a button is let go by the release after
    /// a mode change.
    #[test]
    fn a_held_direction_or_half_axis_is_let_go_after_a_mode_change() {
        let p = buttons_on(&[
            hat_from_button("n", "north"),
            axis_from_button("a", "absolute", "lower"),
        ]);
        let (mut w, rec) = recorded(&p, register);
        w.process_event(button(1, true));
        w.process_event(button(2, true));
        assert_eq!(hat_now(&rec), HatDirection::North);
        assert_eq!(axis_now(&rec), -1.0);
        w.apply(Request::SwitchMode("Other".into()));
        w.process_event(button(1, false));
        w.process_event(button(2, false));
        assert_eq!(hat_now(&rec), HatDirection::Center);
        assert_eq!(axis_now(&rec), 0.0);
    }

    /// 06 S195: Stop lets go of the holds (the device is released at rest): a hold from
    /// the last Run never comes back, nor makes a diagonal, in the next one.
    #[test]
    fn stop_lets_go_of_a_held_direction() {
        let p = buttons_on(&[hat_from_button("n", "north"), hat_from_button("e", "east")]);
        let (mut w, rec) = recorded(&p, register);
        w.process_event(button(1, true));
        w.stop();
        w.start("Default");
        w.process_event(button(2, true));
        assert_eq!(
            hat_now(&rec),
            HatDirection::East,
            "no diagonal with a held-over north"
        );
        w.process_event(button(2, false));
        assert_eq!(hat_now(&rec), HatDirection::Center, "nothing to return to");
    }
}
