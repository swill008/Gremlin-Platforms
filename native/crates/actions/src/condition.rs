// SPDX-License-Identifier: GPL-3.0-only

//! Condition: runs its true or false actions by tests on other inputs' state (a stick
//! input, keys, a vJoy output, a Logical Device control, or the binding's own input),
//! joined by All or Any. The release goes to the list the press picked (05 S145).

use std::sync::Arc;

use gremlin_core::error::{ErrorText, GremlinError, Result};
use gremlin_core::event::{
    normalize_guid, Event, HatDirection, InputType, InputValue, ModeType, Value,
};
use gremlin_core::modules::{guid_key, UUID_OSC};
use gremlin_core::output::OscRuntime;
use gremlin_core::profile_xml::Element;
use gremlin_core::wiring::{
    action_ids, property_text, Action, ActionContext, ActionFactory, ActionProperty, Activation,
    ActivationMode, BuildContext, ControlId, InputState, LogicalDevice, Request,
};

use crate::props::{read_bool, read_float, read_int, read_named, read_string, truthy};

// ---- Comparators (action_plugins/condition/comparator.py) --------------------------------

#[derive(Clone, Debug, PartialEq)]
enum Comparator {
    /// `RangeComparator`: lower <= state <= upper.
    Range { lower: f64, upper: f64 },
    /// `PressedComparator`: every state is `is_pressed`, or with "switched" every input is
    /// Switched on (05 S161).
    Pressed { is_pressed: bool, switched: bool },
    /// `DirectionComparator`: the hat is in one of the directions.
    Direction(Vec<HatDirection>),
}

impl Comparator {
    /// `AbstractCondition._comparator_from_xml` (condition.py:574).
    fn from_condition(node: &Element) -> Result<Self> {
        let comp = node.child("comparator").ok_or_else(|| {
            GremlinError::profile(
                "ConditionAction: Missing comparator node in condition XML.".to_owned(),
            )
        })?;
        match read_string(comp, "comparator-type")?.as_str() {
            "pressed" => {
                let is_pressed = read_bool(comp, "is-pressed")?;
                // Saved before Switched on: no test, so Pressed (comparator.py:1455).
                let test = match property_text(comp, "test") {
                    Some(_) => read_string(comp, "test")?,
                    None => "pressed".to_owned(),
                };
                Ok(Self::Pressed {
                    is_pressed,
                    switched: test == "switched",
                })
            }
            "range" => Ok(Self::Range {
                lower: read_float(comp, "lower-limit")?,
                upper: read_float(comp, "upper-limit")?,
            }),
            "direction" => {
                let mut directions = Vec::new();
                for p in comp.elements().filter(|e| e.tag == "property") {
                    if p.child("name").and_then(Element::text).as_deref() == Some("direction") {
                        let text = p.child("value").and_then(Element::text).unwrap_or_default();
                        directions.push(HatDirection::from_name(&text).map_err(|e| {
                            // Python lets `HatDirection.to_enum`'s GremlinError pass as it is (types.py).
                            // UNLOGGED: `from_name` already logged it.
                            GremlinError::Profile(ErrorText::unlogged(e.to_string()))
                        })?);
                    }
                }
                Ok(Self::Direction(directions))
            }
            other => Err(GremlinError::profile(format!(
                "ConditionAction: Unable to create comparator of type \"{other}\"."
            ))),
        }
    }

