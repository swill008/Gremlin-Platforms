// SPDX-License-Identifier: GPL-3.0-only

//! The program plugins' host (15 S1-S10, S16, S18; CONTRACT sections 1-5): finds the plugins
//! at start, turns off any that was in a call when Gremlin ended (and says so once), runs each
//! plugin that is on on its own thread ([`worker`]), turns plugins on and off (with a History
//! entry titled with the plugin's name, 01 S34), removes one to the Recycle Bin, and applies a
//! plugin's binding requests to the open profile ([`apply`]).
//!
//! The Qt-free owner of manifests, state and markers is `gremlin_core::plugins`; loading a DLL
//! is `gremlin_drivers::plugin_dll::PluginDll` behind [`Loader`]. The QML side reads all of
//! this through `gremlin_ui::plugins_port`, implemented by [`PortImpl`].

pub(crate) mod apply;
// B3 (CONTRACT): `facts::control_facts`; B1: `files::{apply_files, undo_files, can_undo}`.
pub(crate) mod facts;
pub(crate) mod files;
#[cfg(feature = "qt")]
pub(crate) mod program;
pub(crate) mod worker;

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use gremlin_core::clock::Clock;
use gremlin_core::plugins::{
    crashed_at_last_run, discover, file_sha256, state::clear_in_call, Found, PluginLibrary,
    PluginState, Reply, Request, StateFile,
};
use gremlin_core::sync::lock;
use gremlin_ui::plugins_port::{self, Answer, PluginInfo, PluginRow, PluginsPort, PortEvent};
use serde_json::{json, Value};

use apply::Applier;
use worker::{Worker, WorkerEvent, WorkerSetup};

/// Loads a plugin's DLL (the program: `PluginDll::open`; tests: fakes).
pub(crate) trait Loader: Send + Sync {
    fn load(&self, dll: &Path) -> Result<Box<dyn PluginLibrary>, String>;
}

/// What the host does in the rest of the program.
pub(crate) trait HostWorld: Send + Sync {
    /// History: the plugin was turned on or off (01 S34, 15 S5).
    fn switched(&self, id: &str, name: &str, on: bool);
    /// Moves a folder to the Recycle Bin.
    fn to_recycle_bin(&self, folder: &Path) -> Result<(), String>;
    /// One line in the main window's message line.
    fn say(&self, text: &str);
    /// Opens a folder in Explorer.
    fn open_folder(&self, folder: &Path);
    /// Opens the plugin's window (`qml` is its file); Err is the message (file and line).
    fn open_window(&self, id: &str, name: &str, qml: &Path) -> Result<(), String>;
    /// The profile runs (04 S49).
    fn profile_running(&self) -> bool;
    /// `{"current", "all"}` of the open profile's modes.
    fn modes(&self) -> Value;
    /// `[{"id", "buttons", "axes", "hats"}]`: the vJoy output devices.
    fn vjoy_devices(&self) -> Value;
    fn device_name(&self, guid: &str) -> String;
    fn vjoy_number(&self, guid: &str) -> Option<u32>;
    /// `[{guid, name, vid, pid, plugged}]`: the devices the program knows (G7, S23').
    fn devices(&self) -> Value;
    /// The vendor and product number of a device, None when it is not listed.
    fn device_ids(&self, guid: &str) -> Option<(u16, u16)>;
    /// Asks the main window to show one binding (`Topic::GoToBinding`); `json` is
    /// `{device, deviceName, mode, inputType, inputId, bindingIndex, title}`.
    fn go_to_binding(&self, json: &str);
}

/// What the host is made with.
pub(crate) struct HostSetup {
    /// `<program folder>\plugins` (the shipped plugins).
    pub shipped: PathBuf,
    /// `<data folder>\plugins` (the user's plugins, the state file, the markers, the data).
    pub user: PathBuf,
    pub test_mode: bool,
    pub program_version: String,
    pub loader: Arc<dyn Loader>,
    pub clock: Arc<dyn Clock>,
    pub world: Arc<dyn HostWorld>,
}

#[derive(Default)]
struct Inner {
    found: Vec<Found>,
    state: StateFile,
    notice: String,
    workers: HashMap<String, Arc<Worker>>,
    /// What the threads found out at run time (not answering, needs update, failed); kept
    /// until the plugin is turned on again.
    runtime: HashMap<String, (PluginState, Option<String>)>,
}

