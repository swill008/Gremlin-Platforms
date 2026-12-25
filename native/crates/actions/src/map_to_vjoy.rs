// SPDX-License-Identifier: GPL-3.0-only

//! Map to vJoy: feeds a vJoy axis (Absolute, or Relative through a loop on Run timers),
//! button or hat. From a button it also
//! holds a hat direction (`vjoy-hat-direction`, 05 S185) or an axis end in Absolute mode
//! (`axis-button-end`, 05 S186) through the output module's holds, let go at Stop and
//! after a mode change (06 S195).

use std::sync::atomic::{AtomicU32, Ordering};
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
use crate::props::{
    bad_value, find, hat_pressed, read_bool, read_float, read_int, read_named, read_string,
};

/// `RelativeAxisLoop.SCALING_MULTIPLIER`.
const SCALING_MULTIPLIER: f64 = 1.0 / 1000.0;
/// `THREAD_SLEEP_DURATION_S`: one loop step.
const STEP: Duration = Duration::from_millis(10);
/// The stick rests for over 1.0 s on the Run's clock.
const REST: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AxisMode {
    Absolute,
    Relative,
}

impl AxisMode {
    /// Case-insensitive, unknown is an error.
    fn lookup(text: &str) -> Result<Self> {
        match text.to_lowercase().as_str() {
            "absolute" => Ok(Self::Absolute),
            "relative" => Ok(Self::Relative),
            _ => {
                // An unknown axis mode is a GremlinError, logged when it is made, and the
                // property read then fails with the ProfileError.
                drop(GremlinError::gremlin("Invalid AxisMode in lookup"));
                Err(bad_value("axis-mode", Some(text), "axis_mode"))
            }
        }
    }
}

/// The relative axis loop's flags.
#[derive(Default)]
struct Loop {
    /// `thread_running`.
    running: bool,
    should_stop: bool,
    delta: f64,
    /// `thread_last_update`: `ctx.now()` of the last input.
    last_update: Option<SystemTime>,
    /// A newer loop replaced an older one.
    generation: u64,
    timer: Option<ActionTimer>,
}

/// What the action keeps of its own; the output's values are read back from the output
/// module (`output.vjoy_value`), never remembered.
#[derive(Default)]
struct State {
    /// The last button write turned the output on (`waits_for_end`).
    /// Stop leaves it alone.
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

    /// The loop's device is lost: `output.vjoy_lost` (Gremlin held the device and lost it).
    fn lost(&self) -> bool {
        self.reader
            .as_ref()
            .is_some_and(|reader| reader.vjoy_lost(self.vjoy_id))
    }

    /// Reads the output axis the relative loop moves.
    fn read_axis(&self, ctx: &ActionContext<'_>) -> f64 {
        match self.read(InputType::JoystickAxis, ctx) {
            InputValue::Axis(v) => v,
            _ => 0.0,
        }
    }
}

/// The action's functor.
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
    /// The number this box holds by; with the start the event came through it is who holds
    /// the button for the output module ([`ActionContext::hold_source`], 06 S191).
    source: u32,
    state: Arc<Mutex<State>>,
}

/// The next [`MapToVjoy::source`], one count for the whole program (every profile load builds
/// new boxes): two boxes share a number only once it wraps, after 2^32 boxes.
static SOURCES: AtomicU32 = AtomicU32::new(0);

impl MapToVjoy {
    /// Whether the input is a button.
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
            let source = ctx.hold_source(self.source);
            ctx.outputs
                .hold_vjoy_button(vjoy_id, button, source, pressed)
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
            let source = ctx.hold_source(self.source);
            ctx.outputs.hold_vjoy_value(vjoy_id, hold, source, pressed)
        };
        if written {
            lock(&self.state).value_held =
                pressed && !ctx.has_property(ActionProperty::DisableAutoRelease);
        }
    }

    /// A new deflection sets the relative step, starting the loop if it is not running.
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
            // The loop starts from the output's value now.
            let axis = self.target.read_axis(ctx);
            step(&self.state, &self.target, generation, axis, ctx);
        }
    }
}

/// One step of the relative loop, then the next one in 10 ms.
fn step(
    state: &Arc<Mutex<State>>,
    target: &Target,
    generation: u64,
    value: f64,
    ctx: &mut ActionContext<'_>,
) {
    // A device Gremlin held and lost ends the loop.
    if target.lost() {
        let mut st = lock(state);
        if st.relative.running && st.relative.generation == generation {
            st.relative.running = false;
        }
        return;
    }
    // The axis was changed by something else since the last step: the loop ends.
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
        // The write did not go out: nothing to drive.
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
                    // Not when a parent holds it (DisableAutoRelease).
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
    /// output module still reads it on) or a hat off centre, read back; a hat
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

    /// The loop stops. Nothing
    /// else is cleared: no output is remembered, it reads the module, and Stop lets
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
        _ => Err(bad_value(
            "vjoy-hat-direction",
            Some(&text),
            "hat_direction",
        )),
    }
}

/// `axis-button-end` (05 S186): `upper` is +1, `lower` -1; another name is a profile error.
fn axis_end(element: &Element) -> Result<Option<f64>> {
    match optional_string(element, "axis-button-end")?.as_deref() {
        None => Ok(None),
        Some("upper") => Ok(Some(1.0)),
        Some("lower") => Ok(Some(-1.0)),
        Some(text) => Err(bad_value("axis-button-end", Some(text), "upper_lower")),
    }
}

/// The data read from XML.
fn build(element: &Element, ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    let activation = Activation::from_element(element)?;
    let vjoy_id = read_int(element, "vjoy-device-id")?;
    let input_id = read_int(element, "vjoy-input-id")?;
    let type_text = read_named(element, "vjoy-input-type", "input_type")?;
    let kind = InputType::from_name(&type_text)
        .map_err(|_| bad_value("vjoy-input-type", Some(&type_text), "input_type"))?;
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

/// The registry's facts about this kind (16 S47-S50).
pub fn declaration() -> gremlin_core::action_registry::ActionDeclaration {
    use gremlin_core::action_registry::{
        ActionDeclaration, BoxValue, Heading, Points, ValueEditor,
    };
    use gremlin_core::event::InputType;
    ActionDeclaration {
        tag: "map-to-vjoy",
        name: "Map to vJoy",
        short_name: "Map",
        heading: Heading::MapTo,
        inputs: &[
            InputType::JoystickAxis,
            InputType::JoystickButton,
            InputType::JoystickHat,
            InputType::Keyboard,
        ],
        points: Points::None,
        point_type: None,
        changes_value: false,
        runs_while_paused: false,
        keeps_memory: false,
        has_feedback_state: false,
        is_timing_box: false,
        what_it_does: "Sends the input to a vJoy device.",
        form: "action_plugins/map_to_vjoy/MapToVjoyAction.qml",
        icon: "\u{f448}",
        modes: None,
        box_values: &[
            BoxValue {
                key: "device",
                label: "Device",
                line: 1,
                editor: ValueEditor::List,
                shared: None,
            },
            BoxValue {
                key: "output",
                label: "Output",
                line: 1,
                editor: ValueEditor::List,
                shared: None,
            },
        ],
    }
}

#[cfg(test)]
mod tests;
