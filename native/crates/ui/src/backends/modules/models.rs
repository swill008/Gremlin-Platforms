// SPDX-License-Identifier: GPL-3.0-only

//! The page's [`ModulesBackend`]: the models' own reads and writes.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use gremlin_core::device_zip::{device_photo_ref, normal_ref};
use gremlin_core::module_file_io::{damage_reason, py_path_text, ModuleFileDamaged};
use gremlin_core::module_pictures::PictureSrc;
use gremlin_core::modules::{self, is_output_name, Claim};
use gremlin_core::owners::Doc;
use gremlin_core::py_repr::{str_repr, value_repr};
use gremlin_core::pyjson;
use gremlin_core::sync::lock;
use serde_json::{json, Map, Value};

use super::helpers::{claim_friendly, file_name, stamp_of};
use super::python_text::{as_uri, os_error_words, py_int_set_order, repr_of};
use super::{RustModulesBackend, LOGICAL_GUID, LOGICAL_NAME, SETUP_EDIT};
use crate::driver_input_window::{
    apply_claim, save_input_of, DeviceInfo, Key, OscItem, SaveParams,
};
use crate::module_window::{apply_view, Cards, Status};
use crate::modules_backend::ModulesBackend;

impl ModulesBackend for RustModulesBackend {
    fn status(&self) -> &dyn Status {
        self
    }

    fn cards(&self) -> &dyn Cards {
        self
    }

    fn plog(&self, line: &str) {
        self.world.persist_log(line);
    }

    fn config_changed(&self) {
        self.world.config_changed();
    }

    fn profile_id(&self) -> u64 {
        self.world.profile_id()
    }

    fn axis_short(&self, number: i64) -> String {
        self.world.axis_short(number)
    }

    fn view_doc(&self, name: &str, guid: &str) -> Map<String, Value> {
        let path = self.module_file(name, guid);
        if path.is_file() {
            let loaded = self.read_doc_of(&path);
            let result = if loaded.is_some() { "ok" } else { "error" };
            self.world.trace(
                "READ",
                "Output Configuration",
                "viewConfigJson",
                &path,
                result,
            );
            loaded.unwrap_or_default()
        } else {
            self.world.trace(
                "READ",
                "Output Configuration",
                "viewConfigJson",
                &path,
                "missing",
            );
            Map::new()
        }
    }

    fn save_view(&self, name: &str, guid: &str, incoming: &str) -> Option<String> {
        let path = match self.store.ensure_device_dir(name, guid) {
            Ok(dir) => gremlin_core::module_pictures::module_file_in(&dir),
            Err(error) => {
                self.plog(
                    "save view failed",
                    &[("name", str_repr(name)), ("error", repr_of(&error))],
                );
                return None;
            }
        };
        let shown = py_path_text(&path);
        self.plog(
            "save view",
            &[("name", str_repr(name)), ("path", str_repr(&shown))],
        );
        let incoming = pyjson::parse(incoming)
            .ok()
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default();
        let who = "Output Configuration";
        let written = self.store.update_path(
            &path,
            &mut |doc| {
                apply_view(doc, &incoming, name);
                true
            },
            who,
            true,
        );
        let failed = |error: String| {
            self.plog(
                "save view failed",
                &[("path", str_repr(&shown)), ("error", error)],
            );
            self.world
                .trace("SAVE", who, "saveViewConfig", &path, "error");
        };
        match written {
            Ok(false) => return None,
            Ok(true) => {}
            Err(error) => {
                failed(repr_of(&error));
                return None;
            }
        }
        let read = std::fs::read(&path)
            .map_err(|e| str_repr(&os_error_words(&e)))
            .and_then(|bytes| {
                String::from_utf8(bytes).map_err(|_| str_repr("the file is not text"))
            })
            .and_then(|text| {
                pyjson::parse(&text).map_err(|e| str_repr(&format!("not valid JSON: {e}")))
            });
        let doc = match read {
            Ok(Value::Object(doc)) => doc,
            Ok(_) => Map::new(),
            Err(error) => {
                failed(error);
                return None;
            }
        };
        self.world.trace("SAVE", who, "saveViewConfig", &path, "ok");
        if !doc.get("view").is_some_and(Value::is_object) {
            self.plog("save view mismatch", &[("path", str_repr(&shown))]);
            return None;
        }
        Some(shown)
    }

