// SPDX-License-Identifier: GPL-3.0-only

//! The wiring: the run-time bindings of a profile and the dispatch of one input event to
//! them. Python `gremlin/code_runner.py` (`CallbackObject`, the virtual buttons,
//! `_setup_profile`), `gremlin/event_handler.py` (`EventHandler`: lookup with mode
//! inheritance, pause, the pending table of spec 06 S38), `gremlin/mode_manager.py`
//! (the mode stack) and `gremlin/base_classes.py` (`AbstractFunctor`).
//!
//! Actions plug in through [`ActionFactory`]: one builder per action tag. The contract for
//! porting an action is `claude/plans/rust-action-contract.md`.
//!
//! Single-threaded: a [`Wiring`] lives on the input thread (06 S100).

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::panic::{self, AssertUnwindSafe};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::error::{GremlinError, Result};
use crate::event::{
    normalize_guid, AxisButtonDirection, Event, HatDirection, InputId, InputKey, InputType,
    InputValue, ModeType, Value, UUID_VIRTUAL,
};
use crate::log::panic_text;
use crate::output::Outputs;
use crate::profile_xml::{parse_py_float, Element, Profile};
use crate::run_scope::{ActionTimer, ActionTimerFn, AtStop, RunScope};
use crate::sync::lock;

/// How deep containers may nest before the build gives up (a library that loops).
pub const BUILD_DEPTH_LIMIT: usize = 64;

/// Logical Device sends one after another before the next is dropped (`logical_loop.MAX_HOPS`).
pub const MAX_HOPS: usize = 8;

// ---- The context an action runs with ----------------------------------------------------

/// What an action writes through while it runs: outputs, Run timers, requests and Logical
/// Device sends. Made by the wiring for each binding (and each due timer) on the input thread.
pub struct ActionContext<'a> {
    pub outputs: &'a mut Outputs,
    dispatch: &'a mut Dispatch,
    /// False for the timers fired at Stop: input is cut, their sends are dropped.
    live: bool,
}

impl<'a> ActionContext<'a> {
    fn new(outputs: &'a mut Outputs, dispatch: &'a mut Dispatch, live: bool) -> Self {
        Self {
            outputs,
            dispatch,
            live,
        }
    }

    /// Calls `f` on the input thread after `delay` (Python `run_scope.timer`); Stop cancels
    /// it, or runs it at once with [`AtStop::Fire`].
    pub fn timer<F>(&self, name: &str, delay: Duration, at_stop: AtStop, f: F) -> ActionTimer
    where
        F: FnOnce(&mut ActionContext<'_>) + Send + 'static,
    {
        self.dispatch.run_scope.timer(name, delay, at_stop, f)
    }

    pub fn run_scope(&self) -> &RunScope {
        &self.dispatch.run_scope
    }

    /// A mode or pause request, applied once the binding returns, or before its next
    /// Logical Device send.
    pub fn request(&self, request: Request) {
        self.dispatch.requests.push(request);
    }

    /// Sends `event` (a Logical Device input) into dispatch at once: its bindings run before
    /// this returns, as Python's emit on the input thread does (`modules/runtime.py`, 06
    /// S100); requests made so far are applied first. Leave `event.mode` empty for the
    /// current mode.
    pub fn send_logical(&mut self, mut event: Event) {
        if !self.live {
            return;
        }
        event.synthetic = true;
        self.dispatch.send_logical(self.outputs, event);
    }
}

// ---- Actions ---------------------------------------------------------------------------

/// A run-time action (Python `AbstractFunctor`).
pub trait Action: Send {
    /// Runs the action for one event. `value.current` may be changed for the actions after
    /// this one (Python passes the same `Value` on). True when the action acted; a parent
    /// still runs every child either way (`base_classes.py` `_process_event`, upstream
    /// e30732f8). Outputs, Run timers, requests and Logical Device sends go through `ctx`.
    fn process(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool;

    /// True while this action or a child still needs the event that ends the activation, so
    /// the binding stays pending across a mode change (06 S38; `AbstractFunctor.waits_for_end`).
    fn waits_for_end(&self) -> bool {
        false
    }

    /// Stops outputs that go on without input (relative axis motion); `AbstractFunctor.reset`.
    fn reset(&mut self) {}

    /// The action has `ActionProperty.AlwaysExecute` (it runs while paused: Pause / Resume).
    fn always_execute(&self) -> bool {
        false
    }
}

/// Children run in order with the same value (Python `RootFunctor`, `_process_event`).
#[derive(Default)]
pub struct ActionSequence {
    children: Vec<Box<dyn Action>>,
}

impl ActionSequence {
    pub fn new(children: Vec<Box<dyn Action>>) -> Self {
        Self { children }
    }

    pub fn children(&self) -> &[Box<dyn Action>] {
        &self.children
    }
}

impl Action for ActionSequence {
    fn process(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        let mut acted = false;
        for child in &mut self.children {
            if child.process(event, value, ctx) {
                acted = true;
            }
        }
        acted
    }

    fn waits_for_end(&self) -> bool {
        self.children.iter().any(|c| c.waits_for_end())
    }

    fn reset(&mut self) {
        for child in &mut self.children {
            child.reset();
        }
    }

