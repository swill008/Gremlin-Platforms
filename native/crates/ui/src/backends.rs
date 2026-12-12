// SPDX-License-Identifier: GPL-3.0-only

//! J2: the Rust screen backends (claude/plans/rust-port-j0-contract.md section 6). One file
//! per screen in `backends/`, each implementing that screen's backend trait over the J1
//! owners and the notice hub. Qt-free and Python-free: they build and test with no feature;
//! a screen's `install` function (the Qt side) is behind `qt_base`.

// J2-W1B: Options rows, Options window, Scripts.
pub mod option;
pub mod options_window;
pub mod scripts;

// J2-W2A (OSC Monitor, OSC card, OSC info, Calibration): one block of its own.
pub mod calibration; // J2-W2A
pub mod osc_card; // J2-W2A
pub mod osc_info; // J2-W2A
pub mod osc_monitor; // J2-W2A
pub mod osc_py; // J2-W2A: OSC values as Python's `str` / `repr` show them (shared by Monitor and card)
pub mod osc_senders; // J2-W2A: `osc_option.add_sender` (shared by Monitor, later the Server section)
#[cfg(test)]
pub(crate) mod osc_support; // J2-W2A: fakes for the OSC backends' tests

// J2-W3A (OSC Server section, Companion check, Feedback, OSC page): one block of its own.
pub mod osc_companion; // J2-W3A
pub mod osc_feedback; // J2-W3A
pub mod osc_server; // J2-W3A
#[cfg(test)]
pub(crate) mod osc_test_files; // J2-W3A: OSC's file in memory, for the tests

// J2-W5 (Live Log, Trace, Save Diagnostics, red debug mode, Screen Saver Mode): one block of its own.
pub mod debug_mode; // J2-W5
pub mod diagnostics; // J2-W5
pub mod live_log; // J2-W5
pub mod screen_saver;
pub mod trace; // J2-W5 // J2-W5

#[cfg(test)]
mod test_support;
