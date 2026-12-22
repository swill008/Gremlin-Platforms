// SPDX-License-Identifier: GPL-3.0-only

//! Gremlin Input Tester (D-02-INPUT-TESTER): a separate, read-only program that shows what
//! this process sees (DirectInput, XInput and HID game devices), with a verdict against
//! Gremlin's `expected.json` when opened from Gremlin. Its own exe so HidHide can list it.
//!
//! Everything but the Qt shell is plain Rust and unit-tested without Qt:
//! [`pytext`] and [`timefmt`] (text and time rules the saved files follow), [`devices`] (what is seen),
//! [`compare`] and [`result`] (the verdict and `result.json`), [`log`] and [`logfiles`]
//! (`tester.log` and the Logs tab) and [`state`] (the window's data, signals queued for
//! Qt). With feature `qt`, [`qt_model`] is the cxx-qt `InputTesterModel` over that core
//! and [`app`] starts the window (`qml/tester/InputTester.qml`, unchanged).

pub mod args;
pub mod compare;
pub mod devices;
pub mod log;
pub mod logfiles;
pub mod memory_lines; // 02 S155: the tester's MEMORY lines (--memory-lines)
pub mod pytext;
pub mod result;
pub mod state;
pub mod timefmt;

#[cfg(feature = "qt")]
pub mod app;

#[cfg(feature = "qt")]
pub mod qt_model;