    /// Any direct child (Python `CallbackObject.always_execute` reads the root's children).
    fn always_execute(&self) -> bool {
        self.children.iter().any(|c| c.always_execute())
    }
}

/// An action type this program does not know: kept in the file, does nothing at Run, its
/// children never run (Python `gremlin/unknown_action.py` `UnknownFunctor`).
pub struct UnknownAction {
    pub tag: String,
}

impl Action for UnknownAction {
    fn process(&mut self, _: &Event, _: &mut Value, _: &mut ActionContext<'_>) -> bool {
        false
    }
}

/// An action's activation mode (Python `ActionActivationMode`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActivationMode {
    Deactivated,
    Press,
    Release,
    Both,
    Disallowed,
}

impl ActivationMode {
    pub fn from_name(text: &str) -> Result<Self> {
        match text.trim() {
            "deactivated" => Ok(Self::Deactivated),
            "press" => Ok(Self::Press),
            "release" => Ok(Self::Release),
            "both" => Ok(Self::Both),
            "disallowed" => Ok(Self::Disallowed),
            other => Err(GremlinError::Gremlin(format!(
                "Invalid action activation mode: {other}"
            ))),
        }
    }
}

/// The value that ends an activation: a release (a press when inverted) or a hat centre;
/// never an axis (`base_classes.py` `_is_end_value`).
pub fn is_end_value(current: InputValue, inverted: bool) -> bool {
    match current {
        InputValue::Hat(direction) => direction == HatDirection::Center,
        InputValue::Axis(_) => false,
        InputValue::Button(pressed) => pressed == inverted,
    }
}

/// `AbstractFunctor._should_execute` and `_awaiting_end`: whether an action runs for a
/// value, and whether it is waiting for the ending event (06 S38, S38a).
#[derive(Clone, Copy, Debug)]
pub struct Activation {
    pub mode: ActivationMode,
    awaiting_end: bool,
}

impl Activation {
    pub fn new(mode: ActivationMode) -> Self {
        Self {
            mode,
            awaiting_end: false,
        }
    }

    /// From the action's `activation-mode` property.
    pub fn from_element(element: &Element) -> Result<Self> {
        let text = property_text(element, "activation-mode").ok_or_else(|| {
            GremlinError::Profile(format!(
                "Action {} has no activation-mode",
                element.attribute("id").unwrap_or("?")
            ))
        })?;
        Ok(Self::new(ActivationMode::from_name(&text)?))
    }

    /// A Foreign value runs only activation Both with the end value; a Native run that
    /// starts a press and release pair waits for the end. Disallowed is an error in Python
    /// (raised and logged); here it does not run.
    pub fn should_execute(&mut self, value: &Value, inverted: bool) -> bool {
        if value.mode_type() == ModeType::Foreign {
            let run = self.mode == ActivationMode::Both && is_end_value(value.current, inverted);
            if run {
                self.awaiting_end = false;
            }
            return run;
        }
        let run = match self.mode {
            ActivationMode::Both => true,
            ActivationMode::Deactivated | ActivationMode::Disallowed => false,
            ActivationMode::Press => is_pressed(value.current),
            ActivationMode::Release => !is_pressed(value.current),
        };
        if run {
            self.awaiting_end = self.mode == ActivationMode::Both
                && !matches!(value.current, InputValue::Axis(_))
                && !is_end_value(value.current, inverted);
        }
        run
    }

    pub fn awaiting_end(&self) -> bool {
        self.awaiting_end
    }
}

/// Python truthiness of `value.current` for Press / Release: an axis is true unless 0.0,
/// a hat unless centred.
fn is_pressed(current: InputValue) -> bool {
    match current {
        InputValue::Button(pressed) => pressed,
        InputValue::Axis(v) => v != 0.0,
        InputValue::Hat(direction) => direction != HatDirection::Center,
    }
}

/// The text of `<property><name>name</name><value>...</value></property>` of an action.
pub fn property_text(element: &Element, name: &str) -> Option<String> {
    element
        .elements()
        .filter(|e| e.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))
        .and_then(|p| p.child("value"))
        .map(|v| v.text().unwrap_or_default())
}

/// Every `action-id` below `element`, in file order (Python `util.read_action_ids`).
pub fn action_ids(element: &Element) -> Vec<String> {
    let mut ids = Vec::new();
    collect_ids(element, &mut ids);
    ids
}

fn collect_ids(element: &Element, ids: &mut Vec<String>) {
    for child in element.elements() {
        if child.tag == "action-id" {
            ids.push(child.text().unwrap_or_default().trim().to_owned());
        }
        collect_ids(child, ids);
    }
}

// ---- Building --------------------------------------------------------------------------

/// Builds one action from its library element. `Ok(None)`: the action is not finished and
/// is left out of the Run with one log line (05 Q3, `base_classes.is_unfinished`).
pub type ActionBuilder = fn(&Element, &BuildContext<'_>) -> Result<Option<Box<dyn Action>>>;

/// The action builders by tag (the `type` attribute). `root` is built in.
pub struct ActionFactory {
    builders: HashMap<String, ActionBuilder>,
}

impl Default for ActionFactory {
    fn default() -> Self {
        let mut factory = Self {
            builders: HashMap::new(),
        };
        factory.register("root", build_root);
        factory
    }
}

impl ActionFactory {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers (or replaces) the builder for `tag`.
    pub fn register(&mut self, tag: &str, builder: ActionBuilder) {
        self.builders.insert(tag.to_owned(), builder);
    }

    pub fn is_registered(&self, tag: &str) -> bool {
        self.builders.contains_key(tag)
    }
}

fn build_root(element: &Element, ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    // RootData._from_xml reads the ids of its first <actions> (action_plugins/root:86).
    let ids = element.child("actions").map(action_ids).unwrap_or_default();
    Ok(Some(Box::new(ActionSequence::new(ctx.build_ids(&ids)?))))
}

/// What a builder can reach while it builds: the profile, its children, the request queue.
pub struct BuildContext<'a> {
    profile: &'a Profile,
    factory: &'a ActionFactory,
    requests: Requests,
    place: String,
    depth: Cell<usize>,
}

