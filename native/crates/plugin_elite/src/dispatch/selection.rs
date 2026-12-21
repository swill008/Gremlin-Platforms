// SPDX-License-Identifier: GPL-3.0-only
//! Which keybinds a call reads: the active ones or an imported set, their area files, and `areas`.

use super::{err, is_active_name, text_arg, AreaCommands, Cache, Plugin, PluginError, Res, Set};
use crate::binds::{self, BindsFile, Command};
use crate::commands::{self, CommandInfo, AREAS};
use crate::settings::{self, START_PRESET_FILE};
use crate::store::{Entry, Store};
use crate::vjoy_order::VjoyOrder;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

impl Plugin {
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

    pub(super) fn areas(&self, args: &Value) -> Res {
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
}
