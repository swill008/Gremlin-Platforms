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
mod tests;