impl BuildContext<'_> {
    pub fn profile(&self) -> &Profile {
        self.profile
    }

    /// A handle for asking the wiring to change mode or pause (Change Mode, Pause / Resume).
    pub fn requests(&self) -> Requests {
        self.requests.clone()
    }

    /// Builds an action element through its tag's builder; an unknown tag gives an
    /// [`UnknownAction`].
    pub fn build(&self, element: &Element) -> Result<Option<Box<dyn Action>>> {
        let tag = element.attribute("type").unwrap_or("unknown");
        let Some(builder) = self.factory.builders.get(tag) else {
            return Ok(Some(Box::new(UnknownAction {
                tag: tag.to_owned(),
            })));
        };
        let depth = self.depth.get();
        if depth >= BUILD_DEPTH_LIMIT {
            return Err(GremlinError::Profile(format!(
                "Actions on {} nest deeper than {BUILD_DEPTH_LIMIT}",
                self.place
            )));
        }
        self.depth.set(depth + 1);
        let built = builder(element, self);
        self.depth.set(depth);
        let built = built?;
        if built.is_none() {
            log::warn!(
                target: "system",
                "not finished: {tag} on {} (left out of the Run)",
                self.place
            );
        }
        Ok(built)
    }

    /// Builds the library action with this id.
    pub fn build_id(&self, id: &str) -> Result<Option<Box<dyn Action>>> {
        let element = self.profile.action(id).ok_or_else(|| {
            GremlinError::Profile(format!("{}: no library action {id}", self.place))
        })?;
        self.build(element)
    }

    /// Builds these library actions in order, leaving out unfinished ones.
    pub fn build_ids(&self, ids: &[String]) -> Result<Vec<Box<dyn Action>>> {
        let mut built = Vec::new();
        for id in ids {
            if let Some(action) = self.build_id(id)? {
                built.push(action);
            }
        }
        Ok(built)
    }
}

// ---- Requests from actions -------------------------------------------------------------

/// What an action asks of the wiring; applied right after the action's binding has run.
#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    SwitchMode(String),
    TemporaryMode(String),
    PreviousMode,
    UnwindMode,
    /// The end of a Temporary change: unwinds only while the current mode is this one and
    /// temporary (`ChangeModeFunctor._release_temporary_mode`).
    ReleaseTemporary(String),
    CycleModes(Vec<String>),
    Pause,
    Resume,
    ToggleActive,
}

/// A shared queue of [`Request`]s, cloned into actions at build time.
#[derive(Clone, Debug, Default)]
pub struct Requests(Arc<Mutex<Vec<Request>>>);

impl Requests {
    pub fn push(&self, request: Request) {
        lock(&self.0).push(request);
    }

    fn take(&self) -> Vec<Request> {
        std::mem::take(&mut *lock(&self.0))
    }
}

// ---- Modes -----------------------------------------------------------------------------

/// One entry of the mode stack (`mode_manager.Mode`); equal when all three fields are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mode {
    pub name: String,
    pub previous: Option<String>,
    pub is_temporary: bool,
}

impl Mode {
    pub fn new(name: &str, previous: Option<&str>) -> Self {
        Self {
            name: name.to_owned(),
            previous: previous.map(str::to_owned),
            is_temporary: false,
        }
    }
}

/// The option "action / change-mode / resolution-mode": where a mode loop goes back to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ResolutionMode {
    #[default]
    Oldest,
    Newest,
}

/// The mode history (`mode_manager.ModeManager`). Each change returns true when Python
/// emits `mode_changed`.
#[derive(Clone, Debug)]
pub struct ModeStack {
    stack: Vec<Mode>,
    known: HashSet<String>,
    pub resolution: ResolutionMode,
}

impl ModeStack {
    /// `known`: the running profile's modes; a switch to any other is refused.
    pub fn new(known: HashSet<String>) -> Self {
        Self {
            stack: vec![Mode::new("Invalid", None)],
            known,
            resolution: ResolutionMode::default(),
        }
    }

    pub fn current(&self) -> &str {
        self.stack.last().map_or("Invalid", |m| m.name.as_str())
    }

    pub fn stack(&self) -> &[Mode] {
        &self.stack
    }

    /// A Run starts in `name` on a fresh stack (06 Q3, R3).
    pub fn start_run(&mut self, name: &str) -> bool {
        self.stack = vec![Mode::new(name, None)];
        true
    }

    /// At Stop temporary modes end, and the history with them.
    pub fn end_run(&mut self) -> bool {
        let before = self.current().to_owned();
        let name = self
            .stack
            .iter()
            .rev()
            .find(|m| !m.is_temporary)
            .map_or(before.clone(), |m| m.name.clone());
        self.stack = vec![Mode::new(&name, None)];
        name != before
    }

    pub fn cycle(&mut self, modes: &[String]) -> bool {
        if modes.is_empty() {
            return false;
        }
        let current = self.current().to_owned();
        let target = next_in_cycle(modes, &current, &self.known);
        if target == current {
            return false;
        }
        self.switch_to(Mode::new(&target, Some(&current)))
    }

    /// Swaps the two top modes.
    pub fn previous(&mut self) -> bool {
        let n = self.stack.len();
        if n < 2 {
            return false;
        }
        self.stack.swap(n - 1, n - 2);
        true
    }

    /// Unwinds when the current mode is `name` and temporary; otherwise nothing.
    pub fn release_temporary(&mut self, name: &str) -> bool {
        match self.stack.last() {
            Some(top) if top.name == name && top.is_temporary => self.unwind(),
            _ => false,
        }
    }