/// The program plugins' owner.
pub(crate) struct PluginHost {
    setup: HostSetup,
    me: Weak<PluginHost>,
    inner: Mutex<Inner>,
}

/// `<user plugins>\<id>\data`: the plugin's own data (CONTRACT, lead's decisions).
pub(crate) fn data_folder(user: &Path, id: &str) -> PathBuf {
    user.join(id).join("data")
}

fn state_name(state: &PluginState) -> &'static str {
    match state {
        PluginState::On => "on",
        PluginState::Off => "off",
        PluginState::NeedsUpdate => "needsUpdate",
        PluginState::Failed(_) => "failed",
        PluginState::NotAnswering => "notAnswering",
    }
}

fn ok_text(ok: bool, text: &str) -> String {
    json!({"ok": ok, "text": text}).to_string()
}

impl PluginHost {
    pub(crate) fn new(setup: HostSetup) -> Arc<Self> {
        let state = StateFile::load(&StateFile::in_folder(&setup.user));
        Arc::new_cyclic(|me| PluginHost {
            setup,
            me: me.clone(),
            inner: Mutex::new(Inner {
                state,
                ..Inner::default()
            }),
        })
    }

    /// At start: a plugin left in a call is turned off (said once), the plugins are found
    /// and every plugin that is on gets its thread.
    pub(crate) fn start(&self) {
        let crashed = crashed_at_last_run(&self.setup.user);
        {
            let mut inner = lock(&self.inner);
            for id in &crashed {
                if let Err(error) = inner.state.turn_off(id) {
                    ::log::error!(target: "system", "Plugin {id}: could not be turned off: {error}");
                }
                clear_in_call(&self.setup.user, id);
            }
        }
        self.refresh();
        if !crashed.is_empty() {
            let names: Vec<String> = {
                let inner = lock(&self.inner);
                crashed
                    .iter()
                    .map(|id| {
                        inner
                            .found
                            .iter()
                            .find(|f| f.manifest.id == *id)
                            .map_or_else(|| id.clone(), |f| f.manifest.name.clone())
                    })
                    .collect()
            };
            let text = format!(
                "Gremlin ended while the plugin {} was working, so it is off now. Enable it again in Plugins… if you trust it.",
                names.join(", ")
            );
            ::log::warn!(target: "system", "{text}");
            lock(&self.inner).notice.clone_from(&text);
            self.setup.world.say(&text);
        }
        plugins_port::tell(PortEvent::Changed);
    }

    /// Looks in both folders again; a plugin that is on and has no thread gets one, one that
    /// is no longer on (its DLL changed, it was removed) is stopped.
    pub(crate) fn refresh(&self) {
        let (start, stop) = {
            let mut inner = lock(&self.inner);
            let mut found = discover(&self.setup.shipped, &self.setup.user, &inner.state);
            // A shipped plugin keeps its data in `<user plugins>\<id>\data`: that folder is
            // not a broken plugin of the user's.
            let shipped: Vec<String> = found
                .iter()
                .filter(|f| f.shipped)
                .map(|f| f.manifest.id.clone())
                .collect();
            found.retain(|f| {
                f.shipped
                    || !(matches!(f.state, PluginState::Failed(_))
                        && shipped.contains(&f.manifest.id))
            });
            inner.found = found;
            let on: Vec<Found> = inner
                .found
                .iter()
                .filter(|f| f.state == PluginState::On)
                .filter(|f| !inner.runtime.contains_key(&f.manifest.id))
                .cloned()
                .collect();
            let start: Vec<Found> = on
                .iter()
                .filter(|f| !inner.workers.contains_key(&f.manifest.id))
                .cloned()
                .collect();
            let stop: Vec<String> = inner
                .workers
                .keys()
                .filter(|id| !on.iter().any(|f| f.manifest.id == **id))
                .cloned()
                .collect();
            let stopped: Vec<Arc<Worker>> = stop
                .iter()
                .filter_map(|id| inner.workers.remove(id))
                .collect();
            (start, stopped)
        };
        for worker in stop {
            worker.stop();
        }
        for found in start {
            self.start_worker(&found);
        }
    }

