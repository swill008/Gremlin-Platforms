// SPDX-License-Identifier: GPL-3.0-only

//! The Condition editor (with the tests and comparators it edits and the hat toggles of
//! `HatDirectionModel`): the list of tests, each test's type model
//! (vJoy, Keyboard, Joystick, Current Input, Logical Device) and each comparator's model
//! (range, pressed, direction).
//!
//! What the editor reads from the PC comes through [`Env`] (the stick list and device
//! names, OSC rows, Logical Device controls, vJoy outputs, key names); part b implements it
//! on the real owners and passes it to every call.
//!
//! Conventions of the [`Effect`]s: a signal of the condition editor `i` is
//! `ItemSignal(name, i)`; a signal of its comparator's editor is `comparator.<name>` and of
//! the comparator's hat list `comparator.hat.directionsChanged` (same index). The program's
//! notice for a refused add is `Program("showNotification:Condition:<text>")`. A condition
//! editor and its comparator editor are assumed to exist when their signals are emitted
//! (QML reads them as soon as the list is shown), so a condition without an editor yet
//! emits nothing: only `addCondition` makes conditions, and it emits only the list's
//! `conditionsChanged`. The list's own signals (`conditionsChanged`, `logicalOperatorChanged`)
//! notify properties of the action's editor, so each is `ActionsChanged` then the signal; a
//! condition editor's and a comparator editor's are plain signals.
//!
//! Counted edits: an `EditNoted` attribute set to another value inside the condition,
//! comparator or action data (including the sets made while a new condition is made) is an
//! [`Effect::EditNoted`]; the explicit `note_edit()` calls of the model and of
//! `set_logical_input` are [`Effect::NoteEdit`]s. Both move the title's edit count.
//!
//! Part b (the Qt model) must:
//! - pass the same [`Env`] to every call, built on the real owners (the stick list and its
//!   `GremlinError` log, device mappings, aliases, OSC rows, Logical Device, vJoy module
//!   names and first claimed output, the key table);
//! - read `states` through [`ConditionEditor::states`] (the stick lookup and its error log
//!   happen there) and emit `statesChanged(names)` with the names read at the same time;
//! - make a condition's editor and its comparator's editor before the first edit of it, and
//!   connect `deviceNamesChanged` to [`ConditionEditor::follow_names`] of each Joystick
//!   condition in list order (the old program's editor of a removed Joystick condition keeps
//!   following names and logging; Rust does not: a removed condition has no editor);
//! - turn [`SlotError`] into the slot's raise (the `GremlinError` log line is already
//!   an [`Effect::Log`]).

use serde_json::{json, Value};

use gremlin_core::device_class::UUID_OSC;
use gremlin_core::py_repr::float_repr;
use gremlin_core::{pyfloat, pytext};

use super::{py_repr_str, Effect, Outcome, SlotError};

const HATS: [&str; 8] = [
    "North",
    "NorthEast",
    "East",
    "SouthEast",
    "South",
    "SouthWest",
    "West",
    "NorthWest",
];

/// `InputType` (only the members that can reach a condition).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum It {
    Axis,
    Button,
    Hat,
    Key,
    Mouse,
    VirtualButton,
    Invalid,
}

impl It {
    /// `InputType.to_enum(text)` (lower-cased lookup).
    pub fn from_name(text: &str) -> Option<It> {
        Some(match pytext::lower(text).as_str() {
            "axis" => It::Axis,
            "button" => It::Button,
            "hat" => It::Hat,
            "key" => It::Key,
            "mouse" => It::Mouse,
            "virtual-button" => It::VirtualButton,
            "invalid" => It::Invalid,
            _ => return None,
        })
    }

    /// `InputType.to_string`.
    pub fn name(self) -> &'static str {
        match self {
            It::Axis => "axis",
            It::Button => "button",
            It::Hat => "hat",
            It::Key => "key",
            It::Mouse => "mouse",
            It::VirtualButton => "virtual-button",
            It::Invalid => "invalid",
        }
    }

    fn member(self) -> &'static str {
        match self {
            It::Axis => "JoystickAxis",
            It::Button => "JoystickButton",
            It::Hat => "JoystickHat",
            It::Key => "Keyboard",
            It::Mouse => "Mouse",
            It::VirtualButton => "VirtualButton",
            It::Invalid => "Invalid",
        }
    }

    /// `str(InputType.X)`.
    fn py_str(self) -> String {
        format!("InputType.{}", self.member())
    }

    /// The error for an input type that has no comparator or condition.
    fn key_error(self) -> SlotError {
        SlotError::NotFound(format!("input type {}", self.member()))
    }
}

/// The comparators.
#[derive(Clone, Debug, PartialEq)]
pub enum Comparator {
    Range {
        lower: f64,
        upper: f64,
    },
    Pressed {
        is_pressed: bool,
        test: String,
    },
    /// `HatDirection` names, in the order they were added.
    Direction(Vec<String>),
}

