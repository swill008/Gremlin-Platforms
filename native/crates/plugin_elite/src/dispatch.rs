// SPDX-License-Identifier: GPL-3.0-only
//! The plugin's methods (CONTRACT section 6, gripes CONTRACT "Shared names and shapes"): request
//! JSON in, reply JSON out. No FFI here, so the tests call `Plugin::handle` directly.
//!
//! Every reading method takes an optional `keybinds`: absent, "active" or "game" = the keybinds
//! Elite uses now (read live from the Bindings folder through `StartPreset.4.start`, Odyssey's
//! four lines: General, Ship, SRV, On Foot); any other value = the id of imported keybinds in
//! the store (S22).

use crate::binds::{BindsFile, Command};
use crate::commands::{self, CommandInfo, AREAS};
use crate::game_folder::{EmptyMachine, Machine};
use crate::hardware::Swap;
use crate::settings::{self, SettingsError};
use crate::store::Entry;
use crate::{accepted_unbound, conflicts, device_check, moves, snapshots};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

mod command_calls;
mod keybinds;
mod plans;
mod reports;
mod selection;
mod session;
mod their_hardware;

pub(crate) use plans::file_plan;

/// An error reply: a short code and a plain sentence for the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginError {
    pub code: &'static str,
    pub text: String,
}

pub(crate) fn err(code: &'static str, text: impl Into<String>) -> PluginError {
    PluginError {
        code,
        text: text.into(),
    }
}

impl From<SettingsError> for PluginError {
    fn from(e: SettingsError) -> PluginError {
        PluginError {
            code: e.code,
            text: e.text,
        }
    }
}

type Res = Result<Value, PluginError>;
pub(crate) type Cache = HashMap<PathBuf, BindsFile>;
/// One area's commands: (place in the file, what the table says, the command as read).
pub(crate) type AreaCommands<'c> = Vec<(usize, CommandInfo, &'c Command)>;
/// The swap in force per device key, and whether it was chosen automatically.
pub(crate) type Swaps = HashMap<String, (Swap, bool)>;

/// The loaded plugin: what `start` was given.
pub struct Plugin {
    pub(crate) data: Option<PathBuf>,
    pub(crate) test_mode: bool,
    pub(crate) test_dir: Option<PathBuf>,
    /// What game detection reads (nothing in test mode).
    pub(crate) machine: Box<dyn Machine>,
}

impl Default for Plugin {
    fn default() -> Plugin {
        Plugin {
            data: None,
            test_mode: false,
            test_dir: None,
            machine: Box::new(EmptyMachine),
        }
    }
}

impl std::fmt::Debug for Plugin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Plugin")
            .field("data", &self.data)
            .field("test_mode", &self.test_mode)
            .field("test_dir", &self.test_dir)
            .finish_non_exhaustive()
    }
}

/// Which keybinds a call reads.
#[derive(Debug, Clone)]
pub(crate) enum Set {
    /// What Elite uses now: the four preset names of `StartPreset.4.start`.
    Game([Option<String>; 4]),
    /// Imported keybinds: one kept file for every area.
    Imported(Entry, PathBuf),
}

pub(crate) fn text_arg<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key).and_then(Value::as_str)
}

fn area_index(id: &str) -> Result<usize, PluginError> {
    AREAS.iter().position(|(a, _)| *a == id).ok_or_else(|| {
        err(
            "bad_area",
            "The area must be general, ship, srv or on-foot.",
        )
    })
}

pub(crate) fn path_text(p: &Path) -> String {
    p.to_string_lossy().to_string()
}

/// `keybinds` names the keybinds Elite uses now.
pub(crate) fn is_active_name(id: &str) -> bool {
    id.is_empty() || id == "active" || id == "game"
}

impl Plugin {
    /// A plugin that has not been started.
    pub fn new() -> Plugin {
        Plugin::default()
    }

