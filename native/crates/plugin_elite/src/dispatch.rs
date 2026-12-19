// SPDX-License-Identifier: GPL-3.0-only
//! The plugin's methods (CONTRACT section 6): request JSON in, reply JSON out. No FFI here, so
//! the tests call `Plugin::handle` directly.

use crate::binds::{self, BindsFile, Command};
use crate::commands::{self, CommandInfo, AREAS};
use crate::offer::{self, Need};
use crate::settings::{self, Settings};
use crate::vjoy_order::VjoyOrder;
use crate::{INTERFACE_VERSION, PLUGIN_ID};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const START_PRESET_FILE: &str = "StartPreset.4.start";

/// An error reply: a short code and a plain sentence for the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginError {
    pub code: &'static str,
    pub text: String,
}

fn err(code: &'static str, text: impl Into<String>) -> PluginError {
    PluginError {
        code,
        text: text.into(),
    }
}

type Res = Result<Value, PluginError>;
type Cache = HashMap<PathBuf, BindsFile>;
/// One area's commands: (place in the file, what the table says, the command as read).
type AreaCommands<'c> = Vec<(usize, CommandInfo, &'c Command)>;

/// The loaded plugin: what `start` was given.
#[derive(Debug, Default)]
pub struct Plugin {
    data: Option<PathBuf>,
    test_mode: bool,
    test_dir: Option<PathBuf>,
}

fn text_arg<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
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

