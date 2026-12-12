// SPDX-License-Identifier: GPL-3.0-only

//! Macro: plays a list of steps (keys, mouse, vJoy, joystick, Logical Device, OSC, pauses)
//! once, a number of times, while held or until toggled off, with exclusive and preemptive
//! macros scheduled against each other (Python `action_plugins/macro/__init__.py` and
//! `gremlin/macro.py` `MacroManager`).
//!
//! Python plays each run on its own thread that waits on the program's clock. Here a run
//! is a small state machine on the input thread: its steps run with the action context
//! (outputs, Logical Device sends) until it must wait, and every wait (a Pause, the
//! repeat delay) is a Run timer on the input thread's clock. Program times, the order of
//! steps between macros and Stop (05 S92: a run ends at once, its later steps never come)
//! are Python's. A macro thread could not reach the context: it lives on the input thread.

use std::panic::{self, AssertUnwindSafe};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use gremlin_core::error::{GremlinError, Result};
use gremlin_core::event::{
    normalize_guid, Event, HatDirection, InputId, InputType, InputValue, Value, UUID_LOGICAL_DEVICE,
};
use gremlin_core::output::{Key, MouseButton, VJoyWrite};
use gremlin_core::profile_xml::{parse_py_float, Element, Profile};
use gremlin_core::run_scope::{ActionTimer, AtStop};
use gremlin_core::sync::lock;
use gremlin_core::wiring::{
    Action, ActionContext, ActionFactory, Activation, BuildContext, KeyService, LogicalDevice,
};

// ---- Reading the profile ----------------------------------------------------------------

/// `MacroRepeatModes`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RepeatMode {
    Single,
    Count,
    Toggle,
    Hold,
}

impl RepeatMode {
    /// `MacroRepeatModes.lookup` (action_plugins/macro/__init__.py:47): case-insensitive.
    pub fn lookup(text: &str) -> Result<Self> {
        match text.to_lowercase().as_str() {
            "single" => Ok(Self::Single),
            "count" => Ok(Self::Count),
            "toggle" => Ok(Self::Toggle),
            "hold" => Ok(Self::Hold),
            _ => Err(GremlinError::Profile(format!(
                "Invalid macro repeat mode: {text}"
            ))),
        }
    }
}

/// `AxisMode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AxisMode {
    Absolute,
    Relative,
}

/// A step's value, read by its input type (`value`, plus `axis-mode` for an axis).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StepValue {
    Axis(f64, AxisMode),
    Button(bool),
    Hat(HatDirection),
    /// An input type with no value (Python keeps the default and the step fails at Run).
    None,
}

/// One macro step (gremlin/macro.py `STEP_TYPES`, :1341).
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// `JoystickAction`: an input event as if the device sent it.
    Joystick {
        device_guid: String,
        input_type: InputType,
        input_id: u32,
        value: StepValue,
    },
    /// `KeyAction`.
    Key { key: Key, pressed: bool },
    /// `LogicalDeviceAction`: sets the control and sends it into dispatch.
    LogicalDevice {
        uid: Option<String>,
        input_type: InputType,
        input_id: u32,
        value: StepValue,
    },
    /// `MouseButtonAction`; the wheel "buttons" turn the wheel one notch.
    MouseButton { button: MouseButton, pressed: bool },
    /// `MouseMotionAction`.
    MouseMotion { dx: i32, dy: i32 },
    /// `OscAction`: plays an OSC input as if a message came (09 S159).
    Osc {
        uid: Option<String>,
        input_type: InputType,
        value: StepValue,
    },
    /// `PauseAction`, in seconds.
    Pause(f64),
    /// `VJoyAction`.
    VJoy {
        vjoy_id: u32,
        input_type: InputType,
        input_id: u32,
        value: StepValue,
    },
}

impl Step {
    fn is_pause(&self) -> bool {
        matches!(self, Step::Pause(_))
    }
}

/// The macro's data as `MacroData._from_xml` reads it (action_plugins/macro/__init__.py:162).
#[derive(Clone, Debug, PartialEq)]
pub struct MacroData {
    pub is_exclusive: bool,
    pub is_preemptive: bool,
    pub repeat_mode: RepeatMode,
    pub repeat_count: i64,
    pub repeat_delay: f64,
    /// The readable steps, in order; unreadable and unknown ones are left out (05 S117).
    pub steps: Vec<Step>,
    /// Why each left-out step was left out (`RawMacroStep.problem`).
    pub problems: Vec<String>,
}

impl MacroData {
    pub fn from_element(element: &Element, keys: &KeyService) -> Result<Self> {
        let id = element.attribute("id").unwrap_or("");
        let is_exclusive = read_bool(element, "is-exclusive")?;
        let is_preemptive = if find_property(element, "is-preemptive").is_some() {
            read_bool(element, "is-preemptive")?
        } else {
            false
        };
        let repeat_mode = RepeatMode::lookup(&read_string(element, "repeat-mode")?)?;
        let repeat_count = read_int(element, "repeat-count")?;
        let repeat_delay = read_float(element, "repeat-delay")?;
        let mut entries = Vec::new();
        collect_steps(element, &mut entries);
        let mut steps = Vec::new();
        let mut problems = Vec::new();
        for entry in entries {
            match read_step(entry, keys) {
                Ok(step) => steps.push(step),
                Err(problem) => {
                    log::warn!(target: "system", "Macro {id}: {problem}");
                    problems.push(problem);
                }
            }
        }
        Ok(Self {
            is_exclusive,
            is_preemptive,
            repeat_mode,
            repeat_count,
            repeat_delay,
            steps,
            problems,
        })
    }
}

/// Every `macro-action` below `element`, in file order (`node.iter("macro-action")`).
fn collect_steps<'a>(element: &'a Element, out: &mut Vec<&'a Element>) {
    for child in element.elements() {
        if child.tag == "macro-action" {
            out.push(child);
        }
        collect_steps(child, out);
    }
}

/// Why each step of this macro can't be read (`RawMacroStep.problem`, in file order), and
/// how many steps it has in all; nothing is logged (Python logs when the profile loads).
pub fn step_problems(element: &Element, keys: &KeyService) -> (Vec<String>, usize) {
    let mut entries = Vec::new();
    collect_steps(element, &mut entries);
    let problems = entries
        .iter()
        .filter_map(|entry| read_step(entry, keys).err())
        .collect();
    (problems, entries.len())
}

/// One step (`STEP_TYPES[type].create().from_xml(entry)`); the error is the
/// `RawMacroStep` problem text (gremlin/macro_raw.py:43-57).
fn read_step(entry: &Element, keys: &KeyService) -> std::result::Result<Step, String> {
    let kind = entry.attribute("type").unwrap_or("");
    let step = match kind {
        "joystick" => read_joystick(entry),
        "key" => read_key(entry, keys),
        "logical-device" => read_logical(entry),
        "mouse-button" => read_mouse_button(entry),
        "mouse-motion" => read_motion(entry),
        "osc" => read_osc(entry),
        "pause" => read_float(entry, "duration").map(Step::Pause),
        "vjoy" => read_vjoy(entry),
        other => {
            return Err(format!(
                "Unknown step type '{other}': kept as it was, does nothing."
            ));
        }
    };
    step.map_err(|err| {
        format!("This {kind} step can't be read ({err}): kept as it was, does nothing.")
    })
}

/// `JoystickAction.from_xml` (gremlin/macro.py:641).
fn read_joystick(e: &Element) -> Result<Step> {
    let device_guid = normalize_guid(&read_named(e, "device-guid", "uuid")?);
    let input_type = read_input_type(e)?;
    let input_id = read_u32(e, "input-id")?;
    Ok(Step::Joystick {
        device_guid,
        input_type,
        input_id,
        value: read_value(e, input_type)?,
    })
}

/// `KeyAction.from_xml` (:727): `key_from_code` looks the key up on this PC's layout, and a
/// scan code Windows has no key for fails the step (an unreadable step, 05 S117).
fn read_key(e: &Element, keys: &KeyService) -> Result<Step> {
    let scan_code = read_u32(e, "scan-code")?;
    let extended = read_bool(e, "is-extended")?;
    let key = keys.key_from_code(scan_code, extended)?;
    let pressed = read_bool(e, "is-pressed")?;
    Ok(Step::Key { key, pressed })
}

/// `LogicalDeviceAction.from_xml` (:925): the uid is resolved at Run, against the Run's
/// Logical Device.
fn read_logical(e: &Element) -> Result<Step> {
    let input_type = read_input_type(e)?;
    let input_id = read_u32(e, "input-id")?;
    Ok(Step::LogicalDevice {
        uid: e
            .attribute("uid")
            .filter(|u| !u.is_empty())
            .map(str::to_owned),
        input_type,
        input_id,
        value: read_value(e, input_type)?,
    })
}

/// `MouseButtonAction.from_xml` (:1123): `MouseButton.to_enum` names.
fn read_mouse_button(e: &Element) -> Result<Step> {
    let name = read_string(e, "button")?;
    let button = match name.as_str() {
        "Left" => MouseButton::Left,
        "Right" => MouseButton::Right,
        "Middle" => MouseButton::Middle,
        "Forward" => MouseButton::Forward,
        "Back" => MouseButton::Back,
        "Wheel Up" => MouseButton::WheelUp,
        "Wheel Down" => MouseButton::WheelDown,
        _ => return Err(GremlinError::Gremlin("Invalid type in lookup".to_owned())),
    };
    Ok(Step::MouseButton {
        button,
        pressed: read_bool(e, "is-pressed")?,
    })
}

/// `MouseMotionAction.from_xml` (:1170).
fn read_motion(e: &Element) -> Result<Step> {
    Ok(Step::MouseMotion {
        dx: read_i32(e, "dx")?,
        dy: read_i32(e, "dy")?,
    })
}

/// `OscAction.from_xml` (:1053).
fn read_osc(e: &Element) -> Result<Step> {
    let input_type = read_input_type(e)?;
    let value = if input_type == InputType::JoystickAxis {
        StepValue::Axis(read_float(e, "value")?, AxisMode::Absolute)
    } else {
        StepValue::Button(read_bool(e, "value")?)
    };
    Ok(Step::Osc {
        uid: e
            .attribute("uid")
            .filter(|u| !u.is_empty())
            .map(str::to_owned),
        input_type,
        value,
    })
}

/// `VJoyAction.from_xml` (:1308).
fn read_vjoy(e: &Element) -> Result<Step> {
    let vjoy_id = read_u32(e, "vjoy-id")?;
    let input_type = read_input_type(e)?;
    let input_id = read_u32(e, "input-id")?;
    Ok(Step::VJoy {
        vjoy_id,
        input_type,
        input_id,
        value: read_value(e, input_type)?,
    })
}

/// The `value` (and `axis-mode`) the step's input type has.
fn read_value(e: &Element, input_type: InputType) -> Result<StepValue> {
    Ok(match input_type {
        InputType::JoystickAxis => {
            let value = read_float(e, "value")?;
            let mode = match read_named(e, "axis-mode", "axis_mode")?
                .to_lowercase()
                .as_str()
            {
                "absolute" => AxisMode::Absolute,
                "relative" => AxisMode::Relative,
                _ => {
                    return Err(GremlinError::Gremlin(
                        "Invalid AxisMode in lookup".to_owned(),
                    ));
                }
            };
            StepValue::Axis(value, mode)
        }
        InputType::JoystickButton => StepValue::Button(read_bool(e, "value")?),
        InputType::JoystickHat => StepValue::Hat(HatDirection::from_name(&read_named(
            e,
            "value",
            "hat_direction",
        )?)?),
        _ => StepValue::None,
    })
}

