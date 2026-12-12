// SPDX-License-Identifier: GPL-3.0-only

//! Stage J0 contract: the owner traits of the files the program writes (one writer per
//! file, D-RUST-J-HANDOVER). While the hybrid lives, each Python owner becomes a thin facade
//! over the Rust owner behind one of these traits (`gremlin_ui`, feature `pyext`); after
//! the switch the app context holds the same owners. The method lists are the calls the
//! Python facades and the J2 screen backends need; an owner adds inherent methods in its own
//! files, and a new trait method is a contract change for the lead
//! (claude/plans/rust-port-j0-contract.md).
//!
//! `Config` and `History` exist, so their traits are implemented here by delegation only.
//! The module store's trait is implemented by J1 group E (`app/src/store_host.rs`), as are
//! the Logical Device and OSC file traits (`core/src/logical_store.rs`,
//! `core/src/osc_files.rs`).

use std::path::{Path, PathBuf};

use serde_json::{Map, Value as Json};

use crate::config::{Config, PropertyType, Value};
use crate::error::Result;
use crate::history::{Entry, History};
use crate::osc_files::OscResult;

/// An open JSON document (a module file, a memento, OSC server settings), in file order.
pub type Doc = Map<String, Json>;

/// What every file owner has: a name for logs and the handover table, the files it alone
/// writes, and the flush the shutdown runs (01 S14-S19 order: after the threads stop).
pub trait FileOwner: Send + Sync {
    /// Short owner name ("config", "history", "module_store", "logical_store", "osc_files").
    fn owner_name(&self) -> &'static str;
    /// The files or folders only this owner writes.
    fn owned_paths(&self) -> Vec<PathBuf>;
    /// Writes everything pending now.
    fn flush(&self);
}

/// `configuration.json` (`gremlin.config.Configuration`; owner `core::config::Config`).
pub trait ConfigOwner: FileOwner {
    /// `Configuration().value(section, group, name)`.
    fn value(&self, section: &str, group: &str, name: &str) -> Result<Value>;
    /// `Configuration().set(section, group, name, value)`.
    fn set(&self, section: &str, group: &str, name: &str, value: Value) -> Result<()>;
    /// `Configuration().exists(section, group, name)`.
    fn exists(&self, section: &str, group: &str, name: &str) -> bool;
    /// `Configuration().data_type(section, group, name)`.
    fn data_type(&self, section: &str, group: &str, name: &str) -> Result<PropertyType>;
    /// `Configuration().sections()`: sorted names of the sections with exposed settings.
    fn sections(&self) -> Vec<String>;
    /// `Configuration().groups(section)`: sorted names of the groups with exposed settings.
    fn groups(&self, section: &str) -> Vec<String>;
    /// `Configuration().entries(section, group)`: sorted names of the exposed settings.
    fn entries(&self, section: &str, group: &str) -> Vec<String>;
    /// `Configuration().description(section, group, name)`.
    fn description(&self, section: &str, group: &str, name: &str) -> Result<String>;
    /// `Configuration().properties(section, group, name)`.
    fn properties(&self, section: &str, group: &str, name: &str) -> Result<Doc>;
}

impl FileOwner for Config {
    fn owner_name(&self) -> &'static str {
        "config"
    }

    fn owned_paths(&self) -> Vec<PathBuf> {
        vec![self.path().to_path_buf()]
    }

    fn flush(&self) {
        Config::flush(self);
    }
}

impl ConfigOwner for Config {
    fn value(&self, section: &str, group: &str, name: &str) -> Result<Value> {
        Config::value(self, section, group, name)
    }

    fn set(&self, section: &str, group: &str, name: &str, value: Value) -> Result<()> {
        Config::set(self, section, group, name, value)
    }

    fn exists(&self, section: &str, group: &str, name: &str) -> bool {
        Config::exists(self, section, group, name)
    }

    fn data_type(&self, section: &str, group: &str, name: &str) -> Result<PropertyType> {
        Config::data_type(self, section, group, name)
    }

    fn sections(&self) -> Vec<String> {
        Config::sections(self, true)
    }

    fn groups(&self, section: &str) -> Vec<String> {
        Config::groups(self, section, true)
    }

    fn entries(&self, section: &str, group: &str) -> Vec<String> {
        Config::entries(self, section, group, true)
    }

    fn description(&self, section: &str, group: &str, name: &str) -> Result<String> {
        Config::description(self, section, group, name)
    }

    fn properties(&self, section: &str, group: &str, name: &str) -> Result<Doc> {
        Config::properties(self, section, group, name)
    }
}

/// Tools › History (`gremlin.history`; owner `core::history::History::shared`).
pub trait HistoryOwner: FileOwner {
    /// `history.entries(area)`.
    fn entries(&self, area: Option<&str>) -> Vec<Entry>;
    /// `history.summary()`: what Clear History would delete, (entries, bytes).
    fn summary(&self) -> (u64, u64);
    /// `history.clear_all()`.
    fn clear_all(&self) -> (bool, String, u64, u64);
    /// `history.begin_group(title, area, extra)`: the group's token.
    fn begin_group(&self, title: &str, area: &str, extra: Option<Entry>) -> String;
    /// `history.end_group(token)`.
    fn end_group(&self, token: &str);
    /// `history.add_written_listener(callback)`.
    fn add_written_listener(&self, listener: Box<dyn Fn() + Send>);
    /// `history.add_cleared_listener(callback)`.
    fn add_cleared_listener(&self, listener: Box<dyn Fn() + Send>);
    /// `history.close()`: the last write, after the threads stop.
    fn close(&self);
}

