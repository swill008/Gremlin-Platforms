// SPDX-License-Identifier: GPL-3.0-only

//! `LibraryEnv` for the Library store, and `EnvOf` (the same over the shared store).

use super::*;

// ---- LibraryEnv --------------------------------------------------------------------

impl LibraryEnv for LibraryStore {
    /// `device_library._connected`.
    fn connected(&self) -> Vec<(String, String)> {
        let ctx = self.ctx();
        self.outside
            .live()
            .into_iter()
            .filter(|d| !d.live.is_virtual)
            .filter_map(|d| {
                let name = collapsed(&d.name);
                let guid = guid_text(&d.live.guid);
                let present = !guid.is_empty()
                    && (!kind_of(&ctx, &guid, &name).is_empty() || !guid_key(&guid).is_empty());
                present.then_some((name, guid))
            })
            .collect()
    }

    /// `device_library._modules`: each input module file here, built-in inputs too.
    fn set_up(&self) -> Vec<SetUp> {
        let ctx = self.ctx();
        modules::read_modules(&self.folder)
            .into_iter()
            .filter(|m| !m.is_output())
            .filter(|m| {
                let doc = self.read(&m.dir.join(MODULE_FILE));
                match doc.get("kind") {
                    None | Some(Value::Null) => true,
                    Some(v) => v.as_str() == Some("control.hardware"),
                }
            })
            .map(|m| {
                let built_in = module_is_built_in(&ctx, &m.bound_guid, &[&m.name, &m.slug]);
                // A folder only the Device Mapping Editor saved has no bound id in
                // module.json; the id is in its device.json (`folder_id`).
                let guid = if m.bound_guid.is_empty() {
                    m.folder_id
                } else {
                    m.bound_guid
                };
                SetUp {
                    name: m.name,
                    guid,
                    slug: m.slug,
                    built_in,
                }
            })
            .collect()
    }

    fn is_built_in_guid(&self, guid: &str) -> bool {
        StickPort::is_built_in_guid(self, guid)
    }

    /// `device_class.INTERNAL_INPUTS`, those `can("library_builtin")`.
    fn internal_inputs(&self) -> Vec<InternalInput> {
        [
            (UUID_KEYBOARD, "Keyboard", "keyboard"),
            (UUID_OSC, "OSC", "osc"),
            (UUID_LOGICAL_DEVICE, "Logical Device", "logical_device"),
        ]
        .into_iter()
        .map(|(guid, name, kind)| InternalInput {
            guid: guid.to_owned(),
            name: name.to_owned(),
            kind: kind.to_owned(),
        })
        .collect()
    }

    fn device_kind(&self, guid: &str, own_name: &str) -> String {
        kind_of(&self.ctx(), guid, own_name).to_owned()
    }

    fn alias(&self, guid: &str, default: &str) -> String {
        if guid.is_empty() {
            return default.to_owned();
        }
        self.outside.alias(guid, default)
    }

    fn set_alias(&self, guid: &str, name: &str) -> String {
        self.outside.set_alias(guid, name)
    }

    /// `device_library._remove_folder`'s removal: the folder whole, through the store.
    fn remove_device_folder(&self, name: &str, guid: &str) -> String {
        if name.is_empty() && guid.is_empty() {
            return String::new();
        }
        let dir = self.dir_for(name, guid);
        if !dir.is_dir() {
            return String::new();
        }
        // Found by its name, it can be the folder of another stick (10 S70).
        let held = modules::norm_id(&module_folders::dir_id(&dir));
        let own = if guid_key(guid).is_empty() {
            held.is_empty() || held.starts_with("name:")
        } else {
            held == modules::norm_id(&self.ctx().id_key(name, guid))
        };
        if !own {
            return String::new();
        }
        let failed = module_folders::delete(
            self.host.store(),
            &self.folder,
            &self.ctx(),
            name,
            guid,
            true,
            LIBRARY_WHO,
        );
        if failed.is_empty() {
            return String::new();
        }
        let shown = self.ctx().shown_name_of(name, guid);
        let shown = if shown.is_empty() {
            name.to_owned()
        } else {
            shown
        };
        format!(
            "{shown}'s folder couldn't be removed ({}), so nothing was removed from the Library.",
            failed.trim_end_matches('.')
        )
    }
}

/// `LibraryEnv` for the Library's folder, over the shared store (the Library host's `env`).
#[cfg(any(feature = "qt", test))]
pub(crate) struct EnvOf(pub(crate) Arc<LibraryStore>);

#[cfg(any(feature = "qt", test))]
impl LibraryEnv for EnvOf {
    fn connected(&self) -> Vec<(String, String)> {
        self.0.connected()
    }
    fn set_up(&self) -> Vec<SetUp> {
        self.0.set_up()
    }
    fn is_built_in_guid(&self, guid: &str) -> bool {
        LibraryEnv::is_built_in_guid(&*self.0, guid)
    }
    fn internal_inputs(&self) -> Vec<InternalInput> {
        self.0.internal_inputs()
    }
    fn device_kind(&self, guid: &str, own_name: &str) -> String {
        LibraryEnv::device_kind(&*self.0, guid, own_name)
    }
    fn alias(&self, guid: &str, default: &str) -> String {
        LibraryEnv::alias(&*self.0, guid, default)
    }
    fn set_alias(&self, guid: &str, name: &str) -> String {
        LibraryEnv::set_alias(&*self.0, guid, name)
    }
    fn remove_device_folder(&self, name: &str, guid: &str) -> String {
        self.0.remove_device_folder(name, guid)
    }
}

/// `registry.is_built_in_input(module)`: `device_class.can("library_builtin", module=m)`.
/// The bound id decides; with none, the module's name or its file-name form.
fn module_is_built_in(ctx: &DeviceContext, bound_guid: &str, names: &[&str]) -> bool {
    let key = guid_key(bound_guid);
    if !key.is_empty() {
        return is_input_kind(kind_of(ctx, &key, ""));
    }
    for name in names.iter().filter(|n| !n.is_empty()) {
        let plain = collapsed(name).to_lowercase();
        if matches!(plain.as_str(), "keyboard" | "osc" | "logical device") {
            return true;
        }
    }
    names.iter().any(|n| {
        matches!(
            modules::plain_slug(n).as_str(),
            "keyboard" | "osc" | "logical_device"
        )
    })
}
