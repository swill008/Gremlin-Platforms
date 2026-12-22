// SPDX-License-Identifier: GPL-3.0-only

//! Windows calls (SendInput, hooks, raw input). Unsafe code lives here.

pub mod codepage;
pub mod console;
pub mod cpu_times;
pub mod crash_dump;
pub mod device_reset;
pub mod device_watch_win;
pub mod diagnostics;
pub mod dll_search;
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
pub mod osc_discovery;
pub mod osc_manager;
pub mod osc_net;
pub mod osc_traffic;
pub mod pipe;
pub mod power_requests;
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
pub mod voice_downloads; // VOICE-SETTINGS: the one download owner for voice files (09 S183-S185)

#[cfg(test)]
mod real_mode_tests; // GUARD-FIX: the real ports refuse while real mode is off
