// SPDX-License-Identifier: GPL-3.0-only

//! One script variable as the program holds it (`AbstractVariable` and its 11 classes): its
//! `value`, `is_valid`, `from_xml` and `to_xml`, the ranges, the options and the references to
//! the Logical Device and OSC.
//!
//! What a script file declares comes from the scripting crate ([`Declared`]); the values live
//! here, so the Scripts page reads and writes them without the interpreter.

use crate::error::GremlinError;
use crate::event::InputType;
use crate::keys::Key;
use crate::logical_device::LogicalDeviceRows;
use crate::logical_rows::{Ident, LogicalRow, Ref};
use crate::osc_device::OscDevice;
use crate::osc_rows::OscRow;
use crate::profile_model::actions::property;
use crate::profile_xml::{py_bool, Element, Node};
use crate::py_repr::{float_repr, str_repr};
use crate::pyfloat::{python_float, python_int};

use super::error::ScriptError;

/// A value as the page passes it (the types a variable holds).
#[derive(Clone, Debug)]
pub enum Value {
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
}

impl Value {
    /// The number the old program compares it as (`bool` and `int` are numbers).
    fn number(&self) -> Option<f64> {
        match self {
            Value::Bool(b) => Some(f64::from(u8::from(*b))),
            Value::Int(i) => Some(*i as f64),
            Value::Float(f) => Some(*f),
            Value::Text(_) => None,
        }
    }

    /// `repr(value)`.
    fn repr(&self) -> String {
        match self {
            Value::Bool(b) => py_bool(*b).to_owned(),
            Value::Int(i) => i.to_string(),
            Value::Float(f) => float_repr(*f),
            Value::Text(t) => str_repr(t),
        }
    }

    fn type_name(&self) -> &'static str {
        match self {
            Value::Bool(_) => "bool",
            Value::Int(_) => "int",
            Value::Float(_) => "float",
            Value::Text(_) => "str",
        }
    }
}

impl PartialEq for Value {
    fn eq(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::Text(a), Value::Text(b)) => a == b,
            (Value::Text(_), _) | (_, Value::Text(_)) => false,
            (Value::Int(a), Value::Int(b)) => a == b,
            (a, b) => a.number() == b.number(),
        }
    }
}

/// What one declared variable class is (the model class of the page).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Bool,
    Float,
    Int,
    Keyboard,
    LogicalDevice,
    OscInput,
    Mode,
    Selection,
    String,
    PhysicalInput,
    VirtualInput,
}

impl Class {
    /// The `xml_tag`.
    pub fn tag(self) -> &'static str {
        match self {
            Class::Bool => "bool",
            Class::Float => "float",
            Class::Int => "int",
            Class::Keyboard => "keyboard",
            Class::LogicalDevice => "logical-device",
            Class::OscInput => "osc-input",
            Class::Mode => "mode",
            Class::Selection => "selection",
            Class::String => "string",
            Class::PhysicalInput => "physical-input",
            Class::VirtualInput => "vjoy",
        }
    }

    /// What a value of this class is, in the words a reader knows ("a whole number").
    pub fn words(self) -> &'static str {
        match self {
            Class::Bool => "a Yes or No value",
            Class::Float => "a decimal number",
            Class::Int => "a whole number",
            Class::Keyboard => "a key",
            Class::LogicalDevice => "a Logical Device control",
            Class::OscInput => "an OSC input",
            Class::Mode => "a mode",
            Class::Selection => "a choice",
            Class::String => "text",
            Class::PhysicalInput => "a device input",
            Class::VirtualInput => "a vJoy output",
        }
    }

    /// The saved class name of the variable kind, as the profile file writes it.
    pub fn class_name(self) -> &'static str {
        match self {
            Class::Bool => "BoolVariable",
            Class::Float => "FloatVariable",
            Class::Int => "IntegerVariable",
            Class::Keyboard => "KeyboardVariable",
            Class::LogicalDevice => "LogicalDeviceVariable",
            Class::OscInput => "OscInputVariable",
            Class::Mode => "ModeVariable",
            Class::Selection => "SelectionVariable",
            Class::String => "StringVariable",
            Class::PhysicalInput => "PhysicalInputVariable",
            Class::VirtualInput => "VirtualInputVariable",
        }
    }

    /// The class a saved `<variable type="...">` stands for.
    pub fn of_tag(tag: &str) -> Option<Class> {
        Some(match tag {
            "bool" => Class::Bool,
            "float" => Class::Float,
            "int" => Class::Int,
            "keyboard" => Class::Keyboard,
            "logical-device" => Class::LogicalDevice,
            "osc-input" => Class::OscInput,
            "mode" => Class::Mode,
            "selection" => Class::Selection,
            "string" => Class::String,
            "physical-input" => Class::PhysicalInput,
            "vjoy" => Class::VirtualInput,
            _ => return None,
        })
    }
}

