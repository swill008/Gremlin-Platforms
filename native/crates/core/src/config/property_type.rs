// SPDX-License-Identifier: GPL-3.0-only

//! The setting types and hat directions the settings file names.

/// Python `PropertyType`, with the names the settings file uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropertyType {
    String,
    Int,
    Float,
    Bool,
    AxisValue,
    IntRange,
    FloatRange,
    AxisRange,
    InputType,
    KeyboardKey,
    MouseInput,
    Uuid,
    AxisMode,
    HatDirection,
    List,
    Selection,
    ActivationMode,
    Point2D,
    ScriptVariableType,
    Path,
    Dict,
}

const TYPE_NAMES: [(PropertyType, &str); 21] = [
    (PropertyType::String, "string"),
    (PropertyType::Int, "int"),
    (PropertyType::Float, "float"),
    (PropertyType::Bool, "bool"),
    (PropertyType::AxisValue, "axis_value"),
    (PropertyType::IntRange, "int_range"),
    (PropertyType::FloatRange, "float_range"),
    (PropertyType::AxisRange, "axis_range"),
    (PropertyType::InputType, "input_type"),
    (PropertyType::KeyboardKey, "keyboard_key"),
    (PropertyType::MouseInput, "mouse_input"),
    (PropertyType::Uuid, "uuid"),
    (PropertyType::AxisMode, "axis_mode"),
    (PropertyType::HatDirection, "hat_direction"),
    (PropertyType::List, "list"),
    (PropertyType::Selection, "selection"),
    (PropertyType::ActivationMode, "activation-mode"),
    (PropertyType::Point2D, "point2d"),
    (PropertyType::ScriptVariableType, "plugin_variable_type"),
    (PropertyType::Path, "path"),
    (PropertyType::Dict, "dict"),
];

impl PropertyType {
    /// The name in the settings file (Python `PropertyType.to_string`).
    pub fn name(self) -> &'static str {
        TYPE_NAMES
            .iter()
            .find(|(t, _)| *t == self)
            .map_or("", |(_, n)| n)
    }

    /// Python `PropertyType.to_enum` (case-insensitive).
    pub fn from_name(name: &str) -> Option<Self> {
        let lower = name.to_lowercase();
        TYPE_NAMES
            .iter()
            .find(|(_, n)| *n == lower)
            .map(|(t, _)| *t)
    }

    /// What kind of value the setting needs, in the plain words an error shows
    /// (questions 13 a / 22 a).
    pub(super) fn kind_phrase(self) -> &'static str {
        match self {
            Self::String => "text",
            Self::Int => "a whole number",
            Self::Float => "a number",
            Self::Bool => "a yes/no value",
            Self::AxisValue => "an axis value",
            Self::IntRange => "a range of whole numbers",
            Self::FloatRange => "a range of numbers",
            Self::AxisRange => "an axis range",
            Self::InputType => "an input type",
            Self::KeyboardKey => "a key",
            Self::MouseInput => "a mouse input",
            Self::Uuid => "an identifier",
            Self::AxisMode => "an axis mode",
            Self::HatDirection => "a direction",
            Self::List => "a list of values",
            Self::Selection => "one of its choices",
            Self::ActivationMode => "an activation mode",
            Self::Point2D => "a point",
            Self::ScriptVariableType => "a plugin variable type",
            Self::Path => "a file or folder path",
            Self::Dict => "a table of values",
        }
    }

    /// The Python member name, as `str(PropertyType.X)` shows after `PropertyType.`.
    pub(super) fn python_member(self) -> &'static str {
        match self {
            Self::String => "String",
            Self::Int => "Int",
            Self::Float => "Float",
            Self::Bool => "Bool",
            Self::AxisValue => "AxisValue",
            Self::IntRange => "IntRange",
            Self::FloatRange => "FloatRange",
            Self::AxisRange => "AxisRange",
            Self::InputType => "InputType",
            Self::KeyboardKey => "KeyboardKey",
            Self::MouseInput => "MouseInput",
            Self::Uuid => "UUID",
            Self::AxisMode => "AxisMode",
            Self::HatDirection => "HatDirection",
            Self::List => "List",
            Self::Selection => "Selection",
            Self::ActivationMode => "ActionActivationMode",
            Self::Point2D => "Point2D",
            Self::ScriptVariableType => "ScriptVariableType",
            Self::Path => "Path",
            Self::Dict => "Dict",
        }
    }

    /// Types an option can be registered with (Python `_required_properties`).
    pub(super) fn registrable(self) -> bool {
        matches!(
            self,
            Self::Bool
                | Self::Int
                | Self::Float
                | Self::List
                | Self::String
                | Self::Selection
                | Self::HatDirection
                | Self::Path
                | Self::Dict
        )
    }

    /// Kept in the file as text (Python `util._property_to_string`) rather than raw JSON.
    pub(super) fn is_text_form(self) -> bool {
        matches!(
            self,
            Self::String
                | Self::Int
                | Self::Float
                | Self::Bool
                | Self::InputType
                | Self::AxisMode
                | Self::HatDirection
                | Self::Uuid
                | Self::Selection
                | Self::ActivationMode
                | Self::Point2D
                | Self::Path
        )
    }
}

/// Python `HatDirection`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HatDirection {
    Center,
    North,
    NorthEast,
    East,
    SouthEast,
    South,
    SouthWest,
    West,
    NorthWest,
}

const HAT_NAMES: [(HatDirection, &str); 9] = [
    (HatDirection::Center, "center"),
    (HatDirection::North, "north"),
    (HatDirection::NorthEast, "north-east"),
    (HatDirection::East, "east"),
    (HatDirection::SouthEast, "south-east"),
    (HatDirection::South, "south"),
    (HatDirection::SouthWest, "south-west"),
    (HatDirection::West, "west"),
    (HatDirection::NorthWest, "north-west"),
];

impl HatDirection {
    pub fn name(self) -> &'static str {
        HAT_NAMES
            .iter()
            .find(|(d, _)| *d == self)
            .map_or("", |(_, n)| n)
    }

    pub fn from_name(name: &str) -> Option<Self> {
        let lower = name.to_lowercase();
        HAT_NAMES.iter().find(|(_, n)| *n == lower).map(|(d, _)| *d)
    }
}
