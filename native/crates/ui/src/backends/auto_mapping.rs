// SPDX-License-Identifier: GPL-3.0-only

//! J2-W1A: the Auto Mapping Tool lists' Rust backend (08 S90), the
//! [`AutoMappingBackend`] over the module owner. It ports `gremlin/modules/auto_mapping_tool.py`
//! `input_modules` and `output_modules` (the rows the two lists show) and replaces
//! `rust_install._AutoMappingToolBackend`:
//!
//! - **input modules**: every input module that claims at least one axis, button or hat; two
//!   modules are one device when their shown names match (case and spacing ignored) or their
//!   ids match (braces, dashes and case ignored), and that is transitive; of each group the
//!   module whose folder is the device's own folder is kept, else the first; sorted by name
//!   (Python's `lower()`, stable);
//! - **output modules**: the vJoy output modules in vJoy number order, and every other vJoy
//!   device the driver lists as "vJoy N (no output module)", so none is missing (03 S119).
//!
//! The registry (the module files, the claims) and the module store's folder lookup are the
//! [`ModuleRegistry`] port: the app implements it over `gremlin_core::modules` and the store
//! (group E); the tests use fakes. The lists re-read on four notices, three of them hub
//! topics ([`follow`]); the fourth, the device change event, is the app's event handler's
//! (group C): it calls [`AutoMappingSink::changed`].

use std::path::PathBuf;
use std::sync::Arc;

use gremlin_core::modules::Module;
use gremlin_core::notices::{Delivery, Handler, NoticeHub, SubscriptionId, Topic};
use gremlin_core::pytext;

use crate::auto_mapping_tool_window::{AutoMappingBackend, Kind, RawRow};

/// The module owner's side (`gremlin.modules.registry`, `output`, `store`).
pub trait ModuleRegistry: Send + Sync {
    /// `registry.inputs()`: the input modules, in the registry's order. `Err` is the text of
    /// the exception the read raised (`Type: text`).
    fn inputs(&self) -> Result<Vec<Module>, String>;
    /// `store.device_dir(name, guid)`: the device's own folder.
    fn device_dir(&self, name: &str, guid: &str) -> PathBuf;
    /// `output.vjoy_modules()`: the vJoy output modules by vJoy number, read fresh.
    fn vjoy_modules(&self) -> Result<Vec<(u32, Module)>, String>;
    /// The vJoy devices the device list has, (vJoy number, device id), also those with no
    /// output module (03 S119). Default: none, so only the modules show.
    fn listed_vjoy(&self) -> Vec<(u32, String)> {
        Vec::new()
    }
    /// Whether the module's device is plugged in (its bound id or folder id is in the live
    /// device list); a module with no id (Keyboard, OSC) is built in and counts as plugged in.
    fn connected(&self, module: &Module) -> bool;
}

/// What a list row's name ends in when its device is not plugged in (D-OFFLINE-EDIT).
const NOT_CONNECTED: &str = " (Not connected)";

/// What a vJoy device with no output module is called in the list (03 S119).
pub fn no_module_name(vjoy_id: u32) -> String {
    format!("vJoy {vjoy_id} (no output module)")
}

/// The list's stand-in for a vJoy with no output module: no folder, so the mapper knows to make
/// the module when a run needs it ([`Module::dir`] empty).
fn no_module(vjoy_id: u32, guid: &str) -> Module {
    Module {
        slug: format!("vjoy-{vjoy_id}-no-module"),
        dir: PathBuf::new(),
        name: no_module_name(vjoy_id),
        bound_guid: guid.to_owned(),
        direction: gremlin_core::modules::Direction::Dest,
        claim: gremlin_core::modules::Claim::default(),
        calibration: std::collections::BTreeMap::new(),
        folder_id: String::new(),
    }
}

/// One module as `_row` makes it, with the fields the lists and the collapse use.
struct Row {
    name: String,
    slug: String,
    dir: PathBuf,
    /// `_norm_guid(module.bound_guid)`.
    guid: String,
    vjoy_id: i64,
    /// The module as read (the mapper reads its claim and file).
    module: Module,
}

