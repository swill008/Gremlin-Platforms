// SPDX-License-Identifier: GPL-3.0-only

//! Tools > Screen Saver Mode, the window's rules (12 S1-S43; moved from
//! `gremlin/ui/screen_saver_mode_model.py`, `ScreenSaverModeModel` and its module functions):
//! the saved settings and how a typed value is cleaned, the status texts and the status table,
//! the remembered Devices list (cleaning, merging after Refresh Devices, "Not found" texts, the
//! device key), the Wake PC list (cleaning, merging, ticking, the "in use now" highlight), the
//! Refresh Programs / Refresh System rows and the Ignore outcome, the helper messages and the
//! trace and log lines of each step. No Qt, no Windows calls, no settings store.
//!
//! What stays behind the window's backend (Python until the model moves): the settings store
//! (`config.Configuration` reads and writes, `signal.configChanged`), the core manager calls
//! (`status()`, `apply`, `start_test`, `set_wake_devices` ...), the device disabler and its
//! helper, `hid_report_scan.scan/present`, `power_requests.list_requests/split/set_ignored`,
//! the program threads and queued hand-back, the timers, and the Screen Saver Mode trace.
//! Every function here takes what it needs as arguments and returns the text, row, list or
//! decision, so the window can be driven by a fake in tests. Texts, key names and value forms
//! are the Python model's.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use fancy_regex::Regex;
use gremlin_core::pyfloat::{python_float, python_int};
use gremlin_core::pytext::casefold;
use gremlin_core::pytime::datetime_fromisoformat;
use gremlin_core::screen_saver::{LastAway, Status};
use serde_json::{json, Map, Value};

include!("screen_saver_window/options.rs");

include!("screen_saver_window/parse.rs");

include!("screen_saver_window/devices.rs");

include!("screen_saver_window/wake.rs");

include!("screen_saver_window/status_texts.rs");

include!("screen_saver_window/status_view.rs");

include!("screen_saver_window/typed.rs");

include!("screen_saver_window/programs.rs");

include!("screen_saver_window/snapshot.rs");

#[cfg(test)]
mod tests;