fn read_input_type(e: &Element) -> Result<InputType> {
    InputType::from_name(&read_named(e, "input-type", "input_type")?)
}

// `util.read_property` for the types the macro uses (gremlin/util.py:502-587): a missing
// property, a missing value, a wrong `type` and an unparsable value are errors.

fn find_property<'a>(element: &'a Element, name: &str) -> Option<&'a Element> {
    element
        .elements()
        .filter(|e| e.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))
}

fn value_of(element: &Element, name: &str, kind: &str) -> Result<Option<String>> {
    let property = find_property(element, name)
        .ok_or_else(|| GremlinError::Profile(format!("A property named '{name}' is missing.")))?;
    let value = property.child("value").ok_or_else(|| {
        GremlinError::Profile(format!("Value element of property '{name}' is missing"))
    })?;
    let found = property.attribute("type").ok_or_else(|| {
        GremlinError::Profile("Property element is missing the 'type' attribute.".to_owned())
    })?;
    if found != kind {
        return Err(GremlinError::Profile(format!(
            "Property type mismatch, got '{found}' expected one of: [{kind}]"
        )));
    }
    Ok(value.text().filter(|t| !t.is_empty()))
}

fn failed(text: Option<&str>, kind: &str) -> GremlinError {
    GremlinError::Profile(format!(
        "Failed parsing property value '{}' which should be of type '{kind}",
        text.unwrap_or("None")
    ))
}

fn read_string(element: &Element, name: &str) -> Result<String> {
    Ok(value_of(element, name, "string")?.unwrap_or_default())
}

fn read_named(element: &Element, name: &str, kind: &str) -> Result<String> {
    value_of(element, name, kind)?.ok_or_else(|| failed(None, kind))
}

fn read_int(element: &Element, name: &str) -> Result<i64> {
    let text = value_of(element, name, "int")?;
    text.as_deref()
        .and_then(|t| t.trim().parse().ok())
        .ok_or_else(|| failed(text.as_deref(), "int"))
}

fn read_u32(element: &Element, name: &str) -> Result<u32> {
    u32::try_from(read_int(element, name)?)
        .map_err(|_| GremlinError::Profile(format!("'{name}' is out of range")))
}

fn read_i32(element: &Element, name: &str) -> Result<i32> {
    i32::try_from(read_int(element, name)?)
        .map_err(|_| GremlinError::Profile(format!("'{name}' is out of range")))
}

fn read_float(element: &Element, name: &str) -> Result<f64> {
    let text = value_of(element, name, "float")?;
    text.as_deref()
        .and_then(parse_py_float)
        .ok_or_else(|| failed(text.as_deref(), "float"))
}

/// `PropertyType.Bool` (`util.parse_bool(text, False)`): an empty value is False.
fn read_bool(element: &Element, name: &str) -> Result<bool> {
    let text = value_of(element, name, "bool")?;
    let Some(t) = text.as_deref() else {
        return Ok(false);
    };
    if t.chars().all(char::is_numeric) {
        return match t {
            "0" => Ok(false),
            "1" => Ok(true),
            _ => Err(failed(text.as_deref(), "bool")),
        };
    }
    match t.to_lowercase().as_str() {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(failed(text.as_deref(), "bool")),
    }
}

/// The profile's macro delay, or the Options default when it has none or says to use
/// Options (`ProfileSettings.effective_macro_delay`, gremlin/profile.py:239-270).
fn default_delay(profile: &Profile, options_delay: f64) -> f64 {
    let settings = &profile.settings;
    let from_options = settings
        .child("macro-delay-source")
        .and_then(Element::text)
        .is_some_and(|t| t.trim() == "options");
    if from_options {
        return options_delay;
    }
    settings
        .child("macro-default-delay")
        .and_then(Element::text)
        .and_then(|t| parse_py_float(&t))
        .unwrap_or(options_delay)
}

// ---- The scheduler (`MacroManager`) -------------------------------------------------------

/// Unique per built macro (`Macro._next_macro_id`).
static NEXT_MACRO_ID: AtomicU64 = AtomicU64::new(1);

/// A macro as it plays (`gremlin.macro.Macro` and its repeat).
struct MacroDef {
    id: u64,
    steps: Vec<Step>,
    repeat: RepeatMode,
    count: i64,
    delay: f64,
    exclusive: bool,
    preemptive: bool,
    logical: LogicalDevice,
}

impl MacroDef {
    /// `_preempts_others`: exclusive and preemptive pauses every other macro.
    fn preempts_others(&self) -> bool {
        self.exclusive && self.preemptive
    }

    /// `_repeat`'s limit; None repeats until stopped.
    fn limit(&self) -> Option<i64> {
        match self.repeat {
            RepeatMode::Single => Some(1),
            RepeatMode::Count => Some(self.count),
            RepeatMode::Toggle | RepeatMode::Hold => None,
        }
    }

    /// The delay between repetitions (none for Single).
    fn repeat_delay(&self) -> f64 {
        if self.repeat == RepeatMode::Single {
            0.0
        } else {
            self.delay
        }
    }
}

