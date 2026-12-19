// SPDX-License-Identifier: GPL-3.0-only
//! Elite Dangerous plugin for Gremlin-Platforms (program plugins, step 1).
//!
//! Reads the game's keybinds files (read only) and says, per command, what Gremlin can offer:
//! a keyboard key, a vJoy button, a vJoy hat direction or half of a vJoy axis. The C interface
//! (`gremlin_plugin_*`, version 1, CONTRACT section 2) is in `ffi`; everything else is plain
//! Rust that the tests call through `dispatch::Plugin::handle`.

pub mod binds;
pub mod commands;
pub mod dispatch;
pub mod game_folder;
pub mod ffi;
pub mod keys;
pub mod offer;
pub mod settings;
pub mod util;
pub mod vjoy_order;

/// The interface version this plugin speaks (CONTRACT section 2).
pub const INTERFACE_VERSION: u32 = 1;
/// The plugin's id, used in the `link` of every binding it makes.
pub const PLUGIN_ID: &str = "elite-dangerous";