    fn start_worker(&self, found: &Found) {
        let id = found.manifest.id.clone();
        let data = data_folder(&self.setup.user, &id);
        if let Err(error) = std::fs::create_dir_all(&data) {
            ::log::warn!(target: "system", "Plugin {id}: its data folder: {error}");
        }
        let me = self.me.clone();
        let setup = WorkerSetup {
            id: id.clone(),
            dll: found.folder.join(&found.manifest.dll),
            timeout: Duration::from_millis(found.manifest.timeout_ms),
            markers: self.setup.user.clone(),
            data_folder: data,
            test_mode: self.setup.test_mode,
            program_version: self.setup.program_version.clone(),
            loader: Arc::clone(&self.setup.loader),
            clock: Arc::clone(&self.setup.clock),
            events: Arc::new(move |id: &str, event: WorkerEvent| {
                if let Some(host) = me.upgrade() {
                    host.on_worker(id, event);
                }
            }),
        };
        match Worker::start(setup) {
            Ok(worker) => {
                lock(&self.inner).workers.insert(id, worker);
            }
            Err(error) => {
                ::log::error!(target: "system", "Plugin {id}: its thread didn't start: {error}");
                lock(&self.inner)
                    .runtime
                    .insert(id, (PluginState::Failed(error.clone()), Some(error)));
            }
        }
    }

    /// What a plugin's thread found out.
    fn on_worker(&self, id: &str, event: WorkerEvent) {
        let found: Option<(PluginState, Option<String>)> = match &event {
            WorkerEvent::Started => None,
            WorkerEvent::Stopped => {
                let mut inner = lock(&self.inner);
                if inner.workers.get(id).is_some_and(|w| !w.answering()) {
                    inner.workers.remove(id);
                }
                None
            }
            WorkerEvent::NeedsUpdate { has } => Some((
                PluginState::NeedsUpdate,
                Some(format!(
                    "Made for plugin interface {has}; Gremlin has interface {}.",
                    gremlin_core::plugins::INTERFACE_VERSION
                )),
            )),
            WorkerEvent::Failed(text) => {
                Some((PluginState::Failed(text.clone()), Some(text.clone())))
            }
            WorkerEvent::NotAnswering { step } => Some((
                PluginState::NotAnswering,
                Some(format!(
                    "It did not answer in time ({step}). It is off from the next start."
                )),
            )),
        };
        let Some((state, note)) = found else {
            plugins_port::tell(PortEvent::Changed);
            return;
        };
        {
            let mut inner = lock(&self.inner);
            // Off at the next start: not answering, needs update or failed alike.
            if let Err(error) = inner.state.turn_off(id) {
                ::log::error!(target: "system", "Plugin {id}: could not be turned off: {error}");
            }
            inner.runtime.insert(id.to_owned(), (state, note));
        }
        plugins_port::tell(PortEvent::Changed);
    }

    fn found(&self, id: &str) -> Option<Found> {
        lock(&self.inner)
            .found
            .iter()
            .find(|f| f.manifest.id == id)
            .cloned()
    }

    fn worker(&self, id: &str) -> Option<Arc<Worker>> {
        lock(&self.inner).workers.get(id).cloned()
    }

    /// Every plugin found, as the Plugins window shows it.
    pub(crate) fn rows(&self) -> Vec<PluginRow> {
        let inner = lock(&self.inner);
        inner
            .found
            .iter()
            .map(|f| {
                let (state, note) = match inner.runtime.get(&f.manifest.id) {
                    Some((state, note)) => (state.clone(), note.clone()),
                    None => (f.state.clone(), f.note.clone()),
                };
                let note = match (&state, note) {
                    (_, Some(note)) => note,
                    (PluginState::Failed(text), None) => text.clone(),
                    _ => String::new(),
                };
                PluginRow {
                    id: f.manifest.id.clone(),
                    name: f.manifest.name.clone(),
                    version: f.manifest.version.clone(),
                    maker: f.manifest.maker.clone(),
                    description: f.manifest.description.clone(),
                    can: f.manifest.can.join("\n"),
                    reads: f.manifest.reads.join("\n"),
                    writes: f.manifest.writes.join("\n"),
                    folder: f.folder.display().to_string(),
                    dll_file: f.manifest.dll.clone(),
                    sha256: f.sha256.clone(),
                    shipped: f.shipped,
                    state: state_name(&state).to_owned(),
                    note,
                }
            })
            .collect()
    }