/// What a script file declares for one variable (the constructor's arguments).
#[derive(Clone, Debug, PartialEq)]
pub struct Declared {
    pub name: String,
    pub description: String,
    pub is_optional: bool,
    pub shape: Shape,
}

/// The class and its own arguments.
#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Bool { value: bool },
    Float { value: f64, min: f64, max: f64 },
    Int { value: i64, min: i64, max: i64 },
    Keyboard,
    LogicalDevice { valid_types: Vec<InputType> },
    OscInput { valid_types: Vec<InputType> },
    Mode,
    Selection { options: Vec<String>, index: usize },
    String { value: String },
    PhysicalInput { valid_types: Vec<InputType> },
    VirtualInput { valid_types: Vec<InputType> },
}

/// `keyboard.key_from_code` on the program's key tables.
pub trait KeyFromCode: Send + Sync {
    fn key_from_code(&self, scan_code: u32, is_extended: bool) -> Result<Key, GremlinError>;
}

/// What a Logical Device variable asks of the Logical Device (`LogicalDevice()`).
pub trait LogicalRefs: Send + Sync {
    /// `inputs_of_type(types)`: by type name, then the label's natural order.
    fn inputs_of_type(&self, types: &[InputType]) -> Vec<LogicalRow>;
    /// `create(kind)`: a new control of the type.
    ///
    /// # Errors
    /// The text of the refusal.
    fn create(&self, kind: InputType) -> Result<LogicalRow, String>;
    fn identifier_of_uid(&self, uid: &str) -> Option<Ident>;
    fn uid_of(&self, kind: InputType, id: i64) -> Option<String>;
    fn exists(&self, ident: Ident) -> bool;
    /// `self[ident].label`; the text of the old program's `KeyError` for a control that is not
    /// there.
    ///
    /// # Errors
    /// No such control.
    fn label_of(&self, ident: Ident) -> Result<String, String>;
    /// `resolve_logical_reference(uid, type, id)`.
    fn resolve_reference(
        &self,
        uid: Option<&str>,
        kind: InputType,
        id: i64,
    ) -> (Option<Ident>, Option<String>);
}

impl LogicalRefs for LogicalDeviceRows {
    fn inputs_of_type(&self, types: &[InputType]) -> Vec<LogicalRow> {
        LogicalDeviceRows::inputs_of_type(self, types)
    }
    fn create(&self, kind: InputType) -> Result<LogicalRow, String> {
        self.edit(|rows| rows.create(kind, None, None, "", "", None))
            .map_err(|e| e.to_string())
    }
    fn identifier_of_uid(&self, uid: &str) -> Option<Ident> {
        LogicalDeviceRows::identifier_of_uid(self, uid)
    }
    fn uid_of(&self, kind: InputType, id: i64) -> Option<String> {
        LogicalDeviceRows::uid_of(self, kind, id)
    }
    fn exists(&self, ident: Ident) -> bool {
        LogicalDeviceRows::exists(self, Ref::Ident(ident))
    }
    fn label_of(&self, ident: Ident) -> Result<String, String> {
        self.get(Ref::Ident(ident))
            .map(|row| row.label)
            .map_err(|e| e.to_string())
    }
    fn resolve_reference(
        &self,
        uid: Option<&str>,
        kind: InputType,
        id: i64,
    ) -> (Option<Ident>, Option<String>) {
        LogicalDeviceRows::resolve_reference(self, uid, Some(kind), Some(id))
    }
}

/// What an OSC input variable asks of OSC's inputs (`OscDevice().rows`).
pub trait OscRefs: Send + Sync {
    fn rows(&self) -> Vec<OscRow>;
    fn by_uid(&self, uid: &str) -> Option<OscRow>;
}

impl OscRefs for OscDevice {
    fn rows(&self) -> Vec<OscRow> {
        OscDevice::rows(self)
    }
    fn by_uid(&self, uid: &str) -> Option<OscRow> {
        OscDevice::by_uid(self, uid)
    }
}

/// The outside a variable reads: the Logical Device, OSC's inputs, the profile's modes and
/// the key tables.
pub struct Ctx<'a> {
    pub logical: &'a dyn LogicalRefs,
    pub osc: &'a dyn OscRefs,
    pub modes: &'a [String],
    pub first_mode: &'a str,
    pub keys: &'a dyn KeyFromCode,
}

