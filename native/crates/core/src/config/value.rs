// SPDX-License-Identifier: GPL-3.0-only

//! A setting's value, an entry, a notice and the hook types.

use super::*;

/// A setting's value. `Text` holds String, Selection and the other text-form types; `Path` holds
/// a Path setting (Python's `Path`, as `str(Path(text))` prints it: see [`Value::path`]; a plain
/// `str` is refused for one, as in Python); `Json` holds List, Dict and the types the file keeps raw.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Text(String),
    Path(String),
    Int(i64),
    Float(f64),
    Bool(bool),
    Hat(HatDirection),
    Json(Json),
}

impl Value {
    /// Python's `Path(text)`: the text as `str(Path(text))` prints it (see [`normalise_path`]).
    pub fn path(text: &str) -> Self {
        Self::Path(normalise_path(text))
    }

    pub(super) fn fits(&self, data_type: PropertyType) -> bool {
        use PropertyType as T;
        match (self, data_type) {
            (Self::Int(_), T::Int)
            | (Self::Float(_), T::Float)
            | (Self::Bool(_), T::Bool)
            // Python: `isinstance(True, int)`; the bool is stored as it is.
            | (Self::Bool(_), T::Int)
            | (Self::Path(_), T::Path)
            | (Self::Hat(_), T::HatDirection) => true,
            (Self::Text(_), t) => matches!(
                t,
                T::String
                    | T::Selection
                    | T::InputType
                    | T::AxisMode
                    | T::ActivationMode
                    | T::Uuid
                    | T::Point2D
            ),
            (Self::Json(j), T::List) => j.is_array(),
            (Self::Json(j), T::Dict) => j.is_object(),
            (Self::Json(_), t) => !t.is_text_form(),
            _ => false,
        }
    }

    /// What kind of value this is, in the plain words an error shows (questions 13 a / 22 a):
    /// yes/no, whole number, number, text, path, list. Held NaN / big ints count as the float / int
    /// Python reads them as.
    pub(super) fn kind_phrase(&self) -> &'static str {
        match self {
            Self::Text(_) => "text",
            Self::Path(_) => "a file or folder path",
            Self::Int(_) => "a whole number",
            Self::Float(_) => "a number",
            Self::Bool(_) => "a yes/no value",
            Self::Hat(_) => "a direction",
            Self::Json(j) => match j {
                Json::Null => "nothing",
                Json::Bool(_) => "a yes/no value",
                Json::Number(n) if n.is_f64() => "a number",
                Json::Number(_) => "a whole number",
                Json::String(_) if pyjson::json_float(j).is_some() => "a number",
                Json::String(s) if pyjson::held_literal(s).is_some() => "a whole number",
                Json::String(_) => "text",
                Json::Array(_) => "a list of values",
                Json::Object(_) => "a table of values",
            },
        }
    }

    /// Python's `str(type(value))` for this value (`<class 'int'>`), held NaN / big ints
    /// counting as the float / int Python reads them as.
    pub(super) fn python_type_text(&self) -> &'static str {
        match self {
            Self::Text(_) => "<class 'str'>",
            Self::Int(_) => "<class 'int'>",
            Self::Float(_) => "<class 'float'>",
            Self::Bool(_) => "<class 'bool'>",
            Self::Path(_) => "<class 'pathlib._local.WindowsPath'>",
            Self::Hat(_) => "<enum 'HatDirection'>",
            Self::Json(j) => match j {
                Json::Null => "<class 'NoneType'>",
                Json::Bool(_) => "<class 'bool'>",
                Json::Number(n) if n.is_f64() => "<class 'float'>",
                Json::Number(_) => "<class 'int'>",
                Json::String(_) if pyjson::json_float(j).is_some() => "<class 'float'>",
                Json::String(s) if pyjson::held_literal(s).is_some() => "<class 'int'>",
                Json::String(_) => "<class 'str'>",
                Json::Array(_) => "<class 'list'>",
                Json::Object(_) => "<class 'dict'>",
            },
        }
    }

    /// The value as text: a text or path as is, a float as Python's `repr`, `True` /
    /// `False`, a hat by its name, JSON as Python's `json.dumps` writes it.
    pub fn text(&self) -> String {
        match self {
            Self::Text(s) | Self::Path(s) => s.clone(),
            Self::Int(i) => i.to_string(),
            Self::Float(f) => float_repr(*f),
            Self::Bool(b) => py_bool(*b).to_owned(),
            Self::Hat(h) => h.name().to_owned(),
            Self::Json(j) => pyjson::dumps(j, &pyjson::Style::DEFAULT),
        }
    }

    /// The value as the file stores it.
    pub(super) fn to_json(&self) -> Json {
        match self {
            Self::Text(s) | Self::Path(s) => Json::String(s.clone()),
            Self::Int(i) => Json::String(i.to_string()),
            Self::Float(f) => Json::String(float_repr(*f)),
            Self::Bool(b) => Json::String(py_bool(*b).to_owned()),
            Self::Hat(h) => Json::String(h.name().to_owned()),
            Self::Json(j) => j.clone(),
        }
    }
}

/// One setting.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub value: Value,
    pub data_type: PropertyType,
    pub description: String,
    pub properties: Map<String, Json>,
    pub expose: bool,
    /// Set by `register`; `purge_unused` removes entries that never got it.
    pub registered: bool,
    /// The default the option was registered with (13 S-options.changed, 11a); `None` until
    /// registered (an entry read from the file has no default before its option registers).
    pub default: Option<Value>,
}

/// Something the user is told once (the layer above shows it).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub title: String,
    pub message: String,
}

/// The activity trace hook: `(action, window, function, path, result)` (Python `use(trace=)`).
pub type TraceFn = Arc<dyn Fn(&str, &str, &str, &str, &str) + Send + Sync>;
/// The names Options shows: `(name, key)` to the title (Python `use(title=)`).
pub type TitleFn = Arc<dyn Fn(&str, &str) -> String + Send + Sync>;

/// Writes the settings file in place of the built-in safe write (tests replace it to make
/// a write fail).
pub type WriteFn = Arc<dyn Fn(&Path, &str) -> std::io::Result<()> + Send + Sync>;
/// Called after a change was made (see [`Config::use_on_change`]).
pub type ChangeFn = Arc<dyn Fn() + Send + Sync>;
/// Tells the user a notice at once (see [`Config::use_on_notice`]).
pub type NoticeFn = Arc<dyn Fn(Notice) + Send + Sync>;

/// The deferred save's delay (Python `deferred_write.schedule` default, 1000 ms).
pub const SAVE_DELAY: Duration = Duration::from_millis(1000);
