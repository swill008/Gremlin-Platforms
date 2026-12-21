// SPDX-License-Identifier: GPL-3.0-only

//! Finding plugins, which are on, and the in-call markers (15 S5, S6, S7).
//!
//! Every plugin is off when first found. Turning one on records its DLL's SHA-256 in
//! `<data>/plugins/plugins-state.json`; the plugin is on only while the DLL still has that
//! hash, so a changed DLL is off again and asks again. A marker file `<id>.in-call` exists
//! while Gremlin is inside a call into a plugin; one left behind means Gremlin ended in that
//! call, and the caller turns that plugin off at the next start. A quit asked for in the normal
//! way notes `<id>.quit` first, so a call cut short by the end of a normal quit is not a crash
//! (M6). A plugin whose folder Windows still held when it was removed is noted `<id>.remove`;
//! its folder goes at the next start (M9).

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use super::manifest::{self, Manifest};
use super::{file_sha256, INTERFACE_VERSION};

/// The state file's name, in the user's plugins folder.
pub const STATE_FILE_NAME: &str = "plugins-state.json";
const MARKER_ENDING: &str = ".in-call";
/// Written at a normal quit: a marker left beside it is not a crash.
const QUIT_ENDING: &str = ".quit";
/// The plugin was removed while Windows held its folder: the folder goes at the next start.
const REMOVE_ENDING: &str = ".remove";

/// What the Plugins window shows for a plugin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginState {
    On,
    Off,
    /// Made for another interface version: never loaded.
    NeedsUpdate,
    /// Can't be used; the reason is a sentence for the user.
    Failed(String),
    /// Set at run time by the host after a call timed out; [`discover`] never returns it.
    NotAnswering,
}

/// One plugin folder as found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub manifest: Manifest,
    pub folder: PathBuf,
    /// In the program's own plugins folder (not the user's).
    pub shipped: bool,
    /// Lower-case hex SHA-256 of the DLL; empty when the DLL can't be read.
    pub sha256: String,
    pub state: PluginState,
    /// A sentence for the details: a duplicate id, a file that changed, the version needed.
    pub note: Option<String>,
}

/// `<data>/plugins/plugins-state.json`: `{"plugins": {"<id>": {"on": bool, "sha256": "<hex>"}}}`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StateFile {
    path: PathBuf,
    entries: BTreeMap<String, Entry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    on: bool,
    sha256: String,
}

impl StateFile {
    /// The state file inside the user's plugins folder.
    pub fn in_folder(user_plugins: &Path) -> PathBuf {
        user_plugins.join(STATE_FILE_NAME)
    }

    /// Reads the file. One that is missing or unreadable is an empty state (every plugin off);
    /// a damaged one is logged.
    pub fn load(path: &Path) -> StateFile {
        let mut state = StateFile {
            path: path.to_path_buf(),
            entries: BTreeMap::new(),
        };
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) => {
                if e.kind() != io::ErrorKind::NotFound {
                    ::log::warn!(target: "system", "The plugins state file can't be read: {e}");
                }
                return state;
            }
        };
        let Ok(Value::Object(root)) = serde_json::from_str::<Value>(&text) else {
            ::log::warn!(target: "system", "The plugins state file is damaged; every plugin is off.");
            return state;
        };
        if let Some(Value::Object(plugins)) = root.get("plugins") {
            for (id, entry) in plugins {
                let on = entry.get("on").and_then(Value::as_bool).unwrap_or(false);
                let sha = entry
                    .get("sha256")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_ascii_lowercase();
                state.entries.insert(id.clone(), Entry { on, sha256: sha });
            }
        }
        state
    }

    /// True when the plugin was turned on and its DLL still has the hash it had then.
    pub fn is_on(&self, id: &str, sha256: &str) -> bool {
        match self.entries.get(id) {
            Some(e) => e.on && !sha256.is_empty() && e.sha256.eq_ignore_ascii_case(sha256),
            None => false,
        }
    }

    /// True when the plugin was turned on for a DLL with another hash than `sha256`.
    pub fn changed_since_on(&self, id: &str, sha256: &str) -> bool {
        match self.entries.get(id) {
            Some(e) => e.on && !e.sha256.eq_ignore_ascii_case(sha256),
            None => false,
        }
    }

    /// The ids recorded, sorted.
    pub fn ids(&self) -> Vec<String> {
        self.entries.keys().cloned().collect()
    }

    /// Turns the plugin on for the DLL with this hash and writes the file. On a write error
    /// nothing changes.
    pub fn turn_on(&mut self, id: &str, sha256: &str) -> io::Result<()> {
        let mut next = self.entries.clone();
        next.insert(
            id.to_string(),
            Entry {
                on: true,
                sha256: sha256.to_ascii_lowercase(),
            },
        );
        self.commit(next)
    }

    /// Turns the plugin off and writes the file (the hash stays, so a later turn on asks again
    /// anyway: it always does).
    pub fn turn_off(&mut self, id: &str) -> io::Result<()> {
        let mut next = self.entries.clone();
        if let Some(e) = next.get_mut(id) {
            e.on = false;
        } else {
            return Ok(());
        }
        self.commit(next)
    }

    /// Forgets the plugin (it was removed) and writes the file.
    pub fn forget(&mut self, id: &str) -> io::Result<()> {
        let mut next = self.entries.clone();
        if next.remove(id).is_none() {
            return Ok(());
        }
        self.commit(next)
    }

    fn commit(&mut self, next: BTreeMap<String, Entry>) -> io::Result<()> {
        write_atomic(&self.path, &render(&next))?;
        self.entries = next;
        Ok(())
    }
}

