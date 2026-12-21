// SPDX-License-Identifier: GPL-3.0-only
//! Commands accepted as unbound (15 S53): a command with no key or button the user chose to leave
//! empty. Accepted ids live in `settings.json` (`acceptedUnbound`); an accepted command leaves the
//! Not bound count and list, and shows on the Accepted tab until something is bound to it.

use crate::commands::AREAS;
use crate::dispatch::{err, text_arg, Plugin, PluginError};
use crate::settings;
use serde_json::{json, Value};

type Res = Result<Value, PluginError>;

/// The accepted commands that are still unbound in the named keybinds, as
/// `{acceptedUnbound: [{command, name, area, areaName, group}], commands: [stored ids]}`.
fn reply(plugin: &Plugin, args: &Value, stored: &[String]) -> Res {
    let set = plugin.set_of(args)?;
    let mut cache = crate::dispatch::Cache::new();
    let mut shown: Vec<Value> = Vec::new();
    for (idx, (area, area_name)) in AREAS.iter().enumerate() {
        let Ok((_, items)) = plugin.area_commands(&set, idx, &mut cache) else {
            continue;
        };
        for (_, info, cmd) in items {
            if cmd.bound_slots().is_empty()
                && stored.contains(&info.id)
                && !shown.iter().any(|r| r["command"] == json!(info.id))
            {
                shown.push(json!({
                    "command": info.id, "name": info.name, "area": area,
                    "areaName": area_name, "group": info.group,
                }));
            }
        }
    }
    Ok(json!({"acceptedUnbound": shown, "commands": stored}))
}

/// `accepted_unbound {keybinds?}`: the current list.
pub fn list(plugin: &Plugin, args: &Value) -> Res {
    let stored = plugin.accepted_unbound_ids()?;
    reply(plugin, args, &stored)
}

/// `accept_unbound {commands, keybinds?}` (`add` true) or `undo_unbound` (false): adds or removes
/// those command ids and returns the current list. Errors: `bad_value`, `save_failed`.
pub fn change(plugin: &Plugin, args: &Value, add: bool) -> Res {
    let ctx = plugin.ctx()?;
    let stored = settings::change_accepted_unbound(&ctx, args, add)?;
    reply(plugin, args, &stored)
}

/// `unbound_commands {area, group, keybinds?}`: the ids of the group's commands with nothing bound
/// and not yet accepted, for Accept All Unbound in This Group. Reply `{commands: [ids]}`.
pub fn group_ids(plugin: &Plugin, args: &Value) -> Res {
    let area = text_arg(args, "area").unwrap_or("");
    let group = text_arg(args, "group").unwrap_or("");
    let idx = AREAS
        .iter()
        .position(|(id, _)| *id == area)
        .ok_or_else(|| err("bad_value", "unbound_commands needs a known area."))?;
    let set = plugin.set_of(args)?;
    let stored = plugin.accepted_unbound_ids()?;
    let mut cache = crate::dispatch::Cache::new();
    let (_, items) = plugin.area_commands(&set, idx, &mut cache)?;
    let mut ids: Vec<String> = Vec::new();
    for (_, info, cmd) in items {
        if info.group == group
            && cmd.bound_slots().is_empty()
            && !stored.contains(&info.id)
            && !ids.contains(&info.id)
        {
            ids.push(info.id.clone());
        }
    }
    Ok(json!({"commands": ids}))
}