    pub(crate) fn notice(&self) -> String {
        lock(&self.inner).notice.clone()
    }

    /// The turn-on question's facts (15 S5).
    pub(crate) fn turn_on_question(&self, id: &str) -> Value {
        match self.found(id) {
            Some(f) => json!({
                "name": f.manifest.name,
                "maker": f.manifest.maker,
                "version": f.manifest.version,
                "dllPath": f.folder.join(&f.manifest.dll).display().to_string(),
            }),
            None => json!({}),
        }
    }

    /// Turns a plugin on: its DLL's hash is recorded, History says so, its thread starts.
    pub(crate) fn turn_on(&self, id: &str) -> Result<String, String> {
        let found = self
            .found(id)
            .ok_or_else(|| "That plugin is no longer in the plugins folder.".to_owned())?;
        match &found.state {
            PluginState::NeedsUpdate => {
                return Err(found
                    .note
                    .unwrap_or_else(|| "The plugin needs an update.".to_owned()))
            }
            PluginState::Failed(text) => return Err(text.clone()),
            _ => {}
        }
        let dll = found.folder.join(&found.manifest.dll);
        let sha = file_sha256(&dll).map_err(|e| format!("The plugin's DLL can't be read: {e}"))?;
        {
            let mut inner = lock(&self.inner);
            inner
                .state
                .turn_on(id, &sha)
                .map_err(|e| format!("The plugin could not be enabled: {e}"))?;
            inner.runtime.remove(id);
            if let Some(old) = inner.workers.remove(id) {
                old.stop();
            }
        }
        clear_in_call(&self.setup.user, id);
        self.setup.world.switched(id, &found.manifest.name, true);
        ::log::info!(target: "system", "Plugin {id} enabled ({})", found.manifest.version);
        self.refresh();
        plugins_port::tell(PortEvent::Changed);
        Ok(format!("{} is on.", found.manifest.name))
    }

    /// Turns a plugin off: History says so, its thread is asked to stop.
    pub(crate) fn turn_off(&self, id: &str) {
        let name = self
            .found(id)
            .map_or_else(|| id.to_owned(), |f| f.manifest.name);
        let worker = {
            let mut inner = lock(&self.inner);
            if let Err(error) = inner.state.turn_off(id) {
                ::log::error!(target: "system", "Plugin {id}: could not be turned off: {error}");
            }
            inner.runtime.remove(id);
            inner.workers.remove(id)
        };
        if let Some(worker) = worker {
            worker.stop();
        }
        self.setup.world.switched(id, &name, false);
        ::log::info!(target: "system", "Plugin {id} disabled");
        self.refresh();
        plugins_port::tell(PortEvent::Changed);
    }

    /// Removes a user's plugin: off first, then its folder goes to the Recycle Bin.
    pub(crate) fn remove(&self, id: &str) -> Result<String, String> {
        let found = self
            .found(id)
            .ok_or_else(|| "That plugin is no longer in the plugins folder.".to_owned())?;
        if found.shipped {
            return Err(
                "This plugin comes with Gremlin and can't be removed. Turn it off instead."
                    .to_owned(),
            );
        }
        let was_on = found.state == PluginState::On || self.worker(id).is_some();
        if was_on {
            self.turn_off(id);
        }
        self.setup.world.to_recycle_bin(&found.folder)?;
        {
            let mut inner = lock(&self.inner);
            if let Err(error) = inner.state.forget(id) {
                ::log::warn!(target: "system", "Plugin {id}: the state file: {error}");
            }
            inner.runtime.remove(id);
        }
        ::log::info!(target: "system", "Plugin {id} removed to the Recycle Bin");
        self.refresh();
        plugins_port::tell(PortEvent::Changed);
        Ok(format!("{} is in the Recycle Bin.", found.manifest.name))
    }

    /// Queues a call from the plugin's window.
    pub(crate) fn call(
        &self,
        id: &str,
        request_id: u64,
        method: &str,
        args_json: &str,
        answer: Answer,
    ) {
        let Some(worker) = self.worker(id) else {
            answer(Reply::error(request_id, "off", "The plugin is off.").to_json());
            return;
        };
        let request = Request::new(request_id, method, worker::args_of(args_json));
        worker.call(request, answer);
    }