    /// `__call__` of the comparators, with Python's comparisons of the state values: a
    /// bool is 1 / 0 next to a number; a hat equals no bool or number. An `Err` is a
    /// Python exception that is not a `GremlinError` (see [`Failure::Raised`]).
    fn compare(&self, states: &[InputValue]) -> std::result::Result<bool, String> {
        match self {
            Self::Range { lower, upper } => {
                let v = match states.first() {
                    Some(InputValue::Axis(v)) => *v,
                    Some(InputValue::Button(b)) => f64::from(u8::from(*b)),
                    // The texts are Python's own exceptions: `lower <= HatDirection` is a
                    // TypeError, `states[0]` of nothing an IndexError (comparator.py:62, 155).
                    Some(InputValue::Hat(_)) => {
                        return Err(
                            "'<=' not supported between instances of 'float' and 'HatDirection'"
                                .to_owned(),
                        );
                    }
                    None => return Err("list index out of range".to_owned()),
                };
                Ok(*lower <= v && v <= *upper)
            }
            Self::Pressed { is_pressed, .. } => Ok(states.iter().all(|s| match s {
                InputValue::Button(b) => b == is_pressed,
                InputValue::Axis(v) => *v == f64::from(u8::from(*is_pressed)),
                InputValue::Hat(_) => false,
            })),
            Self::Direction(directions) => match states.first() {
                Some(InputValue::Hat(d)) => Ok(directions.contains(d)),
                Some(_) => Ok(false),
                None => Err("list index out of range".to_owned()),
            },
        }
    }
}

// ---- Tests on states (action_plugins/condition/condition.py) -----------------------------

/// What one test reads (`AbstractState` subclasses).
#[derive(Clone, Debug, PartialEq)]
enum State {
    /// `CurrentInputCondition.State`: the value at the Condition.
    Current,
    /// `JoystickCondition.State`, read through the input module.
    Joystick {
        device: String,
        input_type: InputType,
        id: u32,
        /// An OSC input is kept by its permanent id (09 S159); `input_type` and `id` are
        /// its number when the Condition was built, read again from the uid on every test.
        osc_uid: Option<String>,
    },
    /// `KeyboardCondition.State`.
    Key { scan_code: u32, extended: bool },
    /// `VJoyCondition.State`, read through the vJoy output module.
    VJoy {
        vjoy_id: u32,
        input_type: InputType,
        id: u32,
    },
    /// `LogicalDeviceCondition.State`; None: the control is missing.
    Logical(Option<(InputType, u32)>),
}

/// `ConditionType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ConditionType {
    Joystick,
    Keyboard,
    CurrentInput,
    VJoy,
    LogicalDevice,
}

impl ConditionType {
    /// `ConditionType.to_enum` (gremlin/types.py:526).
    fn from_name(text: &str) -> Result<Self> {
        match text {
            "joystick" => Ok(Self::Joystick),
            "keyboard" => Ok(Self::Keyboard),
            "current_input" => Ok(Self::CurrentInput),
            "vjoy" => Ok(Self::VJoy),
            "logical_device" => Ok(Self::LogicalDevice),
            other => Err(GremlinError::gremlin(format!(
                "Invalid condition operator type: {other}"
            ))),
        }
    }
}

/// Why a test could not give an answer.
#[derive(Debug, PartialEq)]
enum Failure {
    /// A `GremlinError` (a stick that is not there, a wrong input type): the Condition
    /// catches it, logs it and runs neither list (`_select_functors`, :169-175).
    Gremlin(String),
    /// A vJoy output whose driver fails (the reason): neither list runs and the profile
    /// pauses (06 Q10).
    VJoy(String),
    /// Any other Python exception (a TypeError or IndexError from a malformed comparator):
    /// nothing catches it in the Condition, so the binding's call ends and the event
    /// handler logs it (`event_handler.py:816`).
    Raised(String),
}

/// One condition of the list (`AbstractCondition` subclasses).
#[derive(Clone, Debug, PartialEq)]
struct Check {
    kind: ConditionType,
    comparator: Comparator,
    states: Vec<State>,
}

/// What a test may read while it runs.
struct Reads<'a> {
    inputs: &'a dyn InputState,
    logical: &'a LogicalDevice,
    /// OSC's rows (`osc_persist.osc_rows()`); None before the app sets them.
    osc: Option<&'a dyn OscRuntime>,
}

