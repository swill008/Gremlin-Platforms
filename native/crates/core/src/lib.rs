// SPDX-License-Identifier: GPL-3.0-only

//! Wiring, profile, modes, clock, threads, errors and log. No Qt, no Windows calls.

/// The crate's name, so the workspace has one test that runs.
pub const NAME: &str = "gremlin_core";

pub mod action_analysis; // ACT-HOSTS part 3: a binding's sequence warnings (gremlin/action_analysis.py)
pub mod action_library; // 16 S151-S210, 10 S84: the Action Library store and the .gflow file (S2 group A)
pub mod action_registry; // 16 S47-S50: the one list of action kinds and their facts (BINDING-FLOW REG)
pub mod action_write;
pub mod activity_log; // J1-F: logs.txt, the activity log
pub mod auto_mapping; // J3 MAPPER: the Auto Mapping Tool's mapper (gremlin/auto_mapping_tool.py)
pub mod binding_edit;
pub mod binding_summary; // J1-D2: binding_summary.py, sensitivity_shape.py
pub mod binding_text; // 07 G12: a binding's short text, one owner for the chips and the pool
pub mod bound_unclaimed; // 03 S158: outputs a binding sends to that the output module does not claim
pub mod burst; // J1-D1: BurstNotice (gremlin/notice.py)
pub mod clock;
pub mod config;
pub mod control;
pub mod control_safe; // 13 S138: the control API calls whose arguments may be shown
pub mod converter; // 16 S277-S314: the one-time converter of the old layout to format 17 (OT-8)
pub mod data_folder;
pub mod dest_error;
pub mod dest_text;
pub mod device_aliases; // J1-D1: the names users give devices
pub mod device_class; // 03 S90b: a device's class, decided in one place
pub mod device_database; // DEV-DB: the device database (names of known sticks' inputs)
pub mod device_forget; // J1-D1: Remove from Library forgets a device's settings
pub mod device_helper_protocol;
pub mod device_match; // 13 S124: the one match of a device by its id or shown name
pub mod device_pack;
pub mod device_sounds;
pub mod device_zip;
pub mod doctor; // 01 S236, 13 S139: the doctor, the program's one checklist
pub mod doctor_profile; // 01 S237: the doctor's profile checks
pub mod error;
pub mod event;
pub mod facts; // 13 S132: the facts owner (named sections read now, kept and compared)
pub mod file_refs;
pub mod file_text; // 04 (new encoding statement, answer 13 a): a profile file's bytes as text, one decoder
pub mod file_trace; // 01 S242: the Files row
pub mod fingerprint;
pub mod flow; // 16 S1-S27, S97: boxes, connections and places, the one walker (BINDING-FLOW FLOW)
pub mod flow_insert; // 16 S188-S199: putting a saved flow into the profile (S2 group D-CORE)
pub mod flow_layout; // 16 S99-S104, S121: the Binding Flow Editor's layout (BINDING-FLOW LAYOUT)
pub mod health;
pub mod held_layouts; // PG-H: the Device Bindings page's unsaved layouts (store.py _pending)
pub mod history;
pub mod history_modules;
pub mod history_profile;
pub mod image_details; // 08 S138: a picture without its hidden details
pub mod import_undo; // 08 #22: the one owner of Undo Import (Module Setup and the Device Pack)
pub mod imported_setup; // 03 S153: an imported setup moved to the stick plugged in later
pub mod input_monitor; // J2W5-FEED-OWNER: gremlin/input_monitor.py (the Input Monitor capture)
pub mod input_thread;
pub mod json_value; // what Python makes of a JSON value: bool(), ==, int()
pub mod keys;
pub mod layout_world; // J2-W7 PG-P: what the layout pages ask of the program
pub mod library;
pub mod library_build;
pub mod library_contents; // 10 S79: what a configuration holds, in words, and how two differ
pub mod library_copy;
pub mod library_json; // LIB-VIEW: the Library's answers as the window backend's JSON
pub mod library_made;
pub mod library_profiles;
pub mod library_swap;
pub mod log;
pub mod log_feed; // J2W5-FEED-OWNER: gremlin/log_feed.py + log_level.apply_log_level (the Live feed and the loggers' levels)
pub mod log_file; // J1-F: writer of the program log files (Python FileHandler / RotatingFileHandler)
pub mod logical_device; // J2-W7: the Logical Device rows' owner (LogicalStoreOwner)
pub mod logical_rows; // J2-W7: the Logical Device rows' rules (LogicalRows)
pub mod logical_store; // J1-E: Logical Device file owner
pub mod mode_notice; // 04 S101, S102: the mode-change record and its header and pill words
pub mod module_file_io;
pub mod module_folders;
pub mod module_import; // GAP-IMPORT: Import from, its Undo and Start Fresh (gremlin/modules/store.py)
pub mod module_pairing; // LIB-VIEW: the vJoy Viewer's and the Device Mapping Editor's lists
pub mod module_pictures; // J1-E: the pictures and staged edits of the module store
pub mod module_store;
pub mod modules;
pub mod naming; // 02 S151: the one cleaning step of the naming rule
pub mod notices; // J0: the notice hub contract (replaces gremlin.signal)
pub mod os_errors; // D78: Python's OSError words for every Windows error code
pub mod osc;
pub mod osc_bulk; // OSC-GAPS: Bulk capture (gremlin/ui/osc_bulk.py)
pub mod osc_companion_check;
pub mod osc_device;
pub mod osc_device_model;
pub mod osc_files; // J1-E: OSC file owner (RUST-OSC-FILE-WRITERS)
pub mod osc_rows;
pub mod osc_tosc; // OSC-GAPS: the TouchOSC layout reader (gremlin/osc_tosc.py)
pub mod output;
pub mod output_devices; // MH-OUTDEV: gremlin/ui/output_modules.py (the Map to vJoy selector's rules)
pub mod owners; // J0: the file owner traits (one writer per file)
pub mod pack_refs; // 08 S117-S120: what an action names outside itself
pub mod pairing; // J1-D1: what drives what, the bindings-changed notice
pub mod picture_delete; // 03 #42: removing picture files, waiting while one is held open
pub mod plugins; // 15 S1-S10: program plugins (manifest, state, protocol, binding requests)
pub mod process_monitor; // FG-WATCH: gremlin/process_monitor.py (the foreground-program watcher)
pub mod profile_diff; // 13 S150: profile.diff and history.diff
pub mod profile_model;
pub mod profile_xml;
pub mod py_repr;
pub mod pyfloat; // Python float() rules (H13)
pub mod pyjson;
pub mod pytext;
pub mod pytime; // Python datetime.fromisoformat (H13)
pub mod real_mode; // GUARD-FIX: real ports refuse unless the real program enabled real mode
pub mod recovery;
pub mod references;
#[cfg(any(test, feature = "test-rules"))]
pub mod rules; // TEST-RULES: gremlin/validate.py as test support (never shipped)
pub mod run_scope;
pub mod screen_saver;
pub mod script_list; // WIRE5-SCRIPTS: the open profile's scripts and their variables (ScriptManager, Script)
pub mod search_index;
pub mod search_query;
pub mod search_tags;
pub mod session_file; // 13 S148: the session recording file
pub mod settings_registry; // SET-REG: every registered setting
pub mod share_file;
pub mod start_records; // 01 S238, 02 S154: the start environments and device history files
pub mod store_host;
pub mod stores;
pub mod sync;
pub mod test_drivers; // 13 S47: test mode's fake driver states
pub mod text_diff; // J2-W8: gremlin/text_diff.py
pub mod threads;
pub mod tool_flags; // 02 S155: the shared start-flag reader (program and Input Tester)
pub mod trace;
pub mod trace_frames; // 01 S226, 13 S146: the Redraws row and perf.frames
pub mod trace_memory; // 01 S214-S219: the Memory and Qt categories rows, no Python original
pub mod trace_response; // Response Times row (gripe 16), no Python original
pub mod trace_system; // 01 S228: the System row
pub mod trace_timing; // gremlin/trace_timing.py
pub mod trace_user; // 01 S227: the User actions row
pub mod trace_watch; // gremlin/trace_watch.py
pub mod updater;
pub mod usages;
pub mod voice; // VOICE-SETTINGS: engine ids, voice and download types, Speed/Volume rules (09 S181-S193)
pub mod wire;
pub mod wiring;

pub use error::{GremlinError, Result};

#[cfg(test)]
mod tests {
    #[test]
    fn crate_name() {
        assert_eq!(super::NAME, "gremlin_core");
    }
}