/// The data of one variable.
#[derive(Clone, Debug)]
pub enum Data {
    Bool(Value),
    Float {
        value: Value,
        min: f64,
        max: f64,
    },
    Int {
        value: Value,
        min: i64,
        max: i64,
    },
    Keyboard(Option<Key>),
    LogicalDevice {
        ident: Ident,
        uid: Option<String>,
        valid_types: Vec<InputType>,
    },
    OscInput {
        uid: Option<String>,
        valid_types: Vec<InputType>,
    },
    Mode(String),
    Selection {
        options: Vec<String>,
        index: usize,
    },
    Text(Value),
    PhysicalInput {
        guid: Option<String>,
        input_type: InputType,
        input_id: i64,
        valid_types: Vec<InputType>,
    },
    VirtualInput {
        vjoy_id: i64,
        input_type: InputType,
        input_id: i64,
        valid_types: Vec<InputType>,
    },
}

/// One variable of a script.
#[derive(Clone, Debug)]
pub struct Var {
    pub name: String,
    pub description: String,
    pub is_optional: bool,
    pub data: Data,
}

fn no_attribute(class: Class, attribute: &str) -> ScriptError {
    ScriptError::NoSuchPart(format!(
        "a {} variable has no {attribute}",
        class.class_name()
    ))
}

fn first_type(valid_types: &[InputType]) -> Result<InputType, String> {
    valid_types
        .first()
        .copied()
        .ok_or_else(|| "This variable can't hold a button, axis or hat.".to_owned())
}

/// `clamp_value(value, min, max)` with the old program's `max` and `min` picking (the first of
/// equals).
fn clamp(value: &Value, lo: Value, hi: Value) -> Result<Value, ScriptError> {
    let (lo, hi) = match (lo.number(), hi.number()) {
        (Some(l), Some(h)) if l > h => (hi, lo),
        _ => (lo, hi),
    };
    let above = |a: &Value, b: &Value| -> Result<bool, ScriptError> {
        match (a.number(), b.number()) {
            (Some(x), Some(y)) => Ok(x > y),
            _ => Err(ScriptError::WrongType(format!(
                "can't compare a {} with a {}",
                a.type_name(),
                b.type_name()
            ))),
        }
    };
    // max(min_val, value): the later one only when it is larger.
    let raised = if above(value, &lo)? {
        value.clone()
    } else {
        lo
    };
    // min(max_val, raised): the later one only when it is smaller.
    Ok(if above(&hi, &raised)? { raised } else { hi })
}

impl Var {
    /// The class of the variable.
    pub fn class(&self) -> Class {
        match &self.data {
            Data::Bool(_) => Class::Bool,
            Data::Float { .. } => Class::Float,
            Data::Int { .. } => Class::Int,
            Data::Keyboard(_) => Class::Keyboard,
            Data::LogicalDevice { .. } => Class::LogicalDevice,
            Data::OscInput { .. } => Class::OscInput,
            Data::Mode(_) => Class::Mode,
            Data::Selection { .. } => Class::Selection,
            Data::Text(_) => Class::String,
            Data::PhysicalInput { .. } => Class::PhysicalInput,
            Data::VirtualInput { .. } => Class::VirtualInput,
        }
    }

    /// The variable a declaration makes with the script's own defaults. A Logical Device
    /// variable names the first control of its types, making one when there is none
    /// (`LogicalDeviceVariable`).
    ///
    /// # Errors
    /// The Logical Device refused a new control (the text of the load error).
    pub fn declared(d: &Declared, ctx: &Ctx<'_>) -> Result<Var, String> {
        let data = match &d.shape {
            Shape::Bool { value } => Data::Bool(Value::Bool(*value)),
            Shape::Float { value, min, max } => Data::Float {
                value: Value::Float(*value),
                min: *min,
                max: *max,
            },
            Shape::Int { value, min, max } => Data::Int {
                value: Value::Int(*value),
                min: *min,
                max: *max,
            },
            Shape::Keyboard => Data::Keyboard(None),
            Shape::LogicalDevice { valid_types } => {
                let first = ctx.logical.inputs_of_type(valid_types).into_iter().next();
                let row = match first {
                    Some(row) => row,
                    None => ctx.logical.create(first_type(valid_types)?)?,
                };
                Data::LogicalDevice {
                    ident: row.ident(),
                    uid: Some(row.uid.clone()).filter(|u| !u.is_empty()),
                    valid_types: valid_types.clone(),
                }
            }
            Shape::OscInput { valid_types } => Data::OscInput {
                uid: None,
                valid_types: valid_types.clone(),
            },
            Shape::Mode => Data::Mode(ctx.first_mode.to_owned()),
            Shape::Selection { options, index } => Data::Selection {
                options: options.clone(),
                index: *index,
            },
            Shape::String { value } => Data::Text(Value::Text(value.clone())),
            Shape::PhysicalInput { valid_types } => Data::PhysicalInput {
                guid: None,
                input_type: first_type(valid_types)?,
                input_id: 1,
                valid_types: valid_types.clone(),
            },
            Shape::VirtualInput { valid_types } => Data::VirtualInput {
                vjoy_id: 1,
                input_type: first_type(valid_types)?,
                input_id: 1,
                valid_types: valid_types.clone(),
            },
        };
        Ok(Var {
            name: d.name.clone(),
            description: d.description.clone(),
            is_optional: d.is_optional,
            data,
        })
    }