fn render(entries: &BTreeMap<String, Entry>) -> String {
    let mut plugins = serde_json::Map::new();
    for (id, e) in entries {
        plugins.insert(id.clone(), json!({"on": e.on, "sha256": e.sha256}));
    }
    let mut text = serde_json::to_string_pretty(&json!({"plugins": Value::Object(plugins)}))
        .unwrap_or_default();
    text.push('\n');
    text
}

/// Writes next to the file, then renames over it (the model is `recovery.rs`).
fn write_atomic(path: &Path, text: &str) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)
}

/// Finds the plugins in the program's folder (`shipped`) and the user's (`user`). A folder
/// that doesn't exist has none. The same id in both: the shipped one is used and its note says
/// so. Sorted by name. Nothing is loaded or run.
pub fn discover(shipped: &Path, user: &Path, state: &StateFile) -> Vec<Found> {
    let mut found: Vec<Found> = Vec::new();
    let mut shipped_found = scan(shipped, true, state);
    let user_found = scan(user, false, state);
    for u in user_found {
        // A shipped plugin keeps its data in <user plugins>\<id>\data: that folder has no
        // plugin.json and is not a plugin of its own.
        let data_only = !u.folder.join("plugin.json").exists()
            && shipped_found
                .iter()
                .any(|s| s.folder.file_name() == u.folder.file_name());
        if data_only {
            continue;
        }
        let same = if matches!(u.state, PluginState::Failed(_)) {
            None
        } else {
            shipped_found.iter_mut().find(|s| {
                s.manifest.id == u.manifest.id && !matches!(s.state, PluginState::Failed(_))
            })
        };
        if let Some(s) = same {
            let note = format!(
                "A plugin with the same id is in your plugins folder ({}); the one that came with Gremlin is used.",
                u.folder.display()
            );
            s.note = Some(match s.note.take() {
                Some(old) => format!("{old} {note}"),
                None => note,
            });
        } else {
            found.push(u);
        }
    }
    found.extend(shipped_found);
    found.sort_by(|a, b| {
        a.manifest
            .name
            .to_lowercase()
            .cmp(&b.manifest.name.to_lowercase())
            .then_with(|| a.manifest.id.cmp(&b.manifest.id))
    });
    found
}

fn scan(root: &Path, shipped: bool, state: &StateFile) -> Vec<Found> {
    let Ok(read) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut folders: Vec<PathBuf> = read
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    folders.sort();
    folders
        .into_iter()
        .map(|folder| examine(folder, shipped, state))
        .collect()
}