    /// Answers one request (a JSON text) with one reply (a JSON text).
    pub fn handle(&mut self, request_json: &str) -> String {
        let Ok(request) = serde_json::from_str::<Value>(request_json) else {
            return reply_error(
                &Value::Null,
                &err("bad_request", "The request was not valid JSON."),
            );
        };
        let id = request.get("id").cloned().unwrap_or(Value::Null);
        let method = request.get("method").and_then(Value::as_str).unwrap_or("");
        let empty = json!({});
        let args = request.get("args").unwrap_or(&empty);
        match self.dispatch(method, args) {
            Ok(result) => json!({"id": id, "ok": true, "result": result}).to_string(),
            Err(e) => reply_error(&id, &e),
        }
    }

    fn dispatch(&mut self, method: &str, args: &Value) -> Res {
        match method {
            "start" => self.start(args),
            "stop" => {
                self.data = None;
                Ok(json!({}))
            }
            "settings" => self.settings_reply(),
            "set_settings" => self.set_settings(args),
            "areas" => self.areas(args),
            "list_commands" => self.list_commands(args),
            "find" => self.find(args),
            "make_binding" => self.make_binding(args),
            "vjoy_order" => self.vjoy_order_reply(),
            "set_vjoy_order" => self.set_vjoy_order(args),
            "changes" => self.changes(args),
            "keybinds" => self.keybinds(),
            "keybinds_properties" => self.keybinds_properties(args),
            "set_friendly_name" => self.set_friendly_name(args),
            "import_keybinds" => self.import_keybinds(args),
            "rename_keybinds" => self.rename_keybinds(args),
            "delete_keybinds" => self.delete_keybinds(args),
            "duplicate_keybinds" => self.duplicate_keybinds(args),
            "export_keybinds" => self.export_keybinds(args),
            "keybinds_file" => self.keybinds_file(args),
            "hardware" => self.hardware(args),
            "set_hardware" => self.set_hardware(args),
            "compare" => self.compare(args),
            "recommend" => self.recommend(args),
            "in_use" => self.in_use(args),
            // Plans Gremlin will write are noted, so the watch doesn't take them for
            // changes made outside Gremlin (15 S33).
            "rebind_plan" => {
                let plan = self.rebind_plan(args)?;
                self.note_plan(&plan);
                Ok(plan)
            }
            "make_active_plan" => {
                let plan = self.make_active_plan(args)?;
                self.note_plan(&plan);
                Ok(plan)
            }
            "verify" => self.verify(args),
            "made_active" => self.made_active(args),
            "move_plan" => {
                let plan = moves::move_plan(self, args)?;
                self.note_plan(&plan);
                Ok(plan)
            }
            "device_check" => device_check::run(self, args),
            "tick" | "files_changed" => snapshots::tick(self, args),
            "snapshots" => snapshots::list(self, args),
            "restore_plan" => snapshots::restore_plan(self, args),
            "delete_snapshot" => snapshots::delete_snapshot(self, args),
            "conflicts" => conflicts::run(self, args),
            "accepted_unbound" => accepted_unbound::list(self, args),
            "accept_unbound" => accepted_unbound::change(self, args, true),
            "undo_unbound" => accepted_unbound::change(self, args, false),
            "unbound_commands" => accepted_unbound::group_ids(self, args),
            "save_settings" => self.save_settings(args),
            "dismiss_report" => {
                let ctx = self.ctx()?;
                Ok(settings::dismiss_report(&ctx, args)?)
            }
            _ => Err(err(
                "unknown_method",
                format!("This plugin has no method {method}."),
            )),
        }
    }
}

fn reply_error(id: &Value, e: &PluginError) -> String {
    json!({"id": id, "ok": false, "error": {"code": e.code, "text": e.text}}).to_string()
}

/// Each command with the id of the area it belongs to (the table's), for the device counts.
fn tagged(commands: &[Command]) -> Vec<(String, Command)> {
    let table = commands::table();
    commands
        .iter()
        .map(|c| (table.info(&c.id).area, c.clone()))
        .collect()
}