    // ---- the Logical Device and OSC ----------------------------------------------------

    fn current(ident: Ident, uid: &Option<String>, ctx: &Ctx<'_>) -> Ident {
        uid.as_deref()
            .and_then(|u| ctx.logical.identifier_of_uid(u))
            .unwrap_or(ident)
    }

    fn logical_missing(uid: &Option<String>, ctx: &Ctx<'_>) -> bool {
        uid.as_deref()
            .is_some_and(|u| ctx.logical.identifier_of_uid(u).is_none())
    }

    fn osc_row(uid: &Option<String>, ctx: &Ctx<'_>) -> Option<OscRow> {
        uid.as_deref().and_then(|u| ctx.osc.by_uid(u))
    }

    /// `variable.is_valid()`.
    pub fn is_valid(&self, ctx: &Ctx<'_>) -> bool {
        match &self.data {
            Data::Bool(v) => *v == Value::Bool(true) || *v == Value::Bool(false),
            Data::Float { value, .. } => value.number().is_some(),
            Data::Int { value, .. } => matches!(value, Value::Bool(_) | Value::Int(_)),
            Data::Keyboard(key) => key.is_some(),
            Data::LogicalDevice { ident, uid, .. } => {
                !Self::logical_missing(uid, ctx)
                    && ctx.logical.exists(Self::current(*ident, uid, ctx))
            }
            Data::OscInput { uid, valid_types } => {
                Self::osc_row(uid, ctx).is_some_and(|row| valid_types.contains(&row.input_type))
            }
            Data::Mode(mode) => ctx.modes.contains(mode),
            Data::Selection { .. } => true,
            Data::Text(value) => matches!(value, Value::Text(t) if !t.is_empty()),
            Data::PhysicalInput {
                guid,
                input_type,
                valid_types,
                ..
            } => guid.is_some() && valid_types.contains(input_type),
            Data::VirtualInput {
                input_type,
                valid_types,
                ..
            } => valid_types.contains(input_type),
        }
    }

    // ---- values ------------------------------------------------------------------------

    /// `variable.value` of a bool, float, int, string, mode or selection variable.
    pub fn value(&self) -> Result<Value, ScriptError> {
        match &self.data {
            Data::Bool(v) | Data::Text(v) => Ok(v.clone()),
            Data::Float { value, .. } | Data::Int { value, .. } => Ok(value.clone()),
            Data::Mode(m) => Ok(Value::Text(m.clone())),
            Data::Selection { options, index } => Ok(Value::Text(options[*index].clone())),
            _ => Err(no_attribute(self.class(), "value")),
        }
    }

    /// `variable.value = value`.
    ///
    /// # Errors
    /// A text that is no option (`ValueError`), a text where a number is clamped
    /// (`TypeError`).
    pub fn set_value(&mut self, value: Value) -> Result<(), ScriptError> {
        let class = self.class();
        match &mut self.data {
            Data::Bool(v) | Data::Text(v) => *v = value,
            Data::Float {
                value: held,
                min,
                max,
            } => *held = clamp(&value, Value::Float(*min), Value::Float(*max))?,
            Data::Int {
                value: held,
                min,
                max,
            } => *held = clamp(&value, Value::Int(*min), Value::Int(*max))?,
            Data::Mode(mode) => {
                *mode = match value {
                    Value::Text(t) => t,
                    other => other.repr(),
                }
            }
            Data::Selection { options, index } => {
                let found = match &value {
                    Value::Text(t) => options.iter().position(|o| o == t),
                    _ => None,
                };
                *index = found.ok_or_else(|| {
                    ScriptError::BadValue(format!("{} is not one of the options", value.repr()))
                })?;
            }
            _ => return Err(no_attribute(class, "value")),
        }
        Ok(())
    }

    /// `(min_value, max_value)` of a float or int variable.
    pub fn range(&self) -> Result<(f64, f64), ScriptError> {
        match &self.data {
            Data::Float { min, max, .. } => Ok((*min, *max)),
            Data::Int { min, max, .. } => Ok((*min as f64, *max as f64)),
            _ => Err(no_attribute(self.class(), "min_value")),
        }
    }

    /// `SelectionVariable.options`.
    pub fn options(&self) -> Result<Vec<String>, ScriptError> {
        match &self.data {
            Data::Selection { options, .. } => Ok(options.clone()),
            _ => Err(no_attribute(self.class(), "options")),
        }
    }

