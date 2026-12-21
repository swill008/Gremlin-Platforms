// SPDX-License-Identifier: GPL-3.0-only

//! The page's `Status` (the options it keeps and the pictures' state).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use gremlin_core::device_zip::{device_image_ref, device_photo_ref, normal_ref};
use gremlin_core::module_pictures::PictureSrc;
use serde_json::{json, Value};

use super::helpers::{config_json, config_value, decode_files, encode_files, file_name};
use super::python_text::repr_of;
use super::status_options::status_options;
use super::{RustModulesBackend, GROUP, LOGICAL_GUID, LOGICAL_NAME, SECTION};
use crate::module_window::Status;

impl Status for RustModulesBackend {
    fn value(&self, key: &str) -> Value {
        match self.config.value(SECTION, GROUP, key) {
            Ok(value) => config_json(&value),
            Err(_) => status_options()
                .iter()
                .find(|o| o.name == key)
                .map_or(Value::Null, |o| config_json(&o.initial)),
        }
    }

    fn write(&self, key: &str, value: Value) {
        if let Err(error) = self.config.set(SECTION, GROUP, key, config_value(&value)) {
            log::warn!(target: "system", "status save {key}: {error}");
        }
    }

    fn split_ratio(&self, old: f64) -> f64 {
        self.world.split_ratio(old)
    }

    fn save_split(&self, ratio: f64) -> Result<(), String> {
        self.world.save_split(ratio)
    }

    /// `_logical_picture`: the Logical Device card's picture as Undo keeps it: its photo
    /// files (name -> bytes) and the bottom background picture node with its place.
    fn logical_picture(&self) -> Value {
        let mut files = BTreeMap::new();
        for path in self.store.photo_files(LOGICAL_NAME, LOGICAL_GUID) {
            if let Ok(data) = std::fs::read(&path) {
                files.insert(file_name(&path), data);
            }
        }
        let doc = Value::Object(self.read_path(&self.world.logical_file()));
        let reference = device_photo_ref(&doc);
        let (mut node, mut index) = (Value::Null, 0);
        if let (false, Some(nodes)) = (
            reference.is_empty(),
            doc.get("nodes").and_then(Value::as_array),
        ) {
            for (at, item) in nodes.iter().enumerate() {
                let background = item.get("plane").and_then(Value::as_str) == Some("background");
                let src = match item.get("src") {
                    Some(v) if crate::module_window::truthy(v) => {
                        gremlin_core::py_repr::value_str(v)
                    }
                    _ => String::new(),
                };
                if background && normal_ref(&src) == reference {
                    node = item.clone();
                    index = at;
                    break;
                }
            }
        }
        json!({"files": encode_files(&files), "node": node, "index": index})
    }

    /// `_image_state`: a device's image as Home Undo keeps it.
    fn image_state(&self, device_name: &str, guid: &str) -> Value {
        let path = self.module_file(device_name, guid);
        let doc = if path.is_file() {
            Value::Object(self.read_path(&path))
        } else {
            json!({})
        };
        let reference = normal_ref(&self.store.device_image_ref(&doc));
        let mut files = BTreeMap::new();
        let found = if reference.is_empty() {
            None
        } else {
            self.store
                .find_picture(path.parent().unwrap_or(Path::new("")), &reference, None)
        };
        if let Some(found) = found {
            if let Ok(data) = std::fs::read(&found) {
                files.insert(file_name(&found), data);
            }
        }
        json!({"name": device_name, "guid": guid, "ref": reference, "files": encode_files(&files)})
    }