    pub(crate) fn busy(&self, id: &str) -> bool {
        self.worker(id).is_some_and(|w| w.busy())
    }

    /// The plugins that are on, for the Plugins menu.
    pub(crate) fn enabled(&self) -> Vec<(String, String)> {
        self.rows()
            .into_iter()
            .filter(|r| r.state == "on")
            .map(|r| (r.id, r.name))
            .collect()
    }

    /// Opens the plugin's window (only a plugin that is on).
    pub(crate) fn open(&self, id: &str) -> Result<(), String> {
        let found = self
            .found(id)
            .ok_or_else(|| "That plugin is no longer in the plugins folder.".to_owned())?;
        if self.worker(id).is_none() {
            return Err(format!("{} is off. Enable it first.", found.manifest.name));
        }
        let qml = found.folder.join(&found.manifest.qml);
        self.setup.world.open_window(id, &found.manifest.name, &qml)
    }

    pub(crate) fn info(&self, id: &str) -> Option<PluginInfo> {
        self.found(id).map(|f| PluginInfo {
            name: f.manifest.name,
            version: f.manifest.version,
        })
    }

    pub(crate) fn user_folder(&self) -> &Path {
        &self.setup.user
    }

    pub(crate) fn world(&self) -> &Arc<dyn HostWorld> {
        &self.setup.world
    }
}

/// `gremlin_ui::plugins_port::PluginsPort` over the host and the applier.
pub(crate) struct PortImpl {
    pub host: Arc<PluginHost>,
    pub applier: Arc<Applier>,
}

impl PluginsPort for PortImpl {
    fn rows(&self) -> Vec<PluginRow> {
        self.host.rows()
    }

    fn notice(&self) -> String {
        self.host.notice()
    }

    fn profile_running(&self) -> bool {
        self.host.world().profile_running()
    }

    fn refresh(&self) {
        self.host.refresh();
        plugins_port::tell(PortEvent::Changed);
    }

    fn turn_on_question(&self, id: &str) -> String {
        self.host.turn_on_question(id).to_string()
    }

    fn turn_on(&self, id: &str) -> String {
        match self.host.turn_on(id) {
            Ok(text) => ok_text(true, &text),
            Err(text) => ok_text(false, &text),
        }
    }

    fn turn_off(&self, id: &str) {
        self.host.turn_off(id);
    }

    fn remove(&self, id: &str) -> String {
        match self.host.remove(id) {
            Ok(text) => ok_text(true, &text),
            Err(text) => ok_text(false, &text),
        }
    }

    fn open_plugins_folder(&self) {
        let folder = self.host.user_folder().to_path_buf();
        if let Err(error) = std::fs::create_dir_all(&folder) {
            ::log::warn!(target: "system", "The plugins folder: {error}");
        }
        self.host.world().open_folder(&folder);
    }

    fn open(&self, id: &str) -> String {
        match self.host.open(id) {
            Ok(()) => ok_text(true, ""),
            Err(text) => ok_text(false, &text),
        }
    }

    fn enabled_list(&self) -> String {
        let list: Vec<Value> = self
            .host
            .enabled()
            .into_iter()
            .map(|(id, name)| json!({"id": id, "name": name}))
            .collect();
        Value::Array(list).to_string()
    }

    fn info(&self, id: &str) -> Option<PluginInfo> {
        self.host.info(id)
    }

    fn call(&self, id: &str, request_id: u64, method: &str, args_json: &str, answer: Answer) {
        self.host.call(id, request_id, method, args_json, answer);
    }

    fn busy(&self, id: &str) -> bool {
        self.host.busy(id)
    }

    fn preview_bindings(&self, id: &str, request_json: &str) -> String {
        self.applier.preview(id, request_json).to_json()
    }

    fn add_bindings(&self, id: &str, request_json: &str) -> String {
        let answer = self.applier.add(id, request_json);
        if answer.undo {
            plugins_port::tell(PortEvent::UndoChanged);
        }
        answer.to_json()
    }