/// The Joystick state's device is OSC's (`ids.OSC`).
fn is_osc(device: &str) -> bool {
    guid_key(device) == guid_key(UUID_OSC)
}

/// `MissingOscInput`'s message (condition.py:656).
fn missing_osc(uid: Option<&str>) -> String {
    format!(
        "ConditionAction: OSC input {} not present.",
        uid.unwrap_or("None")
    )
}

/// A `MissingOscInput` (the message [`missing_osc`] makes).
fn is_missing_osc(message: &str) -> bool {
    message.starts_with("ConditionAction: OSC input ") && message.ends_with(" not present.")
}

fn bad_type(input_type: InputType, kind: &str) -> String {
    format!(
        "ConditionAction: Invalid InputType {} in {kind}.",
        input_type.name()
    )
}

impl State {
    /// `AbstractState.get`.
    fn get(&self, value: &Value, reads: &Reads<'_>) -> std::result::Result<InputValue, String> {
        match self {
            Self::Current => Ok(value.current),
            Self::Joystick {
                device,
                input_type,
                id,
                osc_uid,
            } => {
                let (input_type, id) = if is_osc(device) {
                    Self::refresh_osc(osc_uid.as_deref(), reads)?
                } else {
                    (*input_type, *id)
                };
                match input_type {
                    InputType::JoystickAxis => Ok(InputValue::Axis(
                        reads.inputs.axis_value(device, &ControlId::Index(id)),
                    )),
                    InputType::JoystickButton => Ok(InputValue::Button(
                        reads.inputs.button_pressed(device, &ControlId::Index(id)),
                    )),
                    InputType::JoystickHat => Ok(InputValue::Hat(
                        reads.inputs.hat_direction(device, &ControlId::Index(id)),
                    )),
                    other => Err(bad_type(other, "JoystickCondition")),
                }
            }
            Self::Key {
                scan_code,
                extended,
            } => Ok(InputValue::Button(
                reads.inputs.key_pressed(*scan_code, *extended),
            )),
            Self::VJoy {
                vjoy_id,
                input_type,
                id,
            } => match input_type {
                InputType::JoystickAxis | InputType::JoystickButton | InputType::JoystickHat => {
                    Ok(reads.inputs.vjoy_value(*vjoy_id, *input_type, *id))
                }
                other => Err(bad_type(*other, "VJoyCondition")),
            },
            Self::Logical(control) => {
                let (input_type, id) =
                    control.ok_or("LogicalDeviceCondition: the control is missing.")?;
                match input_type {
                    InputType::JoystickAxis
                    | InputType::JoystickButton
                    | InputType::JoystickHat => {
                        reads.logical.value(input_type, id).ok_or_else(|| {
                            "LogicalDeviceCondition: the control is missing.".to_owned()
                        })
                    }
                    other => Err(bad_type(other, "LogicalDeviceCondition")),
                }
            }
        }
    }

    /// `_refresh_osc` (condition.py:595) and the `MissingOscInput` of `get`: an OSC input's
    /// type and number come from its uid now. A uid OSC's file no longer has (or an OSC
    /// state with no uid) is missing, never re-targeted by number (D-09-OSC-FILE 2): the
    /// host traces it, and the Condition runs neither list.
    fn refresh_osc(
        uid: Option<&str>,
        reads: &Reads<'_>,
    ) -> std::result::Result<(InputType, u32), String> {
        let found = match (uid, reads.osc) {
            (Some(uid), Some(osc)) => osc.identifier_of_uid(uid),
            _ => None,
        };
        found.ok_or_else(|| {
            if let Some(osc) = reads.osc {
                osc.condition_missing(uid);
            }
            missing_osc(uid)
        })
    }