    /// Drops the top mode.
    pub fn unwind(&mut self) -> bool {
        if self.stack.len() < 2 {
            return false;
        }
        self.stack.pop();
        true
    }

    pub fn switch_to(&mut self, mode: Mode) -> bool {
        if !self.known.is_empty() && !self.known.contains(&mode.name) {
            log::warn!(
                target: "system",
                "Mode '{}' is not in the profile: the mode was not changed.",
                mode.name
            );
            return false;
        }
        let mut stack = self.stack.clone();
        if let Some(idx) = stack.iter().position(|m| *m == mode) {
            match (mode.is_temporary, self.resolution) {
                (_, ResolutionMode::Oldest) => stack.truncate(idx),
                (false, ResolutionMode::Newest) => {
                    stack.drain(..=idx);
                }
                (true, ResolutionMode::Newest) => {
                    let mut idx2 = idx;
                    while idx2 > 0 && stack[idx2].is_temporary {
                        idx2 -= 1;
                    }
                    stack = stack[idx2..]
                        .iter()
                        .filter(|m| **m != mode)
                        .cloned()
                        .collect();
                    for i in 1..stack.len() {
                        let name = stack[i - 1].name.clone();
                        if stack[i].previous.as_deref() != Some(name.as_str()) {
                            stack[i].previous = Some(name);
                        }
                    }
                }
            }
        }
        stack.push(mode);
        self.stack = stack;
        true
    }

    pub fn temporary(&mut self, mut mode: Mode) -> bool {
        mode.is_temporary = true;
        self.switch_to(mode)
    }
}

/// `ModeSequence.next(current, known)`: the mode after `current` (the first when it is not
/// in the list), stepping over modes the profile no longer has.
fn next_in_cycle(modes: &[String], current: &str, known: &HashSet<String>) -> String {
    let len = modes.len();
    let mut idx = modes
        .iter()
        .position(|m| m == current)
        .map_or(0, |i| (i + 1) % len);
    if !known.is_empty() {
        for _ in 0..len {
            if known.contains(&modes[idx]) {
                break;
            }
            idx = (idx + 1) % len;
        }
    }
    modes[idx].clone()
}

// ---- Buttons made from an axis range or hat directions -----------------------------------

/// The up/down state of a virtual button (`code_runner.VirtualButton._fsm`).
#[derive(Clone, Copy, Debug, Default)]
struct ButtonState {
    down: bool,
}

impl ButtonState {
    fn press(&mut self) -> bool {
        !std::mem::replace(&mut self.down, true)
    }

    fn release(&mut self) -> bool {
        std::mem::replace(&mut self.down, false)
    }
}

/// An axis range as a button (06 S39; `code_runner.VirtualAxisButton`).
#[derive(Clone, Debug)]
pub struct VirtualAxisButton {
    lower_limit: f64,
    upper_limit: f64,
    direction: AxisButtonDirection,
    last_value: Option<f64>,
    held_from_start: bool,
    state: ButtonState,
}

impl VirtualAxisButton {
    pub fn new(lower_limit: f64, upper_limit: f64, direction: AxisButtonDirection) -> Self {
        Self {
            lower_limit,
            upper_limit,
            direction,
            last_value: None,
            held_from_start: false,
            state: ButtonState::default(),
        }
    }

    /// The button states this axis value sends, in order.
    pub fn update(&mut self, value: f64) -> Vec<bool> {
        let inside = self.lower_limit <= value && value <= self.upper_limit;
        let Some(last) = self.last_value.replace(value) else {
            // First value of the Run: nothing is sent, inside or not.
            self.held_from_start = inside;
            return Vec::new();
        };
        let moved = if last < value {
            AxisButtonDirection::Below
        } else if last > value {
            AxisButtonDirection::Above
        } else {
            AxisButtonDirection::Anywhere
        };
        let valid_direction =
            moved == self.direction || self.direction == AxisButtonDirection::Anywhere;
        let jumped = (last < self.lower_limit && value > self.upper_limit)
            || (last > self.upper_limit && value < self.lower_limit);
        if jumped {
            if !valid_direction {
                return Vec::new();
            }
            self.state.press();
            self.state.release();
            return vec![true, false];
        }
        if self.held_from_start {
            if !inside {
                self.held_from_start = false;
            }
            return Vec::new();
        }
        if inside && valid_direction {
            return if self.state.press() {
                vec![true]
            } else {
                Vec::new()
            };
        }
        if inside {
            return Vec::new();
        }
        if self.state.release() {
            vec![false]
        } else {
            Vec::new()
        }
    }
}

/// Hat directions as a button (`code_runner.VirtualHatButton`).
#[derive(Clone, Debug)]
pub struct VirtualHatButton {
    directions: Vec<HatDirection>,
    state: ButtonState,
}

impl VirtualHatButton {
    pub fn new(mut directions: Vec<HatDirection>) -> Self {
        // profile.VirtualHatButton keeps list(set(directions)).
        let mut seen = HashSet::new();
        directions.retain(|d| seen.insert(*d));
        Self {
            directions,
            state: ButtonState::default(),
        }
    }

    pub fn update(&mut self, value: Option<HatDirection>) -> Vec<bool> {
        let pressed = value.is_some_and(|d| self.directions.contains(&d));
        let changed = if pressed {
            self.state.press()
        } else {
            self.state.release()
        };
        if changed {
            vec![pressed]
        } else {
            Vec::new()
        }
    }
}

