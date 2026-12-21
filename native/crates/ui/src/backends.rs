// SPDX-License-Identifier: GPL-3.0-only

//! J2: the Rust backends of the screens, one file per screen in `backends/`, each
//! implementing that screen's trait over the J1 owners (`claude/plans/rust-port-j0-contract.md`
//! section 6). Qt-free: a backend holds owners and ports, and the model's global
//! `set_backend` takes it. Every owner it needs is a trait object, so the tests run over fakes.
//!
//! Where an owner the screen needs is not in the app context yet (the open profile, the
//! module store's writers, the search index), the backend names it as a small port trait in
//! its own file; the app implements the port, and the tests use fakes.
//!
//! Each backend that follows notices has a `follow(hub, sink)` function: the sink is the
//! screen's model entry points (the Qt side implements it under `qt_base`), so the
//! subscriptions are tested through the real hub without Qt.

// J2-W1A: Search, Health, Xbox Setup, Auto Mapping Tool lists.
pub mod auto_mapping;
pub mod binding_edits; // the edits Search and Health share
pub mod device_library; // LIB-VIEW
pub mod device_pack; // J2-W8
pub mod health;
pub mod history; // J2-W8
pub mod rows; // the rows Search and Health share
pub mod search;
pub mod viewer; // LIB-VIEW
pub mod voice_settings; // Voice Settings (09 S181-S193)
pub mod xbox_setup;

// J2-W1B: Options rows, Options window, Scripts.
pub mod option;
pub mod options_window;
pub mod scripts;
pub mod sensitivity; // J3 PACK-SENS: the Sensitivity window's backend (pieces B to D)

// J2-W2A (OSC Monitor, OSC card, OSC info, Calibration): one block of its own.
pub mod calibration; // J2-W2A
pub mod osc_card; // J2-W2A
pub mod osc_info; // J2-W2A
pub mod osc_monitor; // J2-W2A
pub mod osc_py; // J2-W2A: OSC values as Python's `str` / `repr` show them (shared by Monitor and card)
pub mod osc_senders; // J2-W2A: `osc_option.add_sender` (shared by Monitor, later the Server section)
pub mod osc_test; // OSC-SWITCH: OSC test mode's switch, status line and Send test message

// J2-W4A: Reset Devices, Drivers, HidHide, Update, What's New.
pub mod drivers;
pub mod hidhide;
pub mod reset_devices;
pub mod update;
pub mod whats_new;

#[cfg(test)]
pub(crate) mod osc_support; // J2-W2A: fakes for the OSC backends' tests

// J2-W3A (OSC Server section, Companion check, Feedback, OSC page): one block of its own.
#[cfg(test)]
pub(crate) mod held_test_files; // PG-K: module files in memory, for the layout pages' tests
pub mod osc_companion; // J2-W3A
pub(crate) mod osc_error; // the OSC owner calls' log words (question 13 a)
pub mod osc_feedback; // J2-W3A
pub mod osc_server; // J2-W3A
#[cfg(test)]
pub(crate) mod osc_test_files; // J2-W3A: OSC's file in memory, for the tests

// PG-H: the Device Bindings page.
pub mod hardware_layout;
// PG-K: the Keyboard page.
pub mod keyboard_layout;
// MAIN-HOSTS: the main window's `backend` and the device models' facts.
pub mod main_backend;

// J2-W5 (Live Log, Trace, Save Diagnostics, red debug mode, Screen Saver Mode): one block of its own.
pub mod debug_mode; // J2-W5
pub mod diagnostics; // J2-W5
pub mod live_log; // J2-W5
pub mod screen_saver;
pub mod trace; // J2-W5 // J2-W5

// J2-W6 (Modules, Xbox page, Device Map and photo maker, the pages' edit lock): one block.
pub mod device_map_pairing; // J2-W6
pub mod edit_lock; // J2-W6
pub mod layout_profile;
pub mod xbox_page; // J2-W6 // J2-W7 PG-P: the layout pages' profile questions

// J2-W7: the OSC page (PG-O).
pub mod osc_layout;

// J2-W9B (the Device Map editor's store and the photo maker's store).
pub mod map_store; // J2-W9B

// MAIN-HOSTS (DME-HOST): the Device Mapping Editor's `HardwareProfile` host (the model is `qt_base`).
#[cfg(feature = "qt_base")]
pub mod hardware_host;
// MH-WIN: the window trace and memory release hosts over the window state store.
#[cfg(feature = "qt_base")]
pub mod window_trace;

pub mod logical_layout; // J2-W7: the Logical Device page

// J2-W9A (the Modules page: Home's cards, Configure Module's list, the module file watch).
pub mod modules; // J2-W9A

/// The clipboard (`search_model._set_clipboard`): text goes on it, on the GUI thread only.
/// The app implements it over Qt's clipboard; Search and Health take it as a port.
pub trait Clipboard: Send + Sync {
    fn set_text(&self, text: &str);
}

// One copy of the fakes both waves' tests use: a main thread, a hub, a settings owner, a
// recording History, an open profile, a search index, an event log.
#[cfg(test)]
pub(crate) mod test_support;