    /// `AbstractState.get_switched`: stick buttons and keys have an on/off.
    fn get_switched(&self, reads: &Reads<'_>) -> bool {
        match self {
            // An OSC input has no "Switched on" (condition.py:675).
            Self::Joystick {
                device,
                input_type: InputType::JoystickButton,
                id,
                ..
            } if !is_osc(device) => reads
                .inputs
                .button_switched_on(device, &ControlId::Index(*id)),
            Self::Key {
                scan_code,
                extended,
            } => reads.inputs.key_switched_on(*scan_code, *extended),
            _ => false,
        }
    }
}

impl Check {
    /// `can_switch` (05 S161): keys, and stick buttons only.
    fn can_switch(&self) -> bool {
        match self.kind {
            ConditionType::Keyboard => true,
            ConditionType::Joystick => {
                !self.states.is_empty()
                    && self.states.iter().all(|s| {
                        matches!(
                            s,
                            State::Joystick {
                                input_type: InputType::JoystickButton,
                                device,
                                ..
                            } if !is_osc(device)
                        )
                    })
            }
            _ => false,
        }
    }

    /// `AbstractCondition.__call__` (condition.py:464) with the subclasses' guards: a check
    /// on an unplugged stick is false (05 S146), so is one on a missing Logical Device
    /// control.
    fn evaluate(&self, value: &Value, reads: &Reads<'_>) -> std::result::Result<bool, Failure> {
        let never = match self.kind {
            ConditionType::Joystick => self.states.iter().any(|s| match s {
                // An OSC input always counts as there (`is_connected`).
                State::Joystick { device, .. } => {
                    !is_osc(device) && !reads.inputs.device_connected(device)
                }
                _ => false,
            }),
            ConditionType::LogicalDevice => self.states.contains(&State::Logical(None)),
            _ => false,
        };
        if never {
            return Ok(false);
        }
        for state in &self.states {
            if let State::VJoy {
                vjoy_id,
                input_type,
                id,
            } = state
            {
                if let Some(reason) = reads.inputs.vjoy_failure(*vjoy_id, *input_type, *id) {
                    return Err(Failure::VJoy(reason));
                }
            }
        }
        let reads_switched = matches!(self.comparator, Comparator::Pressed { switched: true, .. })
            && self.can_switch();
        if reads_switched {
            return Ok(self.states.iter().all(|s| s.get_switched(reads)));
        }
        let states = self
            .states
            .iter()
            .map(|s| s.get(value, reads))
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(Failure::Gremlin)?;
        self.comparator.compare(&states).map_err(Failure::Raised)
    }

