// SPDX-License-Identifier: GPL-3.0-only

//! The program plugins' port (15 S1-S10, S16, S18): what the Plugins window
//! (`PluginsModel`) and a plugin's own window (`PluginBridge`) ask of the program. Qt-free:
//! the app's plugin host implements [`PluginsPort`] and installs it before any QML loads;
//! the two Qt types only read it, so every rule is tested without Qt.
//!
//! The program tells the live Qt objects what changed through [`tell`]; each object listens
//! with [`listen`] and is dropped from the list once it is gone.

use std::sync::{Arc, Mutex, RwLock};

use gremlin_core::sync::lock;

/// One row of the Plugins window (CONTRACT section 5, `PluginsModel`'s roles).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PluginRow {
    pub id: String,
    pub name: String,
    pub version: String,
    pub maker: String,
    pub description: String,
    /// What it can do, one sentence per line.
    pub can: String,
    /// Which files it reads, one per line.
    pub reads: String,
    /// Which files it may change, one per line (the manifest's `writes`).
    pub writes: String,
    pub folder: String,
    pub dll_file: String,
    pub sha256: String,
    pub shipped: bool,
    /// `on`, `off`, `needsUpdate`, `failed` or `notAnswering`.
    pub state: String,
    pub note: String,
}

/// What a plugin's window shows of its plugin.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PluginInfo {
    pub name: String,
    pub version: String,
}

/// One plugin notice (15 S4, gripe list 2 item 14): a line a plugin asked the program to show
/// in the main window's footer and in Health's Plugins part, until it is dismissed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PluginNotice {
    pub id: u64,
    pub plugin_id: String,
    pub plugin_name: String,
    /// `info` or `warning`.
    pub level: String,
    pub text: String,
}

/// The notices as JSON for QML: `[{id, pluginId, plugin, level, text}]`, oldest first.
pub fn notices_json(notices: &[PluginNotice]) -> String {
    let rows: Vec<serde_json::Value> = notices
        .iter()
        .map(|n| {
            serde_json::json!({
                "id": n.id,
                "pluginId": n.plugin_id,
                "plugin": n.plugin_name,
                "level": n.level,
                "text": n.text,
            })
        })
        .collect();
    serde_json::Value::Array(rows).to_string()
}

/// `{ok, text}` for `plugin.openPath`: opens an existing folder with `open`; a path that is
/// empty, missing or a file is refused with a sentence and `open` is not called.
pub fn open_existing(path: &str, open: impl FnOnce(&std::path::Path)) -> String {
    let given = path.trim();
    let folder = std::path::Path::new(given);
    let answer = if given.is_empty() {
        (false, "There is no folder to open.".to_owned())
    } else if !folder.is_dir() {
        (false, format!("The folder {given} does not exist."))
    } else {
        open(folder);
        (true, String::new())
    };
    serde_json::json!({"ok": answer.0, "text": answer.1}).to_string()
}

/// Where an answer to a plugin call goes: the reply JSON (CONTRACT section 2), on any thread.
pub type Answer = Box<dyn FnOnce(String) + Send>;

/// What the plugins' Qt objects ask of the program.
pub trait PluginsPort: Send + Sync {
    // ---- the Plugins window ----------------------------------------------------------
    /// Every plugin found, sorted by name.
    fn rows(&self) -> Vec<PluginRow>;
    /// The crash notice ("... was turned off ..."), empty when none.
    fn notice(&self) -> String;
    /// The profile runs: nothing may change it (04 S49).
    fn profile_running(&self) -> bool;
    /// Looks in the plugins folders again.
    fn refresh(&self);
    /// `{name, maker, version, dllPath}` for the turn-on question (15 S5).
    fn turn_on_question(&self, id: &str) -> String;
    /// `{ok, text}`.
    fn turn_on(&self, id: &str) -> String;
    fn turn_off(&self, id: &str);
    /// `{ok, text}`: the plugin's folder goes to the Recycle Bin.
    fn remove(&self, id: &str) -> String;
    fn open_plugins_folder(&self);
    /// `{ok, text}`: opens the plugin's window; a QML error names its file and line.
    fn open(&self, id: &str) -> String;
    /// `[{id, name}]`: the plugins that are on, for the Plugins menu.
    fn enabled_list(&self) -> String;