    /// `variable.valid_types`.
    pub fn valid_types(&self) -> Result<Vec<InputType>, ScriptError> {
        match &self.data {
            Data::LogicalDevice { valid_types, .. }
            | Data::OscInput { valid_types, .. }
            | Data::PhysicalInput { valid_types, .. }
            | Data::VirtualInput { valid_types, .. } => Ok(valid_types.clone()),
            _ => Err(no_attribute(self.class(), "valid_types")),
        }
    }

    /// The chosen key, none when no key is chosen.
    pub fn key(&self) -> Result<Option<Key>, ScriptError> {
        match &self.data {
            Data::Keyboard(key) => Ok(key.clone()),
            _ => Err(no_attribute(self.class(), "value")),
        }
    }

    pub fn set_key(&mut self, key: Key) -> Result<(), ScriptError> {
        match &mut self.data {
            Data::Keyboard(held) => {
                *held = Some(key);
                Ok(())
            }
            _ => Err(no_attribute(self.class(), "value")),
        }
    }

    /// `variable.value.label` of a Logical Device variable (`KeyError` when the control is
    /// not there).
    pub fn ld_label(&self, ctx: &Ctx<'_>) -> Result<String, ScriptError> {
        match &self.data {
            Data::LogicalDevice { ident, uid, .. } => ctx
                .logical
                .label_of(Self::current(*ident, uid, ctx))
                .map_err(ScriptError::NotFound),
            _ => Err(no_attribute(self.class(), "value")),
        }
    }

    /// The control the variable shows now (`_shown_logical`).
    pub fn ld_shown(&self, ctx: &Ctx<'_>) -> Result<(InputType, i64), ScriptError> {
        match &self.data {
            Data::LogicalDevice { ident, uid, .. } => {
                let shown = Self::current(*ident, uid, ctx);
                Ok((shown.kind, shown.id))
            }
            _ => Err(no_attribute(self.class(), "_identifier")),
        }
    }

    /// Points the variable at the control and stores its permanent id.
    pub fn ld_set(&mut self, kind: InputType, id: i64, ctx: &Ctx<'_>) -> Result<(), ScriptError> {
        let class = self.class();
        match &mut self.data {
            Data::LogicalDevice { ident, uid, .. } => {
                *ident = Ident::new(kind, id);
                *uid = ctx.logical.uid_of(kind, id).filter(|u| !u.is_empty());
                Ok(())
            }
            _ => Err(no_attribute(class, "value")),
        }
    }

    /// `variable.choices()` as (permanent id, label), by label.
    pub fn osc_choices(&self, ctx: &Ctx<'_>) -> Result<Vec<(String, String)>, ScriptError> {
        match &self.data {
            Data::OscInput { valid_types, .. } => {
                let mut rows: Vec<OscRow> = ctx
                    .osc
                    .rows()
                    .into_iter()
                    .filter(|r| valid_types.contains(&r.input_type))
                    .collect();
                rows.sort_by_cached_key(|r| crate::pytext::casefold(&r.label));
                Ok(rows
                    .into_iter()
                    .map(|r| {
                        let uid = r
                            .uid_text()
                            .map_or_else(|| crate::osc_rows::value_str(&r.uid), str::to_owned);
                        (uid, r.label)
                    })
                    .collect())
            }
            _ => Err(no_attribute(self.class(), "choices")),
        }
    }

    pub fn osc_is_missing(&self, ctx: &Ctx<'_>) -> Result<bool, ScriptError> {
        match &self.data {
            Data::OscInput { uid, .. } => Ok(uid.is_some() && Self::osc_row(uid, ctx).is_none()),
            _ => Err(no_attribute(self.class(), "is_missing")),
        }
    }

    pub fn osc_uid(&self) -> Result<Option<String>, ScriptError> {
        match &self.data {
            Data::OscInput { uid, .. } => Ok(uid.clone()),
            _ => Err(no_attribute(self.class(), "uid")),
        }
    }

    pub fn set_osc_uid(&mut self, text: &str) -> Result<(), ScriptError> {
        let class = self.class();
        match &mut self.data {
            Data::OscInput { uid, .. } => {
                *uid = Some(text.to_owned()).filter(|u| !u.is_empty());
                Ok(())
            }
            _ => Err(no_attribute(class, "uid")),
        }
    }

    /// `(device guid, type, id)` of a physical input variable.
    pub fn physical(&self) -> Result<(Option<String>, InputType, i64), ScriptError> {
        match &self.data {
            Data::PhysicalInput {
                guid,
                input_type,
                input_id,
                ..
            } => Ok((guid.clone(), *input_type, *input_id)),
            _ => Err(no_attribute(self.class(), "value")),
        }
    }

