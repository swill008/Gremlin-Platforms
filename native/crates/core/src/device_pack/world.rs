// SPDX-License-Identifier: GPL-3.0-only

//! The two ports an import works through: the module store and the Logical Device / OSC files.

use crate::event::InputType;
use crate::profile_model::Controls;
use std::collections::HashMap;
use std::io;
use std::path::Path;
use std::path::PathBuf;

use super::*;

// ---- the ports --------------------------------------------------------------------

/// A device `store.match_known_device` found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownDevice {
    pub name: String,
    pub guid: String,
    pub connected: bool,
}

/// A connected stick or vJoy device, as `store.live_devices` lists it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LiveDevice {
    pub guid: String,
    pub button_count: i64,
    pub hat_count: i64,
    pub axis_count: i64,
    /// `axis_map[i].axis_index`, in order.
    pub axis_indices: Vec<i64>,
    pub is_virtual: bool,
    pub vjoy_id: i64,
}

/// The module store an import writes through (device folders, damage marks and the module
/// files). Writes record History in the app; files are plain files, so reads go straight to the disk.
pub trait PackStore {
    /// `store.match_known_device(name, guid)`.
    fn match_known_device(&self, name: &str, guid: &str) -> Option<KnownDevice>;
    /// `store.live_devices()`.
    fn live_devices(&self) -> Vec<LiveDevice>;
    /// The controls of a device that isn't plugged in, when its whole list is known (03 S151,
    /// S150: the owner's `complete` list). None: plugged in, not set up here, or only the
    /// selected controls are known (then no "doesn't have these controls" note).
    fn unplugged_limits(&self, guid: &str) -> Option<Controls>;
    /// `store.module_file(name, guid)`: the device's module file (may not exist yet).
    fn module_file(&self, name: &str, guid: &str) -> PathBuf;
    /// `store.ensure_device_dir(name, guid)`: the folder, made now.
    fn ensure_device_dir(&self, name: &str, guid: &str) -> io::Result<PathBuf>;
    /// `store.damage_of(path)`: why the file is damaged ("" when it isn't).
    fn damage_of(&self, path: &Path) -> String;
    /// [`PackStore::damage_of`] with whether the read failed because the file is busy (locked
    /// by another program or not allowed for the moment), decided from the I/O error and not
    /// from the reason's words.
    fn damage_state(&self, path: &Path) -> crate::module_file_io::DamageState;
    /// `store.replace(path, data, who, force=force)`; a damaged module file is an `Err`.
    fn replace(&self, path: &Path, data: &[u8], who: &str, force: bool) -> io::Result<()>;
    /// `store.delete_path(path, who)`.
    fn delete_path(&self, path: &Path) -> io::Result<()>;
    /// `store.put_picture_at(dest, data)`: atomic.
    fn put_picture_at(&self, dest: &Path, data: &[u8]) -> io::Result<()>;
    /// `store.archive_stamp()`: "2026-12-14_hh_mm_ss" (year-month-day) style, local time.
    fn archive_stamp(&self) -> String;
    /// `store.folder_name_for(shown)`.
    fn folder_name_for(&self, shown: &str) -> String;
    /// `device_class::device_kind(guid, name)`: "keyboard", "osc", "logical_device",
    /// "xbox", "vjoy" or "" for an external device.
    fn device_kind(&self, guid: &str, name: &str) -> String;
    /// The device photo test: the picture's embedded key equals
    /// `store.background_key(doc, base)`.
    fn photo_key_matches(&self, data: &[u8], doc: &Doc, base: &Path) -> bool;
    /// `store.write_device_photo(base, data)`.
    fn write_device_photo(&self, base: &Path, data: &[u8]) -> io::Result<()>;
    /// `store.known_devices()`: one row per device here, plugged in or not.
    fn known_devices(&self) -> Vec<KnownDevice>;
    /// `store.makes_device_photo(doc)`: input modules only.
    fn makes_device_photo(&self, doc: &Doc) -> bool;
    /// Writes the pack's pictures where the window can show them and
    /// returns the picture URLs by file name (the folder is dropped by the caller later).
    fn stage_images(&self, files: &Pictures) -> HashMap<String, String>;
    /// `store.id_key(name, guid)`.
    fn id_key(&self, name: &str, guid: &str) -> String;
    /// `store.dir_of_id(key)`: the device folder with this id (None: it has none).
    fn dir_of_id(&self, key: &str) -> Option<PathBuf>;
    /// `store.device_dir(name, guid)`: the device's folder (it may not exist yet).
    fn device_dir(&self, name: &str, guid: &str) -> PathBuf;
    /// `store.shown_name_of(name, guid)`.
    fn shown_name_of(&self, name: &str, guid: &str) -> String;
    /// `device_zip._folder_of(name, guid, key)`: the folder the device already has, by its
    /// id alone.
    fn existing_device_folder(&self, name: &str, guid: &str, key: &str) -> Option<PathBuf>;
    /// `device_zip._new_folder(name, guid, key, existing)`: (the folder to unpack into, the
    /// folder this call made: None when it was there).
    fn new_device_folder(
        &self,
        name: &str,
        guid: &str,
        key: &str,
        existing: Option<&Path>,
    ) -> io::Result<(PathBuf, Option<PathBuf>)>;
    /// `store.write_file(path, data)`: the bytes as they are.
    fn write_file(&self, path: &Path, data: &[u8]) -> io::Result<()>;
    /// `store._dirs_changed()`: the folder index is built again at the next lookup.
    fn dirs_changed(&self);
    /// A device folder an undone import made was removed (`key`: the id it held): the stick's
    /// numbered name goes with it (02 S13).
    fn folder_gone(&self, _key: &str) {}
}

