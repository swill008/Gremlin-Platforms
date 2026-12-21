// SPDX-License-Identifier: GPL-3.0-only

//! The Logical Device's own module file (`gremlin/logical_device_file.py`, D-04-LD-FILE; J1
//! group E): the one owner that writes it. The layout (controls and groups) lives under
//! "logical-device" in `<modules>/Logical Device/module.json`; every other key of the file is
//! left as it is. Writes go through the module store ([`ModuleStoreOwner::update_path`]), so
//! module-file History records them (08 S4, S46). A version 14 profile's own rows are not
//! read (D-04-LD-NOLEGACY).
//!
//! The editing rows (`gremlin.logical_device.LogicalRows`: live inputs with values the Run
//! reads) are not this owner's: they are runtime state, see the J1-E report and the page 14
//! block. The notices that follow a reload go out here, through the [`NoticeHub`].

use std::path::PathBuf;
use std::sync::Arc;

use serde_json::{Map, Value as Json};

use crate::history_modules::truthy;
use crate::notices::{Notice, NoticeHub, Origin, Topic};
use crate::osc_files::{value_str, OscError, OscResult};
use crate::owners::{Doc, FileOwner, ModuleStoreOwner};
use crate::pytext;

pub const KEY: &str = "logical-device";
pub const WHO: &str = "Logical Device";

/// What the owner reaches the program for.
pub trait LogicalFileHooks: Send + Sync {
    /// `path()`: the module file in the Logical Device's folder (it may not exist yet).
    fn path(&self) -> OscResult<PathBuf>;
    /// `_write_path()`: `path()`, its folder made first (with its `device.json`).
    fn write_path(&self) -> OscResult<PathBuf>;
}

/// `_clean(layout, every_control)`: a layout with a controls list and a groups list,
/// whatever was read. `every_control` keeps controls that aren't objects too (for loading:
/// the rows skip and keep them, AD1).
pub fn clean_layout(layout: Option<&Json>, every_control: bool) -> Doc {
    let empty = Map::new();
    let layout = match layout {
        Some(Json::Object(m)) => m,
        _ => &empty,
    };
    let controls: Vec<Json> = match layout.get("controls") {
        Some(Json::Array(items)) => items
            .iter()
            .filter(|c| every_control || c.is_object())
            .cloned()
            .collect(),
        _ => Vec::new(),
    };
    let groups: Vec<Json> = match layout.get("groups") {
        Some(Json::Array(items)) => items
            .iter()
            .filter(|g| !pytext::strip(&text_of_group(g)).is_empty())
            .map(|g| Json::String(value_str(g)))
            .collect(),
        _ => Vec::new(),
    };
    let mut out = Map::new();
    out.insert("controls".into(), Json::Array(controls));
    out.insert("groups".into(), Json::Array(groups));
    out
}

/// `str(g or "")`.
fn text_of_group(g: &Json) -> String {
    if truthy(Some(g)) {
        value_str(g)
    } else {
        String::new()
    }
}

/// `_with_unreadable(layout, rows)`: the controls the rows couldn't read put back in their
/// places (AD1), so a Save never drops a row of the file.
pub fn with_unreadable(layout: &Doc, unreadable: &[(usize, Json)]) -> Doc {
    let mut controls: Vec<Json> = match layout.get("controls") {
        Some(Json::Array(items)) => items.clone(),
        _ => Vec::new(),
    };
    let mut kept: Vec<&(usize, Json)> = unreadable.iter().collect();
    kept.sort_by_key(|pair| pair.0);
    for (index, entry) in kept {
        controls.insert((*index).min(controls.len()), entry.clone());
    }
    let mut out = layout.clone();
    out.insert("controls".into(), Json::Array(controls));
    out
}

