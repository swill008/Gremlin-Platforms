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

use crate::props::{
    find as find_property, read_bool, read_float, read_int, read_named, read_string,
};
use gremlin_core::error::{ErrorText, GremlinError, Result};
use gremlin_core::event::{
    normalize_guid, Event, HatDirection, InputId, InputType, InputValue, Value, UUID_LOGICAL_DEVICE,
};
use gremlin_core::output::{Key, MouseButton, VJoyWrite};
use gremlin_core::profile_xml::{Element, Profile};
use gremlin_core::pyfloat::python_float;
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
            _ => Err(GremlinError::profile(format!(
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
                "Unknown step type '{other}'. The program kept it as it was, and it does nothing."
            ));
        }
    };
    step.map_err(|err| {
        // `{err}` is Python's `str(GremlinError)`: the message's `repr`.
        format!(
            "This {kind} step can't be read ({}). The program kept it as it was, and it does nothing.",
            gremlin_core::py_repr::str_repr(&err.to_string())
        )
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
        _ => return Err(GremlinError::gremlin("Invalid type in lookup".to_owned())),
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
                    return Err(GremlinError::gremlin(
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

fn read_u32(element: &Element, name: &str) -> Result<u32> {
    u32::try_from(read_int(element, name)?).map_err(|_| unlogged_range(name))
}

fn read_i32(element: &Element, name: &str) -> Result<i32> {
    i32::try_from(read_int(element, name)?).map_err(|_| unlogged_range(name))
}

fn unlogged_range(name: &str) -> GremlinError {
    // UNLOGGED: Rust-only range check; Python's `read_property` int has no range.
    GremlinError::Profile(ErrorText::unlogged(format!("'{name}' is out of range")))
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
        .and_then(|t| python_float(&t))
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

    /// `MacroManager.playing_threads`: the ids of the runs being played, that is running
    /// and not held behind a preemptive macro, of every macro of the wiring.
    pub fn playing(&self) -> Vec<u64> {
        lock(&self.0.state)
            .running
            .iter()
            .filter(|e| !matches!(e.phase, Phase::Held))
            .map(|e| e.id)
            .collect()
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
mod tests;
