// SPDX-License-Identifier: GPL-3.0-only
//! Their hardware (S23'): the swap in force per device and `hardware` / `set_hardware`.

use super::{err, is_active_name, tagged, text_arg, Plugin, PluginError, Res, Swaps};
use crate::binds::{self, BindsFile, Command};
use crate::device_check;
use crate::hardware::{self, Swap};
use crate::store::{Entry, Store};
use serde_json::{json, Map, Value};
use std::collections::HashMap;

impl Plugin {
    pub(super) fn imported_file(&self, args: &Value) -> Result<(Entry, BindsFile), PluginError> {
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
    pub(super) fn swaps_of(&self, entry: &Entry, args: &Value) -> Result<Swaps, PluginError> {
        let path = Store::load(self.data()?).file_path(entry);
        let file = binds::read_file(&path).map_err(|e| err("bad_file", e.0))?;
        self.swaps_for(entry, &file, args)
    }

    pub(super) fn swaps_for(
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

    pub(super) fn hardware_rows(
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
    pub(super) fn hardware(&self, args: &Value) -> Res {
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
    pub(super) fn set_hardware(&self, args: &Value) -> Res {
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
}
