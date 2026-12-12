// SPDX-License-Identifier: GPL-3.0-only

//! Windows calls (SendInput, hooks, raw input). Unsafe code lives here.

pub mod console;
pub mod event_hook;
pub mod key_layout;
pub mod osc_manager;
pub mod osc_net;
pub mod pipe;
pub mod process;
pub mod registry;
pub mod screen_saver_win;
pub mod sendinput;