    fn undo(&self, id: &str) -> String {
        let answer = self.applier.undo(id);
        plugins_port::tell(PortEvent::UndoChanged);
        answer.to_string()
    }

    fn can_undo(&self, id: &str) -> bool {
        self.applier.can_undo(id) || files::can_undo(&self.host, id)
    }

    fn modes(&self) -> String {
        self.host.world().modes().to_string()
    }

    fn vjoy_devices(&self) -> String {
        self.host.world().vjoy_devices().to_string()
    }

    fn linked_bindings(&self, id: &str) -> String {
        self.applier.linked(id).to_string()
    }

    fn open_folder(&self, id: &str) {
        if let Some(found) = self.host.found(id) {
            self.host.world().open_folder(&found.folder);
        }
    }

    fn control_targets(&self, control_json: &str, mode: &str) -> String {
        self.applier.targets(control_json, mode).to_string()
    }

    fn find_uses(&self, command: &str) -> String {
        // The port call carries no plugin id (the bridge's contract): every plugin's
        // bindings that carry this command are listed.
        let mut bindings: Vec<Value> = Vec::new();
        for (id, _) in self.host.enabled() {
            if let Some(Value::Array(rows)) = self.applier.uses(&id, command).get("bindings") {
                bindings.extend(rows.iter().cloned().map(|mut row| {
                    let device = row["device"].as_str().unwrap_or_default().to_owned();
                    row["deviceName"] = json!(self.host.world().device_name(&device));
                    row
                }));
            }
        }
        json!({"ok": true, "bindings": bindings}).to_string()
    }

    fn go_to_binding(&self, json: &str) {
        let Ok(row) = serde_json::from_str::<Value>(json) else {
            return;
        };
        let device = row["device"]
            .as_str()
            .or_else(|| row["input"]["device"].as_str())
            .unwrap_or_default();
        let kind_number = match row["input"]["kind"].as_str() {
            Some("axis") => 2,
            Some("hat") => 4,
            _ => 3,
        };
        let name = row["deviceName"]
            .as_str()
            .map(str::to_owned)
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| self.host.world().device_name(device));
        let title = row["note"]
            .as_str()
            .filter(|n| !n.is_empty())
            .or_else(|| row["link"]["command"].as_str())
            .unwrap_or_default();
        let target = json!({
            "device": device,
            "deviceName": name,
            "mode": row["mode"],
            "inputType": row["inputType"].as_i64().unwrap_or(kind_number),
            "inputId": row["inputId"].as_i64().or_else(|| row["input"]["id"].as_i64()).unwrap_or(0),
            "bindingIndex": row["bindingIndex"].as_i64().unwrap_or(0),
            "title": title,
        });
        self.host.world().go_to_binding(&target.to_string());
    }

    fn remove_bindings(&self, id: &str, command: &str) -> String {
        let answer = self.applier.remove(id, command);
        if answer["undo"] == true {
            plugins_port::tell(PortEvent::UndoChanged);
        }
        answer.to_string()
    }

    fn devices(&self) -> String {
        self.host.world().devices().to_string()
    }

    fn control_facts(&self, vid_pid: &str) -> String {
        facts::control_facts(&self.host, vid_pid)
    }

    fn apply_files(&self, id: &str, plan_json: &str) -> String {
        let answer = files::apply_files(&self.host, id, plan_json);
        plugins_port::tell(PortEvent::UndoChanged);
        answer
    }

    fn undo_files(&self, id: &str) -> String {
        let answer = files::undo_files(&self.host, id);
        plugins_port::tell(PortEvent::UndoChanged);
        answer
    }

    fn device_ids(&self, guid: &str) -> Option<(u16, u16)> {
        self.host.world().device_ids(guid)
    }

    fn open_data_folder(&self, id: &str) {
        if self.host.found(id).is_none() {
            return;
        }
        let folder = data_folder(self.host.user_folder(), id);
        if let Err(error) = std::fs::create_dir_all(&folder) {
            ::log::warn!(target: "system", "Plugin {id}: its data folder: {error}");
        }
        self.host.world().open_folder(&folder);
    }

    fn device_name(&self, guid: &str) -> String {
        self.host.world().device_name(guid)
    }

    fn vjoy_number(&self, guid: &str) -> Option<u32> {
        self.host.world().vjoy_number(guid)
    }
}