    fn source_friendly(
        &self,
        model: u64,
        slug: &str,
        name: &str,
        guid: &str,
        kind: &str,
        hid: i64,
    ) -> String {
        let claim = self.source_claim(model, slug, name, guid);
        claim_friendly(self.world.as_ref(), &claim, kind, hid)
    }

    fn clear_claims(&self, model: u64) {
        let mut caches = lock(&self.caches);
        caches.dest.remove(&model);
        caches.source.remove(&model);
    }

    fn osc_address(&self, guid: &str, kind: &str, hid: i64) -> String {
        if modules::guid_key(guid) != modules::guid_key(modules::UUID_OSC) {
            return String::new();
        }
        self.world.osc_address(kind, hid)
    }

    fn last_from_hid(&self, direction: &str) -> bool {
        self.world.last_from_hid(direction)
    }

    /// The destination poll's reads: outputs only change while a profile runs.
    fn dest_poll(
        &self,
        model: u64,
        rows: &[(String, String, String)],
    ) -> Vec<(String, String, i64, String)> {
        if !self.world.runtime_active() {
            lock(&self.caches).snap.insert(model, HashMap::new());
            return Vec::new();
        }
        let mut out = Vec::new();
        for (slug, name, guid) in rows {
            let (vid, claim) = self.dest_target(model, slug, name, guid);
            if vid == 0 {
                continue;
            }
            let snap = self.world.vjoy_state(vid, &claim);
            let prev = lock(&self.caches)
                .snap
                .entry(model)
                .or_default()
                .insert(slug.clone(), snap.clone());
            let prev = prev
                .filter(crate::module_window::truthy)
                .unwrap_or_else(|| json!({}));
            let Some((kind, hid)) = self.world.dest_last_change(&prev, &snap) else {
                continue;
            };
            let friendly = claim_friendly(self.world.as_ref(), &claim, &kind, hid);
            out.push((slug.clone(), kind, hid, friendly));
        }
        out
    }

    fn local_file(&self, url: &str) -> bool {
        self.local_file_of(url).is_some()
    }

    fn set_device_image(&self, name: &str, guid: &str, url: &str) -> bool {
        let Some(src) = self.local_file_of(url) else {
            return false;
        };
        !self
            .store
            .set_device_image(name, guid, &PictureSrc::Path(src), "Home", "")
            .is_empty()
    }

    fn remove_device_image(&self, name: &str, guid: &str) -> bool {
        match self.store.remove_device_image(name, guid, "Home") {
            Ok(done) => done,
            Err(error) => {
                self.plog(
                    "card image remove failed",
                    &[("name", str_repr(name)), ("error", repr_of(&error))],
                );
                false
            }
        }
    }

    fn logical_damaged(&self) -> bool {
        let path = self.world.logical_file();
        let reason = damage_reason(&path);
        if reason.is_empty() {
            return false;
        }
        self.world
            .report_refused(&ModuleFileDamaged::new(&path, &reason));
        true
    }

    fn logical_has_photo(&self) -> bool {
        !self
            .store
            .photo_files(LOGICAL_NAME, LOGICAL_GUID)
            .is_empty()
    }

    fn set_logical_image(&self, url: &str) -> bool {
        let path = self.world.logical_file();
        let reference = self.import_photo(LOGICAL_NAME, LOGICAL_GUID, url);
        if reference.is_empty() {
            return false;
        }
        let folder = path.parent().map(Path::to_path_buf);
        self.store
            .update_path(
                &path,
                &mut |doc| {
                    self.store
                        .set_device_photo(doc, &reference, folder.as_deref());
                    true
                },
                "Home",
                true,
            )
            .unwrap_or(false)
    }

