// SPDX-License-Identifier: GPL-3.0-only
//! Starting the plugin and its settings: `start`, the data folder, the settings calls.

use super::{err, text_arg, Plugin, PluginError, Res};
use crate::game_folder;
use crate::settings::{self, Ctx};
use crate::{snapshots, INTERFACE_VERSION};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

impl Plugin {
    pub(super) fn start(&mut self, args: &Value) -> Res {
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
    pub(super) fn note_plan(&self, plan: &Value) {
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

    pub(super) fn settings_reply(&self) -> Res {
        let ctx = self.ctx()?;
        Ok(settings::settings_reply(&ctx, &*self.machine))
    }

    pub(super) fn set_settings(&self, args: &Value) -> Res {
        let ctx = self.ctx()?;
        settings::apply_settings(&ctx, args)?;
        Ok(settings::settings_reply(&ctx, &*self.machine))
    }

    /// `save_settings {watch?, lastTab?}`: keeps those two and nothing else is reloaded
    /// (the settings code is `settings::save_settings`).
    pub(super) fn save_settings(&self, args: &Value) -> Res {
        let ctx = self.ctx()?;
        let out = settings::save_settings(&ctx, args)?;
        let reply = json!(out);
        Ok(if reply.is_null() { json!({}) } else { reply })
    }
}