    // ---- a plugin's window -----------------------------------------------------------
    fn info(&self, id: &str) -> Option<PluginInfo>;
    /// Queues one call to the plugin; `answer` gets the reply (or the timeout reply).
    fn call(&self, id: &str, request_id: u64, method: &str, args_json: &str, answer: Answer);
    /// True while a call of this plugin waits for its answer.
    fn busy(&self, id: &str) -> bool;
    /// A queued call nobody waits for any more (the control API gave up on it) is dropped
    /// unsent; one that started already runs on.
    fn cancel_call(&self, id: &str, request_id: u64);
    fn preview_bindings(&self, id: &str, request_json: &str) -> String;
    fn add_bindings(&self, id: &str, request_json: &str) -> String;
    fn undo(&self, id: &str) -> String;
    fn can_undo(&self, id: &str) -> bool;
    /// `{"current", "all"}`.
    fn modes(&self) -> String;
    /// `[{"id", "buttons", "axes", "hats"}]`.
    fn vjoy_devices(&self) -> String;
    /// The bindings of the open profile linked to this plugin.
    fn linked_bindings(&self, id: &str) -> String;
    fn open_data_folder(&self, id: &str);
    /// Opens the plugin's own folder (Open Plugin's Folder in the Plugins window, G8).
    fn open_folder(&self, id: &str);
    /// G7: follows a heard control (`{device, kind, id, direction?}`) through the open
    /// profile's `mode` ("" = its first mode) to the vJoy inputs it sends to:
    /// `{"targets": [{"vjoy", "kind", "id"}]}`.
    fn control_targets(&self, control_json: &str, mode: &str) -> String;
    /// G8: `{"bindings": [{"device", "input", "mode", "bindingIndex"}]}` of the open profile's
    /// bindings that carry this command (the plugin's link).
    fn find_uses(&self, command: &str) -> String;
    /// G8: shows one binding of `find_uses` in the open profile (notice `GoToBinding`).
    fn go_to_binding(&self, json: &str);
    /// G8: removes the bindings linked to `command` from the open profile, with Undo:
    /// `{ok, text, removed}`.
    fn remove_bindings(&self, id: &str, command: &str) -> String;
    /// `[{"guid", "name", "vid", "pid", "plugged"}]`: the devices the program knows.
    fn devices(&self) -> String;
    /// S24: facts about the profile's other modes, other profiles and Library configurations
    /// for one stick (`vidPid` is `VVVVPPPP`, 8 hex digits).
    fn control_facts(&self, vid_pid: &str) -> String;
    /// S47: what feeds each vJoy output of the open profile: `{ok, building, outputs: [{vjoy,
    /// kind, id, feeds: [{device, deviceName, vid, pid, plugged, kind, id, label, mode}]}]}`.
    fn vjoy_feeds(&self) -> String;
    /// S27: writes a plan `{files: [{path, bytes_b64, expectHash}], label}` into the plugin's
    /// declared folders, with a backup; `answer` gets `{ok, backup, error?}` when done. The
    /// file work never runs on the caller's (window) thread (M8).
    fn apply_files(&self, id: &str, plan_json: &str, answer: Answer);
    /// S27: puts the last written files back from their backup; `answer` gets `{ok, text}`
    /// when done, off the caller's thread (M8).
    fn undo_files(&self, id: &str, answer: Answer);
    /// The shown name of a device (`controlPressed`'s `deviceName`).
    fn device_name(&self, guid: &str) -> String;
    /// The vJoy number of a device that is a vJoy device, else None.
    fn vjoy_number(&self, guid: &str) -> Option<u32>;
    /// The vendor and product number of a device (`controlPressed`'s `vid`, `pid`), None when
    /// the device is not known or has none (a key, a mouse).
    fn device_ids(&self, guid: &str) -> Option<(u16, u16)>;

    // ---- gripe list 2 items 2 and 14 (defaults keep an older port compiling) ---------
    /// `{ok, text}`: opens an existing folder in Explorer (`plugin.openPath`); use
    /// [`open_existing`] so a missing path is refused the same way everywhere.
    fn open_path(&self, _path: &str) -> String {
        serde_json::json!({"ok": false, "text": "The plugins are not available."}).to_string()
    }
    /// True when `path` is an existing folder (`plugin.pathExists`).
    fn path_exists(&self, path: &str) -> bool {
        !path.trim().is_empty() && std::path::Path::new(path.trim()).is_dir()
    }
    /// The notices not yet dismissed, oldest first.
    fn notices(&self) -> Vec<PluginNotice> {
        Vec::new()
    }
    /// Dismisses one notice (`NoticesChanged` follows).
    fn dismiss_notice(&self, _id: u64) {}
}