impl FileOwner for History {
    fn owner_name(&self) -> &'static str {
        "history"
    }

    /// The History folder is named by the files port `History` was made with; the app
    /// context (group F) records it, so nothing is listed here.
    fn owned_paths(&self) -> Vec<PathBuf> {
        Vec::new()
    }

    fn flush(&self) {
        History::flush(self);
    }
}

impl HistoryOwner for History {
    fn entries(&self, area: Option<&str>) -> Vec<Entry> {
        History::entries(self, area)
    }

    fn summary(&self) -> (u64, u64) {
        History::summary(self)
    }

    fn clear_all(&self) -> (bool, String, u64, u64) {
        History::clear_all(self)
    }

    fn begin_group(&self, title: &str, area: &str, extra: Option<Entry>) -> String {
        History::begin_group(self, title, area, extra)
    }

    fn end_group(&self, token: &str) {
        History::end_group(self, token);
    }

    fn add_written_listener(&self, listener: Box<dyn Fn() + Send>) {
        History::add_written_listener(self, listener);
    }

    fn add_cleared_listener(&self, listener: Box<dyn Fn() + Send>) {
        History::add_cleared_listener(self, listener);
    }

    fn close(&self) {
        History::close(self);
    }
}

/// The module files (`gremlin.modules.store`; core `module_store::ModuleStore` plus the
/// app's hooks, J1 group E). Sends [`crate::notices::Topic::ModuleFilesChanged`], the only
/// owner that may.
pub trait ModuleStoreOwner: FileOwner {
    /// `store.read_path(path)`: the file's document; empty when missing or damaged.
    fn read_path(&self, path: &Path) -> Doc;
    /// `store.update_path(path, change, who, report=report)`: reads fresh, lets `change`
    /// edit, writes back unless it returns false. Ok(false): refused or nothing written.
    fn update_path(
        &self,
        path: &Path,
        change: &mut dyn FnMut(&mut Doc) -> bool,
        who: &str,
        report: bool,
    ) -> Result<bool>;
    /// `store.delete_path(path, who)`: deletes one file (a module file is kept by History
    /// once it is gone, 08 S12). A missing file is fine; an `Io` error is the OS error.
    fn delete_path(&self, path: &Path, who: &str) -> Result<()>;
    /// `store.delete(name, guid, pictures=, who=)`: deletes the device's module file, or with
    /// `pictures` its whole folder. The reason it failed, or "" (Python's own text).
    fn delete(&self, name: &str, guid: &str, pictures: bool, who: &str) -> String;
    /// `store.ensure_device_dir(name, guid)`: the device's folder, made when missing, with its
    /// `device.json` (id and shown name). An `Io` error is the OS error.
    fn ensure_device_dir(&self, name: &str, guid: &str) -> Result<PathBuf>;
    /// `store.sync_dir_name(name, guid)`: after a device scan or a names change the device's
    /// folder takes its shown name when it differs; a failure is logged and tried again at
    /// the next one. Main thread.
    fn sync_dir_name(&self, name: &str, guid: &str);
}

/// The Logical Device file (`gremlin.logical_device.LogicalDevice`; J1 group E,
/// `core/src/logical_store.rs`). Inputs are named by label; the store resolves identifiers.
/// Sends `LogicalDeviceModified` and `LogicalDeviceReloaded`.
pub trait LogicalStoreOwner: FileOwner {
    /// `memento()`: the whole state, for Undo.
    fn memento(&self) -> Doc;
    /// `restore(memo)`.
    fn restore(&self, memo: &Doc);
    /// `create_many(type, count, group, user_label)`: the new inputs' labels.
    fn create_many(&self, kind: &str, count: u32, group: &str, user_label: &str) -> Vec<String>;
    /// `set_user_label(label, text)`.
    fn set_user_label(&self, label: &str, text: &str) -> Result<()>;
    /// `delete(label)`.
    fn delete(&self, label: &str) -> Result<()>;
    /// `delete_group(name)`.
    fn delete_group(&self, name: &str);
    /// `place(label, group, before)`.
    fn place(&self, label: &str, group: &str, before: Option<&str>) -> Result<()>;
    /// `sort_within(key_name)`.
    fn sort_within(&self, key_name: &str);
    /// `sort_groups()`.
    fn sort_groups(&self);
}

/// What an owner without OSC's module file says to the calls that need it (J2-W3A rows owner).
const NOT_HELD: &str = "this owner does not hold OSC's module file";