/// A virtual button of either kind.
#[derive(Clone, Debug)]
pub enum VirtualButton {
    Axis(VirtualAxisButton),
    Hat(VirtualHatButton),
}

impl VirtualButton {
    /// From a binding's `<virtual-button>` (`profile.VirtualAxisButton/VirtualHatButton.from_xml`).
    pub fn from_element(input_type: InputType, element: &Element) -> Result<Self> {
        let text = |tag: &str| {
            element
                .child(tag)
                .and_then(Element::text)
                .ok_or_else(|| GremlinError::Profile(format!("<virtual-button> has no <{tag}>")))
        };
        let float = |tag: &str| -> Result<f64> {
            let t = text(tag)?;
            parse_py_float(&t)
                .ok_or_else(|| GremlinError::Profile(format!("<{tag}> '{t}' is not a number")))
        };
        match input_type {
            InputType::JoystickAxis => Ok(Self::Axis(VirtualAxisButton::new(
                float("lower-limit")?,
                float("upper-limit")?,
                AxisButtonDirection::from_name(&text("axis-button-direction")?)
                    .map_err(|e| GremlinError::Profile(e.to_string()))?,
            ))),
            InputType::JoystickHat => {
                let directions = element
                    .elements()
                    .filter(|e| e.tag == "hat-direction")
                    .map(|e| HatDirection::from_name(&e.text().unwrap_or_default()))
                    .collect::<Result<Vec<_>>>()
                    .map_err(|e| GremlinError::Profile(e.to_string()))?;
                Ok(Self::Hat(VirtualHatButton::new(directions)))
            }
            other => Err(GremlinError::Profile(format!(
                "A {} input has no virtual button",
                other.name()
            ))),
        }
    }

    fn update(&mut self, event: &Event) -> Vec<bool> {
        match self {
            Self::Axis(button) => button.update(match event.value {
                InputValue::Axis(v) => v,
                _ => 0.0,
            }),
            Self::Hat(button) => button.update(match event.value {
                InputValue::Hat(d) => Some(d),
                _ => None,
            }),
        }
    }

    fn is_down(&self) -> bool {
        match self {
            Self::Axis(b) => b.state.down,
            Self::Hat(b) => b.state.down,
        }
    }
}

// ---- The wiring ------------------------------------------------------------------------

enum CallbackKind {
    /// A binding's root action (`CallbackObject._physical_event_setup`).
    Actions(Box<dyn Action>),
    /// An axis or hat used as a button: sends button events to the virtual input that
    /// carries the actions (`VirtualButtonFunctor`).
    Virtual {
        button: VirtualButton,
        template: Event,
    },
}

/// One binding at run time (`CallbackObject`).
struct Callback {
    /// Taken out while the binding runs, so a Logical Device send can dispatch meanwhile.
    kind: Option<CallbackKind>,
    always_execute: bool,
}

impl Callback {
    fn waits_for_end(&self) -> bool {
        match &self.kind {
            Some(CallbackKind::Actions(root)) => root.waits_for_end(),
            Some(CallbackKind::Virtual { button, .. }) => button.is_down(),
            None => false,
        }
    }
}

/// A binding reached by a Logical Device send while it is still running (a loop back to
/// itself). Python runs it again inside itself; here it runs right after it returns.
struct Reentry {
    cb: usize,
    event: Event,
    mode_type: ModeType,
    mode: String,
    depth: usize,
}

type Table = HashMap<String, HashMap<InputKey, usize>>;

/// A profile's bindings at run time and the dispatch of input events to them.
pub struct Wiring {
    dispatch: Dispatch,
    outputs: Outputs,
}

/// Everything but the outputs, so an action's context can hold both at once.
struct Dispatch {
    callbacks: Vec<Callback>,
    /// Callback lists; a mode that inherits an input shares its parent's list.
    lists: Vec<Vec<usize>>,
    /// Mode -> input -> list, after inheritance (`EventHandler.callbacks`).
    lookup: Table,
    modes: ModeStack,
    active: bool,
    /// Per input, the bindings waiting for the ending event, with their mode (06 S38).
    pending: HashMap<InputKey, Vec<(String, usize)>>,
    requests: Requests,
    mode_changes: Vec<String>,
    run_scope: RunScope,
    /// Logical Device sends under way, one inside another (the loop guard's hops).
    ld_depth: usize,
    ld_loop_told: bool,
    reentered: Vec<Reentry>,
}