static PORT: RwLock<Option<Arc<dyn PluginsPort>>> = RwLock::new(None);

/// Installs the program's plugin host; replaces an earlier one.
pub fn install(port: Arc<dyn PluginsPort>) {
    *PORT
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(port);
}

/// The installed port, None before [`install`].
pub fn port() -> Option<Arc<dyn PluginsPort>> {
    PORT.read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

/// What changed, told to every live Qt object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortEvent {
    /// The list, a state or the notice changed.
    Changed,
    /// The open profile changed (or another one opened).
    ProfileChanged,
    /// The profile started or stopped running.
    RunningChanged,
    /// A plugin's Undo became possible or not.
    UndoChanged,
    /// A plugin notice was added or dismissed.
    NoticesChanged,
}

/// A listener: false when its object is gone (it is then dropped).
pub type Listener = Box<dyn Fn(PortEvent) -> bool + Send + Sync>;

static LISTENERS: Mutex<Vec<Listener>> = Mutex::new(Vec::new());

/// Adds a listener.
pub fn listen(listener: Listener) {
    lock(&LISTENERS).push(listener);
}

/// Tells every listener (any thread; each listener only queues to its own thread).
pub fn tell(event: PortEvent) {
    lock(&LISTENERS).retain(|listener| listener(event));
}

/// Whether an action pane has edits not yet applied (05 S31-S34): a plugin's change of the
/// open profile waits until they are applied or discarded. The binding pages install it.
pub type PaneCheck = Arc<dyn Fn() -> bool + Send + Sync>;

static PANE_CHECK: RwLock<Option<PaneCheck>> = RwLock::new(None);

/// Installs the pages' check; replaces an earlier one.
pub fn install_pane_check(check: PaneCheck) {
    *PANE_CHECK
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(check);
}

/// True when an action pane has edits not yet applied (false before a check is installed).
pub fn pane_has_changes() -> bool {
    let check = PANE_CHECK
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    check.is_some_and(|c| c())
}

#[cfg(test)]
mod notice_tests {
    use super::*;

    /// Gripe list 2 item 2: `plugin.openPath` opens an existing folder and refuses a missing
    /// one without opening anything. Fails on the old code: there was no `open_existing`
    /// (and no `openPath` call at all).
    #[test]
    fn open_path_opens_only_an_existing_folder() {
        let dir = std::env::temp_dir();
        let mut opened = Vec::new();
        let ok = open_existing(&dir.to_string_lossy(), |p| opened.push(p.to_path_buf()));
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&ok).unwrap()["ok"],
            true
        );
        assert_eq!(opened, vec![dir.clone()]);

        let missing = dir.join("no-such-folder-for-plugin-open-path-test");
        let mut called = false;
        let no = open_existing(&missing.to_string_lossy(), |_| called = true);
        let no: serde_json::Value = serde_json::from_str(&no).unwrap();
        assert_eq!(no["ok"], false);
        assert!(no["text"].as_str().unwrap().contains("does not exist"));
        assert!(!called, "a missing folder must not be opened");

        let empty = open_existing("  ", |_| called = true);
        assert!(empty.contains("\"ok\":false"));
        assert!(!called);
    }

    /// Item 14: the notices reach QML as `[{id, pluginId, plugin, level, text}]`. Fails on the
    /// old code: there was no `PluginNotice` or `notices_json`.
    #[test]
    fn notices_reach_qml_as_json() {
        let json = notices_json(&[PluginNotice {
            id: 4,
            plugin_id: "elite".into(),
            plugin_name: "Elite Dangerous".into(),
            level: "warning".into(),
            text: "A stick is missing".into(),
        }]);
        let rows: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(rows[0]["id"], 4);
        assert_eq!(rows[0]["plugin"], "Elite Dangerous");
        assert_eq!(rows[0]["text"], "A stick is missing");
        assert_eq!(notices_json(&[]), "[]");
    }
}