/// A manifest that stands in for a folder that has no usable one.
fn stub(folder: &Path) -> Manifest {
    let name = folder
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    Manifest {
        interface: 0,
        id: name.clone(),
        name,
        version: String::new(),
        maker: String::new(),
        description: String::new(),
        can: Vec::new(),
        reads: Vec::new(),
        writes: Vec::new(),
        writes_typed: None,
        dll: String::new(),
        qml: String::new(),
        timeout_ms: manifest::DEFAULT_TIMEOUT_MS,
        watch: Vec::new(),
        tick_seconds: 0,
        events: Vec::new(),
    }
}

fn failed(folder: PathBuf, shipped: bool, manifest: Manifest, reason: String) -> Found {
    Found {
        manifest,
        folder,
        shipped,
        sha256: String::new(),
        state: PluginState::Failed(reason),
        note: None,
    }
}

fn examine(folder: PathBuf, shipped: bool, state: &StateFile) -> Found {
    let text = match manifest::read_text(&folder) {
        Ok(text) => text,
        Err(reason) => return failed(folder.clone(), shipped, stub(&folder), reason),
    };
    let manifest = match manifest::parse_manifest(&text) {
        Ok(m) => m,
        Err(reason) => {
            // A plugin made for another interface may have another manifest shape: still
            // say it needs an update rather than that its manifest is wrong.
            return match manifest::peek_interface(&text) {
                Some(v) if v != INTERFACE_VERSION => {
                    let base = stub_for(&text, &stub(&folder));
                    needs_update(folder, shipped, base, v)
                }
                _ => failed(folder.clone(), shipped, stub(&folder), reason),
            };
        }
    };
    if manifest.interface != INTERFACE_VERSION {
        let v = manifest.interface;
        return needs_update(folder, shipped, manifest, v);
    }
    let folder_name = folder
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if folder_name != manifest.id {
        return failed(
            folder,
            shipped,
            manifest.clone(),
            format!(
                "The plugin's folder must be named after its id: \"{}\", not \"{folder_name}\".",
                manifest.id
            ),
        );
    }
    let dll = folder.join(&manifest.dll);
    if !dll.is_file() {
        return failed(
            folder,
            shipped,
            manifest.clone(),
            format!("The plugin file {} is missing.", manifest.dll),
        );
    }
    if !folder.join(&manifest.qml).is_file() {
        return failed(
            folder,
            shipped,
            manifest.clone(),
            format!("The plugin's window file {} is missing.", manifest.qml),
        );
    }
    let sha256 = match file_sha256(&dll) {
        Ok(h) => h,
        Err(e) => {
            return failed(
                folder,
                shipped,
                manifest.clone(),
                format!("The plugin file {} can't be read: {e}.", manifest.dll),
            )
        }
    };
    let mut note = None;
    let plugin_state = if state.is_on(&manifest.id, &sha256) {
        PluginState::On
    } else {
        if state.changed_since_on(&manifest.id, &sha256) {
            note = Some(format!(
                "{} changed since you enabled this plugin, so it is off. Enable it again to use it.",
                manifest.dll
            ));
        }
        PluginState::Off
    };
    Found {
        manifest,
        folder,
        shipped,
        sha256,
        state: plugin_state,
        note,
    }
}

/// The stub for a manifest of another shape: the folder's name, and the name and version the
/// text has when it has them.
fn stub_for(text: &str, base: &Manifest) -> Manifest {
    let mut m = base.clone();
    if let Ok(Value::Object(obj)) = serde_json::from_str::<Value>(text) {
        if let Some(Value::String(n)) = obj.get("name") {
            if !n.trim().is_empty() && n.chars().count() <= 80 {
                m.name = n.trim().to_string();
            }
        }
        if let Some(Value::String(v)) = obj.get("version") {
            if v.chars().count() <= 40 {
                m.version = v.trim().to_string();
            }
        }
    }
    m
}

fn needs_update(folder: PathBuf, shipped: bool, mut manifest: Manifest, needs: u32) -> Found {
    manifest.interface = needs;
    Found {
        manifest,
        folder,
        shipped,
        sha256: String::new(),
        state: PluginState::NeedsUpdate,
        note: Some(format!(
            "This plugin was made for interface version {needs}; this Gremlin has version {INTERFACE_VERSION}. It needs an update from its maker."
        )),
    }
}