    /// `ConditionData._from_xml`'s per-type `from_xml` (condition.py:719-1296).
    fn from_element(
        node: &Element,
        logical: &LogicalDevice,
        osc: Option<&dyn OscRuntime>,
    ) -> Result<Self> {
        let kind = ConditionType::from_name(&read_string(node, "condition-type")?)?;
        let comparator = Comparator::from_condition(node)?;
        let input_type = |e: &Element| -> Result<InputType> {
            InputType::from_name(&read_named(e, "input-type", "input_type")?).map_err(|err| {
                // UNLOGGED: `InputType.to_enum` raised (and logged) it already (types.py).
                GremlinError::Profile(ErrorText::unlogged(err.to_string()))
            })
        };
        let number = |e: &Element, name: &str| -> Result<u32> {
            let n = read_int(e, name)?;
            u32::try_from(n).map_err(|_| {
                // UNLOGGED: Rust-only range check; Python keeps the int as it is.
                GremlinError::Profile(ErrorText::unlogged(format!("Bad {name} {n}")))
            })
        };
        let inputs = || node.elements().filter(|e| e.tag == "input");
        let states = match kind {
            ConditionType::CurrentInput => vec![State::Current],
            ConditionType::Joystick => inputs()
                .map(|e| {
                    let device = normalize_guid(&read_named(e, "device-guid", "uuid")?);
                    let mut input_type = input_type(e)?;
                    let mut id = number(e, "input-id")?;
                    // "osc-uid": an OSC input by its permanent id (09 S159), as
                    // `osc_persist.resolve_osc_reference` takes it: a uid wins (its current
                    // number, or the saved one when OSC's file lacks it); with none, the
                    // input with the saved number and its uid.
                    let mut osc_uid = None;
                    if is_osc(&device) {
                        let saved = match property_text(e, "osc-uid") {
                            Some(_) => read_string(e, "osc-uid")?,
                            None => String::new(),
                        };
                        if !saved.is_empty() {
                            if let Some((found_type, found_id)) =
                                osc.and_then(|o| o.identifier_of_uid(&saved))
                            {
                                (input_type, id) = (found_type, found_id);
                            }
                            osc_uid = Some(saved);
                        } else {
                            osc_uid = osc.and_then(|o| o.uid_of_number(input_type, id));
                        }
                    }
                    Ok(State::Joystick {
                        device,
                        input_type,
                        id,
                        osc_uid,
                    })
                })
                .collect::<Result<Vec<_>>>()?,
            ConditionType::Keyboard => inputs()
                .map(|e| {
                    Ok(State::Key {
                        scan_code: number(e, "scan-code")?,
                        extended: read_bool(e, "is-extended")?,
                    })
                })
                .collect::<Result<Vec<_>>>()?,
            ConditionType::VJoy => vec![State::VJoy {
                vjoy_id: number(node, "vjoy-id")?,
                input_type: input_type(node)?,
                id: number(node, "input-id")?,
            }],
            ConditionType::LogicalDevice => {
                let saved_type = input_type(node)?;
                let saved_id = number(node, "input-id")?;
                let uid = match property_text(node, "uid") {
                    Some(_) => read_string(node, "uid")?,
                    None => String::new(),
                };
                vec![State::Logical(logical.resolve(&uid, saved_type, saved_id))]
            }
        };
        Ok(Self {
            kind,
            comparator,
            states,
        })
    }
}

// ---- The action ---------------------------------------------------------------------------

/// `LogicalOperator`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Operator {
    Any,
    All,
}

/// Which list a value goes to; Neither after an error (no list runs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Branch {
    True,
    False,
    Neither,
}

/// `ConditionFunctor`.
struct Condition {
    activation: Activation,
    /// `data.behavior_type`: the binding's input type (05 S164; Python sets it on load in
    /// `Library.bind_behavior`), from `BuildContext::behavior`.
    behavior: InputType,
    operator: Operator,
    checks: Vec<Check>,
    logical: LogicalDevice,
    /// OSC's rows (`osc_rows()`), for a test on an OSC input.
    osc: Option<Arc<dyn OscRuntime>>,
    true_actions: Vec<Box<dyn Action>>,
    false_actions: Vec<Box<dyn Action>>,
    /// The list the last press (hat push, axis move) went to: the release goes there.
    cache: Option<Branch>,
}

impl Condition {
    /// `_select_functors` and `_condition_truth_state` (condition/__init__.py:161-196):
    /// every test runs, then All / Any; a `GremlinError` runs no list. Any other error
    /// is raised as Python lets it go: the call ends (the core catches the panic and logs
    /// it), no list runs and the Condition's memory of the last list stays as it was.
    /// `Err`: a vJoy output's driver fails (the reason).
    fn select(
        &self,
        value: &Value,
        inputs: &dyn InputState,
    ) -> std::result::Result<Branch, String> {
        let reads = Reads {
            inputs,
            logical: &self.logical,
            osc: self.osc.as_deref(),
        };
        let outcomes = self
            .checks
            .iter()
            .map(|c| c.evaluate(value, &reads))
            .collect::<std::result::Result<Vec<_>, _>>();
        Ok(match outcomes {
            Ok(outcomes) => {
                let truth = match self.operator {
                    Operator::All => outcomes.iter().all(|o| *o),
                    Operator::Any => outcomes.iter().any(|o| *o),
                };
                if truth {
                    Branch::True
                } else {
                    Branch::False
                }
            }
            // `MissingOscInput` was logged (bounded) and traced where it was found (:169).
            Err(Failure::Gremlin(e)) if is_missing_osc(&e) => Branch::Neither,
            Err(Failure::Gremlin(e)) => {
                log::error!(target: "system", "ConditionAction: Error executing condition - {e}");
                Branch::Neither
            }
            Err(Failure::VJoy(reason)) => return Err(reason),
            Err(Failure::Raised(text)) => panic!("{text}"),
        })
    }