    fn remove_logical_image(&self) -> bool {
        let path = self.world.logical_file();
        let found = self.store.photo_files(LOGICAL_NAME, LOGICAL_GUID);
        if self.store.remove_picture_files(&found).is_err() {
            return false;
        }
        let folder = path.parent().map(Path::to_path_buf);
        self.store
            .update_path(
                &path,
                &mut |doc| {
                    if device_photo_ref(&Value::Object(doc.clone())).is_empty() {
                        return false;
                    }
                    self.store.set_device_photo(doc, "", folder.as_deref());
                    true
                },
                "Home",
                true,
            )
            .is_ok()
    }

    /// The store-only slots of `ModuleListModel`, by name.
    fn store_call(&self, name: &str, args: &[&str]) -> Value {
        let arg = |i: usize| args.get(i).copied().unwrap_or("");
        match name {
            "module_file_for" => json!(file_name(&self.store.device_dir(arg(0), arg(1)))),
            "id_key" => json!(self.store.id_key(arg(0), arg(1))),
            "maps_folder_url" => json!(as_uri(&self.store.folder())),
            "imported_folder_url" => {
                let mut result = as_uri(&self.store.folder());
                if !arg(0).is_empty() {
                    let base = self.store.device_dir(arg(0), arg(1));
                    if base.is_dir() {
                        let imported = base.join("imported");
                        result = as_uri(if imported.is_dir() { &imported } else { &base });
                    }
                }
                json!(result)
            }
            "module_file_exists" => json!(self.module_file(arg(0), arg(1)).is_file()),
            other => self.world.store_call(other, args),
        }
    }

    fn open_module(&self, name: &str, guid: &str) -> Map<String, Value> {
        let doc = self.load_module_doc(name, guid);
        let claim = Claim::read(&doc);
        let ids = |set: &std::collections::BTreeSet<u32>| {
            value_repr(&json!(set.iter().collect::<Vec<_>>()))
        };
        let friendly: Vec<Value> = claim
            .friendly
            .keys()
            .map(|k| Value::String(k.clone()))
            .collect();
        self.plog(
            "open module",
            &[
                ("name", str_repr(name)),
                ("guid", str_repr(guid)),
                ("buttons", ids(&claim.buttons)),
                ("axes", ids(&claim.axes)),
                ("hats", ids(&claim.hats)),
                ("friendly", value_repr(&Value::Array(friendly))),
            ],
        );
        doc
    }

    fn device_info(&self, guid: &str, name: &str) -> Option<DeviceInfo> {
        self.world.device_info(guid, name)
    }

    fn waiting_names(&self, guid: &str, name: &str) -> Vec<(String, String)> {
        self.world.waiting_names(guid, name)
    }

    fn hold_name(&self, guid: &str, name: &str, key: &str, text: &str) {
        self.world.hold_name(guid, name, key, text);
    }

    fn names_written(&self, guid: &str, name: &str) {
        self.world.names_written(guid, name);
    }

    fn device_connected(&self, guid: &str, name: &str) -> bool {
        self.world.device_connected(guid, name)
    }

    fn osc_items(&self) -> Vec<OscItem> {
        self.world.osc_items()
    }

    fn keyboard_listed(&self) -> Vec<Key> {
        self.world.keyboard_listed()
    }

    fn key_from_code(&self, scan: i64, extended: bool) -> Option<Key> {
        self.world.key_from_code(scan, extended)
    }

    fn set_order(&self, keys: &[i64]) -> Vec<i64> {
        py_int_set_order(keys)
    }

    fn typing_in_a_text_box(&self) -> bool {
        self.world.typing_in_a_text_box()
    }

    /// `same_device`: the id to keep (a re-plugged stick's new one).
    fn same_device(&self, event_guid: &str, guid: &str, name: &str) -> Option<String> {
        if modules::guid_key(event_guid) == modules::guid_key(guid) {
            return Some(guid.to_owned());
        }
        if name.is_empty() {
            return None;
        }
        let want = self.card_key(name);
        let event = modules::guid_key(event_guid);
        self.world
            .joystick_devices()
            .into_iter()
            .find(|(dev_name, dev_guid)| {
                modules::guid_key(dev_guid) == event
                    && (self.card_key(dev_name) == want || dev_name == name)
            })
            .map(|(_, dev_guid)| dev_guid)
    }

