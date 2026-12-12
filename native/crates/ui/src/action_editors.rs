// SPDX-License-Identifier: GPL-3.0-only

//! H24 part a: the rules of the action editors' models (05, `action_plugins/*/model.py` and
//! `gremlin/ui/action_model.py`). No Qt: a model (part b) calls these and turns the
//! [`Effect`]s into Qt signals, program notices and trace lines in the order given, and a
//! [`SlotError`] into what the Python slot would have raised (RUST-H8-SLOT-RAISE: the
//! effects before the error were already emitted; state changed before it stays changed).
//!
//! One module per model, named after the action's tag. Golden tests drive the real Python
//! model over fakes (`testdata/gen_*.py`) and compare every step's effects and properties.

use gremlin_core::profile_xml::py_float;

pub mod axis_pair;
pub mod base;
pub mod condition;
pub mod curve;
pub mod r#macro;
pub mod map_to_keyboard;
pub mod reference;
pub mod response_curve;
pub mod send_osc;
pub mod simple;

/// What one slot call did, in the order Python did it.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// A Qt signal of the model (or of an object it owns, `object.signal`) was emitted.
    Signal(&'static str),
    /// A signal of a numbered sub-object (`point[3].changed`).
    ItemSignal(&'static str, usize),
    /// The program-wide `signal.actionsChanged` (an attached editor's `_action_edited`).
    ActionsChanged,
    /// `gremlin.edits.note_edit()`.
    NoteEdit,
    /// An `EditNoted` object had an attribute set to another value (`gremlin.edits`): moves the
    /// edit count like [`Effect::NoteEdit`].
    EditNoted,
    /// One WINDOW trace line: control "Response Curve" etc., then the text. Only produced
    /// while the caller says the Window trace row is on.
    Trace(&'static str, String),
    /// `signal.inputItemChanged.emit(enumeration_index)`, emitted at once.
    ItemChanged(i64),
    /// A program-wide signal other than `actionsChanged` (`signal.reloadCurrentInputItem`).
    Program(&'static str),
    /// A signal emitted after the slot returns (`QTimer.singleShot(0)`): name, argument.
    Later(&'static str, i64),
    /// A call into a backend the model uses (`library.release`, `binding.sync_data`): its
    /// name, then its argument as text.
    Backend(&'static str, String),
    /// A log record: level name, then the message (`logging.getLogger("system")`).
    Log(&'static str, String),
}

impl Effect {
    /// The text the golden files use for an effect.
    pub fn text(&self) -> String {
        match self {
            Effect::Signal(name) => format!("sig:{name}"),
            Effect::ItemSignal(name, i) => format!("sig:{name}[{i}]"),
            Effect::ActionsChanged => "program:actionsChanged".to_owned(),
            Effect::NoteEdit => "note_edit".to_owned(),
            Effect::EditNoted => "edit_noted".to_owned(),
            Effect::Trace(control, text) => format!("trace:{control}:{text}"),
            Effect::ItemChanged(i) => format!("program:inputItemChanged:{i}"),
            Effect::Program(name) => format!("program:{name}"),
            Effect::Later(name, arg) => format!("later:{name}:{arg}"),
            Effect::Backend(name, arg) => format!("backend:{name}:{arg}"),
            Effect::Log(level, text) => format!("log:{level}:{text}"),
        }
    }
}

/// The Python exception a slot would have raised.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlotError {
    /// Python's class name: `IndexError`, `GremlinError`, `KeyError`, `AssertionError`,
    /// `AttributeError`, `ZeroDivisionError`.
    pub class: &'static str,
    /// `str(exception)`.
    pub text: String,
    /// A `GremlinError` logs its message at ERROR when it is made: the raw message.
    pub logged: Option<String>,
}

impl SlotError {
    pub fn new(class: &'static str, text: impl Into<String>) -> Self {
        SlotError {
            class,
            text: text.into(),
            logged: None,
        }
    }

    /// `GremlinError(value)`: `str()` is `repr(value)`; making it logs `value` at ERROR on
    /// the "system" logger (the slot's outcome carries that as an [`Effect::Log`]).
    pub fn gremlin(value: impl Into<String>) -> Self {
        let value = value.into();
        SlotError {
            class: "GremlinError",
            text: py_repr_str(&value),
            logged: Some(value),
        }
    }

    pub fn index() -> Self {
        Self::new("IndexError", "list index out of range")
    }

    pub fn index_text(text: &str) -> Self {
        Self::new("IndexError", text)
    }

    pub fn zero_division() -> Self {
        Self::new("ZeroDivisionError", "float division by zero")
    }
}

/// The result of a slot, setter or property read: the effects in order, and the error if
/// Python raised after them.
#[derive(Clone, Debug, PartialEq)]
pub struct Outcome<T = ()> {
    pub effects: Vec<Effect>,
    pub result: Result<T, SlotError>,
}

impl<T> Outcome<T> {
    pub fn ok(&self) -> bool {
        self.result.is_ok()
    }
}

/// Python's `f"{value:.{digits}f}"`.
pub fn fixed(value: f64, digits: usize) -> String {
    if value.is_nan() {
        "nan".to_owned()
    } else if value.is_infinite() {
        if value > 0.0 { "inf" } else { "-inf" }.to_owned()
    } else {
        format!("{value:.digits$}")
    }
}

/// A Python number the editors keep: a float, or the int zero some code writes
/// (`Point2D(0, 0)`), which differs from `0.0` only in how `* -1` and `repr` treat it.
#[derive(Clone, Copy, Debug)]
pub struct Num {
    pub v: f64,
    pub int: bool,
}

impl Num {
    pub const fn f(v: f64) -> Self {
        Num { v, int: false }
    }

    pub const fn zero_int() -> Self {
        Num { v: 0.0, int: true }
    }

    /// `repr(number)`.
    pub fn repr(self) -> String {
        if self.int {
            format!("{}", self.v as i64)
        } else {
            py_float(self.v)
        }
    }

    /// `-self`.
    pub fn negated(self) -> Num {
        if self.int {
            // int zero stays 0 (no negative zero for ints).
            Num {
                v: if self.v == 0.0 { 0.0 } else { -self.v },
                int: true,
            }
        } else {
            Num::f(-self.v)
        }
    }

    /// `self - other` (an int result only for int - int).
    pub fn minus(self, other: Num) -> Num {
        Num {
            v: self.v - other.v,
            int: self.int && other.int,
        }
    }

    /// `self + other`.
    pub fn plus(self, other: Num) -> Num {
        Num {
            v: self.v + other.v,
            int: self.int && other.int,
        }
    }

    /// `self + float`.
    pub fn add_f(self, other: f64) -> Num {
        Num::f(self.v + other)
    }
}

/// Python's `max(a, b)`: `b` only when `b > a`.
pub fn py_max(a: f64, b: f64) -> f64 {
    if b > a {
        b
    } else {
        a
    }
}

/// Python's `min(a, b)`: `b` only when `b < a`.
pub fn py_min(a: f64, b: f64) -> f64 {
    if b < a {
        b
    } else {
        a
    }
}

/// `repr(str)`.
pub fn py_repr_str(text: &str) -> String {
    let quote = if text.contains('\'') && !text.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::new();
    out.push(quote);
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == quote => {
                out.push('\\');
                out.push(c);
            }
            c => out.push(c),
        }
    }
    out.push(quote);
    out
}