    /// [`select`](Self::select) for a running binding: a failing vJoy driver pauses the
    /// profile and runs no list.
    fn pick(&self, value: &Value, ctx: &ActionContext<'_>) -> Branch {
        self.select(value, ctx.inputs()).unwrap_or_else(|reason| {
            ctx.request(Request::VJoyFailed(reason));
            Branch::Neither
        })
    }

    fn list(&mut self, branch: Branch) -> &mut [Box<dyn Action>] {
        match branch {
            Branch::True => &mut self.true_actions,
            Branch::False => &mut self.false_actions,
            Branch::Neither => &mut [],
        }
    }

    /// `_process_event`: every action of the list runs with the same value.
    fn run(
        &mut self,
        branch: Branch,
        event: &Event,
        value: &mut Value,
        ctx: &mut ActionContext<'_>,
    ) {
        let one_end = self.activation.mode != ActivationMode::Both;
        let list = self.list(branch);
        let run = |ctx: &mut ActionContext<'_>| {
            for action in list {
                action.process(event, value, ctx);
            }
        };
        if one_end {
            ctx.with_property(ActionProperty::OneEnd, run);
        } else {
            run(ctx);
        }
    }

    /// `_process_button` (:127): the press picks the list; the release goes to it, or is
    /// evaluated when no press was seen.
    fn process_button(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) {
        // Python truthiness: a hat, centred too, is true.
        if truthy(value.current) {
            let branch = self.pick(value, ctx);
            self.cache = Some(branch);
            self.run(branch, event, value, ctx);
        } else {
            let branch = match self.cache.take() {
                Some(b) => b,
                None => self.pick(value, ctx),
            };
            self.run(branch, event, value, ctx);
        }
    }

    /// `_process_axis` (:89): every move is evaluated; a change of list resets the old one
    /// so what it left running stops.
    fn process_axis(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) {
        let branch = self.pick(value, ctx);
        if let Some(old) = self.cache {
            if old != branch {
                for action in self.list(old) {
                    action.reset();
                }
            }
        }
        self.cache = Some(branch);
        self.run(branch, event, value, ctx);
    }

    /// `_process_hat` (:142): centre goes to the list of the last push; a push that
    /// changes list first centres the old one.
    fn process_hat(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) {
        if value.current == InputValue::Hat(HatDirection::Center) {
            let branch = match self.cache.take() {
                Some(b) => b,
                None => self.pick(value, ctx),
            };
            self.run(branch, event, value, ctx);
            return;
        }
        let branch = self.pick(value, ctx);
        if let Some(old) = self.cache {
            if old != branch {
                let mut centre = event.clone();
                centre.value = InputValue::Hat(HatDirection::Center);
                let mut centre_value =
                    Value::new(InputValue::Hat(HatDirection::Center), ModeType::Native);
                self.run(old, &centre, &mut centre_value, ctx);
            }
        }
        self.cache = Some(branch);
        self.run(branch, event, value, ctx);
    }
}

impl Action for Condition {
    /// `ConditionFunctor.__call__` (condition/__init__.py:55).
    fn process(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        if !self.activation.should_execute(value, false) {
            return false;
        }
        if value.mode_type() == ModeType::Foreign {
            // The press happened in another mode (06 S38): the release goes only to the
            // list that ran the press, never to a newly picked one.
            if let Some(branch) = self.cache.take() {
                self.run(branch, event, value, ctx);
            }
            return true;
        }
        match self.behavior {
            InputType::JoystickAxis => self.process_axis(event, value, ctx),
            InputType::JoystickHat => self.process_hat(event, value, ctx),
            _ => self.process_button(event, value, ctx),
        }
        true
    }

