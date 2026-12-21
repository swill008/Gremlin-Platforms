// SPDX-License-Identifier: GPL-3.0-only
//! Elite Dangerous plugin for Gremlin-Platforms (program plugins).
//!
//! Reads the game's keybinds files and says, per command, what Gremlin can offer: a keyboard
//! key, a vJoy button, a vJoy hat direction or half of a vJoy axis. Keeps imported keybinds
//! (S22), swaps their hardware for the user's (S23'), compares (S25), recommends (S24), says
//! when a control is already used (U7), moves the binds of a device to another (items 5/12),
//! watches the Bindings folder (item 9), and plans writes to Elite (Rebind in Elite, Make Active,
//! S27') that the host carries out. The C interface (`gremlin_plugin_*`, version 1, CONTRACT
//! section 2) is in `ffi`; everything else is plain Rust that the tests call through
//! `dispatch::Plugin::handle`.

pub mod accepted_unbound;
pub mod binds;
pub mod commands;
pub mod compare;
pub mod conflicts;
pub mod control_text;
pub mod device_check;
pub mod dispatch;
pub mod ffi;
pub mod game_folder;
pub mod hardware;
pub mod import;
pub mod in_use;
pub mod keys;
pub mod moves;
pub mod offer;
pub mod patch;
pub mod recommend;
pub mod settings;
pub mod snapshots;
pub mod store;
pub mod util;
pub mod vjoy_order;

/// The interface version this plugin speaks (CONTRACT section 2).
pub const INTERFACE_VERSION: u32 = 1;
/// The plugin's id, used in the `link` of every binding it makes.
pub const PLUGIN_ID: &str = "elite-dangerous";