    pub fn set_physical(
        &mut self,
        new_guid: &str,
        kind: InputType,
        id: i64,
    ) -> Result<(), ScriptError> {
        let class = self.class();
        match &mut self.data {
            Data::PhysicalInput {
                guid,
                input_type,
                input_id,
                ..
            } => {
                *guid = Some(new_guid.to_owned());
                *input_type = kind;
                *input_id = id;
                Ok(())
            }
            _ => Err(no_attribute(class, "value")),
        }
    }

    fn virtual_parts(&mut self) -> Result<(&mut i64, &mut InputType, &mut i64), ScriptError> {
        let class = self.class();
        match &mut self.data {
            Data::VirtualInput {
                vjoy_id,
                input_type,
                input_id,
                ..
            } => Ok((vjoy_id, input_type, input_id)),
            _ => Err(no_attribute(class, "_input_type")),
        }
    }

    pub fn virtual_type(&self) -> Result<InputType, ScriptError> {
        match &self.data {
            Data::VirtualInput { input_type, .. } => Ok(*input_type),
            _ => Err(no_attribute(self.class(), "_input_type")),
        }
    }

    pub fn set_virtual_type(&mut self, kind: InputType) -> Result<(), ScriptError> {
        *self.virtual_parts()?.1 = kind;
        Ok(())
    }

    pub fn virtual_input_id(&self) -> Result<i64, ScriptError> {
        match &self.data {
            Data::VirtualInput { input_id, .. } => Ok(*input_id),
            _ => Err(no_attribute(self.class(), "input_id")),
        }
    }

    pub fn set_virtual_input_id(&mut self, id: i64) -> Result<(), ScriptError> {
        *self.virtual_parts()?.2 = id;
        Ok(())
    }

    pub fn vjoy_id(&self) -> Result<i64, ScriptError> {
        match &self.data {
            Data::VirtualInput { vjoy_id, .. } => Ok(*vjoy_id),
            _ => Err(no_attribute(self.class(), "vjoy_id")),
        }
    }

    pub fn set_vjoy_id(&mut self, id: i64) -> Result<(), ScriptError> {
        *self.virtual_parts()?.0 = id;
        Ok(())
    }

    // ---- XML out -----------------------------------------------------------------------

    fn node(&self) -> Element {
        let mut node = Element::new("variable");
        node.set_attribute("type", self.class().tag());
        node.children
            .push(Node::Element(property("string", "name", &self.name)));
        node
    }

    fn push(node: &mut Element, kind: &str, name: &str, value: &str) {
        node.children
            .push(Node::Element(property(kind, name, value)));
    }

    /// `variable.to_xml()`: none for a variable that is not valid; a Logical Device or OSC
    /// variable whose control or input is gone is kept. A bool variable that holds 0 or 1
    /// (valid in the old program) is written as the bool it equals, where the old program's
    /// `to_xml` raised a `ProfileError` and the save failed (PY-BOOL-VARIABLE-NOT-BOOL).
    pub fn to_xml(&self, ctx: &Ctx<'_>) -> Option<Element> {
        let missing = match &self.data {
            Data::LogicalDevice { uid, .. } => Self::logical_missing(uid, ctx),
            Data::OscInput { uid, .. } => uid.is_some() && Self::osc_row(uid, ctx).is_none(),
            _ => false,
        };
        if !missing && !self.is_valid(ctx) {
            return None;
        }
        let mut node = self.node();
        match &self.data {
            Data::Bool(value) => {
                let on = match value {
                    Value::Bool(b) => *b,
                    other => other.number()? == 1.0,
                };
                Self::push(&mut node, "bool", "value", py_bool(on));
            }
            Data::Float { value, .. } => match value {
                Value::Float(f) => Self::push(&mut node, "float", "value", &float_repr(*f)),
                Value::Int(i) => Self::push(&mut node, "int", "value", &i.to_string()),
                Value::Bool(b) => Self::push(&mut node, "int", "value", py_bool(*b)),
                Value::Text(_) => return None,
            },
            Data::Int { value, .. } => match value {
                Value::Int(i) => Self::push(&mut node, "int", "value", &i.to_string()),
                Value::Bool(b) => Self::push(&mut node, "int", "value", py_bool(*b)),
                _ => return None,
            },
            Data::Keyboard(Some(key)) => {
                Self::push(&mut node, "int", "scan-code", &key.scan_code().to_string());
                Self::push(&mut node, "bool", "is-extended", py_bool(key.is_extended()));
            }
            Data::Keyboard(None) => return None,
            Data::LogicalDevice { ident, uid, .. } => {
                let shown = Self::current(*ident, uid, ctx);
                Self::push(&mut node, "input_type", "input-type", shown.kind.name());
                Self::push(&mut node, "int", "input-id", &shown.id.to_string());
                if let Some(uid) = uid.as_deref().filter(|u| !u.is_empty()) {
                    node.set_attribute("uid", uid);
                }
            }
            Data::OscInput { uid, .. } => {
                if let Some(uid) = uid.as_deref().filter(|u| !u.is_empty()) {
                    node.set_attribute("uid", uid);
                }
            }
            Data::Mode(mode) => Self::push(&mut node, "string", "value", mode),
            Data::Selection { index, .. } => {
                Self::push(&mut node, "int", "index", &index.to_string());
            }
            Data::Text(Value::Text(t)) => Self::push(&mut node, "string", "value", t),
            Data::Text(_) => return None,
            Data::PhysicalInput {
                guid,
                input_type,
                input_id,
                ..
            } => {
                Self::push(
                    &mut node,
                    "uuid",
                    "device-guid",
                    guid.as_deref().unwrap_or_default(),
                );
                Self::push(&mut node, "input_type", "input-type", input_type.name());
                Self::push(&mut node, "int", "input-id", &input_id.to_string());
            }
            Data::VirtualInput {
                vjoy_id,
                input_type,
                input_id,
                ..
            } => {
                Self::push(&mut node, "int", "vjoy-id", &vjoy_id.to_string());
                Self::push(&mut node, "input_type", "input-type", input_type.name());
                Self::push(&mut node, "int", "input-id", &input_id.to_string());
            }
        }
        Some(node)
    }

