// SPDX-License-Identifier: GPL-3.0-only
//! The keybinds store calls (S22): list, import, rename, delete, duplicate, export, properties.

use super::{err, is_active_name, path_text, tagged, text_arg, Plugin, PluginError, Res, Set};
use crate::binds::{self, Command};
use crate::commands::AREAS;
use crate::hardware;
use crate::import;
use crate::settings;
use crate::store::{self, Entry, Store};
use serde_json::{json, Value};
use std::path::PathBuf;

impl Plugin {
    /// `keybinds {}` -> `{active, items:[{id, name, from, date, note, source, active}], problem?}`.
    /// Elite's own keybinds are the item "game"; an imported one is Active when
    /// `StartPreset.4.start` names, for every area, the preset Make Active wrote it as.
    pub(super) fn keybinds(&self) -> Res {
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
    pub(super) fn import_keybinds(&self, args: &Value) -> Res {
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
    pub(super) fn rename_keybinds(&self, args: &Value) -> Res {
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
    pub(super) fn delete_keybinds(&self, args: &Value) -> Res {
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
    pub(super) fn menu_source(&self, args: &Value) -> Result<(PathBuf, Entry), PluginError> {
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
    pub(super) fn duplicate_keybinds(&self, args: &Value) -> Res {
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
    pub(super) fn export_keybinds(&self, args: &Value) -> Res {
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
    pub(super) fn keybinds_file(&self, args: &Value) -> Res {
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
    pub(super) fn set_friendly_name(&self, args: &Value) -> Res {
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
    pub(super) fn keybinds_properties(&self, args: &Value) -> Res {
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
}
