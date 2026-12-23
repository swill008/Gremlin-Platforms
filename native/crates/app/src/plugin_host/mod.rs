// SPDX-License-Identifier: GPL-3.0-only

//! The program plugins' host (15 S1-S10, S16, S18; CONTRACT sections 1-5): finds the plugins
//! at start, turns off any that was in a call when Gremlin ended (and says so once), runs each
//! plugin that is on on its own thread ([`worker`]), turns plugins on and off (with a History
//! entry titled with the plugin's name, 01 S34), removes one to the Recycle Bin, and applies a
//! plugin's binding requests to the open profile ([`apply`]).
//!
//! One copy per plugin (H1): a plugin's thread that was asked to stop is kept in `stopping`
//! until it has ended, and no new copy starts while it runs; Enable waits for it (bounded by
//! the plugin's time limit) and is refused while it is stuck. Remove waits the same way before
//! moving the folder, and a folder Windows still holds goes at the next start (M9). Turning on
//! and off, not answering and a plugin's notices are told to the notice hub as events
//! (`pluginEnabled`, `pluginDisabled`, `pluginNotAnswering`, `pluginNotice`, S62).
//!
//! The Qt-free owner of manifests, state and markers is `gremlin_core::plugins`; loading a DLL
//! is `gremlin_drivers::plugin_dll::PluginDll` behind [`Loader`]. The QML side reads all of
//! this through `gremlin_ui::plugins_port`, implemented by [`PortImpl`].
//!
//! While a plugin is on, window open or not (gripe list 2 items 9, 15, 16): the folders its
//! manifest lists under `watch` are watched ([`watch`]), `tickSeconds` gives it a background
//! `tick` (in [`worker`]), the program events it lists reach it ([`events`]), and its replies'
//! notices go to the notices store ([`notices`]).

pub(crate) mod apply;
pub(crate) mod call_log;
pub(crate) mod events;
// B3 (CONTRACT): `facts::control_facts`; B1: `files::{apply_files, undo_files, can_undo}`.
pub(crate) mod facts;
// 15 S47: `feeds::vjoy_feeds`.
pub(crate) mod feeds;
pub(crate) mod files;
pub(crate) mod notices;
mod port_more;
#[cfg(feature = "qt")]
pub(crate) mod program;
pub(crate) mod watch;
pub(crate) mod worker;

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use gremlin_core::clock::Clock;
use gremlin_core::plugins::{
    clear_remove_at_start, crashed_at_last_run, discover, file_sha256, mark_remove_at_start,
    removals_due, state::clear_in_call, Found, Manifest, PluginLibrary, PluginState, Reply,
    Request, StateFile,
};
use gremlin_core::sync::lock;
use gremlin_core::threads::TimerHandle;
use gremlin_ui::plugins_port::{
    self, Answer, PluginInfo, PluginNotice, PluginRow, PluginsPort, PortEvent,
};
use serde_json::{json, Value};

use apply::Applier;
use watch::PluginWatch;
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
    /// A plugin event for the notice hub (the events feed, S62): `topic` is `pluginEnabled`,
    /// `pluginDisabled`, `pluginNotAnswering` or `pluginNotice`; `data` is `{id, name}` and,
    /// for a notice, `text`.
    fn event(&self, topic: &str, data: Value);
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
    /// Threads asked to stop that may not have ended yet (H1: no second copy meanwhile).
    stopping: HashMap<String, Arc<Worker>>,
    /// What the threads found out at run time (not answering, needs update, failed); kept
    /// until the plugin is turned on again.
    runtime: HashMap<String, (PluginState, Option<String>)>,
}

/// The program plugins' owner.
pub(crate) struct PluginHost {
    setup: HostSetup,
    me: Weak<PluginHost>,
    inner: Mutex<Inner>,
    /// The watched folders per plugin ([`watch`]); its own lock, held only to compare a look
    /// with the last one and by a re-baseline (never with `inner`, never while a folder is
    /// read, M7).
    watches: Mutex<HashMap<String, PluginWatch>>,
    /// The one folder watch timer while a plugin watches.
    watch_timer: Mutex<Option<TimerHandle>>,
    /// The devices plugged in when last looked ([`events::devices_changed`]).
    devices: Mutex<Vec<Value>>,
}

