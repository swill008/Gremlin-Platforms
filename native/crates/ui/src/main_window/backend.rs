// SPDX-License-Identifier: GPL-3.0-only

//! The pure logic of `Backend` (the old backend code, the context property `backend`)
//! as Qt-free rules (H25 part a; spec 01 S95 Run and Stop, 02 S89/S90 auto-load, 13 S17/S25
//! menu commands). Every method keeps the old method's name in snake case, and makes the same calls
//! out, in the same order, through [`BackendHost`]: the golden file records those calls as
//! text and the test's host writes the same text.
//!
//! What this file owns: the Run/Stop state (`_starting`, `_wanted_active`), the device-change
//! behaviour, the toolbar mode pick, auto-load by the program in front, the input highlight
//! decision, the command bridge's answers, the control API's `commands` and `command.run`,
//! the page and editor open ids' own two calls (`open_id_list`, `run_open_id`, 13 S143),
//! the window title and the save problem texts, the Action expanded state and the Recent list
//! updates. It owns a [`UiStateRules`] (`ui_state`); its signals reach the host interleaved
//! with Backend's own, as the old program sends them.
//!
//! Also here: profile save (`saveProfile` and its texts), load (`_read_profile`, `_load_profile`,
//! `loadProfile`, `loadRecentProfile`, `openLastProfile`, `run_profile`), `newProfile`, the load
//! notices (`_cant_send_notice`, `_source_device_name`, `_load_notes`) and the recovery offer
//! state; the profile itself, its XML files, the recovery copies, the Library and the
//! Configuration are the host's.
//!
//! What the program's owners hold (part b contract, in the report): the constructor (config,
//! Logical Device and OSC files, process monitor, recovery timer, health), the connected slots
//! (`_profile_change_handler` runs on `profileChanged`: mode reset, user scripts, the Scripts
//! models; `_device_change`, `_on_mode_changed`, `_on_run_started`/`stopped` are connected to the
//! input thread and the device listener), `restoreRecovery`, the three `discard*` slots,
//! `unfinishedActions`, `takeRecoveryOffer`, `profileContainsUnsavedChanges` /
//! `profileLooksUnsaved`, `useDarkMode`, `uiScale`, `healthBrokenCount`, `recentProfiles`, the
//! program folders and `minimize`; `setCommandBridge` keeps the two JavaScript functions (the rules
//! hold only whether each is set; the model holds and calls them through
//! [`BackendHost::js_call_list`] and [`BackendHost::js_call_run`]).
//!
//! Where the old Backend raises, the rules return a [`MainError`]; nothing is changed that it had
//! not changed before it raised (the Run state after `activate_gremlin`'s `finally` block,
//! for one).

use super::device::{DeviceFacts, InputIdentifier};
use super::ui_state::{CurrentInput, UiEmit, UiStateRules};
use super::{path_name, py_truthy, py_uuid, MainError};
use gremlin_core::event::{Event, HatDirection, InputId, InputType, InputValue};
use gremlin_core::modules::{guid_key, UUID_OSC};
use gremlin_core::profile_xml::py_bool;
use gremlin_core::py_repr::{str_repr, value_repr, value_str};
use gremlin_core::references::IdKey;
use serde_json::Value;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

mod action_list;
pub mod api_save;
mod autoload;
mod commands;
mod devices;
mod highlight;
mod host;
mod open_ids;
pub mod profile_files;
mod run;
mod state;
mod texts;
mod types;

pub use host::*;
pub use profile_files::{is_old_layout_file, ntpath_dirname};
pub use types::*;

/// `MAX_RECENT_PROFILES` in the old program: the Recent list keeps this many.
pub const MAX_RECENT_PROFILES: i64 = 5;

/// `Backend`'s state and rules.
pub struct BackendRules {
    ui_state: Rc<RefCell<UiStateRules>>,
    starting: Cell<bool>,
    wanted_active: Cell<bool>,
    /// Run and Stop commands queued on the input thread whose answer is not back yet: an
    /// answer while a later one is still queued is stale and doesn't change the status
    /// (06 THR-QUICK-STOP).
    queued_runs: Cell<u32>,
    /// The input thread refused the last Run or Stop asked for (its queue full): the control
    /// API's call ends at once instead of waiting for an answer (06 section 12, question 15 a).
    refused: Cell<bool>,
    autoload_held: RefCell<Option<String>>,
    autoload_missing: RefCell<BTreeSet<String>>,
    /// The (profile, program) an auto-load start is waiting on, and the one whose start
    /// failed with which error text: auto-load tries again at every switch, but the error box
    /// shows once while the same profile fails for the same program with the same text
    /// (gripe 22). A start by the user always shows it.
    autoload_start: RefCell<Option<(String, String)>>,
    autoload_failed: RefCell<Option<((String, String), String)>>,
    load_problem: RefCell<String>,
    save_failure: RefCell<String>,
    /// What the box says when the profile itself was not written (gripe 93).
    save_notice: RefCell<String>,
    save_problem: RefCell<String>,
    action_state: RefCell<BTreeMap<(String, i64), bool>>,
    recovery_offer: RefCell<Option<Value>>,
    command_list_set: Cell<bool>,
    command_run_set: Cell<bool>,
    /// `setActionBridge(list_fn, run_fn)` (13 S118): whether each function was handed over.
    action_list_set: Cell<bool>,
    action_run_set: Cell<bool>,
    /// `setOpenIdBridge(list_fn, run_fn)` (13 S143): whether each function was handed over.
    open_id_list_set: Cell<bool>,
    open_id_run_set: Cell<bool>,
}

impl Default for BackendRules {
    fn default() -> Self {
        Self::new()
    }
}

impl BackendRules {
    pub fn new() -> Self {
        Self::with_ui_state(Rc::new(RefCell::new(UiStateRules::new())))
    }

    /// Rules working on the UIState rules `ui_state` (the `UIState` Qt object's own).
    pub fn with_ui_state(ui_state: Rc<RefCell<UiStateRules>>) -> Self {
        Self {
            ui_state,
            starting: Cell::new(false),
            wanted_active: Cell::new(false),
            queued_runs: Cell::new(0),
            refused: Cell::new(false),
            autoload_held: RefCell::new(None),
            autoload_missing: RefCell::new(BTreeSet::new()),
            autoload_start: RefCell::new(None),
            autoload_failed: RefCell::new(None),
            load_problem: RefCell::new(String::new()),
            save_failure: RefCell::new(String::new()),
            save_notice: RefCell::new(String::new()),
            save_problem: RefCell::new(String::new()),
            action_state: RefCell::new(BTreeMap::new()),
            recovery_offer: RefCell::new(None),
            command_list_set: Cell::new(false),
            command_run_set: Cell::new(false),
            action_list_set: Cell::new(false),
            action_run_set: Cell::new(false),
            open_id_list_set: Cell::new(false),
            open_id_run_set: Cell::new(false),
        }
    }
}

#[cfg(test)]
mod api_save_tests;
#[cfg(test)]
mod tests;