impl Comparator {
    /// `comparator_map[input_type]()`: the comparator a new test of this input type gets;
    /// `None` when the input type has no comparator.
    fn for_input(it: It) -> Option<Comparator> {
        match it {
            It::Axis => Some(Comparator::Range {
                lower: -1.0,
                upper: 1.0,
            }),
            It::Button | It::Key => Some(Comparator::Pressed {
                is_pressed: true,
                test: "pressed".to_owned(),
            }),
            It::Hat => Some(Comparator::Direction(Vec::new())),
            _ => None,
        }
    }

    fn same_class(&self, other: &Comparator) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }

    /// `typeName`.
    pub fn type_name(&self) -> &'static str {
        match self {
            Comparator::Range { .. } => "range",
            Comparator::Pressed { .. } => "pressed",
            Comparator::Direction(_) => "direction",
        }
    }

    pub fn json(&self) -> Value {
        match self {
            Comparator::Range { lower, upper } => {
                json!({"type": "range", "lower": float_repr(*lower), "upper": float_repr(*upper)})
            }
            Comparator::Pressed { is_pressed, test } => {
                json!({"type": "pressed", "is_pressed": is_pressed, "test": test})
            }
            Comparator::Direction(d) => json!({"type": "direction", "directions": d}),
        }
    }
}

/// One tested input.
#[derive(Clone, Debug, PartialEq)]
pub enum State {
    VJoy {
        id: i64,
        it: It,
        input: i64,
    },
    Key {
        scan: i64,
        ext: bool,
        name: String,
    },
    Joy {
        guid: String,
        it: It,
        input: i64,
        osc_uid: Option<String>,
        /// The stick was found (`self.joystick is not None`).
        joystick: bool,
        /// A device mapping exists (`self.device_lookup is not None`).
        lookup: bool,
    },
    Current,
    Logical {
        it: It,
        input: i64,
        uid: Option<String>,
        present: bool,
    },
}

/// `ConditionType`, by its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Joystick,
    Keyboard,
    CurrentInput,
    VJoy,
    LogicalDevice,
    /// "Current Mode" (16 S41, S45): true when the program's mode is any of the listed modes.
    Mode,
}

impl Kind {
    fn from_value(v: i64) -> Option<Kind> {
        Some(match v {
            1 => Kind::Joystick,
            2 => Kind::Keyboard,
            3 => Kind::CurrentInput,
            4 => Kind::VJoy,
            5 => Kind::LogicalDevice,
            6 => Kind::Mode,
            _ => return None,
        })
    }

    /// `ConditionType.to_string`.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Joystick => "joystick",
            Kind::Keyboard => "keyboard",
            Kind::CurrentInput => "current_input",
            Kind::VJoy => "vjoy",
            Kind::LogicalDevice => "logical_device",
            Kind::Mode => "current_mode",
        }
    }

    pub fn from_name(text: &str) -> Option<Kind> {
        [
            Kind::Joystick,
            Kind::Keyboard,
            Kind::CurrentInput,
            Kind::VJoy,
            Kind::LogicalDevice,
            Kind::Mode,
        ]
        .into_iter()
        .find(|k| k.name() == text)
    }

    fn display(self) -> &'static str {
        match self {
            Kind::Joystick => "Joystick",
            Kind::Keyboard => "Keyboard",
            Kind::CurrentInput => "Current Input",
            Kind::VJoy => "vJoy",
            Kind::LogicalDevice => "Logical Device",
            Kind::Mode => "Current Mode",
        }
    }

    fn value(self) -> i64 {
        match self {
            Kind::Joystick => 1,
            Kind::Keyboard => 2,
            Kind::CurrentInput => 3,
            Kind::VJoy => 4,
            Kind::LogicalDevice => 5,
            Kind::Mode => 6,
        }
    }
}

/// One test of the list.
#[derive(Clone, Debug, PartialEq)]
pub struct Cond {
    pub kind: Kind,
    pub comparator: Option<Comparator>,
    pub states: Vec<State>,
    /// The modes of a mode test (empty for every other kind): it holds when the program's
    /// mode is any of them.
    pub modes: Vec<String>,
}

/// An input event the picker sends (`Event`): a key (`scan`, `ext`) or a stick input.
#[derive(Clone, Debug, PartialEq)]
pub struct Ev {
    pub it: It,
    pub guid: String,
    pub id: i64,
    pub scan: (i64, bool),
}

/// One OSC input row for the picker and the resolvers.
#[derive(Clone, Debug, PartialEq)]
pub struct OscRow {
    pub uid: String,
    pub label: String,
    pub it: It,
}

