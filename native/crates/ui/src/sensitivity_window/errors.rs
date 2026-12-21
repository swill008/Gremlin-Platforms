// SPDX-License-Identifier: GPL-3.0-only

//! The Sensitivity window's rules: the Python exceptions the window's maths raise.

use super::*;

/// What Python raises where the window evaluates a curve or turns a value into a whole
/// number. The rules return it and the model raises the same exception in the same slot or
/// property getter. Nothing is changed before it is raised: the state is as it was, the
/// getter gives no value to QML, and a connected slot (`_feed_editors` on `changed`) stops
/// at that point while the emitter goes on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PyError {
    /// `ZeroDivisionError`: a Cubic Bezier Spline segment whose lookup has the same x twice.
    ZeroDivision,
    /// `ValueError`: `int(nan)`.
    Value,
    /// `OverflowError`: `int(inf)` or `round(inf)`.
    Overflow,
}

impl PyError {
    /// The exception class name.
    pub fn class(self) -> &'static str {
        match self {
            PyError::ZeroDivision => "ZeroDivisionError",
            PyError::Value => "ValueError",
            PyError::Overflow => "OverflowError",
        }
    }

    /// The exception's text (`str(exc)`).
    pub fn message(self) -> &'static str {
        match self {
            PyError::ZeroDivision => "float division by zero",
            PyError::Value => "cannot convert float NaN to integer",
            PyError::Overflow => "cannot convert float infinity to integer",
        }
    }
}
