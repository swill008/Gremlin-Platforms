// SPDX-License-Identifier: GPL-3.0-only

//! The Sensitivity window's rules: the errors the window's maths give.

use std::fmt;

/// What goes wrong where the window evaluates a curve or turns a value into a whole number.
/// The rules return it and the model logs it in the same slot or property getter. Nothing
/// is changed before it is raised: the state is as it was, the getter gives no value to QML,
/// and a connected slot (`_feed_editors` on `changed`) stops at that point while the emitter
/// goes on. It is only written to the log, never shown on screen.
///
/// Replaced the Python-style `PyError` (a class name such as `ZeroDivisionError` and its
/// text) on 2026-12-21 (user, question 13 a).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MathsError {
    /// A Cubic Bezier Spline segment whose lookup has the same x twice (a division by zero).
    SameX,
    /// A value that is not a number can't be made a whole number.
    NotANumber,
    /// An infinite value can't be made a whole number.
    Infinite,
}

impl fmt::Display for MathsError {
    /// The program's own log text, `<what>: <detail>`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            MathsError::SameX => "maths: a curve segment has the same x twice",
            MathsError::NotANumber => "maths: a value that is not a number can't be made whole",
            MathsError::Infinite => "maths: an infinite value can't be made whole",
        })
    }
}