/// What the editor reads from the PC. Part b implements it on the real owners.
pub trait Env {
    /// `LogicalDevice().inputs_of_type()`: (type, id) of every control.
    fn logical_controls(&self) -> Vec<(It, i64)>;
    /// `resolve_logical_reference(uid, type, id)`: the control it names now, and the uid.
    fn logical_resolve(
        &self,
        uid: Option<&str>,
        it: It,
        id: i64,
    ) -> (Option<(It, i64)>, Option<String>);
    /// The label of the control (`LogicalDevice()[identifier].label`).
    fn logical_label(&self, it: It, id: i64) -> Option<String>;
    /// `LogicalDevice().device_guid`.
    fn logical_guid(&self) -> String;
    /// `output.first_claimed_output(kinds)`: (vJoy number, kind, input number).
    fn first_claimed_output(&self) -> Option<(i64, It, i64)>;
    /// `output.vjoy_module_name(id)`.
    fn vjoy_module_name(&self, id: i64) -> Option<String>;
    /// `key_from_code(scan, ext).name`.
    fn key_name(&self, scan: i64, ext: bool) -> String;
    /// `Joystick()[guid]` found the stick (it logs when not).
    fn joystick_present(&self, guid: &str) -> bool;
    /// `DeviceDatabase().get_mapping_by_uuid(guid)` is not `None`.
    fn has_mapping(&self, guid: &str) -> bool;
    /// `device_lookup.input_name((type, id))`.
    fn input_name(&self, guid: &str, it: It, id: i64) -> String;
    /// `common.input_to_ui_string(type, id)`.
    fn ui_string(&self, it: It, id: i64) -> String;
    /// The device's name from the one naming rule (02 S151).
    fn shown_name(&self, guid: &str) -> String;
    /// `resolve_osc_reference(uid, type, id)`.
    fn osc_resolve(
        &self,
        uid: Option<&str>,
        it: It,
        id: i64,
    ) -> (Option<(It, i64)>, Option<String>);
    /// `osc_rows().identifier_of_uid(uid)`.
    fn osc_identifier(&self, uid: &str) -> Option<(It, i64)>;
    /// `osc_rows().by_uid(uid).label`.
    fn osc_label(&self, uid: &str) -> Option<String>;
    /// `osc_rows().rows()`.
    fn osc_rows(&self) -> Vec<OscRow>;
}

/// `int(text, base)` for a string (base 10 or 16; core `pyfloat` reads it). The
/// error says what was not a number. Results are limited to 128 bits.
pub fn py_int_base(text: &str, base: u32) -> Result<i128, String> {
    pyfloat::python_int_radix(text, base)
        .ok_or_else(|| format!("not a whole number: {}", py_repr_str(text)))
}

/// `int(text)`.
pub fn py_int(text: &str) -> Result<i64, String> {
    py_int_base(text, 10).and_then(|n| i64::try_from(n).map_err(|_| format!("{n} is out of range")))
}

fn guid_missing(guid: &str) -> String {
    format!("No device with guid '{guid}' exists")
}

/// `ConditionModel` and the models of its conditions.
pub struct ConditionEditor {
    logical_operator: i64,
    behavior: It,
    conds: Vec<Cond>,
    out: Vec<Effect>,
}

impl ConditionEditor {
    pub fn new(logical_operator: i64, behavior: It, conds: Vec<Cond>) -> Self {
        ConditionEditor {
            logical_operator,
            behavior,
            conds,
            out: Vec::new(),
        }
    }

    pub fn conditions(&self) -> &[Cond] {
        &self.conds
    }

    /// `logicalOperator`.
    pub fn logical_operator(&self) -> String {
        self.logical_operator.to_string()
    }

    fn run<T>(&mut self, f: impl FnOnce(&mut Self) -> Result<T, SlotError>) -> Outcome<T> {
        self.out.clear();
        let result = f(self);
        Outcome {
            effects: std::mem::take(&mut self.out),
            result,
        }
    }

    /// `GremlinError(text)`: logs, and is what the slot raises.
    fn gremlin(&mut self, text: impl Into<String>) -> SlotError {
        let text = text.into();
        self.out.push(Effect::Log("ERROR", text.clone()));
        SlotError::gremlin(text)
    }

    /// A signal that notifies a property of the action's editor: the program's notice, then
    /// the listeners.
    fn emit(&mut self, name: &'static str) {
        self.out.push(Effect::ActionsChanged);
        self.out.push(Effect::Signal(name));
    }

    /// A comparator replaced: the attribute set is a counted edit.
    fn counted(&mut self, changed: bool) {
        if changed {
            self.out.push(Effect::EditNoted);
        }
    }

    fn sig(&mut self, name: &'static str, i: usize) {
        self.out.push(Effect::ItemSignal(name, i));
    }

    // ---- The list -----------------------------------------------------------------

    /// `logicalOperators`.
    pub fn logical_operators() -> Value {
        json!([{"value": "1", "text": "Any"}, {"value": "2", "text": "All"}])
    }

    /// `conditionOperators`.
    pub fn condition_operators() -> Value {
        Value::Array(
            [
                Kind::Joystick,
                Kind::Keyboard,
                Kind::CurrentInput,
                Kind::VJoy,
                Kind::LogicalDevice,
                Kind::Mode,
            ]
            .iter()
            .map(|k| json!({"value": k.value().to_string(), "text": k.display()}))
            .collect(),
        )
    }