/// `_identity()` merged into the document where missing: what makes it the Logical Device's
/// module file for the Library and Import.
fn put_identity(doc: &mut Doc) {
    let guid = crate::event::UUID_LOGICAL_DEVICE.to_uppercase();
    for (key, value) in [
        ("kind", "control.hardware"),
        ("device", WHO),
        ("direction", "source"),
        ("boundName", WHO),
        ("boundGuidLocal", guid.as_str()),
    ] {
        if !truthy(doc.get(key)) {
            doc.insert(key.into(), Json::String(value.to_owned()));
        }
    }
}

/// The Logical Device file's owner.
pub struct LogicalFile {
    store: Arc<dyn ModuleStoreOwner>,
    hub: Arc<dyn NoticeHub>,
    hooks: Arc<dyn LogicalFileHooks>,
}

impl LogicalFile {
    pub fn new(
        store: Arc<dyn ModuleStoreOwner>,
        hub: Arc<dyn NoticeHub>,
        hooks: Arc<dyn LogicalFileHooks>,
    ) -> Self {
        Self { store, hub, hooks }
    }

    /// `save(rows, who)`'s file edit: the layout (`to_dict` cleaned, the controls the last
    /// load couldn't read put back) into the file, keeping its other keys. False when a
    /// damaged file was refused (said in the error dialog by the store).
    pub fn save_rows(
        &self,
        to_dict: &Json,
        unreadable: &[(usize, Json)],
        who: &str,
    ) -> OscResult<bool> {
        let layout = with_unreadable(&clean_layout(Some(to_dict), false), unreadable);
        let path = self.hooks.write_path()?;
        let mut change = |doc: &mut Doc| -> bool {
            put_identity(doc);
            doc.insert(KEY.to_owned(), Json::Object(layout.clone()));
            true
        };
        self.store
            .update_path(
                &path,
                &mut change,
                if who.is_empty() { WHO } else { who },
                true,
            )
            .map_err(|e| {
                // Plain words on screen (it shows in the Save's "not written" line), Windows'
                // full text in the log (question 22 a).
                log::info!(target: "system", "The Logical Device's file couldn't be saved: {e}");
                OscError::Hook(match &e {
                    crate::error::GremlinError::Io { source, .. } => {
                        crate::os_errors::plain_reason(source).into_owned()
                    }
                    other => other.to_string(),
                })
            })
    }

    /// `store._reload_logical_device` after the file was read again: the notification for
    /// the controls that couldn't be read, then the two notices (the Logical page drops its
    /// Undo steps and redraws).
    pub fn reloaded(&self, warnings: &[String]) {
        if !warnings.is_empty() {
            self.hub.send(
                Notice::ShowNotification {
                    title: WHO.to_owned(),
                    text: warnings.join("\n"),
                },
                Origin::Rust,
            );
        }
        for topic in [Topic::LogicalDeviceReloaded, Topic::LogicalDeviceModified] {
            self.hub.send(Notice::Plain(topic), Origin::Rust);
        }
    }

    /// The path the owner writes.
    pub fn path(&self) -> OscResult<PathBuf> {
        self.hooks.path()
    }

    /// `load()`'s read (`_read_raw`): why the file can't be read (`store.damage_of`), else
    /// its layout with every control kept (`_clean(..., every_control=True)`); a missing file
    /// is an empty layout. The rows' owner (`core::logical_device`) loads it.
    pub fn read_layout_raw(&self) -> OscResult<Result<Doc, String>> {
        let path = self.hooks.path()?;
        let reason = crate::module_file_io::damage_reason(&path);
        if !reason.is_empty() {
            return Ok(Err(reason));
        }
        let doc = self.store.read_path(&path);
        Ok(Ok(clean_layout(doc.get(KEY), true)))
    }
}

impl FileOwner for LogicalFile {
    fn owner_name(&self) -> &'static str {
        "logical_store"
    }

    fn owned_paths(&self) -> Vec<PathBuf> {
        self.hooks.path().into_iter().collect()
    }

    /// Every write is made when it is asked for: nothing is pending.
    fn flush(&self) {}
}

#[cfg(test)]
mod tests;
