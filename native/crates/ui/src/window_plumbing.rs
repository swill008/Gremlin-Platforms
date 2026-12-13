// SPDX-License-Identifier: GPL-3.0-only

//! H26 (screen 26, window plumbing): the Qt-free rules of the program's window helpers that
//! have no screen of their own (01, 13). Each submodule is one moved Python module's rules;
//! the Qt parts (event filters, the native message filter, item walking, `grabWindow`) are in
//! `src/window_plumbing.cpp`, reached from Python through `src/window_plumbing_python.rs`.

pub mod state; // gremlin/window_state.py (01 S175-S178)
pub mod titles; // gremlin/ui/window_titles.py (01 S57)
pub mod tools; // the control API's window tools for the screen tests (13 S38-S45)
pub mod trace; // gremlin/ui/window_trace.py (01 S175-S178)
pub mod tray; // gremlin/ui/system_tray.py (01 S63, S73, S85, S87, S173-S176, S194)
pub mod tray_backend; // what the tray asks of the program (LISTEN-TRAY)
pub mod windows; // gremlin/ui/control_windows.py (13 S18, S25-S29)

#[cfg(test)]
mod tests;
