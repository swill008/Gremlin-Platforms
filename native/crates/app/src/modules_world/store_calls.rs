// SPDX-License-Identifier: GPL-3.0-only

//! GAP-IMPORT (TMP-319 ends here): the store-only slots of Home's model that stand on the
//! module store's import and undo half and on the deletes (`rust_install._ModulesBackend.
//! store_call`): Import from, Undo import, Delete Device, Delete File and Start Fresh. The
//! rules live in their owners (`core::module_import`, `ui::device_map::delete`); this file
//! reaches them over the program's owners: the module store (`LibraryStore`), the Device
//! Library's automatic copy (`LibraryHost::autosave`), the open profile and History.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use gremlin_core::activity_log;
use gremlin_core::device_pack::{PackImport, PackStore};
use gremlin_core::history::History;
use gremlin_core::import_undo::ImportUndo;
use gremlin_core::module_import::{
    import_choices, move_aside, resolve_import_source, ImportEnv, ModuleImport,
};
use gremlin_core::notices::{Notice, Topic};
use gremlin_core::profile_model::InputKey;
use gremlin_ui::device_map::delete::{self, DeleteEnv};
use serde_json::{json, Value};

use super::ProgramModulesWorld;
use crate::library_host::{LibraryHost, StoreWorld};
use crate::library_store::LibraryStore;

/// `module_model._IMPORT_WINDOW`: the window the import's activity and Undo are kept under.
const IMPORT_WINDOW: &str = "Configure Module";

/// The owners Home's store slots run over.
pub(crate) struct StoreParts {
    pub(crate) library: Arc<LibraryStore>,
    pub(crate) host: Arc<LibraryHost>,
    pub(crate) history: Arc<History>,
    /// "Import from" and its Undo, one per device and window.
    pub(crate) imports: ModuleImport,
}

impl StoreParts {
    pub(crate) fn new(
        library: Arc<LibraryStore>,
        host: Arc<LibraryHost>,
        history: Arc<History>,
    ) -> Self {
        Self {
            library,
            host,
            history,
            imports: ModuleImport::new(),
        }
    }

    /// The Undo records go in the program's one Undo Import book (08 gap #22), the one
    /// Export / Import Device's Restore Import keeps its record in.
    pub(crate) fn sharing_import_undo(mut self, undo: Arc<Mutex<ImportUndo>>) -> Self {
        self.imports = ModuleImport::sharing(undo);
        self
    }
}

/// `DeleteEnv` over the program's owners.
pub(super) struct DeleteWorld<'a> {
    world: &'a ProgramModulesWorld,
    parts: &'a StoreParts,
}

impl<'a> DeleteWorld<'a> {
    pub(super) fn new(world: &'a ProgramModulesWorld, parts: &'a StoreParts) -> Self {
        Self { world, parts }
    }
}