impl Wiring {
    /// Builds every binding of `profile` (`CodeRunner._setup_profile`) and the lookup with
    /// mode inheritance (`EventHandler.build_event_lookup`).
    pub fn build(profile: &Profile, factory: &ActionFactory) -> Result<Self> {
        let requests = Requests::default();
        let mut callbacks = Vec::new();
        let mut lists: Vec<Vec<usize>> = Vec::new();
        let mut own: Table = HashMap::new();
        let mut next_virtual = 1u32;
        let mut add = |callbacks: &mut Vec<Callback>, mode: &str, key: InputKey, cb: Callback| {
            callbacks.push(cb);
            let index = callbacks.len() - 1;
            let modes = own.entry(mode.to_owned()).or_default();
            match modes.get(&key) {
                Some(&list) => lists[list].push(index),
                None => {
                    lists.push(vec![index]);
                    modes.insert(key, lists.len() - 1);
                }
            }
        };
        for input in &profile.inputs {
            let input_type = InputType::from_name(&input.input_type).map_err(|_| {
                GremlinError::Profile(format!("Bad input type {}", input.input_type))
            })?;
            let identifier = InputId::parse(input_type, &input.input_id)?;
            let device_guid = normalize_guid(&input.device_id);
            let place = describe_input(profile, &device_guid, input_type, identifier, &input.mode);
            let key = InputKey {
                device_guid: device_guid.clone(),
                input_type,
                identifier,
            };
            for binding in &input.bindings {
                let ctx = BuildContext {
                    profile,
                    factory,
                    requests: requests.clone(),
                    place: place.clone(),
                    depth: Cell::new(0),
                };
                let root = ctx
                    .build_id(&binding.root_action)?
                    .unwrap_or_else(|| Box::new(ActionSequence::default()));
                let always_execute = root.always_execute();
                match &binding.virtual_button {
                    Some(element) => {
                        let button = VirtualButton::from_element(input_type, element)?;
                        let identifier = InputId::Index(next_virtual);
                        next_virtual += 1;
                        let mut template = Event::new(
                            InputType::VirtualButton,
                            identifier,
                            UUID_VIRTUAL,
                            InputValue::Button(false),
                        );
                        template.mode = input.mode.clone();
                        let virtual_key = template.key();
                        add(
                            &mut callbacks,
                            &input.mode,
                            virtual_key,
                            Callback {
                                kind: Some(CallbackKind::Actions(root)),
                                always_execute,
                            },
                        );
                        add(
                            &mut callbacks,
                            &input.mode,
                            key.clone(),
                            Callback {
                                kind: Some(CallbackKind::Virtual { button, template }),
                                always_execute,
                            },
                        );
                    }
                    None => add(
                        &mut callbacks,
                        &input.mode,
                        key.clone(),
                        Callback {
                            kind: Some(CallbackKind::Actions(root)),
                            always_execute,
                        },
                    ),
                }
            }
        }

        let mut lookup = own.clone();
        for mode in &profile.modes {
            let chain = profile.mode_chain(&mode.name);
            let entry = lookup.entry(mode.name.clone()).or_default();
            for ancestor in chain.iter().skip(1) {
                if let Some(inherited) = own.get(*ancestor) {
                    for (key, list) in inherited {
                        entry.entry(key.clone()).or_insert(*list);
                    }
                }
            }
        }
        let known = profile.modes.iter().map(|m| m.name.clone()).collect();
        Ok(Self {
            dispatch: Dispatch {
                callbacks,
                lists,
                lookup,
                modes: ModeStack::new(known),
                active: true,
                pending: HashMap::new(),
                requests,
                mode_changes: Vec::new(),
                run_scope: RunScope::new(),
                ld_depth: 0,
                ld_loop_told: false,
                reentered: Vec::new(),
            },
            outputs: Outputs::default(),
        })
    }

    /// Run start in `mode`: a fresh mode stack, nothing pending.
    pub fn start(&mut self, mode: &str) {
        let d = &mut self.dispatch;
        d.pending.clear();
        d.reentered.clear();
        d.requests.take();
        d.ld_loop_told = false;
        d.run_scope.begin();
        self.outputs.set_running(true);
        if d.modes.start_run(mode) {
            d.mode_changes.push(mode.to_owned());
        }
    }

    /// Stop (`run_scope.stop` stages): nothing pending, Run timers cancelled and the
    /// fire-at-Stop ones run, every action reset, held keys and buttons released, temporary
    /// modes end. What the fired timers request or send to the Logical Device is dropped
    /// (input is already cut).
    pub fn stop(&mut self) {
        let d = &mut self.dispatch;
        d.pending.clear();
        for f in d.run_scope.stop() {
            d.run_timer(&mut self.outputs, f, false);
        }
        d.requests.take();
        d.reentered.clear();
        for cb in &mut d.callbacks {
            if let Some(CallbackKind::Actions(root)) = &mut cb.kind {
                root.reset();
            }
        }
        self.outputs.release_held();
        self.outputs.set_running(false);
        if d.modes.end_run() {
            d.mode_changes.push(d.modes.current().to_owned());
        }
    }

    /// The outputs actions write to (the app sets the real ones before the Run).
    pub fn set_outputs(&mut self, outputs: Outputs) {
        self.outputs = outputs;
    }

    pub fn outputs(&self) -> &Outputs {
        &self.outputs
    }

    /// The Run's timers; the app sets its host and runner.
    pub fn run_scope(&self) -> &RunScope {
        &self.dispatch.run_scope
    }

    /// Runs the Run timers that are due, in the order they fell due; each one's requests
    /// follow it, as a binding's do, and its Logical Device sends run inside it. Call on the
    /// input thread.
    pub fn run_due_timers(&mut self) {
        let d = &mut self.dispatch;
        for f in d.run_scope.take_due() {
            d.run_timer(&mut self.outputs, f, true);
            d.apply_requests();
        }
    }

    pub fn modes(&self) -> &ModeStack {
        &self.dispatch.modes
    }

    pub fn modes_mut(&mut self) -> &mut ModeStack {
        &mut self.dispatch.modes
    }

    pub fn current_mode(&self) -> &str {
        self.dispatch.modes.current()
    }

    /// The handle actions push requests into.
    pub fn requests(&self) -> Requests {
        self.dispatch.requests.clone()
    }

    /// The modes changed to since the last call, in order (Python `mode_changed`).
    pub fn drain_mode_changes(&mut self) -> Vec<String> {
        std::mem::take(&mut self.dispatch.mode_changes)
    }

    pub fn is_active(&self) -> bool {
        self.dispatch.active
    }

    /// Pause (false) or resume (true): while paused only always-execute bindings run.
    pub fn set_active(&mut self, active: bool) {
        self.dispatch.active = active;
    }