    // ---- XML in ------------------------------------------------------------------------

    /// `Script._apply_saved` for one `<variable>`: its saved value, as `from_xml` reads it.
    ///
    /// # Errors
    /// The text of the load error.
    pub fn from_xml(&mut self, entry: &Element, ctx: &Ctx<'_>) -> Result<(), String> {
        let name = self.name.clone();
        match &mut self.data {
            Data::Bool(value) => {
                *value = Value::Bool(matches!(
                    read(&name, entry, "value", &[Prop::Bool])?,
                    Parsed::Bool(true)
                ));
            }
            Data::Float { value, .. } => {
                *value = match read(&name, entry, "value", &[Prop::Float, Prop::Int])? {
                    Parsed::Float(f) => Value::Float(f),
                    Parsed::Int(i) => Value::Int(i),
                    _ => return Ok(()),
                };
            }
            Data::Int { value, .. } => {
                if let Parsed::Int(i) = read(&name, entry, "value", &[Prop::Int])? {
                    *value = Value::Int(i);
                }
            }
            Data::Keyboard(key) => {
                let scan = read_int(&name, entry, "scan-code")?;
                let extended = matches!(
                    read(&name, entry, "is-extended", &[Prop::Bool])?,
                    Parsed::Bool(true)
                );
                let code = u32::try_from(scan).map_err(|_| "The saved key number is negative.")?;
                *key = Some(
                    ctx.keys
                        .key_from_code(code, extended)
                        .map_err(|e| e.to_string())?,
                );
            }
            Data::LogicalDevice { ident, uid, .. } => {
                let kind = read_type(&name, entry, "input-type")?;
                let id = read_int(&name, entry, "input-id")?;
                let saved = entry.attribute("uid").filter(|u| !u.is_empty());
                let (found, found_uid) = ctx.logical.resolve_reference(saved, kind, id);
                *ident = found.unwrap_or_else(|| Ident::new(kind, id));
                *uid = found_uid;
            }
            Data::OscInput { uid, .. } => {
                *uid = entry
                    .attribute("uid")
                    .filter(|u| !u.is_empty())
                    .map(str::to_owned);
            }
            Data::Mode(mode) => {
                if let Parsed::Text(t) = read(&name, entry, "value", &[Prop::String])? {
                    *mode = t;
                }
            }
            Data::Selection { options, index } => {
                let saved = read_int(&name, entry, "index")?;
                match usize::try_from(saved).ok().filter(|i| *i < options.len()) {
                    Some(i) => *index = i,
                    None => log::warn!(
                        target: "system",
                        "Ignoring invalid index {saved} for selection variable '{name}'"
                    ),
                }
            }
            Data::Text(value) => {
                if let Parsed::Text(t) = read(&name, entry, "value", &[Prop::String])? {
                    *value = Value::Text(t);
                }
            }
            Data::PhysicalInput {
                guid,
                input_type,
                input_id,
                ..
            } => {
                let new_guid = match read(&name, entry, "device-guid", &[Prop::Uuid])? {
                    Parsed::Uuid(g) => g,
                    _ => String::new(),
                };
                *guid = Some(new_guid);
                *input_type = read_type(&name, entry, "input-type")?;
                *input_id = read_int(&name, entry, "input-id")?;
            }
            Data::VirtualInput {
                vjoy_id,
                input_type,
                input_id,
                ..
            } => {
                *vjoy_id = read_int(&name, entry, "vjoy-id")?;
                *input_type = read_type(&name, entry, "input-type")?;
                *input_id = read_int(&name, entry, "input-id")?;
            }
        }
        Ok(())
    }
}