impl DeleteEnv for DeleteWorld<'_> {
    fn module_file(&self, name: &str, guid: &str) -> PathBuf {
        PackStore::module_file(&*self.parts.library, name, guid)
    }

    /// `device_library.autosave(name, guid, trigger, reason, profiles)`: one autosave of the
    /// stick; the open profile's file is an empty path when it was never saved.
    fn autosave(
        &self,
        name: &str,
        guid: &str,
        trigger: &str,
        reason: &str,
        profiles: &[PathBuf],
    ) -> Result<Value, String> {
        let store = &*self.parts.library;
        let packs = PackImport::new(store, store);
        let world = StoreWorld {
            packs: &packs,
            sticks: store,
            swap: store,
            gmap: store,
        };
        let paths: Vec<String> = profiles.iter().map(|p| p.display().to_string()).collect();
        let answer = self
            .parts
            .host
            .autosave(&world, name, guid, trigger, reason, &paths);
        Ok(json!({"ok": answer.ok, "error": answer.error, "paths": answer.paths}))
    }

    fn in_one_library_change(&self, body: &mut dyn FnMut() -> String) -> String {
        self.parts.host.library().changing_together(body)
    }

    fn trace(&self, action: &str, who: &str, function: &str, target: &str, result: &str) {
        self.world
            .activity
            .push(activity_log::line(action, who, function, target, result));
    }

    fn store_delete(&self, name: &str, guid: &str, pictures: bool, who: &str) -> String {
        self.parts.library.delete_files(name, guid, pictures, who)
    }

    /// `run_scope.running() or shared_state.runtime_active()`.
    fn profile_running(&self) -> bool {
        gremlin_ui::backends::modules::ModulesWorld::runtime_active(self.world)
    }

    /// `hardware.plugged_in(guid, name)`: a built-in is always there; any other device only
    /// while its id is in the live device list.
    fn plugged_in(&self, name: &str, guid: &str) -> bool {
        if !self
            .parts
            .library
            .device_context()
            .device_kind(guid, name)
            .is_empty()
        {
            return true;
        }
        self.world.connected(guid).is_some()
    }

    fn open_profile(&self) -> Option<Option<PathBuf>> {
        Some(self.world.profile.profile_path())
    }

    /// `_drop_profile_wires(name, guid)`: the device's actions leave the open profile in
    /// memory, its empty group too (the profile is left unsaved, so its own Save keeps the
    /// removal, 03 Q4). Not while the profile runs (S49: nothing is edited then; Delete Device has refused already).
    fn drop_profile_wires(&self, name: &str, guid: &str) {
        let profile = &self.world.profile;
        if profile.editing_locked() {
            return;
        }
        let text = if guid.trim().is_empty() {
            self.parts.library.device_context().guid_for_name(name)
        } else {
            guid.trim().to_owned()
        };
        let uid = gremlin_core::device_pack::parse_guid(&text);
        profile.with_open(|model| {
            let _ = model.change(|model| {
                if let Some(uid) = &uid {
                    let own: Vec<InputKey> = model
                        .inputs()
                        .filter(|i| i.device_id == *uid)
                        .map(InputKey::of)
                        .collect();
                    model.drop_inputs(uid, &own);
                }
                // `_prune_empty_inputs`: an input with no actions leaves, on every device.
                let mut empty: Vec<(String, Vec<InputKey>)> = Vec::new();
                for input in model.inputs().filter(|i| i.bindings.is_empty()) {
                    match empty.iter_mut().find(|(d, _)| *d == input.device_id) {
                        Some((_, keys)) => keys.push(InputKey::of(input)),
                        None => empty.push((input.device_id.clone(), vec![InputKey::of(input)])),
                    }
                }
                for (device, keys) in &empty {
                    model.drop_inputs(device, keys);
                }
                // Python pops a device's key once it has no inputs left.
                model.drop_empty_devices();
                Ok(())
            });
        });
        profile.send_notice(Notice::Plain(Topic::ProfileChanged));
    }

    /// `profile is None or not profile.has_unsaved_changes()`.
    fn profile_saved(&self) -> bool {
        !self.world.profile.has_unsaved_changes()
    }

    /// The one naming rule's name (02 S151, `ProfileHost::device_name(guid, "")`): the user's
    /// name first. A device the rule does not know (it answers "Unnamed
    /// device") keeps `raw`; with no `raw` name either, the caller says "Unnamed device".
    fn shown_name(&self, guid: &str, raw: &str) -> String {
        let guid = guid.trim();
        if guid.is_empty() {
            return raw.to_owned();
        }
        let name = self.world.profile.device_name(guid, "");
        if name.is_empty() || name == gremlin_core::modules::UNNAMED_DEVICE {
            raw.to_owned()
        } else {
            name
        }
    }
}

impl ProgramModulesWorld {
    /// The store-only slots of Home's model, by name (`store_call`): the module store's
    /// import and undo half, Delete Device, Delete File and Start Fresh. The world built
    /// without the store (the start could not install the Device Library) answers null, as
    /// an unknown slot.
    pub(super) fn home_store_call(&self, name: &str, args: &[&str]) -> Value {
        let Some(parts) = &self.store else {
            return Value::Null;
        };
        let arg = |i: usize| args.get(i).copied().unwrap_or("");
        let env: &dyn ImportEnv = &*parts.library;
        let delete_world = DeleteWorld::new(self, parts);
        match name {
            "module_file_names" => json!(import_choices(env, arg(0), arg(1))),
            "import_module_file" => {
                let mut file = arg(2).to_owned();
                if let Some(source) = resolve_import_source(env, &file) {
                    file = source.display().to_string();
                }
                json!(parts
                    .imports
                    .import_file(env, arg(0), arg(1), &file, arg(3), IMPORT_WINDOW))
            }
            "import_can_undo" => json!(parts.imports.can_undo(arg(0), arg(1), IMPORT_WINDOW)),
            "drop_import_undo" => {
                parts.imports.drop_undo(arg(0), arg(1), IMPORT_WINDOW);
                Value::Null
            }
            "import_undo_question" => {
                json!(parts
                    .imports
                    .undo_question(env, arg(0), arg(1), IMPORT_WINDOW))
            }
            "undo_last_import" => json!(parts.imports.undo(env, arg(0), arg(1), IMPORT_WINDOW)),
            "undo_last_import_anyway" => {
                json!(parts
                    .imports
                    .undo_anyway(env, arg(0), arg(1), IMPORT_WINDOW))
            }
            "delete_preview" => json!(delete::delete_preview(&delete_world, arg(0), arg(1))),
            "delete_device" => {
                let collapsed = arg(0).split_whitespace().collect::<Vec<_>>().join(" ");
                let shown = delete_world.shown_name(arg(1), &collapsed);
                let token = parts
                    .history
                    .begin_group(&format!("Deleted {shown}"), "modules", None);
                let answer = delete::delete_device(&delete_world, arg(0), arg(1));
                parts.history.end_group(&token);
                json!(answer)
            }
            "start_fresh" => match move_aside(env, arg(0), arg(1)) {
                Ok(Some(copy)) => json!(copy.display().to_string()),
                Ok(None) => json!(""),
                Err(error) => {
                    ::log::debug!(target: "system", "start fresh failed: {}: {error}", arg(0));
                    json!("")
                }
            },
            "delete_module_file" => {
                json!(delete::delete_module_file(&delete_world, arg(0), arg(1)))
            }
            _ => Value::Null,
        }
    }
}
