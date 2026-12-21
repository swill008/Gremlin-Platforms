// SPDX-License-Identifier: GPL-3.0-only
//! The plugin's methods (CONTRACT section 6, gripes CONTRACT "Shared names and shapes"): request
//! JSON in, reply JSON out. No FFI here, so the tests call `Plugin::handle` directly.
//!
//! Every reading method takes an optional `keybinds`: absent, "active" or "game" = the keybinds
//! Elite uses now (read live from the Bindings folder through `StartPreset.4.start`, Odyssey's
//! four lines: General, Ship, SRV, On Foot); any other value = the id of imported keybinds in
//! the store (S22).

use crate::binds::{self, BindsFile, Command, Shape, Slot};
use crate::commands::{self, CommandInfo, AREAS};
use crate::control_text::{self, ControlText, DeviceId};
use crate::game_folder::{self, EmptyMachine, Machine};
use crate::hardware::{self, Swap};
use crate::import;
use crate::moves;
use crate::offer::{self, Need};
use crate::patch;
use crate::settings::{self, Ctx, SettingsError, START_PRESET_FILE};
use crate::store::{self, Entry, Store};
use crate::vjoy_order::VjoyOrder;
use crate::{
    accepted_unbound, compare, conflicts, device_check, in_use, recommend, snapshots,
    INTERFACE_VERSION, PLUGIN_ID,
};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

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
        self.machine = game_folder::machine(self.test_mode);
        Ok(json!({"interface": INTERFACE_VERSION}))
    }

    /// Notes a file plan for the background watch (snapshots::note_plan); no data
    /// folder means nothing to note.
    fn note_plan(&self, plan: &Value) {
        if let Ok(data) = self.data() {
            snapshots::note_plan(data, plan);
        }
    }

    pub(crate) fn data(&self) -> Result<&Path, PluginError> {
        self.data
            .as_deref()
            .ok_or_else(|| err("not_started", "The plugin has not been started."))
    }

    pub(crate) fn ctx(&self) -> Result<Ctx<'_>, PluginError> {
        Ok(Ctx {
            data: self.data()?,
            test_mode: self.test_mode,
            test_dir: self.test_dir.as_deref(),
        })
    }

    pub(crate) fn allowed(&self, folder: &Path) -> bool {
        settings::folder_allowed(folder, self.test_mode, self.test_dir.as_deref())
    }

    /// Elite's Bindings folder in use (the setting, else the standard folder; never in test mode).
    pub(crate) fn bindings_folder(&self) -> Option<PathBuf> {
        self.ctx().ok().and_then(|c| settings::bindings_folder(&c))
    }

    /// The game's `Products\*\ControlSchemes` folders.
    pub(crate) fn schemes_dirs(&self) -> Vec<PathBuf> {
        self.ctx()
            .map(|c| settings::game_schemes_dirs(&c, &*self.machine))
            .unwrap_or_default()
    }

    fn settings_reply(&self) -> Res {
        let ctx = self.ctx()?;
        Ok(settings::settings_reply(&ctx, &*self.machine))
    }

    fn set_settings(&self, args: &Value) -> Res {
        let ctx = self.ctx()?;
        settings::apply_settings(&ctx, args)?;
        Ok(settings::settings_reply(&ctx, &*self.machine))
    }

    /// `save_settings {watch?, lastTab?}`: keeps those two and nothing else is reloaded
    /// (the settings code is `settings::save_settings`).
    fn save_settings(&self, args: &Value) -> Res {
        let ctx = self.ctx()?;
        let out = settings::save_settings(&ctx, args)?;
        let reply = json!(out);
        Ok(if reply.is_null() { json!({}) } else { reply })
    }

    // ---- which keybinds ----

    pub(crate) fn preset_names(&self) -> Result<[Option<String>; 4], PluginError> {
        let folder = settings::bindings_check(self.bindings_folder().as_deref())?;
        binds::read_start_preset(&folder.join(START_PRESET_FILE)).map_err(|e| err("bad_file", e.0))
    }

    /// The keybinds a call names (`keybinds`), the active ones by default.
    pub(crate) fn set_of(&self, args: &Value) -> Result<Set, PluginError> {
        self.set_named(text_arg(args, "keybinds").unwrap_or(""))
    }

    pub(crate) fn set_named(&self, id: &str) -> Result<Set, PluginError> {
        if is_active_name(id) {
            return Ok(Set::Game(self.preset_names()?));
        }
        let entry = self.imported(id)?;
        let path = Store::load(self.data()?).file_path(&entry);
        Ok(Set::Imported(entry, path))
    }

    pub(crate) fn imported(&self, id: &str) -> Result<Entry, PluginError> {
        Store::load(self.data()?).get(id).cloned().ok_or_else(|| {
            err(
                "no_keybinds",
                format!("There are no imported keybinds {id}."),
            )
        })
    }

    /// The file one area reads: Elite's own through the Bindings folder, then the game's folders
    /// (the highest `<name>.<major>.<minor>.binds` per folder); an imported one for every area.
    pub(crate) fn area_file(&self, set: &Set, idx: usize) -> Result<PathBuf, PluginError> {
        let names = match set {
            Set::Imported(_, path) => return Ok(path.clone()),
            Set::Game(names) => names,
        };
        let area_name = AREAS[idx].1;
        let Some(preset) = names[idx].as_deref() else {
            return Err(err(
                "no_preset",
                format!("{START_PRESET_FILE} names no keybinds for {area_name}."),
            ));
        };
        let mut folders: Vec<PathBuf> = self.bindings_folder().into_iter().collect();
        folders.extend(self.schemes_dirs());
        if let Some(found) = folders
            .iter()
            .find_map(|f| binds::find_preset_file(f, preset))
        {
            return Ok(found);
        }
        let ctx = self.ctx()?;
        Err(settings::missing_preset_error(preset, area_name, &ctx, &*self.machine).into())
    }

    pub(crate) fn load<'c>(
        &self,
        path: &Path,
        cache: &'c mut Cache,
    ) -> Result<&'c BindsFile, PluginError> {
        if !cache.contains_key(path) {
            let file = binds::read_file(path).map_err(|e| {
                err(
                    "bad_file",
                    format!("{} could not be used: {}", path.display(), e.0),
                )
            })?;
            cache.insert(path.to_path_buf(), file);
        }
        cache
            .get(path)
            .ok_or_else(|| err("internal", "The keybinds file was not kept."))
    }

    /// Loads the file of one area (once per path) and returns its shown name and the commands
    /// that belong to the area.
    pub(crate) fn area_commands<'c>(
        &self,
        set: &Set,
        idx: usize,
        cache: &'c mut Cache,
    ) -> Result<(String, AreaCommands<'c>), PluginError> {
        let path = self.area_file(set, idx)?;
        let name = match set {
            Set::Imported(entry, _) => entry.name.clone(),
            Set::Game(_) => path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default(),
        };
        let file = self.load(&path, cache)?;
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
        Ok((name, items))
    }

    /// Every command of every area of a set, once.
    pub(crate) fn all_commands(&self, set: &Set) -> Vec<(CommandInfo, Command)> {
        let mut cache = Cache::new();
        let mut out: Vec<(CommandInfo, Command)> = Vec::new();
        for idx in 0..AREAS.len() {
            if let Ok((_, items)) = self.area_commands(set, idx, &mut cache) {
                for (_, info, cmd) in items {
                    if !out.iter().any(|(i, _)| i.id == info.id) {
                        out.push((info, cmd.clone()));
                    }
                }
            }
        }
        out
    }

    fn areas(&self, args: &Value) -> Res {
        self.data()?;
        let set = self.set_of(args)?;
        let accepted = self.accepted_unbound_ids()?;
        let mut cache = Cache::new();
        let mut out = Vec::new();
        for (idx, (id, shown)) in AREAS.iter().enumerate() {
            match self.area_commands(&set, idx, &mut cache) {
                Ok((file, items)) => {
                    let unbound = items
                        .iter()
                        .filter(|(_, i, c)| c.bound_slots().is_empty() && !accepted.contains(&i.id))
                        .count();
                    let accepted_here = items
                        .iter()
                        .filter(|(_, i, c)| c.bound_slots().is_empty() && accepted.contains(&i.id))
                        .count();
                    out.push(json!({
                        "id": id, "name": shown, "file": file, "count": items.len(),
                        "unbound": unbound, "acceptedUnbound": accepted_here,
                    }));
                }
                Err(e) => out.push(json!({
                    "id": id, "name": shown, "file": "", "count": 0, "unbound": 0, "acceptedUnbound": 0,
                    "problem": e.text,
                })),
            }
        }
        Ok(Value::Array(out))
    }

    /// The command ids accepted as unbound (S53).
    pub(crate) fn accepted_unbound_ids(&self) -> Result<Vec<String>, PluginError> {
        Ok(settings::Settings::load(self.data()?).accepted_unbound)
    }

    pub(crate) fn order(&self) -> Result<VjoyOrder, PluginError> {
        Ok(VjoyOrder::load(self.data()?))
    }

    // ---- the commands ----

    /// `list_commands {area, keybinds?, devices?, linked?, recommended?}`. Rows of imported
    /// keybinds carry `theirs`, `mine` and `mineFrom` ("swap", "you", "empty", "recommended");
    /// rows of Elite's own keybinds carry them as null.
    fn list_commands(&self, args: &Value) -> Res {
        let idx = area_index(text_arg(args, "area").unwrap_or(""))?;
        let order = self.order()?;
        let set = self.set_of(args)?;
        let swaps = match &set {
            Set::Imported(entry, _) => Some(self.swaps_of(entry, args)?),
            Set::Game(_) => None,
        };
        let accepted = self.accepted_unbound_ids()?;
        let mut cache = Cache::new();
        let (_, items) = self.area_commands(&set, idx, &mut cache)?;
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
                .map(|(_, info, cmd)| {
                    let mut row = command_json(info, cmd, &order, swaps.as_ref());
                    let (t, m, from) = match &swaps {
                        Some(s) => theirs_row(cmd, &order, s, args),
                        None => (Value::Null, Value::Null, Value::Null),
                    };
                    row["theirs"] = t;
                    row["mine"] = m;
                    row["mineFrom"] = from;
                    row["acceptedUnbound"] =
                        json!(cmd.bound_slots().is_empty() && accepted.contains(&info.id));
                    row
                })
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
        let set = self.set_of(args)?;
        let mut cache = Cache::new();
        let mut matches = Vec::new();
        for (idx, (area, _)) in AREAS.iter().enumerate() {
            let Ok((_, items)) = self.area_commands(&set, idx, &mut cache) else {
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
        let set = self.set_of(args)?;
        let mut cache = Cache::new();
        let (_, items) = self.area_commands(&set, idx, &mut cache)?;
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
        if let Ok(set) = self.set_named("") {
            for (_, cmd) in self.all_commands(&set) {
                for (_, slot) in cmd.bound_slots() {
                    for c in std::iter::once(&slot.control).chain(slot.modifiers.iter()) {
                        if c.device == "vJoy" && !seen.contains(&c.device_index) {
                            seen.push(c.device_index);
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

    /// For each linked binding of the open profile: what it should send with these keybinds
    /// (S20; with `keybinds` also the "what changes in the open profile" of Make Active, S26).
    fn changes(&self, args: &Value) -> Res {
        let linked = args
            .get("linked")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let order = self.order()?;
        let set = self.set_of(args)?;
        let found: HashMap<String, (CommandInfo, Command)> = self
            .all_commands(&set)
            .into_iter()
            .map(|(i, c)| (i.id.clone(), (i, c)))
            .collect();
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

    // ---- the keybinds store (S22) ----

    /// `keybinds {}` -> `{active, items:[{id, name, from, date, note, source, active}], problem?}`.
    /// Elite's own keybinds are the item "game"; an imported one is Active when
    /// `StartPreset.4.start` names, for every area, the preset Make Active wrote it as.
    fn keybinds(&self) -> Res {
        let data = self.data()?;
        let names = self.preset_names();
        let store = Store::load(data);
        let friendly = settings::Settings::load(data).friendly_names;
        let in_elite: Vec<String> = names
            .as_ref()
            .map(|n| n.iter().flatten().cloned().collect())
            .unwrap_or_default();
        let folder = self.bindings_folder();
        let active_import = store.items.iter().find(|e| {
            !e.made_active_as.is_empty()
                && !in_elite.is_empty()
                && in_elite
                    .iter()
                    .all(|n| n.eq_ignore_ascii_case(&e.made_active_as))
                && folder
                    .as_deref()
                    .is_some_and(|f| binds::find_preset_file(f, &e.made_active_as).is_some())
        });
        let active = active_import.map_or("game".to_string(), |e| e.id.clone());
        let mut shown: Vec<String> = Vec::new();
        for n in &in_elite {
            if !shown.contains(n) {
                shown.push(n.clone());
            }
        }
        let game_name = if shown.is_empty() {
            "Your keybinds".to_string()
        } else {
            format!("Your keybinds ({})", shown.join(", "))
        };
        let mut items = vec![json!({
            "id": "game", "name": game_name,
            "from": "", "date": "", "note": "", "source": "game",
            "friendlyName": friendly.get("game").cloned().unwrap_or_default(),
            "active": active == "game",
        })];
        for e in &store.items {
            items.push(json!({
                "id": e.id, "name": e.name, "from": e.from, "date": e.date, "note": e.note,
                "source": "imported", "active": active == e.id,
                "friendlyName": friendly.get(&e.id).cloned().unwrap_or_default(),
            }));
        }
        let mut reply = json!({"active": active, "items": items});
        if let Err(e) = names {
            reply["problem"] = json!(e.text);
        }
        Ok(reply)
    }

    /// `import_keybinds {path, name?, from?, note?, date?, devices?}` -> `{id, name, devices}`.
    fn import_keybinds(&self, args: &Value) -> Res {
        let data = self.data()?;
        let Some(path) = text_arg(args, "path").filter(|p| !p.is_empty()) else {
            return Err(err("bad_request", "import_keybinds needs a path."));
        };
        let path = PathBuf::from(path);
        if !path.is_file() {
            return Err(err("not_found", "That keybinds file does not exist."));
        }
        if !path.parent().is_some_and(|p| self.allowed(p)) {
            return Err(err(
                "refused",
                "In test mode the plugin reads only files inside the test folder.",
            ));
        }
        let imported = import::read(&path).map_err(|t| err("bad_file", t))?;
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let name = text_arg(args, "name")
            .map(store::clean_text)
            .filter(|n| !n.is_empty())
            .or_else(|| {
                Some(store::clean_text(&imported.file.preset_name)).filter(|n| !n.is_empty())
            })
            .unwrap_or(stem);
        let date = text_arg(args, "date")
            .map(str::to_string)
            .unwrap_or_else(|| store::file_date(&path));
        let mut st = Store::load(data);
        let entry = st
            .add(
                &imported.bytes,
                &name,
                text_arg(args, "from").unwrap_or(""),
                &date,
                text_arg(args, "note").unwrap_or(""),
            )
            .map_err(|t| err("save_failed", t))?;
        let devices = self.hardware_rows(&entry, &imported.file, args)?;
        Ok(json!({"id": entry.id, "name": entry.name, "devices": devices}))
    }

    /// `rename_keybinds {id, name?, from?, note?}` -> the entry.
    fn rename_keybinds(&self, args: &Value) -> Res {
        let id = text_arg(args, "id").unwrap_or("");
        let mut st = Store::load(self.data()?);
        let e = st
            .rename(
                id,
                text_arg(args, "name"),
                text_arg(args, "from"),
                text_arg(args, "note"),
            )
            .map_err(|t| err("bad_request", t))?;
        Ok(json!({"id": e.id, "name": e.name, "from": e.from, "date": e.date, "note": e.note}))
    }

    /// `delete_keybinds {id}`: only imported keybinds, only from the plugin's own folder.
    fn delete_keybinds(&self, args: &Value) -> Res {
        let id = text_arg(args, "id").unwrap_or("");
        if is_active_name(id) {
            return Err(err("refused", "Elite's own keybinds are not deleted here."));
        }
        let mut st = Store::load(self.data()?);
        st.delete(id).map_err(|t| err("no_keybinds", t))?;
        let data = self.data()?;
        let mut stored = settings::Settings::load(data);
        if stored.friendly_names.remove(id).is_some() {
            stored.save(data).map_err(|t| err("save_failed", t))?;
        }
        Ok(json!({}))
    }

    /// The file of the keybinds a menu call names: an imported one's kept copy, or (for Elite's
    /// own keybinds) the first area's file, and the entry's name, from, date, note.
    fn menu_source(&self, args: &Value) -> Result<(PathBuf, Entry), PluginError> {
        let id = text_arg(args, "keybinds").unwrap_or("");
        match self.set_named(id)? {
            Set::Imported(entry, path) => Ok((path, entry)),
            Set::Game(names) => {
                let set = Set::Game(names.clone());
                let (idx, path) = (0..AREAS.len())
                    .find_map(|i| self.area_file(&set, i).ok().map(|p| (i, p)))
                    .ok_or_else(|| err("no_preset", "Elite's keybinds file was not found."))?;
                let name = names[idx].clone().unwrap_or_default();
                let entry = Entry {
                    id: "game".to_string(),
                    name,
                    from: String::new(),
                    date: store::file_date(&path),
                    note: String::new(),
                    file: String::new(),
                    made_active_as: String::new(),
                    imported_at: 0,
                };
                Ok((path, entry))
            }
        }
    }

    /// `duplicate_keybinds {keybinds}` -> the new entry as `keybinds` lists it (S51): a copy of
    /// the file kept as imported keybinds named "<name> (copy)" (and "<friendly> (copy)").
    fn duplicate_keybinds(&self, args: &Value) -> Res {
        let data = self.data()?;
        let (path, src) = self.menu_source(args)?;
        let bytes =
            store::read_bytes_limited(&path, 16 * 1024 * 1024).map_err(|t| err("bad_file", t))?;
        let mut st = Store::load(data);
        let name = format!("{} (copy)", src.name);
        let entry = st
            .add(&bytes, &name, &src.from, &src.date, &src.note)
            .map_err(|t| err("save_failed", t))?;
        let mut friendly = String::new();
        if src.id != "game" {
            let mut stored = settings::Settings::load(data);
            if let Some(f) = stored.friendly_names.get(&src.id).cloned() {
                friendly = store::clean_text(&format!("{f} (copy)"));
                stored
                    .friendly_names
                    .insert(entry.id.clone(), friendly.clone());
                stored.save(data).map_err(|t| err("save_failed", t))?;
            }
        }
        Ok(json!({
            "id": entry.id, "name": entry.name, "from": entry.from, "date": entry.date,
            "note": entry.note, "source": "imported", "active": false,
            "friendlyName": friendly,
        }))
    }

    /// `export_keybinds {keybinds, path}` -> `{path}` (S51): writes the file's bytes to a full
    /// path the user chose. Refused (`bad_request`) for a path that is not absolute, and
    /// (`refused`) for one inside Elite's Bindings folder or the plugin's store.
    fn export_keybinds(&self, args: &Value) -> Res {
        let data = self.data()?;
        let Some(target) = text_arg(args, "path").filter(|p| !p.is_empty()) else {
            return Err(err("bad_request", "export_keybinds needs a path."));
        };
        let target = PathBuf::from(target);
        if !target.is_absolute() || target.file_name().is_none() {
            return Err(err(
                "bad_request",
                "Choose a full file path to save the keybinds to.",
            ));
        }
        let Some(parent) = target.parent().filter(|p| p.is_dir()) else {
            return Err(err("not_found", "That folder does not exist."));
        };
        let store_dir = Store::load(data).dir().to_path_buf();
        let mut guarded: Vec<PathBuf> = self.bindings_folder().into_iter().collect();
        guarded.push(store_dir);
        if guarded.iter().any(|g| settings::is_under(g, parent)) {
            return Err(err(
                "refused",
                "Save the keybinds somewhere else: not in Elite's Bindings folder or Gremlin's own store.",
            ));
        }
        if !self.allowed(parent) {
            return Err(err(
                "refused",
                "In test mode the plugin writes only inside the test folder.",
            ));
        }
        let (path, _) = self.menu_source(args)?;
        let bytes =
            store::read_bytes_limited(&path, 16 * 1024 * 1024).map_err(|t| err("bad_file", t))?;
        std::fs::write(&target, bytes)
            .map_err(|e| err("save_failed", format!("The file could not be saved ({e}).")))?;
        Ok(json!({"path": path_text(&target)}))
    }

    /// `keybinds_file {keybinds}` -> `{path}` (S51): the keybinds' file on disk, for Show in
    /// Folder (the window asks the program to open the folder).
    fn keybinds_file(&self, args: &Value) -> Res {
        let (path, _) = self.menu_source(args)?;
        if !path.is_file() {
            return Err(err("not_found", "That keybinds file is not on disk."));
        }
        Ok(json!({"path": path_text(&path)}))
    }

    /// `set_friendly_name {keybinds, name}` -> `{keybinds, friendlyName}` (S50). The name is kept
    /// in the plugin's settings under the keybinds' id; an empty name clears it. Elite's own
    /// keybinds are named too, kept under "game" (Gremlin only shows it); unknown ids are
    /// `no_keybinds`.
    fn set_friendly_name(&self, args: &Value) -> Res {
        let id = text_arg(args, "keybinds").unwrap_or("");
        let id = if is_active_name(id) { "game" } else { id };
        let data = self.data()?;
        if id != "game" {
            self.imported(id)?;
        }
        let name = store::clean_text(text_arg(args, "name").unwrap_or(""));
        let mut stored = settings::Settings::load(data);
        if name.is_empty() {
            stored.friendly_names.remove(id);
        } else {
            stored.friendly_names.insert(id.to_string(), name.clone());
        }
        stored
            .save(data)
            .map_err(|t| err("save_failed", format!("The name could not be saved ({t}).")))?;
        Ok(json!({"keybinds": id, "friendlyName": name}))
    }

    /// `keybinds_properties {keybinds}` (S50) ->
    /// `{keybinds, file, presetName, imported: {time, from} | null, commands: {total, bound},
    /// devices: [{key, name, kind, kindText, raw, commands}], active, friendlyName}`.
    /// `time` is Unix seconds (null when not recorded), `from` the text given at import (null when
    /// empty). Devices: each one used, most commands first, then a 0 row for keyboard, mouse and
    /// Xbox-style controller when not used. `key` is the Hardware section's device key.
    fn keybinds_properties(&self, args: &Value) -> Res {
        let id = text_arg(args, "keybinds").unwrap_or("");
        let set = self.set_named(id)?;
        let list = self.keybinds()?;
        let active_id = list["active"].as_str().unwrap_or("game").to_string();
        let (key, commands, devices, file, preset, imported, friendly) = match &set {
            Set::Game(names) => {
                let all = self.all_commands(&set);
                let cmds: Vec<(String, Command)> = all
                    .iter()
                    .map(|(info, cmd)| (info.area.clone(), cmd.clone()))
                    .collect();
                let mut shown: Vec<String> = Vec::new();
                for n in names.iter().flatten() {
                    if !shown.contains(n) {
                        shown.push(n.clone());
                    }
                }
                let file = self
                    .area_file(&set, 0)
                    .ok()
                    .and_then(|p| p.file_name().map(|f| f.to_string_lossy().to_string()));
                (
                    "game".to_string(),
                    cmds,
                    self.own_devices()?,
                    file,
                    shown.join(", "),
                    Value::Null,
                    settings::Settings::load(self.data()?)
                        .friendly_names
                        .get("game")
                        .cloned()
                        .unwrap_or_default(),
                )
            }
            Set::Imported(entry, path) => {
                let file = binds::read_file(path).map_err(|e| err("bad_file", e.0))?;
                let mappings = hardware::read_mappings(&self.schemes_dirs());
                let cmds = tagged(&file.commands);
                let devices = hardware::their_devices(&cmds, &mappings);
                let imported = json!({
                    "time": (entry.imported_at > 0).then_some(entry.imported_at),
                    "from": Some(entry.from.as_str()).filter(|f| !f.is_empty()),
                });
                let friendly = settings::Settings::load(self.data()?)
                    .friendly_names
                    .get(&entry.id)
                    .cloned()
                    .unwrap_or_default();
                (
                    entry.id.clone(),
                    cmds,
                    devices,
                    Some(entry.file.clone()),
                    file.preset_name,
                    imported,
                    friendly,
                )
            }
        };
        let bound = commands
            .iter()
            .filter(|(_, c)| !c.bound_slots().is_empty())
            .count();
        let mut rows: Vec<Value> = devices
            .iter()
            .map(|d| {
                let name = match d.kind {
                    hardware::Kind::Keyboard => "Keyboard".to_string(),
                    hardware::Kind::Mouse => "Mouse".to_string(),
                    hardware::Kind::Vjoy => format!("vJoy (Elite's vJoy {})", d.index + 1),
                    _ => hardware::device_name(&d.device),
                };
                json!({"key": d.key, "name": name, "kind": d.kind.as_str(),
                    "kindText": d.kind.text(), "raw": d.device, "commands": d.commands})
            })
            .collect();
        for (kind, raw, name) in [
            (hardware::Kind::Keyboard, "Keyboard", "Keyboard"),
            (hardware::Kind::Mouse, "Mouse", "Mouse"),
            (hardware::Kind::Gamepad, "GamePad", "Xbox-style controller"),
        ] {
            if !devices.iter().any(|d| d.kind == kind) {
                rows.push(json!({"key": "", "name": name, "kind": kind.as_str(),
                    "kindText": kind.text(), "raw": raw, "commands": 0}));
            }
        }
        Ok(json!({
            "keybinds": key,
            "file": file,
            "presetName": preset,
            "imported": imported,
            "commands": {"total": commands.len(), "bound": bound},
            "devices": rows,
            "active": active_id == key,
            "friendlyName": friendly,
        }))
    }

    // ---- their hardware (S23') ----

    fn imported_file(&self, args: &Value) -> Result<(Entry, BindsFile), PluginError> {
        let id = text_arg(args, "keybinds").unwrap_or("");
        if is_active_name(id) {
            return Err(err(
                "not_imported",
                "Their hardware is shown for imported keybinds only.",
            ));
        }
        let entry = self.imported(id)?;
        let path = Store::load(self.data()?).file_path(&entry);
        let file = binds::read_file(&path).map_err(|e| err("bad_file", e.0))?;
        Ok((entry, file))
    }

    /// The swap in force for each of their devices (saved, else the same model among the user's
    /// `devices` passed in the call).
    fn swaps_of(&self, entry: &Entry, args: &Value) -> Result<Swaps, PluginError> {
        let path = Store::load(self.data()?).file_path(entry);
        let file = binds::read_file(&path).map_err(|e| err("bad_file", e.0))?;
        self.swaps_for(entry, &file, args)
    }

    fn swaps_for(
        &self,
        entry: &Entry,
        file: &BindsFile,
        args: &Value,
    ) -> Result<Swaps, PluginError> {
        let mappings = hardware::read_mappings(&self.schemes_dirs());
        let devices = hardware::their_devices(&tagged(&file.commands), &mappings);
        let saved = hardware::load_saved(&Store::load(self.data()?).hardware_path(&entry.id));
        Ok(hardware::effective(
            &devices,
            &saved,
            &hardware::mine_of(args),
        ))
    }

    fn hardware_rows(
        &self,
        entry: &Entry,
        file: &BindsFile,
        args: &Value,
    ) -> Result<Vec<Value>, PluginError> {
        let mappings = hardware::read_mappings(&self.schemes_dirs());
        let devices = hardware::their_devices(&tagged(&file.commands), &mappings);
        let swaps = self.swaps_for(entry, file, args)?;
        Ok(hardware::rows(
            &devices,
            &swaps,
            &hardware::mine_of(args),
            false,
        ))
    }

    /// The devices Elite's own keybinds use (every command once, in its area).
    pub(crate) fn own_devices(&self) -> Result<Vec<hardware::TheirDevice>, PluginError> {
        let set = self.set_named("")?;
        let commands: Vec<(String, Command)> = self
            .all_commands(&set)
            .into_iter()
            .map(|(info, cmd)| (info.area, cmd))
            .collect();
        let mappings = hardware::read_mappings(&self.schemes_dirs());
        Ok(hardware::their_devices(&commands, &mappings))
    }

    /// `hardware {keybinds, devices?}` ->
    /// `{devices:[{key, name, kind, vid, pid, commands, perArea, target, default, isDefault}]}`.
    /// `devices` are the user's (the host's `devices()`). Imported keybinds: the swap in force
    /// (kept for Make Active). Elite's own keybinds: the user's same device is the default, and
    /// nothing is kept here (a choice is applied with `move_plan`).
    fn hardware(&self, args: &Value) -> Res {
        if is_active_name(text_arg(args, "keybinds").unwrap_or("")) {
            let devices = self.own_devices()?;
            let mut rows =
                hardware::rows(&devices, &HashMap::new(), &hardware::mine_of(args), true);
            device_check::add_feeds_from(&mut rows, args, &self.order()?);
            return Ok(json!({"devices": rows}));
        }
        let (entry, file) = self.imported_file(args)?;
        let mut rows = self.hardware_rows(&entry, &file, args)?;
        device_check::add_feeds_from(&mut rows, args, &self.order()?);
        Ok(json!({"devices": rows}))
    }

    /// `set_hardware {keybinds, key, swap, devices?}`: swap `{guid, name, vid?, pid?}`,
    /// `{empty: true}`, or null / `{}` to go back to the automatic choice. Answers as `hardware`.
    fn set_hardware(&self, args: &Value) -> Res {
        let (entry, file) = self.imported_file(args)?;
        let key = text_arg(args, "key").unwrap_or("");
        let mappings = hardware::read_mappings(&self.schemes_dirs());
        let devices = hardware::their_devices(&tagged(&file.commands), &mappings);
        let Some(dev) = devices.iter().find(|d| d.key == key) else {
            return Err(err(
                "not_found",
                format!("Their keybinds use no device {key}."),
            ));
        };
        if !dev.kind.swappable() {
            return Err(err(
                "refused",
                "The keyboard, the mouse and their vJoy need no swap.",
            ));
        }
        let path = Store::load(self.data()?).hardware_path(&entry.id);
        let mut saved = hardware::load_saved(&path);
        match args.get("swap") {
            None | Some(Value::Null) => {
                saved.remove(key);
            }
            Some(v) if v.as_object().is_some_and(Map::is_empty) => {
                saved.remove(key);
            }
            Some(v) => {
                let swap = Swap::from_json(v).ok_or_else(|| {
                    err(
                        "bad_request",
                        "swap must be one of your devices {guid, name} or {empty: true}.",
                    )
                })?;
                saved.insert(key.to_string(), swap);
            }
        }
        hardware::save_saved(&path, &saved).map_err(|t| {
            err(
                "save_failed",
                format!("The hardware swap could not be saved ({t})."),
            )
        })?;
        Ok(json!({"devices": self.hardware_rows(&entry, &file, args)?}))
    }

    // ---- compare, recommend, in use ----

    /// `compare {left, right, area, onlyDifferent}` -> the Library Diff shape.
    fn compare(&self, args: &Value) -> Res {
        let idx = area_index(text_arg(args, "area").unwrap_or(""))?;
        let order = self.order()?;
        let side = |key: &str| -> Result<Vec<compare::Row>, PluginError> {
            let set = self.set_named(text_arg(args, key).unwrap_or(""))?;
            let mut cache = Cache::new();
            let (_, items) = self.area_commands(&set, idx, &mut cache)?;
            Ok(items
                .iter()
                .map(|(_, info, cmd)| {
                    let text: Vec<String> = cmd
                        .bound_slots()
                        .iter()
                        .map(|(_, s)| hardware::their_slot_text(s, &order))
                        .collect();
                    (info.clone(), text.join(", "))
                })
                .collect())
        };
        let left = side("left")?;
        let right = side("right")?;
        let only = args
            .get("onlyDifferent")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        Ok(compare::compare(AREAS[idx].0, &left, &right, only))
    }

    /// `recommend {command, stick, facts, keybinds?, taken?}` -> `{items:[...]}`.
    fn recommend(&self, args: &Value) -> Res {
        let Some(command) = text_arg(args, "command") else {
            return Err(err("bad_request", "recommend needs a command."));
        };
        let stick = recommend::Stick::from_json(args.get("stick").unwrap_or(&Value::Null));
        let list = |k: &str| {
            args.get(k)
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
        };
        let (facts, taken) = (list("facts"), list("taken"));
        let order = self.order()?;
        let sends = self
            .set_of(args)
            .ok()
            .and_then(|set| {
                self.all_commands(&set)
                    .into_iter()
                    .find(|(i, _)| i.id == command)
            })
            .and_then(|(_, cmd)| offer::plan_command(&cmd, &order).ok())
            .map(|plan| recommend::sends_of_actions(&plan.actions()))
            .unwrap_or_default();
        Ok(recommend::recommend(
            command, &stick, &facts, &sends, &taken,
        ))
    }

    /// `in_use {control, area, command, keybinds}` -> `{used:[{command, name, area, control}]}`.
    fn in_use(&self, args: &Value) -> Res {
        let control = args.get("control").cloned().unwrap_or(Value::Null);
        let area = text_arg(args, "area").unwrap_or("");
        if !area.is_empty() {
            area_index(area)?;
        }
        let except = text_arg(args, "command").unwrap_or("");
        let order = self.order()?;
        let set = self.set_of(args)?;
        let all = self.all_commands(&set);
        let commands: Vec<&Command> = all.iter().map(|(_, c)| c).collect();
        let mappings = hardware::read_mappings(&self.schemes_dirs());
        Ok(in_use::in_use(
            &control, area, except, &commands, &order, &mappings,
        ))
    }

    // ---- writing to Elite: the plans (S27'; the host writes) ----

    /// The user's devices as `control_text` needs them, from the `devices` of the call (the
    /// host's `devices()`): sticks with VID, PID and their place among the user's sticks of the
    /// same model; vJoy devices with Elite's DeviceIndex from the vJoy Order.
    pub(crate) fn device_ids(&self, args: &Value) -> Result<Vec<DeviceId>, PluginError> {
        let order = self.order()?;
        let list = args
            .get("devices")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut out: Vec<DeviceId> = Vec::new();
        for d in &list {
            let Some(guid) = d.get("guid").and_then(Value::as_str) else {
                continue;
            };
            let hex = |k: &str| u16::from_str_radix(&hardware::hex4(d.get(k)), 16).unwrap_or(0);
            let (vid, pid) = (hex("vid"), hex("pid"));
            let is_vjoy = d.get("isVjoy").and_then(Value::as_bool).unwrap_or(false);
            let device_index = if is_vjoy {
                d.get("vjoyId")
                    .and_then(Value::as_u64)
                    .and_then(|n| u32::try_from(n).ok())
                    .map(|n| {
                        order
                            .devices
                            .iter()
                            .find(|e| e.vjoy == n)
                            .map_or(n.saturating_sub(1), |e| e.elite_index)
                    })
            } else if vid == 0 && pid == 0 {
                None
            } else {
                // ASSUMED, check in the game: Elite counts twins in the order the host lists them.
                u32::try_from(out.iter().filter(|o| o.vid == vid && o.pid == pid).count()).ok()
            };
            out.push(DeviceId {
                guid: guid.to_string(),
                vid,
                pid,
                device_index,
                elite_name: None,
            });
        }
        Ok(out)
    }

    /// `rebind_plan {command, slot, control, keybinds?, devices?}` -> `{files, label}`: the active
    /// keybinds file with one slot changed to the pressed control. Writes nothing.
    fn rebind_plan(&self, args: &Value) -> Res {
        if !is_active_name(text_arg(args, "keybinds").unwrap_or("")) {
            return Err(err(
                "refused",
                "Rebind in Elite changes only the keybinds Elite uses now.",
            ));
        }
        let Some(command) = text_arg(args, "command") else {
            return Err(err("bad_request", "rebind_plan needs a command."));
        };
        let slot = patch::Slot::parse(text_arg(args, "slot").unwrap_or(""))
            .ok_or_else(|| err("bad_request", "slot must be primary, secondary or binding."))?;
        let control = args
            .get("control")
            .filter(|c| c.is_object())
            .ok_or_else(|| {
                err(
                    "bad_request",
                    "rebind_plan needs the control that was pressed.",
                )
            })?;
        let info = commands::table().info(command);
        let idx = AREAS.iter().position(|(a, _)| *a == info.area).unwrap_or(0);
        let set = self.set_named("")?;
        let path = self.area_file(&set, idx)?;
        let folder = self.bindings_folder();
        if path.parent() != folder.as_deref() {
            return Err(err(
                "not_in_bindings",
                "These keybinds are one of Elite's own presets, kept with the game. Rebind changes only keybinds in your Bindings folder: change any control in Elite once so it saves your own copy.",
            ));
        }
        let devices = self.device_ids(args)?;
        let text =
            control_text::from_heard(control, &devices).map_err(|t| err("bad_control", t))?;
        let raw = store::read_bytes_limited(&path, binds::MAX_FILE_BYTES).map_err(|t| {
            err(
                "bad_file",
                format!("{} could not be read: {t}", path.display()),
            )
        })?;
        let new = patch::set_slot(&raw, command, slot, &text)
            .map_err(|e| err("patch_failed", e.to_string()))?;
        let expect = patch::Expect {
            command: command.to_string(),
            slot,
            text,
        };
        if !patch::verify_change(&raw, &new, &expect) {
            return Err(err(
                "patch_failed",
                "The change did not read back as wanted; nothing was changed.",
            ));
        }
        Ok(json!({
            "files": [file_plan(&path, &raw, &new, false)],
            "label": format!("Rebind {} in Elite", info.name),
        }))
    }

    /// `make_active_plan {keybinds, name, devices?}` -> `{files, label, name, cleared}`: their
    /// file with the hardware swap applied and its own name, added to the Bindings folder as
    /// `<Name>.<major>.<minor>.binds` (the source file's own version, e.g. 4.2 for Odyssey), then
    /// `StartPreset.4.start` switched to it in all four areas (last). Writes nothing in Elite.
    fn make_active_plan(&self, args: &Value) -> Res {
        let id = text_arg(args, "keybinds").unwrap_or("");
        if is_active_name(id) {
            return Err(err(
                "refused",
                "These keybinds are already the ones Elite uses.",
            ));
        }
        let entry = self.imported(id)?;
        let wanted = store::clean_text(text_arg(args, "name").unwrap_or(&entry.name));
        if !patch::name_ok(&wanted) {
            return Err(err(
                "bad_name",
                "The name can't be empty, longer than 100 characters, end in a dot or a space, be a name Windows keeps for itself (CON, PRN, AUX, NUL, COM1-9, LPT1-9), or hold < > : \" / \\ | ? * .. & '.",
            ));
        }
        let folder = settings::bindings_check(self.bindings_folder().as_deref())?;
        let st = Store::load(self.data()?);
        let raw = store::read_bytes_limited(&st.file_path(&entry), binds::MAX_FILE_BYTES)
            .map_err(|t| err("bad_file", t))?;
        let imported = import::parse(raw).map_err(|t| err("bad_file", t))?;

        // The hardware swap: every command, every slot.
        let swaps = self.swaps_for(&entry, &imported.file, args)?;
        let devices = self.device_ids(args)?;
        let mut cleared: Vec<String> = Vec::new();
        let mut changes: Vec<patch::Change> = Vec::new();
        let table = commands::table();
        for cmd in &imported.file.commands {
            for (name, slot) in cmd.bound_slots() {
                let Some(text) = swapped_text(slot, &swaps, &devices) else {
                    continue;
                };
                let Some(which) = patch::Slot::parse(name) else {
                    continue;
                };
                let shown = table.info(&cmd.id).name;
                if text.is_none() && !cleared.contains(&shown) {
                    cleared.push(shown);
                }
                changes.push(patch::Change {
                    command: cmd.id.clone(),
                    slot: which,
                    text,
                });
            }
        }
        // Every slot against one read of the file, checked once (M15).
        let bytes = patch::set_slots(&imported.bytes, &changes).map_err(|e| {
            let shown = match &e {
                patch::PatchError::NoCommand(c) | patch::PatchError::NoSlot { command: c, .. } => {
                    format!("{}: ", table.info(c).name)
                }
                _ => String::new(),
            };
            err("patch_failed", format!("{shown}{e}"))
        })?;

        // Its own name inside and outside; never over an existing file of any version.
        let mut name = wanted.clone();
        let mut n = 2;
        while binds::find_preset_file(&folder, &name).is_some() {
            name = format!("{wanted} {n}");
            n += 1;
        }
        let bytes = patch::set_preset_name(&bytes, &name)
            .map_err(|e| err("patch_failed", e.to_string()))?;
        let (major, minor) = imported.version;
        let new_path = folder.join(format!("{name}.{major}.{minor}.binds"));

        let start_path = folder.join(START_PRESET_FILE);
        let start_raw = store::read_bytes_limited(&start_path, 64 * 1024).map_err(|t| {
            err(
                "bad_file",
                format!("{START_PRESET_FILE} could not be read: {t}"),
            )
        })?;
        let n4 = Some(name.as_str());
        let start_new = patch::start_preset_lines(&start_raw, [n4, n4, n4, n4])
            .map_err(|e| err("patch_failed", e.to_string()))?;

        // "Made active as" is recorded by `made_active`, once the host has written the files.
        Ok(json!({
            "files": [
                file_plan(&new_path, &[], &bytes, true),
                file_plan(&start_path, &start_raw, &start_new, false),
            ],
            "label": format!("Make {name} active in Elite"),
            "name": name,
            "cleared": cleared,
        }))
    }

    /// `made_active {keybinds, name}` -> `{recorded}`: the host wrote Make Active's files, so the
    /// imported keybinds are recorded as made active under `name`. Recorded only when Elite's
    /// Bindings folder holds that preset now (the write is confirmed, not taken on trust).
    fn made_active(&self, args: &Value) -> Res {
        let id = text_arg(args, "keybinds").unwrap_or("");
        let name = text_arg(args, "name").unwrap_or("");
        let entry = self.imported(id)?;
        if !patch::name_ok(name) {
            return Err(err(
                "bad_name",
                "made_active needs the name Make Active wrote.",
            ));
        }
        let folder = settings::bindings_check(self.bindings_folder().as_deref())?;
        if binds::find_preset_file(&folder, name).is_none() {
            return Err(err(
                "not_written",
                format!(
                    "Elite's Bindings folder has no keybinds named {name}; nothing was recorded."
                ),
            ));
        }
        let mut st = Store::load(self.data()?);
        st.set_made_active_as(&entry.id, name)
            .map_err(|t| err("save_failed", t))?;
        Ok(json!({"recorded": true}))
    }

    /// `verify {path, bytes_b64, command?, slot?, control?, devices?}` -> `{ok, problem}`: the
    /// file in Elite's Bindings folder holds exactly these bytes and reads as Elite keybinds;
    /// with `command`, `slot` and `control` also that the slot holds that control.
    fn verify(&self, args: &Value) -> Res {
        let path = PathBuf::from(text_arg(args, "path").unwrap_or(""));
        let in_bindings = self
            .bindings_folder()
            .is_some_and(|f| path.parent() == Some(f.as_path()));
        if !in_bindings || !path.parent().is_some_and(|p| self.allowed(p)) {
            return Err(err(
                "refused",
                "verify reads only files in Elite's Bindings folder.",
            ));
        }
        let expected = store::from_b64(text_arg(args, "bytes_b64").unwrap_or(""))
            .map_err(|t| err("bad_request", t))?;
        let problem = |t: &str| -> Res { Ok(json!({"ok": false, "problem": t})) };
        let disk = match store::read_bytes_limited(&path, binds::MAX_FILE_BYTES) {
            Ok(b) => b,
            Err(t) => return problem(&format!("The file could not be read: {t}")),
        };
        if disk != expected {
            return problem("The file does not hold what was written.");
        }
        let is_binds = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("binds"));
        if is_binds
            && !store::text_of(&disk)
                .ok()
                .is_some_and(|t| binds::parse(t).is_ok())
        {
            return problem("The file does not read as Elite keybinds.");
        }
        if let (Some(command), Some(slot), Some(control)) = (
            text_arg(args, "command"),
            text_arg(args, "slot").and_then(patch::Slot::parse),
            args.get("control").filter(|c| c.is_object()),
        ) {
            let text = control_text::from_heard(control, &self.device_ids(args)?)
                .map_err(|t| err("bad_control", t))?;
            let expect = patch::Expect {
                command: command.to_string(),
                slot,
                text,
            };
            if !patch::verify(&disk, &expect) {
                return problem("The slot does not hold the control that was chosen.");
            }
        }
        Ok(json!({"ok": true, "problem": ""}))
    }
}

/// One file of a write plan: `{path, bytes_b64, expectHash, newHash, create}`. `expectHash` is
/// the SHA-256 (hex) of the file as the plan read it ("" for a file that must not exist yet);
/// the host refuses when the file changed since. `newHash` is the SHA-256 of the new bytes, for
/// the read-back.
pub(crate) fn file_plan(path: &Path, old: &[u8], new: &[u8], create: bool) -> Value {
    json!({
        "path": path_text(path),
        "bytes_b64": store::to_b64(new),
        "expectHash": if create { String::new() } else { store::sha256_hex(old) },
        "newHash": store::sha256_hex(new),
        "create": create,
    })
}

/// A control of theirs written as it is (keyboard, mouse, their vJoy).
fn kept_part(c: &binds::Control) -> control_text::Part {
    control_text::Part {
        device: c.device.clone(),
        device_index: (c.device == "vJoy").then_some(c.device_index),
        key: c.key.clone(),
    }
}

/// What a slot of theirs becomes after the swap: None when nothing in it is a stick (keyboard,
/// mouse, their vJoy stay as they are); `ControlText::none()` (the slot left empty) when its
/// stick is left empty, has no swap, or the control can't be named on the user's device.
fn swapped_text(slot: &Slot, swaps: &Swaps, devices: &[DeviceId]) -> Option<ControlText> {
    let swappable = |c: &binds::Control| hardware::kind_of(&c.device).swappable();
    if !std::iter::once(&slot.control)
        .chain(slot.modifiers.iter())
        .any(swappable)
    {
        return None;
    }
    let heard_of = |c: &binds::Control| match swaps.get(&import::key_of(c)) {
        Some((Swap::Device(m), _)) => hardware::heard_for(c, m),
        _ => None,
    };
    let part_of = |c: &binds::Control| -> Option<control_text::Part> {
        if !swappable(c) {
            return Some(kept_part(c));
        }
        let heard = heard_of(c)?;
        control_text::from_heard(&heard, devices)
            .ok()
            .map(|t| t.part())
    };
    let Some(main) = part_of(&slot.control) else {
        return Some(ControlText::none());
    };
    let mut modifiers = Vec::new();
    for m in &slot.modifiers {
        let Some(p) = part_of(m) else {
            return Some(ControlText::none());
        };
        modifiers.push(p);
    }
    Some(ControlText {
        device: main.device,
        device_index: main.device_index,
        key: main.key,
        modifiers,
    })
}

/// (theirs, mine, mineFrom) of one command of imported keybinds. `args` may carry `linked` (the
/// open profile's linked bindings: a command the user mapped keeps its control, "you") and
/// `recommended` (`{command: text}` from `recommend`).
fn theirs_row(
    cmd: &Command,
    order: &VjoyOrder,
    swaps: &Swaps,
    args: &Value,
) -> (Value, Value, Value) {
    let slots = cmd.bound_slots();
    let theirs: Vec<String> = slots
        .iter()
        .map(|(_, s)| hardware::their_slot_text(s, order))
        .collect();
    let theirs = json!(theirs.join(", "));
    let linked = args
        .get("linked")
        .and_then(Value::as_array)
        .and_then(|list| {
            list.iter().find(|l| {
                let link = l.get("link");
                link.and_then(|k| k.get("plugin")).and_then(Value::as_str) == Some(PLUGIN_ID)
                    && link.and_then(|k| k.get("command")).and_then(Value::as_str)
                        == Some(cmd.id.as_str())
            })
        });
    if let Some(l) = linked {
        let input = l.get("input").cloned().unwrap_or(Value::Null);
        return (theirs, json!(recommend::input_text(&input)), json!("you"));
    }
    let mine: Vec<String> = slots
        .iter()
        .filter_map(|(_, s)| hardware::mine_slot_text(s, order, swaps))
        .collect();
    if !mine.is_empty() {
        return (theirs, json!(mine.join(", ")), json!("swap"));
    }
    if let Some(text) = args
        .get("recommended")
        .and_then(|r| r.get(&cmd.id))
        .and_then(Value::as_str)
    {
        return (theirs, json!(text), json!("recommended"));
    }
    (theirs, json!(""), json!("empty"))
}

fn reply_error(id: &Value, e: &PluginError) -> String {
    json!({"id": id, "ok": false, "error": {"code": e.code, "text": e.text}}).to_string()
}

/// One command row. `keyboard` and `controller` are the two columns: `{possible, items}` with
/// `items` `[{slot, device, control, text}]` (imported keybinds add `theirs` and `mine`).
/// `possible` false = blank cell; possible with no items = a dash. Keys go in `keyboard`, the
/// mouse, vJoy, sticks and pads in `controller`; an axis command takes no key.
fn command_json(
    info: &CommandInfo,
    cmd: &Command,
    order: &VjoyOrder,
    swaps: Option<&Swaps>,
) -> Value {
    let mut keyboard: Vec<Value> = Vec::new();
    let mut controller: Vec<Value> = Vec::new();
    let bound: Vec<Value> = cmd
        .bound_slots()
        .iter()
        .map(|(name, slot)| {
            let modifiers: Vec<&str> = slot.modifiers.iter().map(|m| m.key.as_str()).collect();
            let parts = hardware::slot_parts(slot, order);
            let mut item = json!({
                "slot": name,
                "device": parts.device,
                "control": parts.control,
                "text": parts.text(),
            });
            if let Some(swaps) = swaps {
                item["theirs"] = json!(hardware::their_slot_text(slot, order));
                item["mine"] =
                    json!(hardware::mine_slot_text(slot, order, swaps).unwrap_or_default());
            }
            if parts.controller {
                controller.push(item);
            } else {
                keyboard.push(item);
            }
            json!({
                "slot": name,
                "device": slot.control.device,
                "control": slot.control.key,
                "modifiers": modifiers,
                "text": offer::slot_text(slot, order),
            })
        })
        .collect();
    let keyboard_possible = cmd.shape == Shape::Button || !keyboard.is_empty();
    let mut row = json!({
        "id": info.id, "name": info.name, "bound": bound,
        "shape": cmd.shape.as_str(),
        "keyboard": {"possible": keyboard_possible, "items": keyboard},
        "controller": {"possible": true, "items": controller},
    });
    match offer::plan_command(cmd, order) {
        Ok(plan) => {
            row["offer"] = json!(plan.offer());
            row["reason"] = json!("");
        }
        Err(reason) => {
            row["offer"] = json!("none");
            row["reason"] = json!(reason);
        }
    }
    row
}

/// Each command with the id of the area it belongs to (the table's), for the device counts.
fn tagged(commands: &[Command]) -> Vec<(String, Command)> {
    let table = commands::table();
    commands
        .iter()
        .map(|c| (table.info(&c.id).area, c.clone()))
        .collect()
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