/// An OSC input a reference resolved to: (type name, number).
pub type OscIdent = (String, i64);

/// The Logical Device's and OSC's own files.
pub trait PackWorld {
    /// `LogicalDevice().by_uid(uid) is not None`.
    fn logical_by_uid(&self, uid: &str) -> bool;
    /// `LogicalDevice().exists(Identifier(kind, number))`.
    fn logical_exists(&self, kind: InputType, number: i64) -> bool;
    /// `LogicalDevice().create(kind, input_id=number, uid=uid)`: (its uid, its number).
    fn logical_create(
        &self,
        kind: InputType,
        number: i64,
        uid: Option<&str>,
    ) -> Result<(String, i64), String>;
    /// Takes a created input back out (the all-or-nothing rollback).
    fn logical_remove(&self, uid: &str);
    /// `logical_device_file.save(who=WHO)`.
    fn logical_save(&self) -> Result<(), String>;
    /// `osc_persist.resolve_osc_reference(uid, kind, number)`: the input it is now (None:
    /// not found) and the permanent id found.
    fn osc_resolve(
        &self,
        uid: Option<&str>,
        kind: InputType,
        number: i64,
    ) -> (Option<OscIdent>, Option<String>);
    /// `_create_osc_row(row)`: the new row's uid (None: it can't be made).
    fn osc_create(&self, row: &Doc) -> Option<String>;
    /// `osc_device_file.save(who=WHO)`.
    fn osc_save(&self) -> Result<(), String>;
    /// `LogicalDevice().identifier_of_uid(uid)`: the input it is now (None: not found).
    fn logical_ident_of_uid(&self, uid: &str) -> Option<(InputType, i64)>;
    /// `LogicalDevice().delete(ident)`.
    fn logical_delete(&self, kind: InputType, number: i64);
    /// `osc_rows().by_uid(uid)`: the input and its label (None: not found).
    fn osc_row_of_uid(&self, uid: &str) -> Option<(OscIdent, String)>;
    /// `osc_rows().delete(uid)`.
    fn osc_delete(&self, uid: &str);
    /// OSC's targets, {id, name, host, port} each (none when its file can't be read).
    fn osc_targets(&self) -> Vec<Doc>;
    /// Adds a target with the id it has, and saves OSC's file.
    fn osc_target_add(&self, target: &Doc) -> Result<(), String>;
    /// Takes an added target out again, and saves OSC's file.
    fn osc_target_remove(&self, id: &str);
    /// `output.vjoy_driver_problem()`: (problem, hint), "" when the driver is fine.
    fn vjoy_driver_problem(&self) -> (String, String);
    /// `output.vjoy_exists(n)`.
    fn vjoy_exists(&self, number: i64) -> bool;
    /// `output.xbox_driver_problem()`: (problem, hint), "" when the driver is fine.
    fn xbox_driver_problem(&self) -> (String, String);
    /// `_key_label(ident)`: a Keyboard key's name from its key id.
    fn key_label(&self, ident: &str) -> String;
}

/// No Logical Device and no OSC file: nothing is found, nothing can be made.
pub struct NoWorld;

impl PackWorld for NoWorld {
    fn logical_by_uid(&self, _uid: &str) -> bool {
        false
    }
    fn logical_exists(&self, _kind: InputType, _number: i64) -> bool {
        false
    }
    fn logical_create(
        &self,
        _kind: InputType,
        _number: i64,
        _uid: Option<&str>,
    ) -> Result<(String, i64), String> {
        Err("There is no Logical Device here.".to_owned())
    }
    fn logical_remove(&self, _uid: &str) {}
    fn logical_save(&self) -> Result<(), String> {
        Ok(())
    }
    fn osc_resolve(
        &self,
        _uid: Option<&str>,
        _kind: InputType,
        _number: i64,
    ) -> (Option<OscIdent>, Option<String>) {
        (None, None)
    }
    fn osc_create(&self, _row: &Doc) -> Option<String> {
        None
    }
    fn osc_save(&self) -> Result<(), String> {
        Ok(())
    }
    fn logical_ident_of_uid(&self, _uid: &str) -> Option<(InputType, i64)> {
        None
    }
    fn logical_delete(&self, _kind: InputType, _number: i64) {}
    fn osc_row_of_uid(&self, _uid: &str) -> Option<(OscIdent, String)> {
        None
    }
    fn osc_delete(&self, _uid: &str) {}
    fn osc_targets(&self) -> Vec<Doc> {
        Vec::new()
    }
    fn osc_target_add(&self, _target: &Doc) -> Result<(), String> {
        Err("There is no OSC file here.".to_owned())
    }
    fn osc_target_remove(&self, _id: &str) {}
    fn vjoy_driver_problem(&self) -> (String, String) {
        (String::new(), String::new())
    }
    fn vjoy_exists(&self, _number: i64) -> bool {
        true
    }
    fn xbox_driver_problem(&self) -> (String, String) {
        (String::new(), String::new())
    }
    fn key_label(&self, ident: &str) -> String {
        match crate::pyfloat::python_int(ident).ok_or(()) {
            Ok(n) => format!("Key {}", n & 0xFFFF),
            Err(_) => format!("Key {ident}"),
        }
    }
}