/// OSC's own file (`gremlin.osc_device_file`; J1 group E, `core/src/osc_files.rs`,
/// RUST-OSC-FILE-WRITERS). Every writer calls the engine's `osc_file_changed` and sends the
/// matching notice (`OscServerSettingsChanged`, `OscFeedbackChanged`, `OscDeviceModified`).
pub trait OscFilesOwner: FileOwner {
    /// `read_server()`: defaults filled in.
    fn read_server(&self) -> OscResult<Doc>;
    /// `read_targets()`.
    fn read_targets(&self) -> OscResult<Vec<Doc>>;
    /// `read_feedback()`.
    fn read_feedback(&self) -> OscResult<Vec<Doc>>;
    /// `read_inputs()`.
    fn read_inputs(&self) -> OscResult<Vec<Doc>>;
    /// The feedback rows as the module file holds them, uncleaned (`store.read_path(path)
    /// .get(FEEDBACK_KEY)`, a copy; empty when it is not a list): the OSC page's Undo steps
    /// keep them as they are. Owners that do not hold OSC's module file refuse.
    fn stored_feedback(&self) -> OscResult<Vec<Json>> {
        Err(crate::osc_files::OscError::Hook(NOT_HELD.to_owned()))
    }
    /// `write_server(settings, who)`. Every method here is Err when a hook or the write
    /// failed, where Python raised (J1-E, user 2026-12-12).
    fn write_server(&self, settings: &Doc, who: &str) -> OscResult<bool>;
    /// `write_targets(targets, who)`.
    fn write_targets(&self, targets: &[Doc], who: &str) -> OscResult<bool>;
    /// `write_feedback(rows, who)`.
    fn write_feedback(&self, rows: &[Doc], who: &str) -> OscResult<bool>;
    /// `save_if_dirty(who)`: the address list.
    fn save_if_dirty(&self, who: &str) -> OscResult<bool>;
    /// `new_id()`.
    fn new_id(&self) -> OscResult<String>;
    /// `load()`'s first half: the module file as `store.read_path` reads it (empty when
    /// missing or damaged), with the "missing: defaults used" trace line when the file is not
    /// there. Owners that do not hold OSC's module file (the test fakes) refuse.
    fn load_doc(&self) -> OscResult<Doc> {
        Err(crate::osc_files::OscError::Hook(NOT_HELD.to_owned()))
    }
    /// `load()`'s trace lines once the rows read the document: one warning per unreadable
    /// input (also logged), the cleaned server values and the "loaded" line. `places` are the
    /// unreadable entries' places in the list.
    fn loaded(&self, _doc: &Doc, _places: &[usize], _warnings: &[String]) -> OscResult<()> {
        Err(crate::osc_files::OscError::Hook(NOT_HELD.to_owned()))
    }
    /// `osc_device_file.save(rows, who)`: the input rows into the file, keeping its other
    /// keys and the entries the last load couldn't read. False when a damaged file was
    /// refused. The caller marks its rows saved after a true.
    fn save_rows(&self, _rows: &crate::osc_files::SaveRows, _who: &str) -> OscResult<bool> {
        Err(crate::osc_files::OscError::Hook(NOT_HELD.to_owned()))
    }
    /// `osc_device_file.reloaded(warnings)`: OSC's rows were read again after the file was
    /// replaced (the notification for what couldn't be read, `oscDeviceReloaded`,
    /// `oscDeviceModified`, `oscServerSettingsChanged`, `oscFeedbackChanged`, then the engine).
    fn reloaded(&self, _warnings: &[String]) {}
    /// `ensure_companion_target(who)`: the Companion target, added (127.0.0.1:12321) when
    /// there is none (J2-W3A: the Feedback section and the OSC page ask the owner, as
    /// Python's `osc_device_file.ensure_companion_target` did).
    fn ensure_companion_target(&self, who: &str) -> OscResult<Doc> {
        let targets = self.read_targets()?;
        if let Some(found) = crate::osc_files::find_companion_target(&targets) {
            return Ok(found);
        }
        let mut target = Doc::new();
        target.insert("id".into(), Json::String(self.new_id()?));
        target.insert(
            "name".into(),
            Json::String(crate::osc_files::COMPANION_TARGET.into()),
        );
        target.insert(
            "host".into(),
            Json::String(crate::osc_files::COMPANION_HOST.into()),
        );
        target.insert("port".into(), Json::from(crate::osc_files::COMPANION_PORT));
        let mut all = targets;
        all.push(target.clone());
        self.write_targets(&all, who)?;
        Ok(crate::osc_files::find_companion_target(&self.read_targets()?).unwrap_or(target))
    }
}

#[cfg(test)]
mod contract_tests {
    use std::sync::Arc;

    use super::*;
    use crate::clock::VirtualClock;

    #[test]
    fn config_is_its_file_owner() {
        let dir = std::env::temp_dir().join("gremlin-owners-contract");
        let config = Config::open(
            dir.join("configuration.json"),
            Arc::new(VirtualClock::starting_now()),
        );
        let owner: &dyn ConfigOwner = &config;
        assert_eq!(owner.owner_name(), "config");
        assert_eq!(owner.owned_paths(), vec![dir.join("configuration.json")]);
        assert!(!owner.exists("no", "such", "entry"));
    }
}