    fn claim_path(&self, name: &str, guid: &str) -> Result<String, String> {
        self.store
            .ensure_device_dir(name, guid)
            .map(|dir| py_path_text(&gremlin_core::module_pictures::module_file_in(&dir)))
            .map_err(|e| repr_of(&e))
    }

    /// `saveClaim`'s write (through the open edit, else the store) and its read back.
    fn write_claim(&self, args: &Value) -> Option<(Value, u64)> {
        let text = |key: &str| {
            args.get(key)
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned()
        };
        let (name, guid) = (text("name"), text("guid"));
        let path = PathBuf::from(text("path"));
        let photo = text("photo");
        let remove_image = args
            .get("remove_image")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let output = is_output_name(&name);
        let input = save_input_of(args.get("input").unwrap_or(&Value::Null));
        let params = SaveParams {
            name: name.clone(),
            direction: text("direction"),
            guid: guid.clone(),
            connected: !guid.is_empty() && self.world.device_connected(&guid, &name),
            keyboard: args
                .get("keyboard")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            photo: photo.clone(),
            remove_image,
        };
        let normal = if photo.is_empty() {
            String::new()
        } else {
            normal_ref(&photo)
        };
        let folder = path.parent().map(Path::to_path_buf);
        let mut change = |doc: &mut Doc| -> bool {
            let mut needs_photo = false;
            apply_claim(
                doc,
                &input,
                &params,
                &mut |_, _| needs_photo = true,
                &|_| normal.clone(),
            );
            if needs_photo {
                // An output's photo: the bottom background picture (07 S127).
                self.store.set_device_photo(doc, &photo, folder.as_deref());
            }
            true
        };
        let editing = self
            .store
            .edit_temp_dir(&name, &guid, SETUP_EDIT)
            .join("state.json")
            .is_file();
        let who = "Configure Module";
        let shown = py_path_text(&path);
        let fail = |error: String| {
            self.plog(
                "save claim failed",
                &[("path", str_repr(&shown)), ("error", error)],
            );
        };
        let done = if editing {
            match self
                .store
                .commit_edit(&name, &guid, &mut change, SETUP_EDIT, who)
            {
                Ok(error) if error.is_empty() => Ok(true),
                Ok(error) => {
                    fail(str_repr(&error));
                    return None;
                }
                Err(error) => Err(error),
            }
        } else {
            self.store.update_path(&path, &mut change, who, true)
        };
        match done {
            Ok(false) => return None,
            Ok(true) => {
                if !editing && remove_image && !output {
                    // No edit to clean up after: the dropped image file goes here.
                    self.store.remove_unused_pictures(&name, &guid, None);
                }
            }
            Err(error) => {
                fail(repr_of(&error));
                self.world.trace("SAVE", who, "saveClaim", &path, "error");
                return None;
            }
        }
        let written = std::fs::read(&path)
            .ok()
            .and_then(|b| String::from_utf8(b).ok())
            .and_then(|t| pyjson::parse(&t).ok());
        let Some(written) = written else {
            fail(str_repr("not valid JSON"));
            self.world.trace("SAVE", who, "saveClaim", &path, "error");
            return None;
        };
        self.world.trace("SAVE", who, "saveClaim", &path, "ok");
        let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        Some((written, size))
    }

    fn module_stamp(&self, name: &str, guid: &str) -> (String, Option<(i64, i64)>) {
        let path = self.module_file(name, guid);
        (py_path_text(&path), stamp_of(&path))
    }

    fn slot_overflow(&self, value: &str, past_64_bits: bool) {
        self.world.slot_overflow(value, past_64_bits);
    }

    fn read_doc(&self, name: &str, guid: &str) -> Option<Value> {
        let doc = self.read_path(&self.module_file(name, guid));
        (!doc.is_empty()).then_some(Value::Object(doc))
    }
}