impl Drop for PluginHost {
    fn drop(&mut self) {
        let timer = lock(&self.watch_timer).take();
        if let Some(timer) = timer {
            timer.cancel();
        }
    }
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

/// The manifest lists `kind` under `events`.
fn hears(manifest: &Manifest, kind: &str) -> bool {
    manifest.events.iter().any(|k| k == kind)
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
            watches: Mutex::new(HashMap::new()),
            watch_timer: Mutex::new(None),
            devices: Mutex::new(Vec::new()),
        })
    }

    /// At start: a plugin left in a call is turned off (said once), the plugins are found
    /// and every plugin that is on gets its thread.
    pub(crate) fn start(&self) {
        // Devices plugged in now are not news; running and profile changes reach plugins.
        *lock(&self.devices) = events::device_list(&self.setup.world.devices());
        if let Some(me) = self.me.upgrade() {
            events::listen(&me);
        }
        self.remove_due();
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
            // Removed while Windows held its folder: gone from the list, moved at the next start.
            let due = removals_due(&self.setup.user);
            found.retain(|f| f.shipped || !due.contains(&f.manifest.id));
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
            inner.stopping.retain(|_, w| !w.ended());
            // H1: never a second copy while the old one's thread still runs.
            let start: Vec<Found> = on
                .iter()
                .filter(|f| !inner.workers.contains_key(&f.manifest.id))
                .filter(|f| !inner.stopping.contains_key(&f.manifest.id))
                .cloned()
                .collect();
            let stop: Vec<String> = inner
                .workers
                .keys()
                .filter(|id| !on.iter().any(|f| f.manifest.id == **id))
                .cloned()
                .collect();
            let mut stopped: Vec<Arc<Worker>> = Vec::new();
            for id in &stop {
                if let Some(worker) = inner.workers.remove(id) {
                    inner.stopping.insert(id.clone(), Arc::clone(&worker));
                    stopped.push(worker);
                }
            }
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
            name: found.manifest.name.clone(),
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
            tick: (found.manifest.tick_seconds > 0)
                .then(|| Duration::from_secs(found.manifest.tick_seconds)),
            notices: {
                let me = self.me.clone();
                let sink: worker::NoticeSink =
                    Arc::new(move |id: &str, level: &str, text: &str| {
                        if notices::add(id, level, text) {
                            if let Some(host) = me.upgrade() {
                                host.tell_event(id, "pluginNotice", Some(text));
                            }
                        }
                    });
                sink
            },
        };
        match Worker::start(setup) {
            Ok(worker) => {
                // Runs after `start` answers (the queue waits for it): the plugin knows
                // whether the profile runs without asking.
                if hears(&found.manifest, "running") {
                    let running = self.setup.world.profile_running();
                    let _ = worker.push("event", json!({"kind": "running", "running": running}));
                }
                lock(&self.inner).workers.insert(id, worker);
                if !found.manifest.watch.is_empty() {
                    self.start_watch_timer();
                }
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
            WorkerEvent::NotAnswering { step } => {
                self.tell_event(id, "pluginNotAnswering", None);
                Some((
                    PluginState::NotAnswering,
                    Some(format!(
                        "It did not answer in time ({step}). It is off from the next start."
                    )),
                ))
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

    /// A plugin event to the notice hub: `{id, name}`, and `text` when given.
    fn tell_event(&self, id: &str, topic: &str, text: Option<&str>) {
        let name = self
            .found(id)
            .map_or_else(|| id.to_owned(), |f| f.manifest.name);
        let mut data = json!({"id": id, "name": name});
        if let Some(text) = text {
            data["text"] = json!(text);
        }
        self.setup.world.event(topic, data);
    }

    /// The plugin's thread that was asked to stop and may still run (H1).
    fn stopping_worker(&self, id: &str) -> Option<Arc<Worker>> {
        let mut inner = lock(&self.inner);
        inner.stopping.retain(|_, w| !w.ended());
        inner.stopping.get(id).cloned()
    }

    /// Waits (bounded by the plugin's own time limit) for an old copy of the plugin to end;
    /// false when it still runs (stuck inside the plugin).
    fn old_copy_gone(&self, id: &str) -> bool {
        let Some(old) = self.stopping_worker(id) else {
            return true;
        };
        if !old.wait_ended(old.timeout()) {
            return false;
        }
        let mut inner = lock(&self.inner);
        if inner.stopping.get(id).is_some_and(|w| Arc::ptr_eq(w, &old)) {
            inner.stopping.remove(id);
        }
        true
    }

    /// The plugins removed while Windows held their folder: the folder goes now (start).
    fn remove_due(&self) {
        for id in removals_due(&self.setup.user) {
            let folder = self.setup.user.join(&id);
            if folder.exists() {
                if let Err(error) = self.setup.world.to_recycle_bin(&folder) {
                    ::log::warn!(target: "system", "Plugin {id}: still not removed: {error}");
                    continue;
                }
                ::log::info!(target: "system", "Plugin {id} removed to the Recycle Bin");
            }
            clear_remove_at_start(&self.setup.user, &id);
        }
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

    /// The workers of the plugins that are on and list `kind` under `events`.
    pub(crate) fn workers_hearing(&self, kind: &str) -> Vec<Arc<Worker>> {
        let inner = lock(&self.inner);
        inner
            .workers
            .iter()
            .filter(|(id, _)| {
                inner
                    .found
                    .iter()
                    .any(|f| f.manifest.id == **id && hears(&f.manifest, kind))
            })
            .map(|(_, w)| Arc::clone(w))
            .collect()
    }

    /// Keeps `now` as the devices plugged in; the list before.
    pub(crate) fn swap_devices(&self, now: Vec<Value>) -> Vec<Value> {
        std::mem::replace(&mut *lock(&self.devices), now)
    }

    /// The engine's device listener: plugins listing `devices` hear what came and went.
    pub(crate) fn devices_changed(&self) {
        events::devices_changed(self);
    }

    /// Starts the one folder watch timer unless it runs.
    fn start_watch_timer(&self) {
        let mut timer = lock(&self.watch_timer);
        if timer.as_ref().is_some_and(TimerHandle::is_alive) {
            return;
        }
        let me = self.me.clone();
        *timer = Some(self.setup.clock.call_every(
            "plugin folder watch",
            watch::POLL,
            Arc::new(move || {
                if let Some(host) = me.upgrade() {
                    host.poll_watches();
                }
            }),
        ));
    }

    /// One look at every watching plugin's folders (the timer's work): changes go to the
    /// plugin as `files_changed {paths}`. No `inner` lock is held while files are read.
    pub(crate) fn poll_watches(&self) {
        let targets: Vec<(String, Arc<Worker>, Manifest)> = {
            let inner = lock(&self.inner);
            inner
                .workers
                .iter()
                .filter(|(_, w)| w.answering())
                .filter_map(|(id, w)| {
                    let f = inner.found.iter().find(|f| f.manifest.id == *id)?;
                    (!f.manifest.watch.is_empty())
                        .then(|| (id.clone(), Arc::clone(w), f.manifest.clone()))
                })
                .collect()
        };
        if targets.is_empty() {
            lock(&self.watches).clear();
            let timer = lock(&self.watch_timer).take();
            if let Some(timer) = timer {
                timer.cancel();
            }
            return;
        }
        // A new worker gets a new watch; its folders are worked out with no lock held.
        let new_ones: Vec<(String, Weak<Worker>, Manifest)> = {
            let watches = lock(&self.watches);
            let list = targets
                .iter()
                .filter(|(id, worker, _)| !Self::watch_is_for(&watches, id, worker))
                .map(|(id, worker, manifest)| {
                    (id.clone(), Arc::downgrade(worker), manifest.clone())
                })
                .collect();
            list
        };
        let fresh: Vec<(String, PluginWatch)> = new_ones
            .into_iter()
            .map(|(id, worker, manifest)| {
                let folders =
                    watch::folders_for(self.setup.test_mode, &manifest).unwrap_or_else(|why| {
                        ::log::info!(target: "system", "Plugin {id}: {why}");
                        Vec::new()
                    });
                (id, PluginWatch::new(worker, folders))
            })
            .collect();
        let to_read: Vec<(String, Vec<PathBuf>)> = {
            let mut watches = lock(&self.watches);
            watches.retain(|id, _| targets.iter().any(|(t, _, _)| t == id));
            for (id, made) in fresh {
                watches.insert(id, made);
            }
            let list = watches
                .iter()
                .map(|(id, w)| (id.clone(), w.folders()))
                .collect();
            list
        };
        // M7: the folders are read with no lock held (a network folder may be slow).
        let read: Vec<(String, Vec<(watch::Listing, bool)>)> = to_read
            .into_iter()
            .map(|(id, folders)| {
                let listings = folders
                    .iter()
                    .map(|f| watch::read_listing(f.as_path()))
                    .collect();
                (id, listings)
            })
            .collect();
        let mut changed: Vec<(Arc<Worker>, Value)> = Vec::new();
        {
            let mut watches = lock(&self.watches);
            for (id, listings) in read {
                let Some((_, worker, _)) = targets.iter().find(|(t, _, _)| *t == id) else {
                    continue;
                };
                if !Self::watch_is_for(&watches, &id, worker) {
                    continue;
                }
                if let Some(args) = watches.get_mut(&id).and_then(|w| w.take(listings)) {
                    changed.push((Arc::clone(worker), args));
                }
            }
        }
        for (worker, args) in changed {
            let _ = worker.push("files_changed", args);
        }
    }

    /// The watch kept for `id` was made for this worker.
    fn watch_is_for(
        watches: &HashMap<String, PluginWatch>,
        id: &str,
        worker: &Arc<Worker>,
    ) -> bool {
        watches.get(id).is_some_and(|w| {
            w.worker
                .upgrade()
                .is_some_and(|old| Arc::ptr_eq(&old, worker))
        })
    }

    /// The host wrote these files for the plugin: its watch takes them as they are now.
    pub(crate) fn watch_rebaseline(&self, id: &str, paths: &[PathBuf]) {
        if let Some(watch) = lock(&self.watches).get_mut(id) {
            watch.rebaseline(paths);
        }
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
                    writes: self.writes_text(f),
                    // Shown as Windows shows it: a resource folder given with `/` (an
                    // environment variable) would otherwise mix both separators.
                    folder: f.folder.display().to_string().replace('/', "\\"),
                    dll_file: f.manifest.dll.clone(),
                    sha256: f.sha256.clone(),
                    shipped: f.shipped,
                    state: state_name(&state).to_owned(),
                    note,
                }
            })
            .collect()
    }

    /// "Files it can change": the manifest's `writes` lines and, while the user has selected
    /// "Allow writing to this folder", the folder they typed (15 S4, question 42).
    fn writes_text(&self, found: &Found) -> String {
        let mut lines = found.manifest.writes.clone();
        let data = data_folder(&self.setup.user, &found.manifest.id);
        if !self.setup.test_mode {
            if let Some(folder) = files::typed_write_folder(&found.manifest, &data) {
                let text = folder.display().to_string();
                lines.push(text.strip_prefix(r"\\?\").unwrap_or(&text).to_owned());
            }
        }
        lines.join("\n")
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
        // H1: one copy per plugin. A running one is asked to stop; the new copy starts only
        // once the old one's thread has ended.
        {
            let mut inner = lock(&self.inner);
            if let Some(old) = inner.workers.remove(id) {
                old.stop();
                inner.stopping.insert(id.to_owned(), old);
            }
        }
        if !self.old_copy_gone(id) {
            return Err(format!(
                "{} is still busy from before. Restart Gremlin to enable it again.",
                found.manifest.name
            ));
        }
        {
            let mut inner = lock(&self.inner);
            inner
                .state
                .turn_on(id, &sha)
                .map_err(|e| format!("The plugin could not be enabled: {e}"))?;
            inner.runtime.remove(id);
        }
        clear_in_call(&self.setup.user, id);
        self.setup.world.switched(id, &found.manifest.name, true);
        self.tell_event(id, "pluginEnabled", None);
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
            let worker = inner.workers.remove(id);
            if let Some(worker) = &worker {
                inner.stopping.insert(id.to_owned(), Arc::clone(worker));
            }
            worker
        };
        if let Some(worker) = worker {
            worker.stop();
        }
        lock(&self.watches).remove(id);
        notices::clear_plugin(id);
        self.setup.world.switched(id, &name, false);
        self.tell_event(id, "pluginDisabled", None);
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
        // M9: Windows won't move a folder whose DLL is loaded: the plugin's thread ends first
        // (bounded); a folder still held goes at the next start.
        self.old_copy_gone(id);
        if let Err(error) = self.setup.world.to_recycle_bin(&found.folder) {
            mark_remove_at_start(&self.setup.user, id).map_err(|_| error.clone())?;
            ::log::info!(target: "system", "Plugin {id}: its folder is in use ({error}); it goes at the next start");
            self.forget(id);
            return Ok(format!(
                "{} is still in use. It goes to the Recycle Bin when Gremlin next starts.",
                found.manifest.name
            ));
        }
        self.forget(id);
        ::log::info!(target: "system", "Plugin {id} removed to the Recycle Bin");
        Ok(format!("{} is in the Recycle Bin.", found.manifest.name))
    }

    /// A removed plugin is forgotten: the state file, what it found out, its notices.
    fn forget(&self, id: &str) {
        {
            let mut inner = lock(&self.inner);
            if let Err(error) = inner.state.forget(id) {
                ::log::warn!(target: "system", "Plugin {id}: the state file: {error}");
            }
            inner.runtime.remove(id);
        }
        notices::clear_plugin(id);
        self.refresh();
        plugins_port::tell(PortEvent::Changed);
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
        // M5: only the program sends its own methods (`start {dataFolder}` and the like).
        if Request::is_program_method(method) {
            answer(
                Reply::error(
                    request_id,
                    "refused",
                    &format!("\"{method}\" is the program's own call to the plugin."),
                )
                .to_json(),
            );
            return;
        }
        let Some(worker) = self.worker(id) else {
            answer(Reply::error(request_id, "off", "The plugin is off.").to_json());
            return;
        };
        let request = Request::new(request_id, method, worker::args_of(args_json));
        worker.call(request, answer);
    }

    /// A queued call nobody waits for any more (the API gave up) is dropped unsent.
    pub(crate) fn cancel_call(&self, id: &str, request_id: u64) {
        if let Some(worker) = self.worker(id) {
            worker.cancel(request_id);
        }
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

    fn vjoy_feeds(&self) -> String {
        feeds::vjoy_feeds(&self.host)
    }

    fn apply_files(&self, id: &str, plan_json: &str, answer: Answer) {
        files::apply_files_later(&self.host, id, plan_json, answer);
    }

    fn undo_files(&self, id: &str, answer: Answer) {
        files::undo_files_later(&self.host, id, answer);
    }

    fn cancel_call(&self, id: &str, request_id: u64) {
        self.host.cancel_call(id, request_id);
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

    fn open_path(&self, path: &str) -> String {
        port_more::open_path(&self.host, path)
    }

    fn notices(&self) -> Vec<PluginNotice> {
        port_more::notice_list(&self.host)
    }

    fn dismiss_notice(&self, id: u64) {
        notices::dismiss(id);
    }
}