    /// `_put_logical_picture`: puts the Logical Device card's picture back as
    /// `logical_picture` kept it.
    fn put_logical_picture(&self, saved: &Value) -> Result<(), String> {
        let keep = decode_files(saved.get("files"));
        let pictures = self
            .store
            .device_dir(LOGICAL_NAME, LOGICAL_GUID)
            .join("pictures");
        for (name, data) in &keep {
            if std::fs::read(pictures.join(name)).is_ok_and(|held| &held == data) {
                continue;
            }
            self.store
                .put_picture(
                    LOGICAL_NAME,
                    LOGICAL_GUID,
                    &PictureSrc::Bytes(data.clone()),
                    name,
                )
                .map_err(|e| repr_of(&e))?;
        }
        let path = self.world.logical_file();
        let node = saved.get("node").filter(|n| !n.is_null()).cloned();
        let at = saved
            .get("index")
            .and_then(Value::as_i64)
            .unwrap_or(0)
            .max(0);
        let folder = path.parent().map(Path::to_path_buf);
        self.store
            .update_path(
                &path,
                &mut |doc| {
                    self.store.set_device_photo(doc, "", folder.as_deref());
                    if let Some(node) = &node {
                        if !matches!(doc.get("nodes"), Some(Value::Array(_)))
                            && !doc.contains_key("nodes")
                        {
                            doc.insert("nodes".into(), Value::Array(Vec::new()));
                        }
                        if let Some(Value::Array(nodes)) = doc.get_mut("nodes") {
                            let place = usize::try_from(at).unwrap_or(0).min(nodes.len());
                            nodes.insert(place, node.clone());
                        }
                    }
                    true
                },
                "Home",
                true,
            )
            .map_err(|e| repr_of(&e))?;
        let now = self.store.photo_files(LOGICAL_NAME, LOGICAL_GUID);
        let gone: Vec<PathBuf> = now
            .into_iter()
            .filter(|p| !keep.contains_key(&file_name(p)))
            .collect();
        self.remove_pictures_soon(&gone).map_err(|e| repr_of(&e))
    }

    /// `_put_image_state`: puts a device's image back as `image_state` kept it: its file,
    /// the module file's key (one write through the store, so History has it), and drops
    /// the image file the state doesn't name.
    fn put_image_state(&self, saved: &Value) -> Result<(), String> {
        let text = |key: &str| match saved.get(key) {
            Some(v) if crate::module_window::truthy(v) => gremlin_core::py_repr::value_str(v),
            _ => String::new(),
        };
        let (name, guid, reference) = (text("name"), text("guid"), text("ref"));
        let pictures = self.store.device_dir(&name, &guid).join("pictures");
        for (file, data) in decode_files(saved.get("files")) {
            let dest = pictures.join(&file);
            if std::fs::read(&dest).is_ok_and(|held| held == data) {
                continue;
            }
            self.store
                .put_picture_at(&dest, &PictureSrc::Bytes(data))
                .map_err(|e| repr_of(&e))?;
        }
        let path = self.module_file(&name, &guid);
        let mut old: Vec<String> = Vec::new();
        self.store
            .update_path(
                &path,
                &mut |doc| {
                    old.push(normal_ref(&device_image_ref(&Value::Object(doc.clone()))));
                    if old[0] == reference {
                        return false;
                    }
                    if reference.is_empty() {
                        doc.shift_remove(gremlin_core::module_pictures::DEVICE_IMAGE_KEY);
                    } else {
                        doc.insert(
                            gremlin_core::module_pictures::DEVICE_IMAGE_KEY.into(),
                            Value::String(reference.clone()),
                        );
                    }
                    true
                },
                "Home",
                true,
            )
            .map_err(|e| repr_of(&e))?;
        if let Some(first) = old.first().filter(|o| !o.is_empty() && **o != reference) {
            let gone = self
                .store
                .find_picture(path.parent().unwrap_or(Path::new("")), first, None);
            let doc = Value::Object(self.read_path(&path));
            let named: std::collections::BTreeSet<String> = self
                .store
                .named_refs(&doc)
                .iter()
                .map(|r| normal_ref(r))
                .collect();
            if let Some(gone) = gone.filter(|_| !named.contains(first)) {
                self.remove_pictures_soon(&[gone])
                    .map_err(|e| repr_of(&e))?;
            }
        }
        Ok(())
    }
}