    /// Whether both modes route `key` to the same binding (06 S88, `is_same_binding`).
    pub fn is_same_binding(&self, key: &InputKey, old_mode: &str, new_mode: &str) -> bool {
        let lookup = &self.dispatch.lookup;
        let list = |mode: &str| lookup.get(mode).and_then(|t| t.get(key)).copied();
        matches!((list(old_mode), list(new_mode)), (Some(a), Some(b)) if a == b)
    }

    /// Applies one request now (as an action's request is after its binding runs).
    pub fn apply(&mut self, request: Request) {
        self.dispatch.apply(request);
    }

    /// Dispatches one event (`EventHandler.process_event`): the pending bindings of an
    /// earlier mode get it first as Foreign, then the current mode's bindings as Native.
    pub fn process_event(&mut self, event: Event) {
        self.dispatch.process_event(&mut self.outputs, event);
    }
}

impl Dispatch {
    /// Runs one timer function; a panic is logged.
    fn run_timer(&mut self, outputs: &mut Outputs, f: ActionTimerFn, live: bool) {
        let depth = self.ld_depth;
        let outcome = {
            let mut ctx = ActionContext::new(outputs, self, live);
            panic::catch_unwind(AssertUnwindSafe(|| f(&mut ctx)))
        };
        self.ld_depth = depth;
        if let Err(payload) = outcome {
            let text = panic_text(&*payload);
            log::error!(target: "system", "A timer failed: {text}");
        }
    }

    /// One Logical Device send, dispatched at once; past [`MAX_HOPS`] nested sends it is
    /// dropped, told once per Run (06 S94).
    fn send_logical(&mut self, outputs: &mut Outputs, event: Event) {
        if self.ld_depth >= MAX_HOPS {
            if !self.ld_loop_told {
                self.ld_loop_told = true;
                log::warn!(
                    target: "user",
                    "Logical Device: a loop between controls was stopped ({event})"
                );
            }
            return;
        }
        // Python's Change Mode and Pause act at once, so they hold for the sent event.
        self.apply_requests();
        self.ld_depth += 1;
        self.process_event(outputs, event);
        self.ld_depth -= 1;
    }

    fn apply(&mut self, request: Request) {
        let current = self.modes.current().to_owned();
        let changed = match request {
            Request::SwitchMode(name) => self.modes.switch_to(Mode::new(&name, Some(&current))),
            Request::TemporaryMode(name) => self.modes.temporary(Mode::new(&name, Some(&current))),
            Request::PreviousMode => self.modes.previous(),
            Request::UnwindMode => self.modes.unwind(),
            Request::ReleaseTemporary(name) => self.modes.release_temporary(&name),
            Request::CycleModes(modes) => self.modes.cycle(&modes),
            Request::Pause => {
                self.active = false;
                false
            }
            Request::Resume => {
                self.active = true;
                false
            }
            Request::ToggleActive => {
                self.active = !self.active;
                false
            }
        };
        if changed {
            self.mode_changes.push(self.modes.current().to_owned());
        }
    }

    fn apply_requests(&mut self) {
        for request in self.requests.take() {
            self.apply(request);
        }
    }

    fn process_event(&mut self, outputs: &mut Outputs, mut event: Event) {
        let current = self.modes.current();
        // A virtual button of the press mode reaches the current mode (06 S38d).
        if event.mode.is_empty()
            || (event.event_type == InputType::VirtualButton && event.mode != current)
        {
            event.mode = current.to_owned();
        }
        let natives = self.matching(&event);
        self.run_callbacks(outputs, &event, &natives);
    }

    fn matching(&self, event: &Event) -> Vec<usize> {
        let Some(&list) = self
            .lookup
            .get(&event.mode)
            .and_then(|table| table.get(&event.key()))
        else {
            return Vec::new();
        };
        self.lists[list]
            .iter()
            .copied()
            .filter(|&cb| self.active || self.callbacks[cb].always_execute)
            .collect()
    }

    fn run_callbacks(&mut self, outputs: &mut Outputs, event: &Event, natives: &[usize]) {
        let key = event.key();
        let mut still = Vec::new();
        for (mode, cb) in self.pending.remove(&key).unwrap_or_default() {
            if natives.contains(&cb) {
                continue;
            }
            if !self.active && !self.callbacks[cb].always_execute {
                still.push((mode, cb));
                continue;
            }
            match self.call(outputs, cb, event, ModeType::Foreign, &mode) {
                Ok(true) => {
                    if self.callbacks[cb].waits_for_end() {
                        still.push((mode, cb));
                    }
                }
                // Re-entered: noted as waiting when it runs.
                Ok(false) => {}
                Err(text) => {
                    log::error!(target: "system", "A release action for {event} failed: {text}");
                }
            }
        }
        for &cb in natives {
            match self.call(outputs, cb, event, ModeType::Native, &event.mode) {
                Ok(true) => {
                    if self.callbacks[cb].waits_for_end() {
                        still.push((event.mode.clone(), cb));
                    }
                }
                Ok(false) => {}
                Err(text) => {
                    // One failing binding doesn't stop the others.
                    log::error!(target: "system", "An action for {event} failed: {text}");
                }
            }
        }
        if !still.is_empty() {
            self.pending.insert(key, still);
        }
    }