    /// `logicalOperator = value`.
    pub fn set_logical_operator(&mut self, value: &str) -> Outcome {
        self.run(|s| {
            let parsed = py_int(value).and_then(|n| match n {
                1 | 2 => Ok(n),
                n => Err(format!("{n} is not a valid logical operator")),
            });
            match parsed {
                Ok(n) => {
                    if n != s.logical_operator {
                        s.logical_operator = n;
                        s.out.push(Effect::EditNoted);
                        s.emit("logicalOperatorChanged");
                    }
                }
                Err(e) => s.out.push(Effect::Log(
                    "ERROR",
                    format!("Condition: Invalid logical operator value obtained: \"{e}\"."),
                )),
            }
            Ok(())
        })
    }

    /// `addCondition(condition, mode)`: `mode` is the mode a new mode test starts on (16 S45;
    /// the caller names the editor's own mode, so it is never an empty list); other kinds
    /// ignore it.
    pub fn add_condition(&mut self, condition: i64, mode: &str, env: &dyn Env) -> Outcome {
        self.run(|s| {
            let kind = Kind::from_value(condition).ok_or_else(|| {
                SlotError::BadValue(format!("{condition} is not a valid condition type"))
            })?;
            if kind == Kind::LogicalDevice && env.logical_controls().is_empty() {
                s.out.push(Effect::Program(
                    "showNotification:Condition:Add a Logical Device control first.",
                ));
                return Ok(());
            }
            let mut start = None;
            if kind == Kind::VJoy {
                start = env.first_claimed_output();
                if start.is_none() {
                    s.out.push(Effect::Program(
                        "showNotification:Condition:Claim an output on a vJoy output module first.",
                    ));
                    return Ok(());
                }
            }
            let mut cond = match kind {
                Kind::Joystick | Kind::Keyboard | Kind::CurrentInput => {
                    // The type (not Current Input's own) and the states are set over
                    // the base class's: counted edits.
                    let states = if kind == Kind::CurrentInput {
                        s.out.push(Effect::EditNoted);
                        vec![State::Current]
                    } else {
                        s.out.push(Effect::EditNoted);
                        Vec::new()
                    };
                    Cond {
                        kind,
                        comparator: None,
                        states,
                        modes: Vec::new(),
                    }
                }
                Kind::Mode => Cond {
                    kind,
                    comparator: None,
                    states: Vec::new(),
                    modes: if mode.is_empty() {
                        Vec::new()
                    } else {
                        vec![mode.to_owned()]
                    },
                },
                Kind::VJoy => {
                    let mut c = Cond {
                        kind,
                        comparator: None,
                        states: vec![State::VJoy {
                            id: 1,
                            it: It::Button,
                            input: 1,
                        }],
                        modes: Vec::new(),
                    };
                    s.out.push(Effect::EditNoted);
                    s.out.push(Effect::EditNoted);
                    s.counted(c.create_comparator(It::Button)?);
                    c
                }
                Kind::LogicalDevice => {
                    let mut c = Cond {
                        kind,
                        comparator: None,
                        states: Vec::new(),
                        modes: Vec::new(),
                    };
                    s.out.push(Effect::EditNoted);
                    if let Some(&(it, id)) = env.logical_controls().first() {
                        c.states = vec![logical_state(None, it, id, env)];
                        s.out.push(Effect::EditNoted);
                        s.counted(c.create_comparator(it)?);
                    }
                    c
                }
            };
            if let Some((vid, it, input)) = start {
                s.counted(cond.create_comparator(it)?);
                cond.states = vec![State::VJoy { id: vid, it, input }];
                s.out.push(Effect::EditNoted);
            }
            // A box nothing reaches has no input type: Current Input then starts with no test
            // and offers every type's (stage 1 Q7 a), U3 a); `comparator_kinds`).
            if kind == Kind::CurrentInput && s.behavior != It::Invalid {
                s.counted(cond.create_comparator(s.behavior)?);
            }
            s.conds.push(cond);
            s.out.push(Effect::NoteEdit);
            s.emit("conditionsChanged");
            Ok(())
        })
    }

    /// `removeCondition(index)`.
    pub fn remove_condition(&mut self, index: i64) -> Outcome {
        self.run(|s| {
            let len = s.conds.len() as i64;
            if index >= len {
                return Err(s.gremlin("Attempting to remove a non-existent condition."));
            }
            let at = if index < 0 { index + len } else { index };
            if at < 0 {
                return Err(SlotError::index_text("index out of range"));
            }
            s.conds.remove(at as usize);
            s.out.push(Effect::NoteEdit);
            s.emit("conditionsChanged");
            Ok(())
        })
    }

    // ---- One condition: what the editors have in common ---------------------------

    /// `_on_changed(what)` of the condition's editor (and `LogicalDeviceConditionModel`'s).
    fn changed(&mut self, i: usize, what: &str, env: &dyn Env) -> Result<(), SlotError> {
        match what {
            "states" => {
                self.names_of(i, env)?;
                self.sig("statesChanged", i);
                self.sig("comparatorChanged", i);
            }
            "comparator" => self.sig("comparatorChanged", i),
            "logical-input" => self.sig("logicalInputIdentifierChanged", i),
            _ => {}
        }
        Ok(())
    }

