// SPDX-License-Identifier: GPL-3.0-only

//! Condition: runs its true or false actions by tests on other inputs' state (a stick
//! input, keys, a vJoy output, a Logical Device control, or the binding's own input),
//! joined by All or Any. The release goes to the list the press picked (05 S145).

use gremlin_core::error::{GremlinError, Result};
use gremlin_core::event::{
    normalize_guid, Event, HatDirection, InputType, InputValue, ModeType, Value,
};
use gremlin_core::profile_xml::Element;
use gremlin_core::wiring::{
    action_ids, property_text, Action, ActionContext, ActionFactory, Activation, ActivationMode,
    BuildContext, ControlId, InputState, LogicalDevice,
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
            GremlinError::Profile(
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
                        directions.push(
                            HatDirection::from_name(&text)
                                .map_err(|e| GremlinError::Profile(e.to_string()))?,
                        );
                    }
                }
                Ok(Self::Direction(directions))
            }
            other => Err(GremlinError::Profile(format!(
                "ConditionAction: Unable to create comparator of type \"{other}\"."
            ))),
        }
    }

    /// `__call__` of the comparators, with Python's comparisons of the state values: a
    /// bool is 1 / 0 next to a number; a hat equals no bool or number.
    fn compare(&self, states: &[InputValue]) -> std::result::Result<bool, String> {
        match self {
            Self::Range { lower, upper } => {
                let v = match states.first() {
                    Some(InputValue::Axis(v)) => *v,
                    Some(InputValue::Button(b)) => f64::from(u8::from(*b)),
                    Some(InputValue::Hat(_)) => {
                        return Err("a range cannot compare a hat direction".to_owned());
                    }
                    None => return Err("a range test has no input".to_owned()),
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
                None => Err("a direction test has no input".to_owned()),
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
            other => Err(GremlinError::Gremlin(format!(
                "Invalid condition operator type: {other}"
            ))),
        }
    }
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
            } => match input_type {
                InputType::JoystickAxis => Ok(InputValue::Axis(
                    reads.inputs.axis_value(device, &ControlId::Index(*id)),
                )),
                InputType::JoystickButton => Ok(InputValue::Button(
                    reads.inputs.button_pressed(device, &ControlId::Index(*id)),
                )),
                InputType::JoystickHat => Ok(InputValue::Hat(
                    reads.inputs.hat_direction(device, &ControlId::Index(*id)),
                )),
                other => Err(bad_type(*other, "JoystickCondition")),
            },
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

    /// `AbstractState.get_switched`: stick buttons and keys have an on/off.
    fn get_switched(&self, reads: &Reads<'_>) -> bool {
        match self {
            Self::Joystick {
                device,
                input_type: InputType::JoystickButton,
                id,
            } => reads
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
                                ..
                            }
                        )
                    })
            }
            _ => false,
        }
    }

    /// `AbstractCondition.__call__` (condition.py:464) with the subclasses' guards: a check
    /// on an unplugged stick is false (05 S146), so is one on a missing Logical Device
    /// control.
    fn evaluate(&self, value: &Value, reads: &Reads<'_>) -> std::result::Result<bool, String> {
        let never = match self.kind {
            ConditionType::Joystick => self.states.iter().any(|s| match s {
                State::Joystick { device, .. } => !reads.inputs.device_connected(device),
                _ => false,
            }),
            ConditionType::LogicalDevice => self.states.contains(&State::Logical(None)),
            _ => false,
        };
        if never {
            return Ok(false);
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
            .collect::<std::result::Result<Vec<_>, _>>()?;
        self.comparator.compare(&states)
    }

    /// `ConditionData._from_xml`'s per-type `from_xml` (condition.py:719-1296).
    fn from_element(node: &Element, logical: &LogicalDevice) -> Result<Self> {
        let kind = ConditionType::from_name(&read_string(node, "condition-type")?)?;
        let comparator = Comparator::from_condition(node)?;
        let input_type = |e: &Element| -> Result<InputType> {
            InputType::from_name(&read_named(e, "input-type", "input_type")?)
                .map_err(|err| GremlinError::Profile(err.to_string()))
        };
        let number = |e: &Element, name: &str| -> Result<u32> {
            let n = read_int(e, name)?;
            u32::try_from(n).map_err(|_| GremlinError::Profile(format!("Bad {name} {n}")))
        };
        let inputs = || node.elements().filter(|e| e.tag == "input");
        let states = match kind {
            ConditionType::CurrentInput => vec![State::Current],
            ConditionType::Joystick => inputs()
                .map(|e| {
                    // "osc-uid" (an OSC input by its permanent id, 09 S159) is not ported.
                    Ok(State::Joystick {
                        device: normalize_guid(&read_named(e, "device-guid", "uuid")?),
                        input_type: input_type(e)?,
                        id: number(e, "input-id")?,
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
    true_actions: Vec<Box<dyn Action>>,
    false_actions: Vec<Box<dyn Action>>,
    /// The list the last press (hat push, axis move) went to: the release goes there.
    cache: Option<Branch>,
}

impl Condition {
    /// `_select_functors` and `_condition_truth_state` (condition/__init__.py:161-196):
    /// every test runs, then All / Any; an error runs no list.
    fn select(&self, value: &Value, inputs: &dyn InputState) -> Branch {
        let reads = Reads {
            inputs,
            logical: &self.logical,
        };
        let outcomes = self
            .checks
            .iter()
            .map(|c| c.evaluate(value, &reads))
            .collect::<std::result::Result<Vec<_>, _>>();
        match outcomes {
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
            Err(e) => {
                log::error!(target: "system", "ConditionAction: Error executing condition - {e}");
                Branch::Neither
            }
        }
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
        for action in self.list(branch) {
            action.process(event, value, ctx);
        }
    }

    /// `_process_button` (:127): the press picks the list; the release goes to it, or is
    /// evaluated when no press was seen.
    fn process_button(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) {
        // Python truthiness: a hat, centred too, is true.
        if truthy(value.current) {
            let branch = self.select(value, ctx.inputs());
            self.cache = Some(branch);
            self.run(branch, event, value, ctx);
        } else {
            let branch = match self.cache.take() {
                Some(b) => b,
                None => self.select(value, ctx.inputs()),
            };
            self.run(branch, event, value, ctx);
        }
    }

    /// `_process_axis` (:89): every move is evaluated; a change of list resets the old one
    /// so what it left running stops.
    fn process_axis(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) {
        let branch = self.select(value, ctx.inputs());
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
                None => self.select(value, ctx.inputs()),
            };
            self.run(branch, event, value, ctx);
            return;
        }
        let branch = self.select(value, ctx.inputs());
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
    Ok(Some(Box::new(build_with(element, ctx, ctx.behavior())?)))
}

fn build_with(element: &Element, ctx: &BuildContext<'_>, behavior: InputType) -> Result<Condition> {
    let activation = Activation::from_element(element)?;
    let list = |tag: &str| -> Result<Vec<Box<dyn Action>>> {
        let node = element.child(tag).ok_or_else(|| {
            GremlinError::Profile(format!(
                "Condition {}: no <{tag}>",
                element.attribute("id").unwrap_or("?")
            ))
        })?;
        ctx.build_ids(&action_ids(node))
    };
    let true_actions = list("true-actions")?;
    let false_actions = list("false-actions")?;
    let operator = match read_string(element, "logical-operator")?.as_str() {
        "any" => Operator::Any,
        "all" => Operator::All,
        other => {
            return Err(GremlinError::Gremlin(format!(
                "Invalid logical operator type: {other}"
            )));
        }
    };
    let logical = ctx.logical_device().clone();
    let mut nodes = Vec::new();
    conditions(element, &mut nodes);
    let checks = nodes
        .into_iter()
        .map(|n| Check::from_element(n, &logical))
        .collect::<Result<Vec<_>>>()?;
    Ok(Condition {
        activation,
        behavior,
        operator,
        checks,
        logical,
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
