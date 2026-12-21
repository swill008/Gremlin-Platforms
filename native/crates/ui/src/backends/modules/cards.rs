// SPDX-License-Identifier: GPL-3.0-only

//! The page's `Cards` (Home's cards and Configure Module's list).

use std::path::Path;

use gremlin_core::device_class;
use gremlin_core::module_file_io::damage_reason;
use gremlin_core::modules::{self, is_output_name, plain_slug, Claim};
use serde_json::Value;

use super::RustModulesBackend;
use crate::module_window::{
    CantSend, Card, Cards, DisconnectedDevice, PhysicalDevice, VJoyDevice, VJoyUse, Wire,
};

impl Cards for RustModulesBackend {
    fn physical_devices(&self) -> Vec<PhysicalDevice> {
        self.world.physical_devices()
    }

    fn vjoy_devices(&self) -> Vec<VJoyDevice> {
        self.world.vjoy_devices()
    }

    /// Every input device with a module file that is not plugged in (03 S96): a folder with
    /// a device id and a module file, whose id no live stick or vJoy has, that is not the
    /// Keyboard, OSC, the Logical Device or an output.
    fn disconnected_devices(&self) -> Vec<DisconnectedDevice> {
        let mut skip: Vec<String> = device_class::ALL_KINDS
            .iter()
            .filter_map(|k| k.fixed_id())
            .map(modules::norm_id)
            .collect();
        skip.extend(
            self.world
                .physical_devices()
                .iter()
                .map(|d| modules::norm_id(&d.guid)),
        );
        skip.extend(
            self.world
                .vjoy_devices()
                .iter()
                .map(|d| modules::norm_id(&d.guid)),
        );
        let mut found = Vec::new();
        let dirs = self.store.device_dirs();
        // The folders by id, to tell a stick whose folder is "<name> (N)" (02 S13).
        let entries: Vec<modules::FolderEntry> = dirs
            .iter()
            .map(|(key, dir)| modules::FolderEntry {
                path: dir.clone(),
                name: dir
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                id: key.clone(),
                shown: String::new(),
            })
            .collect();
        for (key, dir) in dirs {
            // A folder known by name only was made before its stick was ever plugged in.
            if key.starts_with("name:") || skip.contains(&key) {
                continue;
            }
            let file = gremlin_core::module_pictures::module_file_in(&dir);
            if !file.is_file() {
                continue;
            }
            let doc = self.read_doc_of(&file).unwrap_or_default();
            let text = |key: &str| match doc.get(key) {
                Some(v) if crate::module_window::truthy(v) => {
                    gremlin_core::py_repr::value_str(v).trim().to_owned()
                }
                _ => String::new(),
            };
            let own = text("device");
            let name = if own.is_empty() {
                text("boundName")
            } else {
                own
            };
            if name.is_empty()
                || is_output_name(&name)
                || text("direction").to_lowercase() == "dest"
            {
                continue;
            }
            // A module file that still holds the plain name of a stick whose folder is
            // "<name> (N)" is that stick's card, not the other device's (02 S13, 03 S96).
            let name = modules::numbered_folder_name(&entries, &key, &name).unwrap_or(name);
            let bound = text("boundGuidLocal");
            let guid = if bound.is_empty() {
                key.to_uppercase()
            } else {
                bound
            };
            found.push(DisconnectedDevice { name, guid });
        }
        found
    }

    fn card_key(&self, name: &str) -> String {
        let slug = plain_slug(name);
        if slug.is_empty() {
            "device".to_owned()
        } else {
            slug
        }
    }

    fn module_exists(&self, name: &str, guid: &str) -> bool {
        self.module_file(name, guid).is_file()
    }

    fn shown(&self, key: &str, raw: &str) -> String {
        if key.is_empty() {
            raw.to_owned()
        } else {
            self.world.display_name(key, raw)
        }
    }

    fn photo(&self, name: &str, guid: &str) -> String {
        self.world.photo(name, guid)
    }

    fn module_damage(&self, name: &str, guid: &str) -> String {
        damage_reason(&self.module_file(name, guid))
    }

    fn claimed_counts(&self, name: &str, guid: &str) -> (usize, usize, usize) {
        let claim = Claim::read(&self.load_module_doc(name, guid));
        (claim.buttons.len(), claim.axes.len(), claim.hats.len())
    }

    /// `_ModulesBackend.has_image`: an input card whose module file names a device image
    /// that is there.
    fn has_image(&self, row: &Card) -> bool {
        if !(row.direction == "source" && row.slug != "logical") {
            return false;
        }
        let name = if row.raw_name.is_empty() {
            &row.name
        } else {
            &row.raw_name
        };
        let path = self.module_file(name, &row.guid);
        if !path.is_file() {
            return false;
        }
        let doc = Value::Object(self.read_doc_of(&path).unwrap_or_default());
        let reference = self.store.device_image_ref(&doc);
        !reference.is_empty()
            && self
                .store
                .find_picture(path.parent().unwrap_or(Path::new("")), &reference, None)
                .is_some()
    }

    fn vjoy_in_use_elsewhere(&self, id: i64) -> bool {
        self.world.vjoy_in_use_elsewhere(id)
    }

    /// `_ModulesBackend.old_card_key`: the card key a stick's module folder was saved under.
    fn old_card_key(&self, guid: &str) -> Option<String> {
        let key = modules::norm_id(guid);
        if key.is_empty() {
            return None;
        }
        let found = self
            .store
            .device_dirs()
            .into_iter()
            .find(|(k, _)| *k == key)
            .map(|(_, dir)| dir)?;
        let doc = self
            .read_doc_of(&gremlin_core::module_pictures::module_file_in(&found))
            .unwrap_or_default();
        let text = |key: &str| match doc.get(key) {
            Some(v) if crate::module_window::truthy(v) => gremlin_core::py_repr::value_str(v),
            _ => String::new(),
        };
        let first = text("boundName");
        let saved_as = if first.is_empty() {
            text("device")
        } else {
            first
        };
        Some(if saved_as.trim().is_empty() {
            String::new()
        } else {
            self.card_key(&saved_as)
        })
    }

    fn wires(&self) -> Vec<Wire> {
        self.world.wires()
    }

    fn cant_send_bindings(&self) -> Vec<CantSend> {
        self.world.cant_send_bindings()
    }

    fn vjoy_uses(&self, vjoys: &[(i64, String)]) -> Vec<VJoyUse> {
        self.world.vjoy_uses(vjoys)
    }

    /// Pad 1's module file holds the switch (03 S161); the modules folder is two levels up.
    fn xbox_output_on(&self) -> bool {
        let file = self.module_file("Xbox 360 Controller", &crate::module_window::xbox_guid());
        match file.parent().and_then(Path::parent) {
            Some(dir) => modules::xbox_output_enabled(dir),
            None => true,
        }
    }
}