/// `_with_default_pauses`: a pause of `delay` between consecutive steps that aren't pauses.
fn with_default_pauses(steps: &[Step], delay: f64) -> Vec<Step> {
    let mut spaced = Vec::with_capacity(steps.len() * 2);
    for (i, step) in steps.iter().enumerate() {
        spaced.push(step.clone());
        if let Some(next) = steps.get(i + 1) {
            if !step.is_pause() && !next.is_pause() {
                spaced.push(Step::Pause(delay));
            }
        }
    }
    spaced
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wait {
    RepeatDelay,
    Pause,
}

enum Phase {
    /// Being played now, or about to be.
    Active,
    /// Waiting while another macro plays preemptively (`execution.held`).
    Held,
    /// Waiting on a Run timer; `token` tells a stale timer apart.
    Timer {
        timer: ActionTimer,
        token: u64,
        wait: Wait,
    },
}

/// One run of a macro (`MacroExecution`).
struct Execution {
    id: u64,
    def: Arc<MacroDef>,
    /// The steps with the default pauses, fixed when the run starts.
    sequence: Arc<Vec<Step>>,
    /// Ends the run after its current repetition (release, toggle off).
    stop_requested: bool,
    /// Repetitions played.
    repetition: i64,
    /// The next step of the current repetition.
    index: usize,
    /// The delay before the current repetition has passed.
    delay_done: bool,
    phase: Phase,
}

impl Execution {
    fn cancel_timer(&self) {
        if let Phase::Timer { timer, .. } = &self.phase {
            timer.cancel();
        }
    }
}

#[derive(Default)]
struct State {
    /// The Run (`run_scope.number`) the bookkeeping belongs to.
    run: u64,
    default_delay: f64,
    waiting: Vec<Execution>,
    /// At most one run per macro, in start order.
    running: Vec<Execution>,
    next_id: u64,
}

impl State {
    fn next(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    /// `MacroManager.start` when a new Run is seen, `stop` when its Run is over.
    fn sync(&mut self, run: u64) {
        if self.run != run {
            self.run = run;
            self.clear();
        }
    }

    fn clear(&mut self) {
        self.waiting.clear();
        for execution in self.running.drain(..) {
            execution.cancel_timer();
        }
    }

    fn enqueue(&mut self, def: &Arc<MacroDef>) {
        let id = self.next();
        self.waiting.push(Execution {
            id,
            def: Arc::clone(def),
            sequence: Arc::default(),
            stop_requested: false,
            repetition: 0,
            index: 0,
            delay_done: false,
            phase: Phase::Active,
        });
    }

    /// `_is_active`: waiting, or running without a stop.
    fn is_active(&self, macro_id: u64) -> bool {
        self.waiting.iter().any(|e| e.def.id == macro_id)
            || self
                .running
                .iter()
                .any(|e| e.def.id == macro_id && !e.stop_requested)
    }

    /// `_stop`: drops the macro's waiting runs and asks its running one to stop. A run
    /// in its repeat delay ends at once (05 S147): its id comes back to be played on.
    fn stop(&mut self, macro_id: u64) -> Vec<u64> {
        self.waiting.retain(|e| e.def.id != macro_id);
        let mut go = Vec::new();
        if let Some(execution) = self.running.iter_mut().find(|e| e.def.id == macro_id) {
            execution.stop_requested = true;
            if let Phase::Timer {
                wait: Wait::RepeatDelay,
                ..
            } = execution.phase
            {
                execution.cancel_timer();
                execution.phase = Phase::Active;
                go.push(execution.id);
            }
        }
        go
    }

    /// `_can_start`: worked out from the running set (05 S149).
    fn can_start(&self, def: &MacroDef, behind_exclusive: bool) -> bool {
        if self.running.iter().any(|e| e.def.id == def.id) {
            return false;
        }
        if def.preempts_others() {
            return !self.running.iter().any(|e| e.def.preempts_others());
        }
        if def.exclusive {
            return self.running.is_empty();
        }
        !behind_exclusive && !self.running.iter().any(|e| e.def.exclusive)
    }

    /// `_dispatch_waiting`: starts every waiting run the rules allow, in order; the ids
    /// of those started come back to be played.
    fn dispatch_waiting(&mut self) -> Vec<u64> {
        let mut behind_exclusive = false;
        let mut started = Vec::new();
        let mut still_waiting = Vec::new();
        for mut execution in std::mem::take(&mut self.waiting) {
            let exclusive = execution.def.exclusive;
            if self.can_start(&execution.def, behind_exclusive) {
                execution.sequence = Arc::new(with_default_pauses(
                    &execution.def.steps,
                    self.default_delay,
                ));
                execution.phase = Phase::Active;
                started.push(execution.id);
                self.running.push(execution);
            } else {
                still_waiting.push(execution);
            }
            behind_exclusive = behind_exclusive || exclusive;
        }
        self.waiting = still_waiting;
        started
    }

    /// The end of a run (`_execute`'s finally): runs held behind a preemptive macro go
    /// on when none is left, then waiting runs start.
    fn finish(&mut self, execution_id: u64) -> Vec<u64> {
        self.running.retain(|e| e.id != execution_id);
        let preempting = self.running.iter().any(|e| e.def.preempts_others());
        let mut go = Vec::new();
        for execution in &mut self.running {
            if matches!(execution.phase, Phase::Held)
                && (execution.def.preempts_others() || !preempting)
            {
                execution.phase = Phase::Active;
                go.push(execution.id);
            }
        }
        go.extend(self.dispatch_waiting());
        go
    }
}

/// Macro runs being played right now, on any thread, with what waits for none to be.
static PLAYING: (Mutex<usize>, Condvar) = (Mutex::new(0), Condvar::new());

/// Held while a macro run plays its steps (not while it waits on a timer); Python's
/// `MacroManager().playing_threads()` that are not asleep on the clock.
pub struct Playing(());

impl Playing {
    pub fn enter() -> Self {
        *lock(&PLAYING.0) += 1;
        Self(())
    }
}

impl Drop for Playing {
    fn drop(&mut self) {
        let mut count = lock(&PLAYING.0);
        *count = count.saturating_sub(1);
        drop(count);
        PLAYING.1.notify_all();
    }
}

/// Waits, at most `limit` of real time, until no macro run is playing (a run is playing
/// only between its waits): true if none is (`test_api.settle_macros`).
pub fn wait_settled(limit: Duration) -> bool {
    let count = lock(&PLAYING.0);
    let (count, _) = PLAYING
        .1
        .wait_timeout_while(count, limit, |count| *count > 0)
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    *count == 0
}

/// Schedules every macro of one Run (`MacroManager`).
#[derive(Default)]
struct Manager {
    state: Mutex<State>,
}

/// What the next turn of a run does once the lock is let go.
enum Next {
    Play(Step, LogicalDevice, u64),
    Stop,
}

impl Manager {
    /// `run_macro`: every call plays it once more, except for a Hold macro already on.
    fn run_macro(self: &Arc<Self>, def: &Arc<MacroDef>, ctx: &mut ActionContext<'_>) {
        let go = {
            let mut state = lock(&self.state);
            state.sync(ctx.run_scope().number());
            let ignored = def.repeat == RepeatMode::Hold && state.is_active(def.id);
            if !ignored {
                state.enqueue(def);
            }
            state.dispatch_waiting()
        };
        self.advance_all(go, ctx);
    }

    /// `stop_macro`: ends it after its current repetition and drops its waiting runs.
    fn stop_macro(self: &Arc<Self>, macro_id: u64, ctx: &mut ActionContext<'_>) {
        let go = {
            let mut state = lock(&self.state);
            state.sync(ctx.run_scope().number());
            let mut go = state.stop(macro_id);
            go.extend(state.dispatch_waiting());
            go
        };
        self.advance_all(go, ctx);
    }

    /// `toggle_macro`: off when it is on (waiting counts, 05 S148), else plays it.
    fn toggle_macro(self: &Arc<Self>, def: &Arc<MacroDef>, ctx: &mut ActionContext<'_>) {
        let go = {
            let mut state = lock(&self.state);
            state.sync(ctx.run_scope().number());
            let mut go = if state.is_active(def.id) {
                state.stop(def.id)
            } else {
                state.enqueue(def);
                Vec::new()
            };
            go.extend(state.dispatch_waiting());
            go
        };
        self.advance_all(go, ctx);
    }

    /// Stop (`MacroManager.stop`): every run ends at once; Stop's own stages release
    /// what is still held.
    fn reset(&self) {
        lock(&self.state).clear();
    }

    fn advance_all(self: &Arc<Self>, ids: Vec<u64>, ctx: &mut ActionContext<'_>) {
        for id in ids {
            self.advance(id, ctx);
        }
    }

    /// A Run timer of the run is due: its wait is over.
    fn on_timer(self: &Arc<Self>, execution_id: u64, token: u64, ctx: &mut ActionContext<'_>) {
        {
            let mut state = lock(&self.state);
            if state.run != ctx.run_scope().number() {
                return;
            }
            let Some(execution) = state.running.iter_mut().find(|e| e.id == execution_id) else {
                return;
            };
            match execution.phase {
                Phase::Timer { token: t, wait, .. } if t == token => {
                    if wait == Wait::RepeatDelay {
                        execution.delay_done = true;
                    }
                    execution.phase = Phase::Active;
                }
                _ => return,
            }
        }
        self.advance(execution_id, ctx);
    }

    /// Plays the run on until it must wait or ends (`_repeat` and `_steps`). The lock is
    /// never held while a step plays: a Logical Device send may reach another macro.
    fn advance(self: &Arc<Self>, execution_id: u64, ctx: &mut ActionContext<'_>) {
        let _playing = Playing::enter();
        loop {
            let next = {
                let mut state = lock(&self.state);
                if state.run != ctx.run_scope().number() {
                    return;
                }
                let token = state.next();
                let preempting = state.running.iter().any(|e| e.def.preempts_others());
                let Some(execution) = state.running.iter_mut().find(|e| e.id == execution_id)
                else {
                    return;
                };
                if !matches!(execution.phase, Phase::Active) {
                    return;
                }
                if execution.index == 0 && execution.repetition > 0 && !execution.delay_done {
                    // Between repetitions: the macro's own stop ends the run at once.
                    if execution.stop_requested {
                        Next::Stop
                    } else {
                        // Also a delay of 0 waits on the clock: a macro repeating with
                        // no time between steps must not hold the input thread.
                        let delay = execution.def.repeat_delay();
                        self.wait(ctx, execution, delay, token, Wait::RepeatDelay);
                        return;
                    }
                } else if execution.index < execution.sequence.len() {
                    // `_wait_while_preempted`, before every step.
                    if preempting && !execution.def.preempts_others() {
                        execution.phase = Phase::Held;
                        return;
                    }
                    let step = execution.sequence[execution.index].clone();
                    execution.index += 1;
                    match step {
                        Step::Pause(duration) if duration > 0.0 => {
                            self.wait(ctx, execution, duration, token, Wait::Pause);
                            return;
                        }
                        Step::Pause(_) => continue,
                        step => Next::Play(step, execution.def.logical.clone(), execution.def.id),
                    }
                } else {
                    execution.repetition += 1;
                    execution.index = 0;
                    execution.delay_done = false;
                    match execution.def.limit() {
                        Some(limit) if execution.repetition >= limit => Next::Stop,
                        _ => continue,
                    }
                }
            };
            let ended = match next {
                Next::Stop => true,
                Next::Play(step, logical, macro_id) => {
                    // What the step presses belongs to this macro (`run_scope.owning`).
                    let before = ctx.outputs.set_owner(Some(macro_id));
                    let outcome =
                        panic::catch_unwind(AssertUnwindSafe(|| play(&step, ctx, &logical)));
                    ctx.outputs.set_owner(before);
                    match outcome {
                        Ok(()) => false,
                        Err(payload) => {
                            // A failing step ends this macro only (`_execute`).
                            let text = payload
                                .downcast_ref::<&str>()
                                .map(|s| (*s).to_owned())
                                .or_else(|| payload.downcast_ref::<String>().cloned())
                                .unwrap_or_default();
                            log::error!(target: "system", "A macro step failed: {text}");
                            // Ended early while its Run goes on: what it still holds goes
                            // up now, not at Stop (`_execute`'s finally, macro.py:337-342).
                            ctx.outputs.release_owner(macro_id);
                            true
                        }
                    }
                }
            };
            if ended {
                let go = lock(&self.state).finish(execution_id);
                self.advance_all(go, ctx);
                return;
            }
        }
    }

    /// Waits `seconds` on a Run timer (`clock.wait`); Stop cancels it.
    fn wait(
        self: &Arc<Self>,
        ctx: &ActionContext<'_>,
        execution: &mut Execution,
        seconds: f64,
        token: u64,
        wait: Wait,
    ) {
        let manager = Arc::clone(self);
        let id = execution.id;
        let timer = ctx.timer(
            "macro",
            Duration::from_secs_f64(seconds.max(0.0)),
            AtStop::Cancel,
            move |ctx: &mut ActionContext<'_>| manager.on_timer(id, token, ctx),
        );
        execution.phase = Phase::Timer { timer, token, wait };
    }
}

/// Plays one step (each `AbstractAction.__call__`).
fn play(step: &Step, ctx: &mut ActionContext<'_>, logical: &LogicalDevice) {
    match step {
        Step::Key { key, pressed } => {
            if *pressed {
                ctx.outputs.key_down(*key);
            } else {
                ctx.outputs.key_up(*key);
            }
        }
        Step::MouseButton { button, pressed } => match button {
            MouseButton::WheelDown => ctx.outputs.mouse_wheel(1),
            MouseButton::WheelUp => ctx.outputs.mouse_wheel(-1),
            _ if *pressed => ctx.outputs.mouse_press(*button),
            _ => ctx.outputs.mouse_release(*button),
        },
        Step::MouseMotion { dx, dy } => ctx.outputs.mouse_motion(*dx, *dy),
        Step::VJoy {
            vjoy_id,
            input_type,
            input_id,
            value,
        } => play_vjoy(ctx, *vjoy_id, *input_type, *input_id, *value),
        Step::Joystick {
            device_guid,
            input_type,
            input_id,
            value,
        } => {
            let value = match (input_type, value) {
                (InputType::JoystickAxis, StepValue::Axis(v, _)) => InputValue::Axis(*v),
                (InputType::JoystickButton, StepValue::Button(b)) => InputValue::Button(*b),
                (InputType::JoystickHat, StepValue::Hat(d)) => InputValue::Hat(*d),
                _ => return,
            };
            // Marked synthetic: the program made it (02 S44).
            ctx.send_logical(Event::new(
                *input_type,
                InputId::Index(*input_id),
                device_guid,
                value,
            ));
        }
        Step::LogicalDevice {
            uid,
            input_type,
            input_id,
            value,
        } => play_logical(ctx, logical, uid.as_deref(), *input_type, *input_id, *value),
        Step::Osc { uid, value, .. } => {
            // `OscAction.__call__` (gremlin/macro.py:1010): the OSC runtime looks the input up
            // by its uid and plays it as its own kind (the recorded value is already shaped).
            let value = match value {
                StepValue::Axis(v, _) => *v,
                StepValue::Button(pressed) => f64::from(u8::from(*pressed)),
                _ => 0.0,
            };
            match ctx.outputs.osc_runtime() {
                Some(osc) => {
                    osc.play_step(uid.as_deref(), value);
                }
                None => log::debug!(
                    target: "system",
                    "macro OSC step: input {} not played (no OSC runtime)",
                    uid.as_deref().unwrap_or("(none chosen)")
                ),
            }
        }
        Step::Pause(_) => {}
    }
}

/// `VJoyAction.__call__` (gremlin/macro.py:1255): a relative axis moves from the output's
/// value now, kept in -1..1.
fn play_vjoy(
    ctx: &mut ActionContext<'_>,
    vjoy_id: u32,
    input_type: InputType,
    input_id: u32,
    value: StepValue,
) {
    let write = match (input_type, value) {
        (InputType::JoystickAxis, StepValue::Axis(v, AxisMode::Absolute)) => {
            VJoyWrite::Axis(input_id, v)
        }
        (InputType::JoystickAxis, StepValue::Axis(v, AxisMode::Relative)) => {
            let current = match ctx.inputs().vjoy_value(vjoy_id, input_type, input_id) {
                InputValue::Axis(c) => c,
                _ => 0.0,
            };
            VJoyWrite::Axis(input_id, (current + v).clamp(-1.0, 1.0))
        }
        (InputType::JoystickButton, StepValue::Button(b)) => VJoyWrite::Button(input_id, b),
        (InputType::JoystickHat, StepValue::Hat(d)) => VJoyWrite::Hat(input_id, d),
        _ => return,
    };
    ctx.outputs.write_vjoy(vjoy_id, write);
}

/// `LogicalDeviceAction.__call__` (:839): sets the control (a relative axis moves by the
/// value, kept in -1..1) and sends it into dispatch. A control the Logical Device lacks
/// does nothing.
fn play_logical(
    ctx: &mut ActionContext<'_>,
    logical: &LogicalDevice,
    uid: Option<&str>,
    input_type: InputType,
    input_id: u32,
    value: StepValue,
) {
    let Some((kind, id)) = logical.resolve(uid.unwrap_or(""), input_type, input_id) else {
        return;
    };
    let value = match (kind, value) {
        (InputType::JoystickAxis, StepValue::Axis(v, AxisMode::Absolute)) => InputValue::Axis(v),
        (InputType::JoystickAxis, StepValue::Axis(v, AxisMode::Relative)) => {
            let current = match logical.value(kind, id) {
                Some(InputValue::Axis(c)) => c,
                _ => 0.0,
            };
            InputValue::Axis((current + v).clamp(-1.0, 1.0))
        }
        (InputType::JoystickButton, StepValue::Button(b)) => InputValue::Button(b),
        (InputType::JoystickHat, StepValue::Hat(d)) => InputValue::Hat(d),
        _ => return,
    };
    logical.update(kind, id, value);
    ctx.send_logical(Event::new(
        kind,
        InputId::Index(id),
        UUID_LOGICAL_DEVICE,
        value,
    ));
}

/// The scheduler for the wiring being built, one per wiring (Python's `MacroManager`
/// singleton); the Run's default delay is set on it (`code_runner`:
/// `MacroManager().default_delay = settings.effective_macro_delay()`), the Options
/// default read as `Configuration().value("action", "macro", "default-delay")`.
fn manager_for(ctx: &BuildContext<'_>) -> Arc<Manager> {
    let manager = ctx.slot::<Manager>();
    lock(&manager.state).default_delay = default_delay(ctx.profile(), ctx.options_macro_delay());
    manager
}

// ---- Macros of user scripts -------------------------------------------------------------

/// The scheduler of one wiring, for the macros user scripts start (`MacroManager()` is one
/// singleton in Python, so a script's macros and a Macro action's schedule against each
/// other).
#[derive(Clone)]
pub struct MacroHandle(Arc<Manager>);

/// A macro a script built, ready to play.
#[derive(Clone)]
pub struct ScriptMacro(Arc<MacroDef>);

/// The scheduler of the wiring being built.
pub fn macro_handle(ctx: &BuildContext<'_>) -> MacroHandle {
    MacroHandle(manager_for(ctx))
}

impl ScriptMacro {
    /// `id` is the script macro's own id: the same macro must come with the same one (the
    /// app keeps it apart from the ids of Macro actions).
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: u64,
        steps: Vec<Step>,
        repeat: RepeatMode,
        count: i64,
        delay: f64,
        exclusive: bool,
        preemptive: bool,
        logical: LogicalDevice,
    ) -> Self {
        Self(Arc::new(MacroDef {
            id,
            steps,
            repeat,
            count,
            delay,
            exclusive,
            preemptive,
            logical,
        }))
    }
}

impl MacroHandle {
    /// `MacroManager.run_macro`.
    pub fn run(&self, script_macro: &ScriptMacro, ctx: &mut ActionContext<'_>) {
        self.0.run_macro(&script_macro.0, ctx);
    }

    /// `MacroManager.toggle_macro`.
    pub fn toggle(&self, script_macro: &ScriptMacro, ctx: &mut ActionContext<'_>) {
        self.0.toggle_macro(&script_macro.0, ctx);
    }

    /// `MacroManager.stop_macro`, by the macro's id.
    pub fn stop(&self, macro_id: u64, ctx: &mut ActionContext<'_>) {
        self.0.stop_macro(macro_id, ctx);
    }

    /// `MacroManager.stop`: every macro ends at once.
    pub fn stop_all(&self) {
        self.0.reset();
    }
}

// ---- The action (`MacroFunctor`) --------------------------------------------------------

/// Python truthiness of `value.current` (a hat is an enum member: true).
fn truthy(value: InputValue) -> bool {
    match value {
        InputValue::Button(pressed) => pressed,
        InputValue::Axis(v) => v != 0.0,
        InputValue::Hat(_) => true,
    }
}

/// `MacroFunctor` (action_plugins/macro/__init__.py:69).
struct MacroAction {
    def: Arc<MacroDef>,
    manager: Arc<Manager>,
    activation: Activation,
    /// A Hold macro started and not yet released.
    holding: bool,
}

impl Action for MacroAction {
    /// `MacroFunctor.__call__` (:94).
    fn process(&mut self, _event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        let is_hold = self.def.repeat == RepeatMode::Hold;
        // A release stops a Hold macro, also one from the mode where the press happened
        // (06 S38).
        if is_hold && self.holding && !truthy(value.current) {
            self.holding = false;
            self.manager.stop_macro(self.def.id, ctx);
            return true;
        }
        if !self.activation.should_execute(value, false) {
            return false;
        }
        if self.def.repeat == RepeatMode::Toggle {
            self.manager.toggle_macro(&self.def, ctx);
            return true;
        }
        self.manager.run_macro(&self.def, ctx);
        if is_hold {
            if truthy(value.current) {
                self.holding = true;
            } else {
                // Started by a release: the input is already up.
                self.manager.stop_macro(self.def.id, ctx);
            }
        }
        true
    }

    /// True while its Hold macro runs (06 S38).
    fn waits_for_end(&self) -> bool {
        self.holding
    }

    /// Stop: every macro ends at once (`MacroManager.stop`, 05 S92).
    fn reset(&mut self) {
        self.holding = false;
        self.manager.reset();
    }
}

/// `MacroData.from_xml` (base `activation-mode`, base_classes.py:265) and the functor's
/// macro (`MacroFunctor.__init__`, :72-91). Never unfinished: its feedback is warnings only.
fn build(element: &Element, ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    let activation = Activation::from_element(element)?;
    let data = MacroData::from_element(element, ctx.keys())?;
    let def = Arc::new(MacroDef {
        id: NEXT_MACRO_ID.fetch_add(1, Ordering::Relaxed),
        steps: data.steps,
        repeat: data.repeat_mode,
        count: data.repeat_count,
        delay: data.repeat_delay,
        exclusive: data.is_exclusive,
        preemptive: data.is_preemptive,
        logical: ctx.logical_device().clone(),
    });
    Ok(Some(Box::new(MacroAction {
        def,
        manager: manager_for(ctx),
        activation,
        holding: false,
    })))
}

pub fn register(factory: &mut ActionFactory) {
    factory.register("macro", build);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::time::SystemTime;

    use gremlin_core::clock::{Clock, SystemClock, VirtualClock};
    use gremlin_core::input_thread::InputThread;
    use gremlin_core::output::{KeySender, Outputs, Recorder, VJoyWriter, Write};
    use gremlin_core::profile_xml::{parse_element, read};
    use gremlin_core::wiring::{InputStateTable, LogicalControl, Wiring};

    const STICK: &str = "7e570001-0001-7e57-7e57-000000000001";
    const LONG: Duration = Duration::from_secs(5);

    // ---- Profiles written inline ----------------------------------------------------

    fn prop(kind: &str, name: &str, value: &str) -> String {
        format!("<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>")
    }

    fn py_bool(b: bool) -> &'static str {
        if b {
            "True"
        } else {
            "False"
        }
    }

    fn vjoy(input_type: &str, id: u32, value: &str) -> String {
        format!(
            "<macro-action type=\"vjoy\">{}{}{}{value}</macro-action>",
            prop("int", "vjoy-id", "1"),
            prop("input_type", "input-type", input_type),
            prop("int", "input-id", &id.to_string()),
        )
    }

    fn button(id: u32, pressed: bool) -> String {
        vjoy("button", id, &prop("bool", "value", py_bool(pressed)))
    }

    fn hat(id: u32, direction: &str) -> String {
        vjoy("hat", id, &prop("hat_direction", "value", direction))
    }

    fn axis(id: u32, value: f64, mode: &str) -> String {
        vjoy(
            "axis",
            id,
            &format!(
                "{}{}",
                prop("float", "value", &value.to_string()),
                prop("axis_mode", "axis-mode", mode)
            ),
        )
    }

    fn pause(seconds: f64) -> String {
        format!(
            "<macro-action type=\"pause\">{}</macro-action>",
            prop("float", "duration", &seconds.to_string())
        )
    }

    /// A macro's settings; the default is Single, activated on press.
    #[derive(Clone, Copy)]
    struct Mac {
        activation: &'static str,
        repeat: &'static str,
        count: u32,
        delay: f64,
        exclusive: bool,
        preemptive: bool,
    }

    impl Default for Mac {
        fn default() -> Self {
            Self {
                activation: "press",
                repeat: "Single",
                count: 1,
                delay: 0.1,
                exclusive: false,
                preemptive: false,
            }
        }
    }

    impl Mac {
        fn repeat(repeat: &'static str, delay: f64) -> Self {
            Self {
                repeat,
                delay,
                ..Self::default()
            }
        }

        fn xml(self, id: &str, steps: &[String]) -> String {
            format!(
                "<action id=\"{id}\" type=\"macro\">{}{}{}{}{}{}{}</action>",
                prop("bool", "is-exclusive", py_bool(self.exclusive)),
                prop("bool", "is-preemptive", py_bool(self.preemptive)),
                prop("string", "repeat-mode", self.repeat),
                prop("int", "repeat-count", &self.count.to_string()),
                prop("float", "repeat-delay", &self.delay.to_string()),
                prop("string", "activation-mode", self.activation),
                steps.concat()
            )
        }
    }

    fn root(id: &str, children: &[&str]) -> String {
        let ids: String = children
            .iter()
            .map(|c| format!("<action-id>{c}</action-id>"))
            .collect();
        format!(
            "<action id=\"{id}\" type=\"root\"><actions>{ids}</actions>{}</action>",
            prop("string", "activation-mode", "disallowed")
        )
    }

    /// Stick buttons bound to roots, the library, and the profile's macro delay.
    fn profile(bindings: &[(u32, &str)], library: &[String], delay: &str) -> String {
        let inputs: String = bindings
            .iter()
            .map(|(button, root)| {
                format!(
                    "<input><device-id>{STICK}</device-id><input-type>button</input-type>\
                     <mode>Default</mode><input-id>{button}</input-id><action-configuration>\
                     <root-action>{root}</root-action><behavior>button</behavior>\
                     </action-configuration></input>"
                )
            })
            .collect();
        format!(
            "<profile version=\"16\"><inputs>{inputs}</inputs><library>{}</library>\
             <settings><startup-mode>Default</startup-mode>\
             <macro-default-delay>{delay}</macro-default-delay></settings>\
             <modes><mode>Default</mode></modes></profile>",
            library.concat()
        )
    }

    // ---- The harness: the wiring on an input thread under a virtual clock ----------

    type VJoyValues = HashMap<(u32, InputType, u32), InputValue>;

    /// vJoy writes kept as state (what the Python harness reads) and logged in order.
    #[derive(Clone, Default)]
    struct VJoyState {
        values: Arc<Mutex<VJoyValues>>,
        table: InputStateTable,
        rec: Recorder,
    }

    impl VJoyWriter for VJoyState {
        fn write_vjoy(&mut self, vjoy_id: u32, write: VJoyWrite) -> bool {
            let (kind, id, value) = match write {
                VJoyWrite::Axis(a, v) => (InputType::JoystickAxis, a, InputValue::Axis(v)),
                VJoyWrite::Button(b, p) => (InputType::JoystickButton, b, InputValue::Button(p)),
                VJoyWrite::Hat(h, d) => (InputType::JoystickHat, h, InputValue::Hat(d)),
            };
            self.table.set_vjoy(vjoy_id, kind, id, value);
            lock(&self.values).insert((vjoy_id, kind, id), value);
            self.rec.write_vjoy(vjoy_id, write)
        }
    }

    fn fake_keys() -> KeyService {
        KeyService::new(Arc::new(crate::testkit::FakeKeyLayout))
    }

    const K: Key = Key {
        scan_code: 37,
        extended: false,
        virtual_code: 0,
    };

    /// Map to Keyboard's stand-in: key K (scan code 37) down on press, up on release.
    struct PressK;

    impl Action for PressK {
        fn process(&mut self, _: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
            if truthy(value.current) {
                ctx.outputs.key_down(K);
            } else {
                ctx.outputs.key_up(K);
            }
            true
        }
    }

    fn build_press_k(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
        Ok(Some(Box::new(PressK)))
    }

    /// Writes the value it gets to vJoy 1 axis / button / hat 1 (a plain Map to vJoy).
    struct Echo;

    impl Action for Echo {
        fn process(&mut self, _: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
            match value.current {
                InputValue::Axis(v) => ctx.outputs.write_vjoy(1, VJoyWrite::Axis(1, v)),
                InputValue::Button(p) => ctx.outputs.write_vjoy(1, VJoyWrite::Button(1, p)),
                InputValue::Hat(d) => ctx.outputs.write_vjoy(1, VJoyWrite::Hat(1, d)),
            }
        }
    }

    fn build_echo(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
        Ok(Some(Box::new(Echo)))
    }

    struct Run {
        w: Arc<Mutex<Wiring>>,
        clock: VirtualClock,
        thread: InputThread<u32>,
        rec: Recorder,
        vjoy: VJoyState,
        // Kept while the wiring lives: the macros find their scheduler by it.
        _profile: Box<Profile>,
    }

    impl Run {
        fn new(xml: &str) -> Self {
            Self::build(xml, LogicalDevice::default(), None)
        }

        fn build(xml: &str, logical: LogicalDevice, keys: Option<Box<dyn KeySender>>) -> Self {
            Self::build_with_options(xml, logical, keys, 0.05)
        }

        /// A Run whose OSC runtime is `osc` (the macro OSC step plays through it).
        fn with_osc(xml: &str, osc: Arc<crate::testkit::FakeOsc>) -> Self {
            Self::build_full(xml, LogicalDevice::default(), None, 0.05, Some(osc))
        }

        fn build_with_options(
            xml: &str,
            logical: LogicalDevice,
            keys: Option<Box<dyn KeySender>>,
            options_delay: f64,
        ) -> Self {
            Self::build_full(xml, logical, keys, options_delay, None)
        }

        fn build_full(
            xml: &str,
            logical: LogicalDevice,
            keys: Option<Box<dyn KeySender>>,
            options_delay: f64,
            osc: Option<Arc<crate::testkit::FakeOsc>>,
        ) -> Self {
            let profile = Box::new(read(xml).unwrap());
            let mut factory = ActionFactory::new();
            factory.set_options_macro_delay(options_delay);
            factory.set_key_layout(Arc::new(crate::testkit::FakeKeyLayout));
            register(&mut factory);
            factory.register("press-k", build_press_k);
            factory.register("echo", build_echo);
            let mut w = Wiring::build_with_logical_device(&profile, &factory, logical).unwrap();
            let rec = Recorder::new();
            let vjoy = VJoyState {
                rec: rec.clone(),
                ..VJoyState::default()
            };
            let mut outputs = Outputs::new(
                Box::new(vjoy.clone()),
                Box::new(rec.clone()),
                keys.unwrap_or_else(|| Box::new(rec.clone())),
                Box::new(rec.clone()),
            );
            if let Some(osc) = osc {
                outputs.set_osc_runtime(osc);
            }
            w.set_outputs(outputs);
            w.set_input_state(Box::new(vjoy.table.clone()));
            let clock = VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::from_secs(100));
            let thread: InputThread<u32> = InputThread::new(Arc::new(clock.clone()));
            thread.start().unwrap();
            let scope = w.run_scope().clone();
            scope.set_host(Arc::new(thread.clone()));
            w.start("Default");
            let w = Arc::new(Mutex::new(w));
            let weak = Arc::downgrade(&w);
            scope.set_runner(Arc::new(move || {
                if let Some(w) = weak.upgrade() {
                    lock(&w).run_due_timers();
                }
            }));
            assert!(thread.wait_idle(LONG), "the input thread never went idle");
            Self {
                w,
                clock,
                thread,
                rec,
                vjoy,
                _profile: profile,
            }
        }

        fn event(&self, button: u32, pressed: bool) {
            lock(&self.w).process_event(Event::new(
                InputType::JoystickButton,
                InputId::Index(button),
                STICK,
                InputValue::Button(pressed),
            ));
        }

        fn press(&self, button: u32) {
            self.event(button, true);
        }

        fn release(&self, button: u32) {
            self.event(button, false);
        }

        fn tap(&self, button: u32) {
            self.press(button);
            self.release(button);
        }

        fn step(&self, ms: u64) {
            self.clock.step(Duration::from_millis(ms));
        }

        fn stop(&self) {
            lock(&self.w).stop();
        }

        fn value(&self, kind: InputType, id: u32) -> Option<InputValue> {
            lock(&self.vjoy.values).get(&(1, kind, id)).copied()
        }

        /// vJoy 1's pressed buttons, sorted.
        fn buttons(&self) -> Vec<u32> {
            let mut pressed: Vec<u32> = lock(&self.vjoy.values)
                .iter()
                .filter(|(_, v)| **v == InputValue::Button(true))
                .map(|((_, _, id), _)| *id)
                .collect();
            pressed.sort_unstable();
            pressed
        }

        /// vJoy 1's axis, to two places as the Python tests round it.
        fn axis(&self, id: u32) -> f64 {
            match self.value(InputType::JoystickAxis, id) {
                Some(InputValue::Axis(v)) => (v * 100.0).round() / 100.0,
                _ => 0.0,
            }
        }

        fn hat(&self, id: u32) -> HatDirection {
            match self.value(InputType::JoystickHat, id) {
                Some(InputValue::Hat(d)) => d,
                _ => HatDirection::Center,
            }
        }

        /// test/behaviour/timed.py `watch`: the state now and after each 10 ms step for
        /// `ms` of program time, a state the same as the one before left out.
        fn watch<T: PartialEq>(&self, ms: u64, read: impl Fn(&Self) -> T) -> Vec<T> {
            let mut seen = vec![read(self)];
            for _ in 0..ms / 10 {
                self.step(10);
                let now = read(self);
                if seen.last() != Some(&now) {
                    seen.push(now);
                }
            }
            seen
        }

        fn watch_buttons(&self, ms: u64) -> Vec<Vec<u32>> {
            self.watch(ms, Self::buttons)
        }

        /// Key K is down (the last key write for it).
        fn k_down(&self) -> bool {
            self.rec
                .writes()
                .iter()
                .rev()
                .find_map(|w| match w {
                    Write::Key(k, down) if k.scan_code == K.scan_code => Some(*down),
                    _ => None,
                })
                .unwrap_or(false)
        }

        fn presses_of(&self, button: u32) -> usize {
            self.rec
                .writes()
                .iter()
                .filter(|w| **w == Write::VJoy(1, VJoyWrite::Button(button, true)))
                .count()
        }
    }

    impl Drop for Run {
        fn drop(&mut self) {
            let _ = self.thread.stop(LONG);
        }
    }

    /// `_changes`: first, then each state that differs from the one before.
    fn changes<T: PartialEq + Clone>(first: T, seen: &[T]) -> Vec<T> {
        let mut out = vec![first];
        for state in seen {
            if out.last() != Some(state) {
                out.push(state.clone());
            }
        }
        out
    }

    // ---- test/behaviour/test_macro.py (profiles/macro.xml) ------------------------

    const SIMPLE: u32 = 1;
    const REPEAT: u32 = 2;
    const ON_RELEASE: u32 = 3;
    const INTERRUPTIBLE: u32 = 4;
    // Hat 1's four directions (Hat as Buttons in macro.xml) as stick buttons.
    const HAT_SINGLE: u32 = 11;
    const HAT_COUNT: u32 = 12;
    const HAT_TOGGLE: u32 = 13;
    const HAT_HOLD: u32 = 14;
    // Hat 2 north and east.
    const PREEMPTIVE_EXCLUSIVE: u32 = 21;
    const EXCLUSIVE_ONLY: u32 = 22;

    /// macro.xml's macros, each on its own stick button; default delay 0.05 s.
    fn macro_profile() -> String {
        let single = Mac::default();
        let mut library = vec![
            single.xml(
                "simple",
                &[
                    hat(1, "north-east"),
                    hat(2, "east"),
                    button(3, true),
                    axis(2, 0.7, "absolute"),
                    axis(3, -0.5, "absolute"),
                    axis(1, 0.2, "relative"),
                    axis(4, -0.1, "relative"),
                ],
            ),
            Mac {
                count: 3,
                ..Mac::repeat("Count", 0.2)
            }
            .xml(
                "repeat",
                &[
                    button(1, true),
                    hat(1, "north"),
                    button(1, false),
                    hat(1, "center"),
                ],
            ),
            Mac {
                activation: "release",
                ..single
            }
            .xml("on-release", &[button(1, true), button(1, false)]),
            single.xml("hat-single", &[axis(1, 0.05, "relative")]),
            Mac {
                count: 2,
                ..Mac::repeat("Count", 0.1)
            }
            .xml("hat-count", &[axis(1, 0.1, "relative")]),
            Mac::repeat("Toggle", 0.1).xml("hat-toggle", &[axis(1, 0.1, "relative")]),
            Mac::repeat("Hold", 0.1).xml("hat-hold", &[axis(1, 0.1, "relative")]),
            Mac::repeat("Hold", 0.1).xml("interruptible", &[axis(2, 0.1, "relative")]),
            Mac {
                exclusive: true,
                preemptive: true,
                ..single
            }
            .xml(
                "preemptive",
                &[button(3, true), pause(0.3), button(3, false)],
            ),
            Mac {
                exclusive: true,
                ..single
            }
            .xml(
                "exclusive",
                &[button(4, true), pause(0.1), button(4, false)],
            ),
        ];
        let bindings = [
            (SIMPLE, "simple"),
            (REPEAT, "repeat"),
            (ON_RELEASE, "on-release"),
            (HAT_SINGLE, "hat-single"),
            (HAT_COUNT, "hat-count"),
            (HAT_TOGGLE, "hat-toggle"),
            (HAT_HOLD, "hat-hold"),
            (INTERRUPTIBLE, "interruptible"),
            (PREEMPTIVE_EXCLUSIVE, "preemptive"),
            (EXCLUSIVE_ONLY, "exclusive"),
        ];
        let roots: Vec<(u32, String)> = bindings
            .iter()
            .map(|(b, child)| {
                let id = format!("r-{child}");
                library.push(root(&id, &[child]));
                (*b, id)
            })
            .collect();
        let refs: Vec<(u32, &str)> = roots.iter().map(|(b, r)| (*b, r.as_str())).collect();
        profile(&refs, &library, "0.05")
    }

    /// Mirrors test_macro.py `test_simple`: seven steps, one at a time.
    #[test]
    fn simple() {
        let r = Run::new(&macro_profile());
        let snapshot = |r: &Run| {
            (
                r.hat(1),
                r.hat(2),
                r.buttons(),
                [r.axis(1), r.axis(2), r.axis(3), r.axis(4)],
            )
        };
        let before = snapshot(&r);
        r.press(SIMPLE);
        let seen = changes(before, &r.watch(1000, snapshot));
        assert_eq!(seen.len(), 8, "{seen:?}");
        let last = seen.last().unwrap();
        assert_eq!(last.0, HatDirection::NorthEast);
        assert_eq!(last.1, HatDirection::East);
        assert_eq!(last.2, [3]);
        // Axes 1 and 4 are relative, from 0.
        assert_eq!(last.3, [0.2, 0.7, -0.5, -0.1]);
    }

    /// Mirrors `test_repeat`: Count 3, the sequence three times, then nothing.
    #[test]
    fn repeat() {
        let r = Run::new(&macro_profile());
        r.press(REPEAT);
        let seen = changes(
            (vec![], HatDirection::Center),
            &r.watch(2000, |r| (r.buttons(), r.hat(1))),
        );
        let one = [
            (vec![1], HatDirection::Center),
            (vec![1], HatDirection::North),
            (vec![], HatDirection::North),
            (vec![], HatDirection::Center),
        ];
        let mut expected = vec![(vec![], HatDirection::Center)];
        for _ in 0..3 {
            expected.extend(one.iter().cloned());
        }
        assert_eq!(seen, expected);
    }

    /// Mirrors `test_trigger_on_release`.
    #[test]
    fn trigger_on_release() {
        let r = Run::new(&macro_profile());
        r.press(ON_RELEASE);
        assert_eq!(r.watch_buttons(100), [Vec::<u32>::new()]);
        r.release(ON_RELEASE);
        assert_eq!(
            changes(vec![], &r.watch_buttons(500)),
            [vec![], vec![1], vec![]]
        );
    }

    /// Mirrors `test_hat_single`.
    #[test]
    fn hat_single() {
        let r = Run::new(&macro_profile());
        r.press(HAT_SINGLE);
        assert_eq!(changes(0.0, &r.watch(500, |r| r.axis(1))), [0.0, 0.05]);
    }

    /// Mirrors `test_hat_count`.
    #[test]
    fn hat_count() {
        let r = Run::new(&macro_profile());
        r.press(HAT_COUNT);
        assert_eq!(changes(0.0, &r.watch(1000, |r| r.axis(1))), [0.0, 0.1, 0.2]);
    }

    /// Steps 10 ms at a time until axis 1 reads 0.4: the values on the way.
    fn until_axis_04(r: &Run) -> Vec<f64> {
        let mut seen = vec![0.0];
        for _ in 0..100 {
            let now = r.axis(1);
            if seen.last() != Some(&now) {
                seen.push(now);
            }
            if now >= 0.4 {
                break;
            }
            r.step(10);
        }
        seen
    }

    /// Mirrors `test_hat_toggle`: +0.1 each repetition, nothing more once toggled off.
    #[test]
    fn hat_toggle() {
        let r = Run::new(&macro_profile());
        r.tap(HAT_TOGGLE);
        assert_eq!(until_axis_04(&r), [0.0, 0.1, 0.2, 0.3, 0.4]);
        r.tap(HAT_TOGGLE);
        assert_eq!(r.watch(1000, |r| r.axis(1)), [0.4]);
    }

    /// Mirrors `test_hat_hold`: +0.1 each repetition while held, nothing after release.
    #[test]
    fn hat_hold() {
        let r = Run::new(&macro_profile());
        r.press(HAT_HOLD);
        assert_eq!(until_axis_04(&r), [0.0, 0.1, 0.2, 0.3, 0.4]);
        r.release(HAT_HOLD);
        assert_eq!(r.watch(1000, |r| r.axis(1)), [0.4]);
    }

    /// Mirrors `test_preemptive_exclusive_pauses_and_resumes_macro`.
    #[test]
    fn preemptive_exclusive_pauses_and_resumes_macro() {
        let r = Run::new(&macro_profile());
        r.press(INTERRUPTIBLE);
        assert_eq!(r.axis(2), 0.1);
        // It runs at once, not after the running macro.
        r.press(PREEMPTIVE_EXCLUSIVE);
        assert_eq!(r.buttons(), [3]);
        // During its 0.3 s Pause the other sends nothing, though its 0.1 s delay passed.
        assert_eq!(r.watch(250, |r| r.axis(2)), [0.1]);
        assert_eq!(r.buttons(), [3]);
        // Once it ends, the interrupted one goes on.
        r.step(100);
        assert!(r.buttons().is_empty());
        assert_eq!(changes(0.1, &r.watch(200, |r| r.axis(2)))[..2], [0.1, 0.2]);
        r.release(INTERRUPTIBLE);
    }

    /// Mirrors `test_non_preemptive_exclusive_waits_for_running_macro`.
    #[test]
    fn non_preemptive_exclusive_waits_for_running_macro() {
        let r = Run::new(&macro_profile());
        r.press(INTERRUPTIBLE);
        assert_eq!(r.axis(2), 0.1);
        r.press(EXCLUSIVE_ONLY);
        let seen = changes(0.1, &r.watch(300, |r| r.axis(2)));
        assert_eq!(seen[..3], [0.1, 0.2, 0.3]);
        assert!(r.buttons().is_empty());
        // The running macro ends: the exclusive one runs (0.1 s Pause).
        r.release(INTERRUPTIBLE);
        assert_eq!(
            changes(vec![], &r.watch_buttons(500)),
            [vec![], vec![4], vec![]]
        );
    }

    // ---- test/behaviour/test_macro_scheduling.py (profiles/macro_scheduling.xml) ---

    const HOLD: u32 = 1;
    const TOGGLE: u32 = 2;
    const EXCLUSIVE: u32 = 3;
    const PREEMPTIVE: u32 = 4;
    const LONG_PAUSE: u32 = 5;
    const HOLD_AND_RELEASE: u32 = 6;
    const MAP_TO_K: u32 = 7;
    const BOTH_EDGES: u32 = 8;
    const EMPTY_THEN_MACRO: u32 = 9;
    const COUNT: u32 = 10;

    const PAUSE_MS: u64 = 300;
    const SOON_MS: u64 = 2000;
    const QUIET_MS: u64 = 800;

    fn pulse(b: u32, seconds: f64) -> [String; 3] {
        [button(b, true), pause(seconds), button(b, false)]
    }

    /// macro_scheduling.xml: repeat delays 5 s, Pauses 0.1-1.5 s, default delay 0.
    fn scheduling_profile() -> String {
        let single = Mac::default();
        let library = vec![
            Mac::repeat("Hold", 5.0).xml("hold", &pulse(21, 0.3)),
            Mac::repeat("Toggle", 5.0).xml("toggle", &pulse(22, 0.3)),
            Mac {
                exclusive: true,
                ..single
            }
            .xml("exclusive", &pulse(23, 0.3)),
            Mac {
                exclusive: true,
                preemptive: true,
                ..single
            }
            .xml("preemptive", &pulse(24, 0.1)),
            Mac::repeat("Hold", 5.0).xml("hold-26", &pulse(26, 0.3)),
            Mac {
                activation: "release",
                ..single
            }
            .xml("release-27", &[button(27, true)]),
            format!(
                "<action id=\"press-k\" type=\"press-k\">{}</action>",
                prop("string", "activation-mode", "both")
            ),
            Mac {
                activation: "both",
                ..Mac::repeat("Hold", 0.2)
            }
            .xml("both-edges", &[axis(5, 0.1, "relative")]),
            single.xml("empty", &[]),
            single.xml("macro-28", &[button(28, true)]),
            Mac {
                count: 1,
                ..Mac::repeat("Count", 5.0)
            }
            .xml("count", &[button(29, true)]),
            single.xml("long-pause", &pulse(30, 1.5)),
            root("r1", &["hold"]),
            root("r2", &["toggle"]),
            root("r3", &["exclusive"]),
            root("r4", &["preemptive"]),
            root("r5", &["long-pause"]),
            root("r6", &["hold-26", "release-27"]),
            root("r7", &["press-k"]),
            root("r8", &["both-edges"]),
            root("r9", &["empty", "macro-28"]),
            root("r10", &["count"]),
        ];
        profile(
            &[
                (HOLD, "r1"),
                (TOGGLE, "r2"),
                (EXCLUSIVE, "r3"),
                (PREEMPTIVE, "r4"),
                (LONG_PAUSE, "r5"),
                (HOLD_AND_RELEASE, "r6"),
                (MAP_TO_K, "r7"),
                (BOTH_EDGES, "r8"),
                (EMPTY_THEN_MACRO, "r9"),
                (COUNT, "r10"),
            ],
            &library,
            "0.0",
        )
    }

    /// `_runs_back_to_back`: the first run's release and the second's press come at the
    /// same program time, so the button reads down through both Pauses.
    fn runs_back_to_back(r: &Run, button: u32) {
        assert_eq!(r.watch_buttons(PAUSE_MS * 2 - 10), [vec![button]]);
        assert_eq!(r.watch_buttons(20), [vec![button], vec![]]);
    }

    /// Mirrors `test_hold_macro_restarts_after_release`: released and pressed again in
    /// the 5 s repeat delay, the delay ends and the new run starts at once (S147).
    #[test]
    fn hold_macro_restarts_after_release() {
        let r = Run::new(&scheduling_profile());
        r.press(HOLD);
        assert_eq!(r.watch_buttons(PAUSE_MS + 50), [vec![21], vec![]]);
        r.release(HOLD);
        r.press(HOLD);
        assert_eq!(r.watch_buttons(SOON_MS), [vec![21], vec![]]);
    }

    /// Mirrors `test_hold_macro_finishes_repetition_before_restarting`.
    #[test]
    fn hold_macro_finishes_repetition_before_restarting() {
        let r = Run::new(&scheduling_profile());
        r.press(HOLD);
        assert_eq!(r.buttons(), [21]);
        r.release(HOLD);
        r.press(HOLD);
        assert_eq!(r.buttons(), [21]);
        runs_back_to_back(&r, 21);
    }

    /// Mirrors `test_hold_macro_never_runs_during_exclusive_macro`.
    #[test]
    fn hold_macro_never_runs_during_exclusive_macro() {
        let r = Run::new(&scheduling_profile());
        r.press(EXCLUSIVE);
        assert_eq!(r.buttons(), [23]);
        r.press(HOLD);
        r.release(HOLD);
        assert_eq!(r.watch_buttons(PAUSE_MS + QUIET_MS), [vec![23], vec![]]);
    }

    /// Mirrors `test_hold_macro_runs_after_exclusive_macro`.
    #[test]
    fn hold_macro_runs_after_exclusive_macro() {
        let r = Run::new(&scheduling_profile());
        r.press(EXCLUSIVE);
        assert_eq!(r.buttons(), [23]);
        r.press(HOLD);
        assert_eq!(
            r.watch_buttons(PAUSE_MS * 2 + 50),
            [vec![23], vec![21], vec![]]
        );
    }

    /// Mirrors `test_toggle_macro_never_runs_during_exclusive_macro` (S148).
    #[test]
    fn toggle_macro_never_runs_during_exclusive_macro() {
        let r = Run::new(&scheduling_profile());
        r.press(EXCLUSIVE);
        assert_eq!(r.buttons(), [23]);
        r.tap(TOGGLE);
        r.tap(TOGGLE);
        assert_eq!(r.watch_buttons(PAUSE_MS + QUIET_MS), [vec![23], vec![]]);
    }

    /// Mirrors `test_toggle_macro_runs_after_exclusive_macro`.
    #[test]
    fn toggle_macro_runs_after_exclusive_macro() {
        let r = Run::new(&scheduling_profile());
        r.press(EXCLUSIVE);
        assert_eq!(r.buttons(), [23]);
        r.tap(TOGGLE);
        assert_eq!(
            r.watch_buttons(PAUSE_MS * 2 + 50),
            [vec![23], vec![22], vec![]]
        );
    }

    /// Mirrors `test_toggle_macro_restarts_after_toggling_off` (S147).
    #[test]
    fn toggle_macro_restarts_after_toggling_off() {
        let r = Run::new(&scheduling_profile());
        r.tap(TOGGLE);
        assert_eq!(r.watch_buttons(PAUSE_MS + 50), [vec![22], vec![]]);
        r.tap(TOGGLE);
        r.tap(TOGGLE);
        assert_eq!(r.watch_buttons(SOON_MS), [vec![22], vec![]]);
    }

    /// Mirrors `test_toggle_macro_finishes_repetition_before_restarting`.
    #[test]
    fn toggle_macro_finishes_repetition_before_restarting() {
        let r = Run::new(&scheduling_profile());
        r.tap(TOGGLE);
        assert_eq!(r.buttons(), [22]);
        r.tap(TOGGLE);
        r.tap(TOGGLE);
        runs_back_to_back(&r, 22);
    }

    /// Mirrors `test_release_macro_runs_in_parallel_with_hold_macro`.
    #[test]
    fn release_macro_runs_in_parallel_with_hold_macro() {
        let r = Run::new(&scheduling_profile());
        r.press(HOLD_AND_RELEASE);
        assert_eq!(r.buttons(), [26]);
        r.release(HOLD_AND_RELEASE);
        assert_eq!(r.buttons(), [26, 27]);
        assert_eq!(r.watch_buttons(PAUSE_MS + 50), [vec![26, 27], vec![27]]);
    }

    /// Mirrors `test_map_to_keyboard_runs_during_exclusive_macro` (S85), with a stand-in
    /// for Map to Keyboard.
    #[test]
    fn map_to_keyboard_runs_during_exclusive_macro() {
        let r = Run::new(&scheduling_profile());
        assert!(!r.k_down());
        r.press(EXCLUSIVE);
        assert_eq!(r.buttons(), [23]);
        r.press(MAP_TO_K);
        assert!(r.k_down());
        assert_eq!(r.buttons(), [23]);
        r.release(MAP_TO_K);
        assert!(!r.k_down());
    }

    /// Mirrors `test_hold_macro_activated_on_press_and_release_stops_on_release`.
    #[test]
    fn hold_macro_activated_on_press_and_release_stops_on_release() {
        let r = Run::new(&scheduling_profile());
        r.press(BOTH_EDGES);
        assert_eq!(r.axis(5), 0.1);
        r.release(BOTH_EDGES);
        assert_eq!(r.watch(QUIET_MS, |r| r.axis(5)), [0.1]);
    }

    /// Mirrors `test_empty_macro_does_not_block_next_macro`.
    #[test]
    fn empty_macro_does_not_block_next_macro() {
        let r = Run::new(&scheduling_profile());
        assert!(r.buttons().is_empty());
        r.press(EMPTY_THEN_MACRO);
        r.step(10);
        assert_eq!(r.buttons(), [28]);
    }

    /// Mirrors `test_macro_runs_twice_when_triggered_while_running`.
    #[test]
    fn macro_runs_twice_when_triggered_while_running() {
        let r = Run::new(&scheduling_profile());
        r.tap(EXCLUSIVE);
        r.tap(EXCLUSIVE);
        runs_back_to_back(&r, 23);
    }

    /// Mirrors `test_count_macro_restarts_after_finishing` (an xfail in Python, which
    /// reads only states): the writes show the second press. No repeat delay after the
    /// last count (S147).
    #[test]
    fn count_macro_restarts_after_finishing() {
        let r = Run::new(&scheduling_profile());
        r.tap(COUNT);
        assert_eq!(r.buttons(), [29]);
        assert_eq!(r.presses_of(29), 1);
        r.tap(COUNT);
        r.step(SOON_MS);
        assert_eq!(r.buttons(), [29]);
        assert_eq!(r.presses_of(29), 2);
    }

    /// Mirrors `test_macro_waits_for_exclusive_macro_after_preemptive_macro_ends` (S149).
    #[test]
    fn macro_waits_for_exclusive_macro_after_preemptive_macro_ends() {
        let r = Run::new(&scheduling_profile());
        r.press(EXCLUSIVE);
        assert_eq!(r.buttons(), [23]);
        r.press(PREEMPTIVE);
        assert_eq!(r.buttons(), [23, 24]);
        r.press(EMPTY_THEN_MACRO);
        // 28 comes as 23 goes up, at the same program time: never with 23.
        assert_eq!(
            r.watch_buttons(PAUSE_MS * 2),
            [vec![23, 24], vec![23], vec![28]]
        );
    }

    /// Mirrors `test_waiting_macro_is_dropped_on_profile_stop` (05 S92).
    #[test]
    fn waiting_macro_is_dropped_on_profile_stop() {
        let r = Run::new(&scheduling_profile());
        r.press(EXCLUSIVE);
        assert_eq!(r.buttons(), [23]);
        r.press(EMPTY_THEN_MACRO);
        r.stop();
        r.step(QUIET_MS);
        assert!(!r.buttons().contains(&28));
    }

    /// Mirrors `test_running_macro_ends_at_once_on_profile_stop` (05 S92).
    #[test]
    fn running_macro_ends_at_once_on_profile_stop() {
        let r = Run::new(&scheduling_profile());
        r.press(EXCLUSIVE);
        assert_eq!(r.buttons(), [23]);
        r.stop();
        let after = r.buttons();
        assert_eq!(r.watch_buttons(QUIET_MS), [after]);
    }

    /// Mirrors `test_running_macro_aborted_on_profile_stop`: Stop returns before the
    /// 1.5 s Pause is over (the only real time measured).
    #[test]
    fn running_macro_aborted_on_profile_stop() {
        let r = Run::new(&scheduling_profile());
        r.press(LONG_PAUSE);
        assert_eq!(r.buttons(), [30]);
        let real = SystemClock;
        let started = real.monotonic();
        r.stop();
        assert!(real.monotonic() - started < Duration::from_secs(1));
        let after = r.buttons();
        assert_eq!(r.watch_buttons(QUIET_MS), [after]);
    }

    /// `test_a_held_hold_macro_ignores_another_press` (test_macro_manager_b4.py): a
    /// second press while it is on is ignored.
    #[test]
    fn a_held_hold_macro_ignores_another_press() {
        let r = Run::new(&scheduling_profile());
        r.press(HOLD);
        r.press(HOLD);
        assert_eq!(r.presses_of(21), 1);
        assert_eq!(r.watch_buttons(PAUSE_MS + 50), [vec![21], vec![]]);
        r.release(HOLD);
        r.step(SOON_MS);
        assert_eq!(r.presses_of(21), 1);
    }

    // ---- Reading, the step kinds, and a failing step ---------------------------------

    /// Mirrors test/unit/test_action_macro.py `test_from_xml`.
    #[test]
    fn reads_the_unit_test_macro() {
        let text = include_str!("../../../../test/unit/xml/action_macro.xml");
        let start = text
            .find("<action id=\"8759f48d-8879-488a-9895-07503bf0dc0c\"")
            .unwrap();
        let end = start + text[start..].find("</action>").unwrap() + "</action>".len();
        let element = parse_element(&text[start..end]).unwrap();
        let data = MacroData::from_element(&element, &fake_keys()).unwrap();
        assert!(!data.is_exclusive);
        assert_eq!(data.repeat_mode, RepeatMode::Single);
        assert_eq!(data.repeat_count, 1);
        assert_eq!(data.repeat_delay, 0.1);
        assert_eq!(data.steps.len(), 10);
        assert!(data.problems.is_empty());
        assert_eq!(data.steps[1], Step::Pause(0.5));
        assert!(matches!(
            data.steps[0],
            Step::Joystick {
                input_type: InputType::JoystickButton,
                input_id: 2,
                value: StepValue::Button(true),
                ..
            }
        ));
    }

    /// 05 S117: an unknown or unreadable step is left out with its problem; the rest play.
    #[test]
    fn unknown_and_unreadable_steps_are_left_out() {
        let xml = Mac::default().xml(
            "m",
            &[
                "<macro-action type=\"teleport\"/>".to_owned(),
                vjoy("button", 1, &prop("bool", "value", "Maybe")),
                button(2, true),
            ],
        );
        let data = MacroData::from_element(&parse_element(&xml).unwrap(), &fake_keys()).unwrap();
        assert_eq!(
            data.steps,
            [Step::VJoy {
                vjoy_id: 1,
                input_type: InputType::JoystickButton,
                input_id: 2,
                value: StepValue::Button(true),
            }]
        );
        assert_eq!(
            data.problems[0],
            "Unknown step type 'teleport': kept as it was, does nothing."
        );
        assert!(data.problems[1].starts_with("This vjoy step can't be read ("));

        let r = Run::new(&profile(&[(1, "r")], &[xml, root("r", &["m"])], "0.0"));
        r.press(1);
        assert_eq!(r.buttons(), [2]);
    }

    /// A key step looks its key up at build (`KeyAction.from_xml` -> `key_from_code`): one
    /// Windows has no key for makes an unreadable step (left out with its problem), the rest
    /// still play, and the profile builds.
    #[test]
    fn a_key_step_with_an_unknown_key_is_left_out() {
        let key = |scan: &str| {
            format!(
                "<macro-action type=\"key\">{}{}{}</macro-action>",
                prop("int", "scan-code", scan),
                prop("bool", "is-extended", "False"),
                prop("bool", "is-pressed", "True")
            )
        };
        let unknown = crate::testkit::UNKNOWN_SCAN.to_string();
        let xml = Mac::default().xml("m", &[key("30"), key(&unknown)]);
        let data = MacroData::from_element(&parse_element(&xml).unwrap(), &fake_keys()).unwrap();
        assert_eq!(data.steps.len(), 1);
        assert_eq!(
            data.problems,
            ["This key step can't be read (Invalid scan code specified: (127, False)): kept as it was, does nothing."]
        );
        // The built-in keys need no layout at all.
        let none = KeyService::new(Arc::new(crate::testkit::FakeKeyLayout));
        let built_in = Mac::default().xml("m", &[key("59")]);
        let data = MacroData::from_element(&parse_element(&built_in).unwrap(), &none).unwrap();
        assert!(matches!(&data.steps[0], Step::Key { key, .. } if key.virtual_code == 0x70));
    }

    #[test]
    fn a_bad_repeat_mode_or_missing_property_fails_the_build() {
        for xml in [
            Mac::repeat("Forever", 0.1).xml("m", &[]),
            Mac::default()
                .xml("m", &[])
                .replace(&prop("bool", "is-exclusive", "False"), ""),
        ] {
            let p = read(&profile(&[(1, "r")], &[xml, root("r", &["m"])], "0.0")).unwrap();
            let mut factory = ActionFactory::new();
            register(&mut factory);
            assert!(Wiring::build(&p, &factory).is_err());
        }
        assert_eq!(RepeatMode::lookup("HOLD").unwrap(), RepeatMode::Hold);
    }

    #[test]
    fn the_default_delay_is_the_profiles_or_the_options() {
        let with = |settings: &str| {
            let xml = format!(
                "<profile version=\"16\"><inputs/><library/><settings>{settings}</settings>\
                 <modes><mode>Default</mode></modes></profile>"
            );
            default_delay(&read(&xml).unwrap(), 0.3)
        };
        assert_eq!(with("<macro-default-delay>0.2</macro-default-delay>"), 0.2);
        assert_eq!(
            with(
                "<macro-default-delay>0.2</macro-default-delay>\
                 <macro-delay-source>options</macro-delay-source>"
            ),
            0.3
        );
        assert_eq!(with(""), 0.3);
    }

    #[test]
    fn default_pauses_go_between_steps_that_are_not_pauses() {
        let k = Step::MouseMotion { dx: 1, dy: 0 };
        let spaced =
            with_default_pauses(&[k.clone(), k.clone(), Step::Pause(1.0), k.clone()], 0.05);
        assert_eq!(
            spaced,
            [k.clone(), Step::Pause(0.05), k.clone(), Step::Pause(1.0), k]
        );
    }

    /// Keys, mouse buttons, the wheel and motion, in order (default delay 0).
    #[test]
    fn key_and_mouse_steps_play_in_order() {
        let key = |pressed: bool| {
            format!(
                "<macro-action type=\"key\">{}{}{}</macro-action>",
                prop("int", "scan-code", "30"),
                prop("bool", "is-extended", "True"),
                prop("bool", "is-pressed", py_bool(pressed))
            )
        };
        let mouse = |name: &str, pressed: bool| {
            format!(
                "<macro-action type=\"mouse-button\">{}{}</macro-action>",
                prop("string", "button", name),
                prop("bool", "is-pressed", py_bool(pressed))
            )
        };
        let motion = format!(
            "<macro-action type=\"mouse-motion\">{}{}</macro-action>",
            prop("int", "dx", "5"),
            prop("int", "dy", "-3")
        );
        let m = Mac::default().xml(
            "m",
            &[
                key(true),
                mouse("Left", true),
                mouse("Left", false),
                mouse("Wheel Up", true),
                mouse("Wheel Down", true),
                motion,
                key(false),
            ],
        );
        let r = Run::new(&profile(&[(1, "r")], &[m, root("r", &["m"])], "0.0"));
        r.press(1);
        let a = Key {
            scan_code: 30,
            extended: true,
            // The key is looked up when the profile builds (the test layout's code).
            virtual_code: crate::testkit::FAKE_VK_BASE + (0xE0 << 8 | 30),
        };
        assert_eq!(
            r.rec.take(),
            [
                Write::Key(a, true),
                Write::MouseButton(MouseButton::Left, true),
                Write::MouseButton(MouseButton::Left, false),
                Write::MouseWheel(-1),
                Write::MouseWheel(1),
                Write::MouseMotion(5, -3),
                Write::Key(a, false),
            ]
        );
    }

    /// A joystick step is dispatched as that input's event: its bindings run.
    #[test]
    fn a_joystick_step_runs_the_bindings_of_its_input() {
        let step = format!(
            "<macro-action type=\"joystick\">{}{}{}{}</macro-action>",
            prop("uuid", "device-guid", STICK),
            prop("input_type", "input-type", "button"),
            prop("int", "input-id", "5"),
            prop("bool", "value", "True")
        );
        let library = [
            Mac::default().xml("m", &[step]),
            Mac::default().xml("v9", &[button(9, true)]),
            root("r1", &["m"]),
            root("r5", &["v9"]),
        ];
        let r = Run::new(&profile(&[(1, "r1"), (5, "r5")], &library, "0.0"));
        r.press(1);
        assert_eq!(r.buttons(), [9]);
    }

    /// A Logical Device step sets the control (relative: from its value) and sends it;
    /// a control the device lacks does nothing.
    #[test]
    fn a_logical_device_step_sets_and_sends_its_control() {
        let ld = |uid: &str, value: f64| {
            format!(
                "<macro-action type=\"logical-device\" uid=\"{uid}\">{}{}{}{}</macro-action>",
                prop("input_type", "input-type", "axis"),
                prop("int", "input-id", "1"),
                prop("float", "value", &value.to_string()),
                prop("axis_mode", "axis-mode", "relative")
            )
        };
        let library = [
            Mac::default().xml(
                "m",
                &[ld("ld-a1", 0.25), ld("ld-a1", 0.25), ld("gone", 0.5)],
            ),
            format!(
                "<action id=\"echo\" type=\"echo\">{}</action>",
                prop("string", "activation-mode", "press")
            ),
            root("r1", &["m"]),
            root("r-ld", &["echo"]),
        ];
        let xml = profile(&[(1, "r1")], &library, "0.0").replace(
            "</inputs>",
            &format!(
                "<input><device-id>{UUID_LOGICAL_DEVICE}</device-id>\
                 <input-type>axis</input-type><mode>Default</mode><input-id>1</input-id>\
                 <action-configuration><root-action>r-ld</root-action>\
                 <behavior>axis</behavior></action-configuration></input></inputs>"
            ),
        );
        let logical = LogicalDevice::new(vec![LogicalControl {
            input_type: InputType::JoystickAxis,
            id: 1,
            uid: "ld-a1".to_owned(),
        }]);
        let r = Run::build(&xml, logical.clone(), None);
        r.press(1);
        assert_eq!(
            logical.value(InputType::JoystickAxis, 1),
            Some(InputValue::Axis(0.5))
        );
        assert_eq!(
            r.rec.take(),
            [
                Write::VJoy(1, VJoyWrite::Axis(1, 0.25)),
                Write::VJoy(1, VJoyWrite::Axis(1, 0.5)),
            ]
        );
    }

    /// An OSC step plays the input the uid names, as the kind its row has (09 S159,
    /// gremlin/macro.py `OscAction.__call__`): an axis clamped to -1..1 by the host, a
    /// button pressed or not. A uid OSC's file lacks, or none chosen, is handed over as
    /// missing (the host traces it); the macro goes on.
    #[test]
    fn an_osc_step_plays_through_the_osc_runtime() {
        let osc_step = |uid: Option<&str>, kind: &str, value: &str| {
            let uid = uid.map(|u| format!(" uid=\"{u}\"")).unwrap_or_default();
            format!(
                "<macro-action type=\"osc\"{uid}>{}{}</macro-action>",
                prop("input_type", "input-type", kind),
                prop(
                    if kind == "axis" { "float" } else { "bool" },
                    "value",
                    value
                )
            )
        };
        let library = [
            Mac::default().xml(
                "m",
                &[
                    osc_step(Some("fire"), "button", "True"),
                    osc_step(Some("throttle"), "axis", "0.5"),
                    osc_step(Some("gone"), "button", "True"),
                    osc_step(None, "button", "False"),
                    osc_step(Some("fire"), "button", "False"),
                ],
            ),
            root("r1", &["m"]),
        ];
        let osc = crate::testkit::FakeOsc::with_rows(&[
            ("fire", InputType::JoystickButton, 1),
            ("throttle", InputType::JoystickAxis, 2),
        ]);
        let r = Run::with_osc(&profile(&[(1, "r1")], &library, "0.0"), osc.clone());
        r.press(1);
        assert_eq!(
            osc.calls(),
            [
                "button fire true",
                "axis throttle 0.5",
                "missing gone",
                "missing (none chosen)",
                "button fire false",
            ]
        );
    }

    struct Boom;

    impl KeySender for Boom {
        fn send_key(&mut self, _: Key, _: bool) {
            panic!("the key sender failed");
        }
    }

    /// test_macro_manager_b4.py `test_a_failing_step_ends_only_its_macro`.
    #[test]
    fn a_failing_step_ends_only_its_macro() {
        let key = format!(
            "<macro-action type=\"key\">{}{}{}</macro-action>",
            prop("int", "scan-code", "30"),
            prop("bool", "is-extended", "False"),
            prop("bool", "is-pressed", "True")
        );
        let library = [
            Mac::default().xml("fails", &[key, button(1, true)]),
            Mac::default().xml("other", &[button(2, true)]),
            root("r1", &["fails"]),
            root("r2", &["other"]),
        ];
        let r = Run::build(
            &profile(&[(1, "r1"), (2, "r2")], &library, "0.0"),
            LogicalDevice::default(),
            Some(Box::new(Boom)),
        );
        r.press(1);
        assert!(r.buttons().is_empty());
        // Not left running: it starts (and fails) again, and the others play.
        r.release(1);
        r.press(1);
        assert_eq!(r.presses_of(1), 0);
        r.press(2);
        assert_eq!(r.buttons(), [2]);
    }

    /// RUST-MACRO-DEFAULT-DELAY: with no delay in the profile the Run uses the Options
    /// value (`code_runner`: `effective_macro_delay()` -> `options_macro_delay()`), not a
    /// fixed 0.05.
    #[test]
    fn the_options_default_delay_spaces_the_steps() {
        let library = [
            Mac::default().xml("m", &[button(1, true), button(2, true)]),
            root("r", &["m"]),
        ];
        let xml = profile(&[(1, "r")], &library, "0.0")
            .replace("<macro-default-delay>0.0</macro-default-delay>", "");
        let r = Run::build_with_options(&xml, LogicalDevice::default(), None, 0.2);
        r.press(1);
        // 0.05 s (the old fixed value) is long past; the Options' 0.2 s is not.
        assert_eq!(r.watch_buttons(150).last().unwrap(), &[1]);
        assert_eq!(r.watch_buttons(100).last().unwrap(), &[1, 2]);
    }

    /// `_execute`'s finally (macro.py:337-342; test_audit3_run_stop.py
    /// `test_a_macro_ending_early_lets_go_of_its_own_keys`): a macro whose step fails
    /// while the Run goes on lets go of the keys it still holds at once, not at Stop.
    #[test]
    fn a_failing_macro_lets_go_of_its_keys_at_once() {
        struct FailOn31(Recorder);
        impl KeySender for FailOn31 {
            fn send_key(&mut self, key: Key, down: bool) {
                assert!(!(key.scan_code == 31 && down), "the key sender failed");
                self.0.send_key(key, down);
            }
        }
        let key = |scan: &str, pressed: &str| {
            format!(
                "<macro-action type=\"key\">{}{}{}</macro-action>",
                prop("int", "scan-code", scan),
                prop("bool", "is-extended", "False"),
                prop("bool", "is-pressed", pressed)
            )
        };
        let library = [
            Mac::default().xml("fails", &[key("30", "True"), key("31", "True")]),
            root("r", &["fails"]),
        ];
        let rec = Recorder::new();
        let r = Run::build(
            &profile(&[(1, "r")], &library, "0.0"),
            LogicalDevice::default(),
            Some(Box::new(FailOn31(rec.clone()))),
        );
        r.press(1);
        // Still running (no Stop): key 30 is already up again.
        assert_eq!(
            rec.writes()
                .iter()
                .filter_map(|w| match w {
                    Write::Key(k, down) => Some((k.scan_code, *down)),
                    _ => None,
                })
                .collect::<Vec<_>>(),
            [(30, true), (30, false)]
        );
    }

    thread_local! {
        static HANDLES: std::cell::RefCell<Vec<MacroHandle>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    fn keep_handle(ctx: &BuildContext<'_>) {
        let handle = macro_handle(ctx);
        HANDLES.with(|h| h.borrow_mut().push(handle));
    }

    /// RUST-MACRO-SHARED: one scheduler per wiring (Python's `MacroManager()` of a Run):
    /// build hooks and builders of one wiring share it, a second wiring built from the same
    /// profile has its own.
    #[test]
    fn each_wiring_has_its_own_scheduler() {
        let p = read(&profile(&[], &[], "0.0")).unwrap();
        let mut factory = ActionFactory::new();
        register(&mut factory);
        factory.on_build(keep_handle);
        factory.on_build(keep_handle);
        Wiring::build(&p, &factory).unwrap();
        Wiring::build(&p, &factory).unwrap();
        let handles = HANDLES.with(|h| std::mem::take(&mut *h.borrow_mut()));
        assert_eq!(handles.len(), 4);
        assert!(Arc::ptr_eq(&handles[0].0, &handles[1].0));
        assert!(Arc::ptr_eq(&handles[2].0, &handles[3].0));
        assert!(!Arc::ptr_eq(&handles[0].0, &handles[2].0));
    }
}