fn path_text(p: &Path) -> String {
    p.to_string_lossy().to_string()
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
            "areas" => self.areas(),
            "list_commands" => self.list_commands(args),
            "find" => self.find(args),
            "make_binding" => self.make_binding(args),
            "vjoy_order" => self.vjoy_order_reply(),
            "set_vjoy_order" => self.set_vjoy_order(args),
            "changes" => self.changes(args),
            _ => Err(err(
                "unknown_method",
                format!("This plugin has no method {method}."),
            )),
        }
    }

    // ---- start and settings ----

    fn start(&mut self, args: &Value) -> Res {
        if args.get("interface").and_then(Value::as_u64) != Some(u64::from(INTERFACE_VERSION)) {
            return Err(err(
                "bad_interface",
                "This plugin speaks interface version 1.",
            ));
        }
        let Some(data) = text_arg(args, "dataFolder").filter(|d| !d.is_empty()) else {
            return Err(err("bad_request", "start needs a dataFolder."));
        };
        let data = PathBuf::from(data);
        std::fs::create_dir_all(&data).map_err(|e| {
            err(
                "data_folder",
                format!("The plugin's data folder could not be made ({e})."),
            )
        })?;
        self.data = Some(data);
        self.test_mode = args
            .get("testMode")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        self.test_dir = if self.test_mode {
            std::env::var_os("GREMLIN_TEST_PLUGINS_DIR")
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        } else {
            None
        };
        Ok(json!({"interface": INTERFACE_VERSION}))
    }

    fn data(&self) -> Result<&Path, PluginError> {
        self.data
            .as_deref()
            .ok_or_else(|| err("not_started", "The plugin has not been started."))
    }

    fn allowed(&self, folder: &Path) -> bool {
        settings::folder_allowed(folder, self.test_mode, self.test_dir.as_deref())
    }

    /// Elite's Bindings folder in use: the setting, else the standard folder (never in test mode).
    fn elite_folder(&self) -> Option<PathBuf> {
        let stored = Settings::load(self.data.as_deref()?).elite_folder;
        match stored {
            Some(p) => self.allowed(&p).then_some(p),
            None if self.test_mode => None,
            None => Some(settings::standard_folder()),
        }
    }

    /// Folders that may hold the game's own presets.
    fn schemes_folders(&self) -> Vec<PathBuf> {
        let stored = self
            .data
            .as_deref()
            .and_then(|d| Settings::load(d).schemes_folder);
        match stored {
            Some(p) if self.allowed(&p) => vec![p],
            Some(_) => Vec::new(),
            None if self.test_mode => Vec::new(),
            None => settings::usual_schemes_folders(),
        }
    }

    fn settings_reply(&self) -> Res {
        self.data()?;
        let folder = self.elite_folder();
        let found = folder.as_deref().is_some_and(Path::is_dir);
        let schemes = self
            .data
            .as_deref()
            .and_then(|d| Settings::load(d).schemes_folder);
        Ok(json!({
            "eliteFolder": folder.as_deref().map(path_text).unwrap_or_default(),
            "standardFolder": path_text(&settings::standard_folder()),
            "found": found,
            "schemesFolder": schemes.as_deref().map(path_text).unwrap_or_default(),
        }))
    }

    fn set_settings(&self, args: &Value) -> Res {
        let data = self.data()?;
        let mut stored = Settings::load(data);
        for (key, slot) in [
            ("eliteFolder", &mut stored.elite_folder),
            ("schemesFolder", &mut stored.schemes_folder),
        ] {
            let Some(text) = text_arg(args, key) else {
                continue;
            };
            if text.is_empty() {
                *slot = None;
                continue;
            }
            let path = PathBuf::from(text);
            if !path.is_dir() {
                return Err(err("not_found", "That folder does not exist."));
            }
            if !self.allowed(&path) {
                return Err(err(
                    "refused",
                    "In test mode the plugin reads only folders inside the test folder.",
                ));
            }
            *slot = Some(path);
        }
        stored.save(data).map_err(|e| {
            err(
                "save_failed",
                format!("The settings could not be saved ({e})."),
            )
        })?;
        self.settings_reply()
    }

    // ---- reading the game's files ----

    fn preset_names(&self) -> Result<[Option<String>; 4], PluginError> {
        let folder = self.elite_folder().ok_or_else(|| {
            err(
                "no_folder",
                "Elite's Bindings folder is not set. Choose it in the plugin's settings.",
            )
        })?;
        let path = folder.join(START_PRESET_FILE);
        if !path.is_file() {
            return Err(err(
                "no_start_preset",
                format!("{START_PRESET_FILE} was not found in {}.", folder.display()),
            ));
        }
        binds::read_start_preset(&path).map_err(|e| err("bad_file", e.0))
    }

    fn area_file(&self, idx: usize, names: &[Option<String>; 4]) -> Result<PathBuf, PluginError> {
        let area_name = AREAS[idx].1;
        let Some(preset) = names[idx].as_deref() else {
            return Err(err(
                "no_preset",
                format!("{START_PRESET_FILE} names no keybinds for {area_name}."),
            ));
        };
        let mut folders: Vec<PathBuf> = self.elite_folder().into_iter().collect();
        folders.extend(self.schemes_folders());
        folders
            .iter()
            .find_map(|f| binds::find_preset_file(f, preset))
            .ok_or_else(|| {
                err(
                    "no_binds_file",
                    format!("The keybinds \"{preset}\" for {area_name} were not found in Elite's folders."),
                )
            })
    }

    /// Loads the file of one area (once per path) and returns its shown name and the commands
    /// that belong to the area.
    fn area_commands<'c>(
        &self,
        idx: usize,
        names: &[Option<String>; 4],
        cache: &'c mut Cache,
    ) -> Result<(String, AreaCommands<'c>), PluginError> {
        let path = self.area_file(idx, names)?;
        if !cache.contains_key(&path) {
            let file = binds::read_file(&path).map_err(|e| {
                err(
                    "bad_file",
                    format!("{} could not be used: {}", path.display(), e.0),
                )
            })?;
            cache.insert(path.clone(), file);
        }
        let file = cache
            .get(&path)
            .ok_or_else(|| err("internal", "The keybinds file was not kept."))?;
        let table = commands::table();
        let items = file
            .commands
            .iter()
            .enumerate()
            .filter_map(|(pos, c)| {
                let info = table.info(&c.id);
                (info.area == AREAS[idx].0).then_some((pos, info, c))
            })
            .collect();
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        Ok((name, items))
    }

    fn areas(&self) -> Res {
        self.data()?;
        let names = self.preset_names()?;
        let mut cache = Cache::new();
        let mut out = Vec::new();
        for (idx, (id, shown)) in AREAS.iter().enumerate() {
            match self.area_commands(idx, &names, &mut cache) {
                Ok((file, items)) => out.push(json!({
                    "id": id, "name": shown, "file": file, "count": items.len(),
                })),
                Err(e) => out.push(json!({
                    "id": id, "name": shown, "file": "", "count": 0, "problem": e.text,
                })),
            }
        }
        Ok(Value::Array(out))
    }

    fn order(&self) -> Result<VjoyOrder, PluginError> {
        Ok(VjoyOrder::load(self.data()?))
    }

    // ---- the commands ----

    fn list_commands(&self, args: &Value) -> Res {
        let idx = area_index(text_arg(args, "area").unwrap_or(""))?;
        let order = self.order()?;
        let names = self.preset_names()?;
        let mut cache = Cache::new();
        let (_, items) = self.area_commands(idx, &names, &mut cache)?;
        let table = commands::table();
        let area = AREAS[idx].0;

        // Groups: the table's order, "Other" last, groups it does not know by first appearance.
        let mut group_names: Vec<(usize, usize, String)> = Vec::new();
        for (pos, info, _) in &items {
            if !group_names.iter().any(|(_, _, g)| *g == info.group) {
                group_names.push((
                    table.group_rank(area, &info.group),
                    *pos,
                    info.group.clone(),
                ));
            }
        }
        group_names.sort();

        let mut groups = Vec::new();
        for (_, _, group) in group_names {
            let mut members: Vec<&(usize, CommandInfo, &Command)> =
                items.iter().filter(|(_, i, _)| i.group == group).collect();
            members.sort_by_key(|(pos, info, _)| {
                (
                    if info.order == 0 {
                        u32::MAX
                    } else {
                        info.order
                    },
                    *pos,
                )
            });
            let list: Vec<Value> = members
                .iter()
                .map(|(_, info, cmd)| command_json(info, cmd, &order))
                .collect();
            groups.push(json!({"name": group, "commands": list}));
        }
        Ok(json!({"groups": groups}))
    }

    fn find(&self, args: &Value) -> Res {
        let text = text_arg(args, "text").unwrap_or("").to_lowercase();
        let words: Vec<&str> = text.split_whitespace().collect();
        if words.is_empty() {
            return Ok(json!({"matches": []}));
        }
        let names = self.preset_names()?;
        let mut cache = Cache::new();
        let mut matches = Vec::new();
        for (idx, (area, _)) in AREAS.iter().enumerate() {
            let Ok((_, items)) = self.area_commands(idx, &names, &mut cache) else {
                continue;
            };
            for (_, info, _) in items {
                let hay = format!("{} {} {}", info.name, info.id, info.group).to_lowercase();
                if words.iter().all(|w| hay.contains(w)) {
                    matches.push(json!({
                        "area": area, "group": info.group, "id": info.id, "name": info.name,
                    }));
                }
            }
        }
        Ok(json!({"matches": matches}))
    }

    fn make_binding(&self, args: &Value) -> Res {
        let idx = area_index(text_arg(args, "area").unwrap_or(""))?;
        let Some(command) = text_arg(args, "command") else {
            return Err(err("bad_request", "make_binding needs a command."));
        };
        let Some(input) = args.get("input").filter(|i| i.is_object()) else {
            return Err(err(
                "bad_request",
                "make_binding needs the control that was pressed.",
            ));
        };
        let order = self.order()?;
        let names = self.preset_names()?;
        let mut cache = Cache::new();
        let (_, items) = self.area_commands(idx, &names, &mut cache)?;
        let Some((_, info, cmd)) = items.iter().find(|(_, i, _)| i.id == command) else {
            return Err(err(
                "not_found",
                format!(
                    "The command {command} is not in the {} keybinds.",
                    AREAS[idx].1
                ),
            ));
        };
        let plan = match offer::plan_command(cmd, &order) {
            Ok(plan) => plan,
            Err(reason) => return Ok(json!({"offer": "none", "reason": reason})),
        };
        let request = match binding_request(info, &plan, input, args) {
            Ok(r) => r,
            Err(reason) => return Ok(json!({"offer": "none", "reason": reason})),
        };
        Ok(request)
    }

    fn vjoy_order_reply(&self) -> Res {
        let data = self.data()?;
        let stored = VjoyOrder::load(data);
        let mut seen: Vec<u32> = Vec::new();
        if let Ok(names) = self.preset_names() {
            let mut cache = Cache::new();
            for idx in 0..AREAS.len() {
                if self.area_file(idx, &names).is_ok() {
                    if let Ok((_, items)) = self.area_commands(idx, &names, &mut cache) {
                        for (_, _, cmd) in items {
                            for (_, slot) in cmd.bound_slots() {
                                for c in std::iter::once(&slot.control).chain(slot.modifiers.iter())
                                {
                                    if c.device == "vJoy" && !seen.contains(&c.device_index) {
                                        seen.push(c.device_index);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        Ok(stored.with_seen(&seen).to_json())
    }

    fn set_vjoy_order(&self, args: &Value) -> Res {
        let data = self.data()?;
        let order = VjoyOrder::from_args(args.get("devices")).map_err(|t| err("bad_order", t))?;
        order.save(data).map_err(|e| {
            err(
                "save_failed",
                format!("The vJoy order could not be saved ({e})."),
            )
        })?;
        Ok(order.to_json())
    }

    fn changes(&self, args: &Value) -> Res {
        let linked = args
            .get("linked")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let order = self.order()?;
        let names = self.preset_names()?;
        let mut cache = Cache::new();
        // Every command of every area, found once.
        let mut found: HashMap<String, (CommandInfo, Command)> = HashMap::new();
        for idx in 0..AREAS.len() {
            if let Ok((_, items)) = self.area_commands(idx, &names, &mut cache) {
                for (_, info, cmd) in items {
                    found
                        .entry(info.id.clone())
                        .or_insert_with(|| (info.clone(), cmd.clone()));
                }
            }
        }
        let mut changed = Vec::new();
        for item in &linked {
            let link = item.get("link");
            if link.and_then(|l| l.get("plugin")).and_then(Value::as_str) != Some(PLUGIN_ID) {
                continue;
            }
            let Some(command) = link.and_then(|l| l.get("command")).and_then(Value::as_str) else {
                continue;
            };
            let old_actions: Vec<Value> = item
                .get("actions")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let was = offer::describe_actions(&old_actions);
            let Some((info, cmd)) = found.get(command) else {
                changed.push(json!({
                    "command": command, "name": crate::util::spaced(command),
                    "now": "The command is no longer in the game's keybinds.",
                    "was": was, "binding": Value::Null,
                }));
                continue;
            };
            let input = item.get("input").cloned().unwrap_or(Value::Null);
            let outcome = offer::plan_command(cmd, &order)
                .and_then(|plan| binding_request(info, &plan, &input, item).map(|b| (plan, b)));
            match outcome {
                Err(reason) => changed.push(json!({
                    "command": command, "name": info.name,
                    "now": reason, "was": was, "binding": Value::Null,
                })),
                Ok((plan, mut binding)) => {
                    let new_actions = plan.actions();
                    if normalise(&new_actions) == normalise(&old_actions) {
                        continue;
                    }
                    binding["replace"] = json!(true);
                    changed.push(json!({
                        "command": command, "name": info.name,
                        "now": offer::describe_actions(&new_actions), "was": was, "binding": binding,
                    }));
                }
            }
        }
        Ok(json!({"changed": changed}))
    }
}

fn reply_error(id: &Value, e: &PluginError) -> String {
    json!({"id": id, "ok": false, "error": {"code": e.code, "text": e.text}}).to_string()
}

fn command_json(info: &CommandInfo, cmd: &Command, order: &VjoyOrder) -> Value {
    let bound: Vec<Value> = cmd
        .bound_slots()
        .iter()
        .map(|(name, slot)| {
            let modifiers: Vec<&str> = slot.modifiers.iter().map(|m| m.key.as_str()).collect();
            json!({
                "slot": name,
                "device": slot.control.device,
                "control": slot.control.key,
                "modifiers": modifiers,
                "text": offer::slot_text(slot, order),
            })
        })
        .collect();
    match offer::plan_command(cmd, order) {
        Ok(plan) => json!({
            "id": info.id, "name": info.name, "bound": bound,
            "offer": plan.offer(), "reason": "",
        }),
        Err(reason) => json!({
            "id": info.id, "name": info.name, "bound": bound,
            "offer": "none", "reason": reason,
        }),
    }
}

/// The binding request (CONTRACT section 3) for a plan and the control the user pressed, or why not.
/// `extra` may carry `mode` and `replace`.
fn binding_request(
    info: &CommandInfo,
    plan: &offer::Plan,
    input: &Value,
    extra: &Value,
) -> Result<Value, String> {
    let kind = input.get("kind").and_then(Value::as_str).unwrap_or("");
    let direction = input.get("direction").and_then(Value::as_str);
    let fits = match plan.need {
        Need::Button => kind == "button" || (kind == "hat" && direction.is_some()),
        Need::Axis => kind == "axis",
    };
    if !fits {
        return Err(match plan.need {
            Need::Button => {
                "This command needs a button or a hat direction, not the control that was pressed."
            }
            Need::Axis => "This command needs an axis, not the control that was pressed.",
        }
        .to_string());
    }
    let mut control = Map::new();
    control.insert(
        "device".into(),
        input.get("device").cloned().unwrap_or(Value::Null),
    );
    control.insert("kind".into(), json!(kind));
    control.insert("id".into(), input.get("id").cloned().unwrap_or(Value::Null));
    if let (true, Some(d)) = (kind == "hat", direction) {
        control.insert("direction".into(), json!(d));
    }
    let mut request = json!({
        "input": Value::Object(control),
        "replace": extra.get("replace").and_then(Value::as_bool).unwrap_or(false),
        "note": info.name,
        "link": {"plugin": PLUGIN_ID, "command": info.id},
        "actions": plan.actions(),
    });
    if let Some(mode) = extra.get("mode").and_then(Value::as_str) {
        request["mode"] = json!(mode);
    }
    Ok(request)
}

/// Binding actions reduced to what the plugin makes, so Gremlin's extra fields don't count as a change.
fn normalise(actions: &[Value]) -> Vec<Value> {
    const KEPT: [&str; 6] = ["type", "vjoy", "kind", "id", "direction", "buttonEnd"];
    actions
        .iter()
        .map(|a| {
            let mut out = Map::new();
            for key in KEPT {
                if let Some(v) = a.get(key) {
                    out.insert(key.to_string(), v.clone());
                }
            }
            if let Some(keys) = a.get("keys").and_then(Value::as_array) {
                let list: Vec<Value> = keys
                    .iter()
                    .map(|k| {
                        json!({
                            "scanCode": k.get("scanCode").cloned().unwrap_or(Value::Null),
                            "extended": k.get("extended").and_then(Value::as_bool).unwrap_or(false),
                        })
                    })
                    .collect();
                out.insert("keys".into(), Value::Array(list));
            }
            Value::Object(out)
        })
        .collect()
}