// ---- util.read_property ------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Prop {
    String,
    Int,
    Float,
    Bool,
    InputType,
    Uuid,
}

impl Prop {
    /// What a value of this type is, in the words a reader knows ("a whole number").
    fn words(self) -> &'static str {
        match self {
            Prop::String => "text",
            Prop::Int => "a whole number",
            Prop::Float => "a decimal number",
            Prop::Bool => "a Yes or No value",
            Prop::InputType => "a button, axis or hat",
            Prop::Uuid => "an ID",
        }
    }

    /// What a value that can't be read as this type isn't (`isn't a whole number`).
    fn not_words(self) -> &'static str {
        match self {
            Prop::String => "text",
            Prop::Int => "a whole number",
            Prop::Float => "a number",
            Prop::Bool => "Yes or No",
            Prop::InputType => "a button, axis or hat",
            Prop::Uuid => "an ID",
        }
    }

    /// `PropertyType.to_enum(text)` for the types the variables use.
    fn of_attribute(text: &str) -> Option<Prop> {
        Some(match text.to_lowercase().as_str() {
            "string" => Prop::String,
            "int" => Prop::Int,
            "float" => Prop::Float,
            "bool" => Prop::Bool,
            "input_type" => Prop::InputType,
            "uuid" => Prop::Uuid,
            _ => return None,
        })
    }
}

enum Parsed {
    Text(String),
    Int(i64),
    Float(f64),
    Bool(bool),
    Type(InputType),
    Uuid(String),
}

fn read_int(who: &str, node: &Element, name: &str) -> Result<i64, String> {
    match read(who, node, name, &[Prop::Int])? {
        Parsed::Int(i) => Ok(i),
        _ => Ok(0),
    }
}

fn read_type(who: &str, node: &Element, name: &str) -> Result<InputType, String> {
    match read(who, node, name, &[Prop::InputType])? {
        Parsed::Type(t) => Ok(t),
        _ => Ok(InputType::Invalid),
    }
}

/// `parse_bool(text, False)`.
fn parse_bool(text: Option<&str>) -> Option<bool> {
    let Some(text) = text else {
        return Some(false);
    };
    if !text.is_empty() && text.chars().all(crate::pytext::is_digit) {
        return match python_int(text) {
            Some(0) => Some(false),
            Some(1) => Some(true),
            _ => None,
        };
    }
    match text.to_lowercase().as_str() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

/// A UUID in the old program's `str(uuid.UUID(text))` form, none for text that is no UUID.
fn python_uuid(text: &str) -> Option<String> {
    let lower = text.to_lowercase();
    let bare = lower.strip_prefix("urn:").unwrap_or(&lower);
    let bare = bare.strip_prefix("uuid:").unwrap_or(bare);
    let hex: String = bare
        .trim_matches(['{', '}'])
        .chars()
        .filter(|c| *c != '-')
        .collect();
    if hex.len() != 32 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    ))
}

/// `util.read_property(node, name, types)`: the value of the named property, or the text
/// of the profile error it gave.
fn read(who: &str, node: &Element, name: &str, types: &[Prop]) -> Result<Parsed, String> {
    let property = node
        .elements()
        .filter(|e| e.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))
        .ok_or_else(|| format!("A property named '{name}' is missing."))?;
    let value = property
        .child("value")
        .ok_or_else(|| format!("Value element of property '{name}' is missing"))?;
    let kind = property
        .attribute("type")
        .ok_or("Property element is missing the 'type' attribute.")?;
    let p_type = Prop::of_attribute(kind).ok_or("Invalid PropertyType in lookup")?;
    if !types.contains(&p_type) {
        let wanted: Vec<&str> = types.iter().map(|t| t.words()).collect();
        return Err(format!(
            "The saved value of '{who}' is {}, but {} was expected.",
            p_type.words(),
            wanted.join(" or ")
        ));
    }
    let text = value.text().filter(|t| !t.is_empty());
    let parsed = match p_type {
        Prop::String => Some(Parsed::Text(text.clone().unwrap_or_default())),
        Prop::Int => text.as_deref().and_then(python_int).map(Parsed::Int),
        Prop::Float => text.as_deref().and_then(python_float).map(Parsed::Float),
        Prop::Bool => parse_bool(text.as_deref()).map(Parsed::Bool),
        Prop::InputType => text
            .as_deref()
            .and_then(|t| InputType::from_name(t).ok())
            .map(Parsed::Type),
        Prop::Uuid => text.as_deref().and_then(python_uuid).map(Parsed::Uuid),
    };
    parsed.ok_or_else(|| match text.as_deref() {
        Some(text) => format!(
            "The saved value '{text}' of '{who}' isn't {}.",
            p_type.not_words()
        ),
        None => format!("The saved value of '{who}' is empty."),
    })
}
