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

// Search, Health, Xbox Setup, Auto Mapping Tool lists.
pub mod action_library; // the Action Library window's program side (16 S151-S175)
pub mod auto_mapping;
pub mod binding_edits; // the edits Search and Health share
pub mod device_library; // LIB-VIEW
pub mod device_pack; // Export / Import Device
pub mod flow_editor; // the Binding Flow Editor's program side (16 S54-S114)
pub mod flow_shared; // a shared item edited from a box, in memory (16 S325)
pub mod flow_insert; // the editor's library insert: the store and this PC's facts (16 S189-S199)
pub mod health;
pub mod history; // The History window
pub mod rows; // the rows Search and Health share
pub mod search;
pub mod viewer; // LIB-VIEW
pub mod voice_settings; // Voice Settings (09 S181-S193)
pub mod xbox_setup;

// Options rows, Options window, Scripts.
pub mod option;
pub mod options_window;
pub mod scripts;
pub mod sensitivity; // J3 PACK-SENS: the Sensitivity window's backend (pieces B to D)

// OSC Monitor, OSC card, OSC info, Calibration: one block of its own.
pub mod calibration; // The Calibration window
pub mod osc_card; // The Home OSC card line
pub mod osc_info; // The OSC Add window text
pub mod osc_monitor; // The OSC Monitor
pub mod osc_py; // OSC values as text, as the Monitor and the card show them
pub mod osc_senders; // Adding an allowed sender (shared by the Monitor and the Server section)
pub mod osc_test; // OSC-SWITCH: OSC test mode's switch, status line and Send test message

// Reset Devices, Drivers, HidHide, Update, What's New.
pub mod drivers;
pub mod hidhide;
pub mod reset_devices;
pub mod update;
pub mod whats_new;

#[cfg(test)]
pub(crate) mod osc_support; // Fakes for the OSC backends' tests

// OSC Server section, Companion check, Feedback, OSC page: one block of its own.
#[cfg(test)]
pub(crate) mod held_test_files; // PG-K: module files in memory, for the layout pages' tests
pub mod osc_companion; // The Companion setup check
pub(crate) mod osc_error; // the OSC owner calls' log words (question 13 a)
pub mod osc_feedback; // The Module Setup Feedback section
pub mod osc_server; // The Module Setup Server section
#[cfg(test)]
pub(crate) mod osc_test_files; // OSC's file in memory, for the tests

// PG-H: the Device Bindings page.
pub mod hardware_layout;
// PG-K: the Keyboard page.
pub mod keyboard_layout;
// MAIN-HOSTS: the main window's `backend` and the device models' facts.
pub mod main_backend;

// Live Log, Trace, Save Diagnostics, red debug mode, Screen Saver Mode: one block of its own.
pub mod debug_mode; // Red debug mode
pub mod diagnostics; // Save Diagnostics
pub mod live_log; // The Live Log Reader
pub mod log_files; // Debug › Log Files… (01 S250)
pub mod screen_saver;
pub mod trace; // The Trace tab

// Modules, Xbox page, Device Map and photo maker, the pages' edit lock: one block.
pub mod device_map_pairing; // The Device Mapping Editor's reads of the program
pub mod edit_lock; // The pages' edit lock
pub mod layout_profile;
pub mod xbox_page; // The Xbox page (PG-P: the layout pages' profile questions)

// The OSC page (PG-O).
pub mod osc_layout;

// The Device Map editor's store and the photo maker's store.
pub mod map_store; // The Device Map editor's and the photo maker's stores

// MAIN-HOSTS (DME-HOST): the Device Mapping Editor's `HardwareProfile` host (the model is `qt_base`).
#[cfg(feature = "qt_base")]
pub mod hardware_host;
// MH-WIN: the window trace and memory release hosts over the window state store.
#[cfg(feature = "qt_base")]
pub mod window_trace;

pub mod logical_layout; // The Logical Device page

// The Modules page: Home's cards, Configure Module's list, the module file watch.
pub mod modules; // The Modules page

/// The clipboard (`search_model._set_clipboard`): text goes on it, on the GUI thread only.
/// The app implements it over Qt's clipboard; Search and Health take it as a port.
pub trait Clipboard: Send + Sync {
    fn set_text(&self, text: &str);
}

// One copy of the fakes both waves' tests use: a main thread, a hub, a settings owner, a
// recording History, an open profile, a search index, an event log.
#[cfg(test)]
pub(crate) mod test_support;