    /// Only a Condition acting on press and release passes the end of an activation on
    /// (:82, 06 S38).
    fn waits_for_end(&self) -> bool {
        if self.activation.mode != ActivationMode::Both {
            return false;
        }
        self.activation.awaiting_end()
            || self
                .true_actions
                .iter()
                .chain(&self.false_actions)
                .any(|a| a.waits_for_end())
    }

    /// `reset_functor_tree` reaches both lists.
    fn reset(&mut self) {
        for action in self.true_actions.iter_mut().chain(&mut self.false_actions) {
            action.reset();
        }
    }

    fn reads_axes_of(&self, device_guid: &str) -> bool {
        self.true_actions
            .iter()
            .chain(&self.false_actions)
            .any(|a| a.reads_axes_of(device_guid))
    }

    /// Only the readers of the list the test picks now; the Condition's own memory of the
    /// last list is left as it is.
    fn work_out_centred(
        &mut self,
        device_guid: &str,
        event: &Event,
        value: &mut Value,
        ctx: &mut ActionContext<'_>,
    ) {
        let branch = self.pick(value, ctx);
        gremlin_core::wiring::work_out_readers(self.list(branch), device_guid, event, value, ctx);
    }
}

/// Every `condition` element below `element`, in file order (`node.iter("condition")`).
fn conditions<'a>(element: &'a Element, out: &mut Vec<&'a Element>) {
    for child in element.elements() {
        if child.tag == "condition" {
            out.push(child);
        }
        conditions(child, out);
    }
}

/// `ConditionData._from_xml` (condition/__init__.py:234): the true and false action ids,
/// "logical-operator", every `condition`, and the base class's "activation-mode".
fn build(element: &Element, ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    // An unfinished condition (no test, no key or input) leaves the whole Condition out of
    // the Run and the rest runs (05 S45, S99), as a save leaves it out.
    if !crate::validity::condition_rule(element).is_empty() {
        return Ok(None);
    }
    Ok(Some(Box::new(build_with(element, ctx, ctx.behavior())?)))
}

fn build_with(element: &Element, ctx: &BuildContext<'_>, behavior: InputType) -> Result<Condition> {
    let activation = Activation::from_element(element)?;
    let list = |tag: &str| -> Result<Vec<Box<dyn Action>>> {
        let node = element.child(tag).ok_or_else(|| {
            // Python's `node.find(tag)` gives None, then an AttributeError (condition/__init__.py).
            // UNLOGGED: not a GremlinError in Python.
            GremlinError::Profile(ErrorText::unlogged(format!(
                "Condition {}: no <{tag}>",
                element.attribute("id").unwrap_or("?")
            )))
        })?;
        ctx.build_ids(&action_ids(node))
    };
    let true_actions = list("true-actions")?;
    let false_actions = list("false-actions")?;
    let operator = match read_string(element, "logical-operator")?.as_str() {
        "any" => Operator::Any,
        "all" => Operator::All,
        other => {
            return Err(GremlinError::gremlin(format!(
                "Invalid logical operator type: {other}"
            )));
        }
    };
    let logical = ctx.logical_device().clone();
    let osc = ctx.osc_runtime();
    let mut nodes = Vec::new();
    conditions(element, &mut nodes);
    let checks = nodes
        .into_iter()
        .map(|n| Check::from_element(n, &logical, osc.as_deref()))
        .collect::<Result<Vec<_>>>()?;
    Ok(Condition {
        activation,
        behavior,
        operator,
        checks,
        logical,
        osc,
        true_actions,
        false_actions,
        cache: None,
    })
}

pub fn register(factory: &mut ActionFactory) {
    factory.register("condition", build);
}

#[cfg(test)]
mod tests;