// ---- in-call markers ------------------------------------------------------------------

fn marker_path(user_plugins: &Path, id: &str) -> PathBuf {
    user_plugins.join(format!("{id}{MARKER_ENDING}"))
}

/// A marker written before a call into a plugin and removed when the call returns. A call
/// that never returns (a hang, or Gremlin crashing inside it) leaves it behind.
#[derive(Debug)]
pub struct InCallMarker {
    path: PathBuf,
}

impl InCallMarker {
    /// Writes `<user plugins>/<id>.in-call`. An id that isn't a valid plugin id is refused.
    pub fn begin(user_plugins: &Path, id: &str) -> io::Result<InCallMarker> {
        if !manifest::valid_plugin_id(id) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "not a plugin id",
            ));
        }
        std::fs::create_dir_all(user_plugins)?;
        let path = marker_path(user_plugins, id);
        std::fs::write(&path, b"in call\n")?;
        Ok(InCallMarker { path })
    }
}

impl Drop for InCallMarker {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

/// Removes a plugin's marker (the caller does this after turning the plugin off).
pub fn clear_in_call(user_plugins: &Path, id: &str) {
    if manifest::valid_plugin_id(id) {
        let _ = std::fs::remove_file(marker_path(user_plugins, id));
    }
}

/// The ids (valid plugin ids) of the files directly in `user_plugins` ending in `ending`.
fn ids_with(user_plugins: &Path, ending: &str) -> Vec<String> {
    let Ok(read) = std::fs::read_dir(user_plugins) else {
        return Vec::new();
    };
    let mut ids: Vec<String> = read
        .filter_map(Result::ok)
        .filter(|e| e.path().is_file())
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let id = name.strip_suffix(ending)?.to_string();
            manifest::valid_plugin_id(&id).then_some(id)
        })
        .collect();
    ids.sort();
    ids
}

/// A normal quit was asked for while the plugin ran (M6): written before its last calls, so a
/// marker the end of the quit leaves behind is not taken as a crash.
pub fn note_clean_quit(user_plugins: &Path, id: &str) -> io::Result<()> {
    if !manifest::valid_plugin_id(id) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "not a plugin id",
        ));
    }
    std::fs::create_dir_all(user_plugins)?;
    std::fs::write(user_plugins.join(format!("{id}{QUIT_ENDING}")), b"quit\n")
}

/// The ids whose marker was left behind by an end that was not a normal quit: they were in a
/// call when Gremlin ended. Sorted. The caller turns them off, clears the markers and says so
/// once. Read at start: the quit notes are removed here, with the markers they excuse.
pub fn crashed_at_last_run(user_plugins: &Path) -> Vec<String> {
    let quit = ids_with(user_plugins, QUIT_ENDING);
    for id in &quit {
        let _ = std::fs::remove_file(user_plugins.join(format!("{id}{QUIT_ENDING}")));
    }
    ids_with(user_plugins, MARKER_ENDING)
        .into_iter()
        .filter(|id| {
            if quit.contains(id) {
                clear_in_call(user_plugins, id);
                false
            } else {
                true
            }
        })
        .collect()
}

/// Notes that the plugin's folder goes to the Recycle Bin at the next start (M9).
pub fn mark_remove_at_start(user_plugins: &Path, id: &str) -> io::Result<()> {
    if !manifest::valid_plugin_id(id) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "not a plugin id",
        ));
    }
    std::fs::create_dir_all(user_plugins)?;
    std::fs::write(
        user_plugins.join(format!("{id}{REMOVE_ENDING}")),
        b"remove\n",
    )
}

/// The plugins removed while their folder was held, sorted.
pub fn removals_due(user_plugins: &Path) -> Vec<String> {
    ids_with(user_plugins, REMOVE_ENDING)
}

/// The removal of a plugin is done (or no longer due).
pub fn clear_remove_at_start(user_plugins: &Path, id: &str) {
    if manifest::valid_plugin_id(id) {
        let _ = std::fs::remove_file(user_plugins.join(format!("{id}{REMOVE_ENDING}")));
    }
}
