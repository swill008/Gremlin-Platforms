// SPDX-License-Identifier: GPL-3.0-only

//! Windows calls (SendInput, hooks, raw input). Unsafe code lives here.

pub mod codepage;
pub mod console;
pub mod cpu_times;
pub mod crash_dump;
pub mod device_reset;
pub mod device_watch_win;
pub mod diag_readme; // 01 S236: the zip's README.txt
pub mod diagnostics;
pub mod dll_search;
pub mod driver_state; // 01 S237: driver service state, problem code, restart pending (doctor)
pub mod environment; // 01 S238, 13 S141: what this start ran on (env.changes)
pub mod event_extract; // 01 S239, 13 S158: the Windows error entries (env.events)
pub mod event_hook;
pub mod file_identity;
pub mod foreground_watch; // FG-WATCH: the real foreground-window reader
pub mod freeze_sample; // Response Times: where a frozen window thread is stuck (01 S205)
pub mod hid_report_scan;
pub mod http;
pub mod input_tester_link; // INPUT-TESTER-LINK: gremlin/input_tester_link.py
pub mod instance_win;
pub mod key_layout;
pub mod launcher;
pub mod memory; // MEMORY: own memory for the Memory trace rows (01 S214-S217)
pub mod net_facts; // 09 S194: who holds a port, this PC's addresses, the firewall rule
pub mod osc_discovery;
pub mod osc_manager;
pub mod osc_net;
pub mod osc_traffic;
pub mod pipe;
pub mod power_requests;
pub mod privacy_check; // 01 S240: what a Save Diagnostics zip would show of the user
pub mod process;
pub mod process_env; // ENV-QT: one setter for variables Qt reads (13 S136)
pub mod process_paths;
pub mod registry;
pub mod screen_saver_win;
pub mod sendinput;
pub mod sound;
pub mod speech;
pub mod stall_report; // WATCHDOG: gremlin/watchdog.py (Windows blocks of the freeze report)
pub mod startup_entry;
pub mod stderr_pipe;
pub mod symbol_names; // 13 S154: program.stacks frames named from the .pdb files beside the exe (GX-B9)
pub mod system_watch; // 01 S228: sleep, wake, session and display changes for the System row
pub mod thread_times; // 01 S235: every thread of the process and its CPU time
pub mod voice_downloads; // VOICE-SETTINGS: the one download owner for voice files (09 S183-S185)

#[cfg(test)]
mod real_mode_tests; // GUARD-FIX: the real ports refuse while real mode is off