    /// `_create_comparator(input_type)`, then its `comparatorChanged`.
    fn make_comparator(&mut self, i: usize, it: It, env: &dyn Env) -> Result<(), SlotError> {
        if self.conds[i].create_comparator(it)? {
            self.out.push(Effect::EditNoted);
            self.changed(i, "comparator", env)?;
        }
        Ok(())
    }

    /// `_update_states(list)`: changed unless both lists are empty (the states compare by
    /// identity).
    fn update_states(
        &mut self,
        i: usize,
        states: Vec<State>,
        env: &dyn Env,
    ) -> Result<(), SlotError> {
        if states.is_empty() && self.conds[i].states.is_empty() {
            return Ok(());
        }
        self.conds[i].states = states;
        self.out.push(Effect::EditNoted);
        self.changed(i, "states", env)
    }

    /// The names of the condition's states (`states`), logging.
    fn names_of(&mut self, i: usize, env: &dyn Env) -> Result<Vec<String>, SlotError> {
        let mut names = Vec::new();
        for n in 0..self.conds[i].states.len() {
            let mut st = self.conds[i].states[n].clone();
            let name = self.display_name(&mut st, env);
            self.conds[i].states[n] = st;
            names.push(name?);
        }
        Ok(names)
    }

    fn display_name(&mut self, st: &mut State, env: &dyn Env) -> Result<String, SlotError> {
        Ok(match st {
            State::VJoy { id, it, input } => {
                let name = env
                    .vjoy_module_name(*id)
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| format!("vJoy {id}"));
                match it {
                    It::Axis => format!("{name} - Axis: {input}"),
                    It::Button => format!("{name} - Button: {input}"),
                    It::Hat => format!("{name} - Hat: {input}"),
                    other => {
                        return Err(self.gremlin(format!(
                            "ConditionAction: Invalid InputType {} in VJoyCondition.",
                            other.py_str()
                        )))
                    }
                }
            }
            State::Key { name, .. } => name.clone(),
            State::Current => "Current Input".to_owned(),
            State::Logical {
                it, input, present, ..
            } => {
                if *present {
                    env.logical_label(*it, *input).unwrap_or_default()
                } else {
                    "(missing)".to_owned()
                }
            }
            State::Joy {
                guid,
                it,
                input,
                osc_uid,
                joystick,
                lookup,
            } => {
                self.find_joystick(guid, joystick, lookup, env);
                if guid == UUID_OSC {
                    let row = osc_uid
                        .as_deref()
                        .filter(|u| !u.is_empty())
                        .and_then(|u| env.osc_label(u));
                    return Ok(format!(
                        "OSC - {}",
                        row.unwrap_or_else(|| "Missing input".to_owned())
                    ));
                }
                let mut input_name = env.ui_string(*it, *input);
                if *lookup {
                    input_name = env.input_name(guid, *it, *input);
                }
                let name = env.shown_name(guid);
                // S151: the one naming rule answers; its last step is "Unnamed device".
                let name = gremlin_core::modules::or_unnamed(&name);
                format!("{name} - {input_name}")
            }
        })
    }

    /// `_find_joystick()`.
    fn find_joystick(&mut self, guid: &str, joystick: &mut bool, lookup: &mut bool, env: &dyn Env) {
        if !*joystick {
            if env.joystick_present(guid) || guid == UUID_OSC {
                *joystick = true;
                if !*lookup {
                    *lookup = env.has_mapping(guid);
                }
            } else {
                self.out.push(Effect::Log("ERROR", guid_missing(guid)));
            }
        }
    }

    /// A joystick state, made as `JoystickCondition.State(...)` does.
    fn joy_state(
        &mut self,
        guid: &str,
        it: It,
        input: i64,
        osc_uid: Option<&str>,
        env: &dyn Env,
    ) -> State {
        let (mut it, mut input, mut uid) = (it, input, None);
        if guid == UUID_OSC {
            let (ident, u) = env.osc_resolve(osc_uid.filter(|u| !u.is_empty()), it, input);
            uid = u;
            if let Some((t, n)) = ident {
                it = t;
                input = n;
            }
        }
        let mut joystick = false;
        if env.joystick_present(guid) || guid == UUID_OSC {
            joystick = true;
        } else {
            self.out.push(Effect::Log("ERROR", guid_missing(guid)));
        }
        State::Joy {
            guid: guid.to_owned(),
            it,
            input,
            osc_uid: uid,
            joystick,
            lookup: env.has_mapping(guid),
        }
    }

    // ---- Reads ----------------------------------------------------------------------

    /// `canSwitch`.
    pub fn can_switch(&self, i: usize) -> bool {
        let c = &self.conds[i];
        match c.kind {
            Kind::Keyboard => true,
            Kind::Joystick => !c.states.is_empty()
                && c.states.iter().all(
                    |s| matches!(s, State::Joy { it: It::Button, guid, .. } if guid != UUID_OSC),
                ),
            _ => false,
        }
    }

    /// `isValid`.
    pub fn is_valid(&self, i: usize) -> bool {
        let c = &self.conds[i];
        // A mode test is finished when it lists a mode (16 S44; 05 S195).
        if c.kind == Kind::Mode {
            return !c.modes.is_empty();
        }
        // Current Input has no input to choose, but a test it needs (GC-ACTIONS-2-2).
        c.comparator.is_some() && (c.kind == Kind::CurrentInput || !c.states.is_empty())
    }

    /// `states`: the names, or the error raised reading them (the effects are the
    /// log lines made on the way).
    pub fn states(&mut self, i: usize, env: &dyn Env) -> Outcome<Vec<String>> {
        self.run(|s| s.names_of(i, env))
    }

    /// `conditionType`.
    pub fn condition_type(&self, i: usize) -> &'static str {
        self.conds[i].kind.name()
    }

    // ---- Current Input's test ---------------------------------------------------------

    /// The kinds of test a Current Input condition offers: its box's input type's one, or all
    /// three (range, pressed, direction) for a box nothing reaches (no input type yet). None
    /// for any other kind of condition.
    pub fn comparator_kinds(&self, i: usize) -> Vec<&'static str> {
        if self.conds[i].kind != Kind::CurrentInput {
            return Vec::new();
        }
        if self.behavior == It::Invalid {
            return vec!["range", "pressed", "direction"];
        }
        Comparator::for_input(self.behavior)
            .map(|c| vec![c.type_name()])
            .unwrap_or_default()
    }

    /// `setComparatorKind(name)` of a Current Input condition: its test becomes one of
    /// `comparator_kinds` (a test of that kind already held stays as it is).
    pub fn set_comparator_kind(&mut self, i: usize, name: &str, env: &dyn Env) -> Outcome {
        self.run(|s| {
            if !s.comparator_kinds(i).contains(&name) {
                return Err(SlotError::BadValue(format!(
                    "{name} is not a test this condition offers"
                )));
            }
            let it = match name {
                "range" => It::Axis,
                "pressed" => It::Button,
                _ => It::Hat,
            };
            s.make_comparator(i, it, env)
        })
    }

    // ---- Mode test --------------------------------------------------------------------

    /// `modes`: the modes a mode test lists.
    pub fn modes(&self, i: usize) -> &[String] {
        &self.conds[i].modes
    }

    /// `setMode(name, on)` of a mode test: the mode joins the list (at its end) or leaves it;
    /// asking for what already holds changes nothing (05 S195).
    pub fn set_mode(&mut self, i: usize, name: &str, on: bool) -> Outcome {
        self.run(|s| {
            let held = s.conds[i].modes.iter().position(|m| m == name);
            match (held, on) {
                (None, true) => s.conds[i].modes.push(name.to_owned()),
                (Some(at), false) => {
                    s.conds[i].modes.remove(at);
                }
                _ => return Ok(()),
            }
            s.out.push(Effect::EditNoted);
            s.sig("modesChanged", i);
            Ok(())
        })
    }

    // ---- vJoy condition -------------------------------------------------------------

    /// `vjoyDeviceId`, `vjoyInputId`, `vjoyInputType`.
    pub fn vjoy(&self, i: usize) -> (i64, i64, &'static str) {
        let (id, it, input) = self.vjoy_state(i);
        (id, input, it.name())
    }

    /// The condition's vJoy output. A damaged file can leave a vJoy condition with no
    /// output (spec 05 S107, GC-ACTIONS-2-1): it opens as unfinished with device -1, "nothing
    /// chosen" for the vJoy selector, so any output the user picks is a change.
    fn vjoy_state(&self, i: usize) -> (i64, It, i64) {
        match self.conds[i].states.first() {
            Some(State::VJoy { id, it, input }) => (*id, *it, *input),
            None => (-1, It::Button, 0),
            _ => unreachable!("not a vJoy condition"),
        }
    }

    /// `vjoyDeviceId = value`.
    pub fn set_vjoy_device_id(&mut self, i: usize, value: i64, env: &dyn Env) -> Outcome {
        self.run(|s| {
            let (id, it, input) = s.vjoy_state(i);
            if value != id {
                s.make_comparator(i, it, env)?;
                s.update_states(
                    i,
                    vec![State::VJoy {
                        id: value,
                        it,
                        input,
                    }],
                    env,
                )?;
            }
            Ok(())
        })
    }

    /// `vjoyInputId = value`.
    pub fn set_vjoy_input_id(&mut self, i: usize, value: i64, env: &dyn Env) -> Outcome {
        self.run(|s| {
            let (id, it, input) = s.vjoy_state(i);
            if value != input {
                s.update_states(
                    i,
                    vec![State::VJoy {
                        id,
                        it,
                        input: value,
                    }],
                    env,
                )?;
            }
            Ok(())
        })
    }

    /// `vjoyInputType = text`.
    pub fn set_vjoy_input_type(&mut self, i: usize, text: &str, env: &dyn Env) -> Outcome {
        self.run(|s| {
            let Some(new) = It::from_name(text) else {
                return Err(s.gremlin("Invalid type in lookup"));
            };
            let (id, it, input) = s.vjoy_state(i);
            if new != it {
                s.make_comparator(i, new, env)?;
                s.update_states(i, vec![State::VJoy { id, it: new, input }], env)?;
            }
            Ok(())
        })
    }

    // ---- Keyboard and Joystick conditions -------------------------------------------

    /// `KeyboardConditionModel.updateFromUserInput(data)`.
    pub fn keyboard_update(&mut self, i: usize, data: &[Ev], env: &dyn Env) -> Outcome {
        self.run(|s| {
            if data.is_empty() {
                return Ok(());
            }
            for ev in data {
                if ev.it != It::Key {
                    return Err(s.gremlin(format!(
                        "ConditionAction: Invalid InputType {} in KeyboardCondition.",
                        ev.it.py_str()
                    )));
                }
            }
            if s.conds[i].comparator.is_none() {
                s.make_comparator(i, It::Key, env)?;
            }
            let states = data
                .iter()
                .map(|e| State::Key {
                    scan: e.scan.0,
                    ext: e.scan.1,
                    name: env.key_name(e.scan.0, e.scan.1),
                })
                .collect();
            s.update_states(i, states, env)
        })
    }

    /// `JoystickConditionModel.updateFromUserInput(data)`.
    pub fn joystick_update(&mut self, i: usize, data: &[Ev], env: &dyn Env) -> Outcome {
        self.run(|s| {
            if data.is_empty() {
                return Ok(());
            }
            let first = data[0].it;
            if data.iter().any(|e| e.it != first) {
                return Err(s.gremlin(
                    "ConditionAction: Multiple InputType types present in a single condition.",
                ));
            }
            s.make_comparator(i, first, env)?;
            let states = data
                .iter()
                .map(|e| s.joy_state(&e.guid, e.it, e.id, None, env))
                .collect();
            s.update_states(i, states, env)
        })
    }

    /// `deviceNamesChanged` reaching a Joystick condition's editor.
    pub fn follow_names(&mut self, i: usize, env: &dyn Env) -> Outcome {
        self.run(|s| {
            s.names_of(i, env)?;
            s.sig("statesChanged", i);
            Ok(())
        })
    }

    /// `oscInputs`: the picker's rows, by label.
    pub fn osc_inputs(env: &dyn Env) -> Vec<(String, String)> {
        let mut rows: Vec<OscRow> = env
            .osc_rows()
            .into_iter()
            .filter(|r| matches!(r.it, It::Axis | It::Button))
            .collect();
        rows.sort_by_key(|r| pytext::casefold(&r.label));
        rows.into_iter()
            .map(|r| {
                let kind = if r.it == It::Axis { "Axis" } else { "Button" };
                (r.uid.clone(), format!("{} ({kind})", r.label))
            })
            .collect()
    }

    /// `setOscInput(uid)`.
    pub fn set_osc_input(&mut self, i: usize, uid: &str, env: &dyn Env) -> Outcome {
        self.run(|s| {
            let Some((it, id)) = env.osc_identifier(uid) else {
                return Ok(());
            };
            s.make_comparator(i, it, env)?;
            let st = s.joy_state(UUID_OSC, it, id, Some(uid), env);
            s.update_states(i, vec![st], env)
        })
    }

    // ---- Logical Device condition ---------------------------------------------------

    /// `logicalInputIdentifier`: the checked control's (device guid, type, id).
    pub fn logical_input(&self, i: usize, env: &dyn Env) -> Result<(String, It, i64), SlotError> {
        match self.conds[i].states.first() {
            Some(State::Logical { it, input, .. }) => Ok((env.logical_guid(), *it, *input)),
            _ => Err(SlotError::index()),
        }
    }

    /// `logicalInputIdentifier = identifier` (only its type and id are read).
    pub fn set_logical_input(&mut self, i: usize, it: It, id: i64, env: &dyn Env) -> Outcome {
        self.run(|s| {
            let (cur_it, cur_id) = match s.conds[i].states.first() {
                Some(State::Logical { it, input, .. }) => (*it, *input),
                _ => return Err(SlotError::index()),
            };
            if it != cur_it || id != cur_id {
                s.conds[i].states[0] = logical_state(None, it, id, env);
                s.out.push(Effect::NoteEdit);
                s.changed(i, "logical-input", env)?;
                let now = match &s.conds[i].states[0] {
                    State::Logical { it, .. } => *it,
                    _ => unreachable!(),
                };
                s.make_comparator(i, now, env)?;
            }
            Ok(())
        })
    }

    // ---- Comparators ----------------------------------------------------------------

    /// `lowerLimit = value`.
    pub fn set_lower(&mut self, i: usize, value: f64) -> Outcome {
        self.run(|s| {
            if let Some(Comparator::Range { lower, .. }) = &mut s.conds[i].comparator {
                if *lower != value {
                    *lower = value;
                    s.out.push(Effect::EditNoted);
                    s.sig("comparator.lowerLimitChanged", i);
                }
            }
            Ok(())
        })
    }

    /// `upperLimit = value`.
    pub fn set_upper(&mut self, i: usize, value: f64) -> Outcome {
        self.run(|s| {
            if let Some(Comparator::Range { upper, .. }) = &mut s.conds[i].comparator {
                if *upper != value {
                    *upper = value;
                    s.out.push(Effect::EditNoted);
                    s.sig("comparator.upperLimitChanged", i);
                }
            }
            Ok(())
        })
    }

    /// `isPressed = value`.
    pub fn set_is_pressed(&mut self, i: usize, value: bool) -> Outcome {
        self.run(|s| {
            if let Some(Comparator::Pressed { is_pressed, .. }) = &mut s.conds[i].comparator {
                if *is_pressed != value {
                    *is_pressed = value;
                    s.out.push(Effect::EditNoted);
                    s.sig("comparator.isPressedChanged", i);
                }
            }
            Ok(())
        })
    }

    /// `test = value` ("pressed" or "switched"; anything else is ignored).
    pub fn set_test(&mut self, i: usize, value: &str) -> Outcome {
        self.run(|s| {
            if !matches!(value, "pressed" | "switched") {
                return Ok(());
            }
            if let Some(Comparator::Pressed { test, .. }) = &mut s.conds[i].comparator {
                if test != value {
                    *test = value.to_owned();
                    s.out.push(Effect::EditNoted);
                    s.sig("comparator.testChanged", i);
                }
            }
            Ok(())
        })
    }

    /// `hat<Direction> = on` of the direction comparator's list.
    pub fn set_hat(&mut self, i: usize, direction: &str, on: bool) -> Outcome {
        self.run(|s| {
            if let Some(Comparator::Direction(list)) = &mut s.conds[i].comparator {
                let at = list.iter().position(|d| d == direction);
                match (on, at) {
                    (true, None) => {
                        list.push(direction.to_owned());
                        s.sig("comparator.hat.directionsChanged", i);
                    }
                    (false, Some(n)) => {
                        list.remove(n);
                        s.sig("comparator.hat.directionsChanged", i);
                    }
                    _ => {}
                }
            }
            Ok(())
        })
    }

    /// `hat<Direction>`.
    pub fn hat(&self, i: usize, direction: &str) -> bool {
        matches!(&self.conds[i].comparator, Some(Comparator::Direction(l)) if l.iter().any(|d| d == direction))
    }

    // ---- The golden files' view ----------------------------------------------------

    /// Every property of every condition, in the golden files' form.
    pub fn state(&mut self, env: &dyn Env) -> Value {
        let mut conds = Vec::new();
        for i in 0..self.conds.len() {
            let mut d = serde_json::Map::new();
            d.insert("type".into(), json!(self.condition_type(i)));
            d.insert("canSwitch".into(), json!(self.can_switch(i)));
            d.insert("isValid".into(), json!(self.is_valid(i)));
            let names = self.states(i, env).result;
            d.insert(
                "states".into(),
                match names {
                    Ok(n) => json!(n),
                    Err(e) => json!(format!("!{e}")),
                },
            );
            d.insert(
                "comparator".into(),
                self.conds[i]
                    .comparator
                    .as_ref()
                    .map_or(Value::Null, Comparator::json),
            );
            if let Some(c) = &self.conds[i].comparator {
                d.insert("typeName".into(), json!(c.type_name()));
                if matches!(c, Comparator::Direction(_)) {
                    let hats: serde_json::Map<String, Value> = HATS
                        .iter()
                        .map(|h| ((*h).to_owned(), json!(self.hat(i, h))))
                        .collect();
                    d.insert("hats".into(), Value::Object(hats));
                }
            }
            if self.conds[i].kind == Kind::Mode {
                d.insert("modes".into(), json!(self.conds[i].modes));
            }
            if self.conds[i].kind == Kind::VJoy {
                let (a, b, c) = self.vjoy(i);
                d.insert("vjoy".into(), json!([a, b, c]));
            }
            if self.conds[i].kind == Kind::LogicalDevice {
                d.insert(
                    "logical".into(),
                    match self.logical_input(i, env) {
                        Ok((g, it, id)) => json!([it.name(), id, g]),
                        Err(e) => json!(format!("!{e}")),
                    },
                );
            }
            conds.push(Value::Object(d));
        }
        json!({"op": self.logical_operator(), "conds": conds, "n": self.conds.len()})
    }
}

/// `LogicalDeviceCondition.State(input_type, input_id, uid)`.
fn logical_state(uid: Option<&str>, it: It, id: i64, env: &dyn Env) -> State {
    let (ident, uid) = env.logical_resolve(uid, it, id);
    let (it, input) = ident.unwrap_or((it, id));
    State::Logical {
        it,
        input,
        uid,
        present: ident.is_some(),
    }
}

impl Cond {
    /// `_create_comparator(input_type)`: a comparator of the class the input needs when the
    /// one held is another class; true when it was replaced.
    fn create_comparator(&mut self, it: It) -> Result<bool, SlotError> {
        let wanted = Comparator::for_input(it).ok_or_else(|| it.key_error())?;
        match &self.comparator {
            Some(c) if c.same_class(&wanted) => Ok(false),
            _ => {
                self.comparator = Some(wanted);
                Ok(true)
            }
        }
    }
}

#[cfg(test)]
mod tests;