/// `_norm_guid`: `str(value or "").strip().strip("{}")`.
fn norm_guid(value: &str) -> String {
    pytext::strip(value)
        .trim_matches(|c| c == '{' || c == '}')
        .to_owned()
}

/// `ids.guid_key`: lower case, no braces or dashes.
fn guid_key(value: &str) -> String {
    pytext::lower(&norm_guid(value).replace('-', ""))
}

/// `_display_key`: case folded, white space collapsed (`str.split()` on Python's white space).
fn display_key(name: &str) -> String {
    pytext::casefold(name)
        .split(pytext::is_space)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn row_of(module: &Module, vjoy_id: u32) -> Row {
    Row {
        name: module.name.clone(),
        slug: module.slug.clone(),
        dir: module.dir.clone(),
        guid: norm_guid(&module.bound_guid),
        vjoy_id: i64::from(vjoy_id),
        module: module.clone(),
    }
}

fn raw_of(row: &Row) -> RawRow {
    RawRow {
        name: row.name.clone(),
        slug: row.slug.clone(),
        guid: Some(row.guid.clone()),
        vjoy_id: Some(row.vjoy_id),
    }
}

/// `_same_device`: the same shown name, or the same id.
fn same_device(left: &Row, right: &Row) -> bool {
    let name = display_key(&left.name);
    if !name.is_empty() && name == display_key(&right.name) {
        return true;
    }
    let guid = guid_key(&left.guid);
    !guid.is_empty() && guid == guid_key(&right.guid)
}

/// The Auto Mapping Tool lists' backend.
pub struct RustAutoMappingBackend {
    registry: Arc<dyn ModuleRegistry>,
}

impl RustAutoMappingBackend {
    pub fn new(registry: Arc<dyn ModuleRegistry>) -> Self {
        Self { registry }
    }

    /// `_choose_input`: the folder that is the device's own, else the first of the group.
    fn choose(&self, group: &[usize], rows: &[Row]) -> usize {
        for &index in group {
            let row = &rows[index];
            if row.dir == self.registry.device_dir(&row.name, &row.guid) {
                return index;
            }
        }
        group[0]
    }

    /// `_collapse_inputs`: one row per device, sorted by name.
    fn collapse(&self, rows: Vec<Row>) -> Vec<Row> {
        let mut parent: Vec<usize> = (0..rows.len()).collect();
        fn find(parent: &mut [usize], mut index: usize) -> usize {
            while parent[index] != index {
                parent[index] = parent[parent[index]];
                index = parent[index];
            }
            index
        }
        for left in 0..rows.len() {
            for right in left + 1..rows.len() {
                if same_device(&rows[left], &rows[right]) {
                    let root_left = find(&mut parent, left);
                    let root_right = find(&mut parent, right);
                    if root_left != root_right {
                        parent[root_right] = root_left;
                    }
                }
            }
        }
        // Groups in the order their first member appears (a dict keyed by root).
        let mut order: Vec<usize> = Vec::new();
        let mut groups: Vec<Vec<usize>> = Vec::new();
        for index in 0..rows.len() {
            let root = find(&mut parent, index);
            match order.iter().position(|r| *r == root) {
                Some(place) => groups[place].push(index),
                None => {
                    order.push(root);
                    groups.push(vec![index]);
                }
            }
        }
        let mut kept: Vec<usize> = groups
            .iter()
            .map(|group| self.choose(group, &rows))
            .collect();
        kept.sort_by_cached_key(|&index| pytext::lower(&rows[index].name));
        let mut slots: Vec<Option<Row>> = rows.into_iter().map(Some).collect();
        kept.into_iter().filter_map(|i| slots[i].take()).collect()
    }
}

impl RustAutoMappingBackend {
    /// `auto_mapping_tool.input_modules()` with the whole module (its claim, folder and bound
    /// id): the rows [`AutoMappingBackend::modules`] shows, one per device, sorted by name.
    ///
    /// # Errors
    /// The text of the exception the registry's read raised.
    pub fn input_module_rows(&self) -> Result<Vec<Module>, String> {
        Ok(self
            .collapse(self.input_rows()?)
            .into_iter()
            .map(|row| row.module)
            .collect())
    }

    /// `auto_mapping_tool.output_modules()` with the whole module: the vJoy output modules by
    /// vJoy number, and a stand-in (empty [`Module::dir`]) for each listed vJoy with none
    /// (03 S119).
    ///
    /// # Errors
    /// The text of the exception the output module's read raised.
    pub fn output_module_rows(&self) -> Result<Vec<(u32, Module)>, String> {
        let mut found = self.registry.vjoy_modules()?;
        for (id, guid) in self.registry.listed_vjoy() {
            if id != 0 && !found.iter().any(|(have, _)| *have == id) {
                found.push((id, no_module(id, &guid)));
            }
        }
        found.sort_by_key(|(id, _)| *id);
        Ok(found)
    }

    /// The input modules that claim at least one axis, button or hat.
    fn input_rows(&self) -> Result<Vec<Row>, String> {
        Ok(self
            .registry
            .inputs()?
            .iter()
            .filter(|m| {
                !m.claim.axes.is_empty() || !m.claim.buttons.is_empty() || !m.claim.hats.is_empty()
            })
            .map(|m| row_of(m, 0))
            .collect())
    }
}

impl AutoMappingBackend for RustAutoMappingBackend {
    fn modules(&self, kind: Kind) -> Result<Vec<RawRow>, String> {
        match kind {
            Kind::Input => {
                let rows = self.input_rows()?;
                Ok(self
                    .collapse(rows)
                    .iter()
                    .map(|row| {
                        let mut raw = raw_of(row);
                        if !self.registry.connected(&row.module) {
                            raw.name.push_str(NOT_CONNECTED);
                        }
                        raw
                    })
                    .collect())
            }
            Kind::Output => {
                Ok(self
                    .output_module_rows()?
                    .iter()
                    .map(|(id, module)| raw_of(&row_of(module, *id)))
                    .collect())
            }
        }
    }
}

/// What the lists' models hear (the Qt side: `auto_mapping_tool_modules::changed`).
pub trait AutoMappingSink: Send + Sync {
    /// One of the notices came: every live list reads again.
    fn changed(&self);
}

/// Subscribes the lists to the hub's three notices (`profileChanged`, `configChanged`,
/// `moduleFilesChanged`; Python connected plain function slots, called at once on the main
/// thread). The device change event is not a hub topic: the app's event handler calls
/// [`AutoMappingSink::changed`] itself. Returns the subscriptions, for
/// [`NoticeHub::unsubscribe`].
pub fn follow(hub: &dyn NoticeHub, sink: Arc<dyn AutoMappingSink>) -> Vec<SubscriptionId> {
    [
        Topic::ProfileChanged,
        Topic::ConfigChanged,
        Topic::ModuleFilesChanged,
    ]
    .into_iter()
    .map(|topic| {
        let sink = sink.clone();
        let handler: Handler = Arc::new(move |_| sink.changed());
        hub.subscribe(topic, Delivery::Auto, handler)
    })
    .collect()
}

/// The Qt side of [`AutoMappingSink`]: the lists' entry point.
#[cfg(feature = "qt_base")]
pub struct QtAutoMappingSink;

#[cfg(feature = "qt_base")]
impl AutoMappingSink for QtAutoMappingSink {
    fn changed(&self) {
        crate::auto_mapping_tool_modules::changed();
    }
}

/// Installs the Rust backend as the lists' (replaces any earlier one) and follows the hub for
/// the models; the app calls it once at start-up, before any QML loads. The returned sink is
/// for the device change event.
#[cfg(feature = "qt_base")]
pub fn install(
    backend: RustAutoMappingBackend,
    hub: &dyn NoticeHub,
) -> (Vec<SubscriptionId>, Arc<dyn AutoMappingSink>) {
    crate::auto_mapping_tool_window::set_backend(Arc::new(backend));
    let sink: Arc<dyn AutoMappingSink> = Arc::new(QtAutoMappingSink);
    (follow(hub, sink.clone()), sink)
}

#[cfg(test)]
mod tests;