    /// Runs one binding (`CallbackObject.__call__`); a panic is caught and returned. False
    /// when the binding is running already: it gets the event right after it returns.
    fn call(
        &mut self,
        outputs: &mut Outputs,
        cb: usize,
        event: &Event,
        mode_type: ModeType,
        mode: &str,
    ) -> std::result::Result<bool, String> {
        let Some(mut kind) = self.callbacks[cb].kind.take() else {
            self.reentered.push(Reentry {
                cb,
                event: event.clone(),
                mode_type,
                mode: mode.to_owned(),
                depth: self.ld_depth,
            });
            return Ok(false);
        };
        let mut event = event.clone();
        if mode_type == ModeType::Foreign && event.event_type == InputType::JoystickHat {
            // The press mode's binding is centred (06 S38c).
            event.value = InputValue::Hat(HatDirection::Center);
        }
        let depth = self.ld_depth;
        let outcome = {
            let mut ctx = ActionContext::new(outputs, self, true);
            panic::catch_unwind(AssertUnwindSafe(|| match &mut kind {
                CallbackKind::Actions(root) => {
                    let mut value = Value::new(generate_value(&event)?, mode_type);
                    // Logical Device sends run inside, before the next action.
                    root.process(&event, &mut value, &mut ctx);
                    Ok(Vec::new())
                }
                CallbackKind::Virtual { button, template } => {
                    let mut states = button.update(&event);
                    if mode_type == ModeType::Foreign {
                        // From the press mode only the release goes on (06 S38a, S38d).
                        states.retain(|pressed| !pressed);
                    }
                    Ok(states
                        .into_iter()
                        .map(|pressed| {
                            let mut e = template.clone();
                            e.value = InputValue::Button(pressed);
                            e
                        })
                        .collect())
                }
            }))
        };
        self.ld_depth = depth;
        self.callbacks[cb].kind = Some(kind);
        let result = match outcome {
            Ok(Ok(emitted)) => {
                self.apply_requests();
                for virtual_event in emitted {
                    self.process_event(outputs, virtual_event);
                }
                Ok(true)
            }
            Ok(Err(text)) => Err(text),
            Err(payload) => Err(panic_text(&*payload)),
        };
        self.run_reentries(outputs, cb);
        result
    }

    /// Runs what reached `cb` while it ran, in order, each at the hop depth it was sent at.
    fn run_reentries(&mut self, outputs: &mut Outputs, cb: usize) {
        while let Some(pos) = self.reentered.iter().position(|r| r.cb == cb) {
            let r = self.reentered.remove(pos);
            let depth = std::mem::replace(&mut self.ld_depth, r.depth);
            match self.call(outputs, cb, &r.event, r.mode_type, &r.mode) {
                Ok(_) => {
                    if self.callbacks[cb].waits_for_end() {
                        let waiting = self.pending.entry(r.event.key()).or_default();
                        if !waiting.iter().any(|(m, c)| *c == cb && *m == r.mode) {
                            waiting.push((r.mode, cb));
                        }
                    }
                }
                Err(text) => {
                    log::error!(target: "system", "An action for {} failed: {text}", r.event);
                }
            }
            self.ld_depth = depth;
        }
    }
}

/// `CallbackObject._generate_values`: axis and hat give their value, buttons and keys their
/// pressed state; anything else is an error.
fn generate_value(event: &Event) -> std::result::Result<InputValue, String> {
    match event.event_type {
        InputType::JoystickAxis
        | InputType::JoystickHat
        | InputType::JoystickButton
        | InputType::Keyboard
        | InputType::VirtualButton => Ok(event.value),
        InputType::Mouse | InputType::Invalid => Err("Invalid event type".into()),
    }
}

/// "<device> <type> <id> (<mode>)" for the log (`code_runner._where`).
fn describe_input(
    profile: &Profile,
    device_guid: &str,
    input_type: InputType,
    identifier: InputId,
    mode: &str,
) -> String {
    let device = profile
        .devices
        .iter()
        .find(|d| normalize_guid(&d.device_id) == device_guid)
        .map_or(device_guid, |d| d.device_name.as_str());
    format!("{device} {} {identifier} ({mode})", input_type.name())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile_xml::read;
    use std::cell::RefCell;

    const STICK: &str = "11111111-1111-4111-8111-111111111111";

    thread_local! {
        static SEEN: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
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
        assert_eq!(w.drain_mode_changes(), ["Default", "Child", "Default"]);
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
    fn a_missing_child_action_fails_the_build() {
        let p = profile(
            &[("button", "Default", "1", "r1", "")],
            &[root("r1", &["gone"])],
            MODES,
        );
        assert!(Wiring::build(&p, &factory()).is_err());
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
            include_str!("../../../../test/golden_files/profile/actions_all.xml"),
            include_str!("../../../../test/golden_files/profile/devices_mixed.xml"),
        ] {
            let p = read(text).unwrap();
            let mut w = Wiring::build(&p, &ActionFactory::new()).unwrap();
            w.start("Default");
            w.process_event(button(1, true));
        }
    }

    // ---- The action context: outputs, Logical Device sends, Run timers ----------------

    use crate::clock::{Clock, SystemClock, VirtualClock};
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

    fn context_factory() -> ActionFactory {
        fn vjoy(e: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
            Ok(Some(Box::new(VJoyButton(number(e, "button")))))
        }
        fn ld(e: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
            Ok(Some(Box::new(LogicalSend(number(e, "target")))))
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

    fn until_sleeping(clock: &VirtualClock) {
        let real = SystemClock;
        let end = real.monotonic() + LONG;
        while clock.sleeping() < 1 {
            assert!(real.monotonic() < end, "the input thread never slept");
            real.sleep(Duration::from_millis(1));
        }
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
        until_sleeping(&clock);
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
        until_sleeping(&clock);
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
        until_sleeping(&clock);
        assert_eq!(clock.step(Duration::from_millis(20)).fired, 0);
        assert!(scope.take_due().is_empty());
        assert!(t.stop(LONG).unwrap());
    }
}
