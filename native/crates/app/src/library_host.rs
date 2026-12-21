// SPDX-License-Identifier: GPL-3.0-only

//! J1 group D: the Device Library's owner in the app (the Rust twin of
//! `gremlin.device_library`'s list, setups and packs, `gremlin.library_undo`'s steps and
//! `gremlin.library_profiles`), over the Rust owners: the open profile
//! ([`ProfileHost`], the Library's `OpenProfile`), the profile files
//! ([`AppProfileFiles`], one write path with the open profile's Save), History
//! (`core::history::History` through [`HistorySteps`] and the profile save record) and the
//! Library's own folder (`core::library::Library` over `DiskFs`). One writer per file: the
//! Library's list, setups and packs go through [`LibraryHost::library`] only; the profiles
//! a Copy, Restore or Swap changes through [`LibraryHost::profiles`] (the open one in
//! memory, the others on disk).
//!
//! The module-store side of Copy, Restore and Swap (`PackPort`, `StickPort`, `SwapStore`,
//! `GmapEnv`: the module store's folder rules, the device photos, the Logical Device and
//! OSC rows an import adds to) is [`StoreWorld`], given by the caller for each operation
//! (`LibraryStore` implements them, `library_store.rs`).

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};
use std::time::Duration;

use gremlin_core::clock::Clock;
use gremlin_core::device_zip::GmapEnv;
use gremlin_core::history::History;
use gremlin_core::library::{
    DeviceRow, HistoryPort, HistoryRecorder, HistoryRef, LibResult, Library, LibraryEnv, LibraryFs,
    Steps,
};
use gremlin_core::library_build::{DiskExport, Exported, LibraryBuild};
use gremlin_core::library_copy::{
    bindings_home, BuildPort, Choices, Copier, CurrentPack, Edited, OpResult, PackPort,
    ProfilePort, StickPort,
};
use gremlin_core::library_profiles::{
    OpenProfile, ProfileFiles, ProfileHistory, ProfileRow, Profiles,
};
use gremlin_core::library_swap::{Stick, SwapStore, Swapper};
use serde_json::{json, Map, Value};

use crate::profile_host::ProfileHost;

/// History as the Library's Undo and Redo use it (`library_undo.recorded_since`,
/// `put_back`): the entries from a time on, newest first; History's own Restore of one
/// (`history_restore.restore`, never outside the usual folders without asking); several
/// put back as one group in the "modules" area.
pub struct HistorySteps {
    history: Arc<History>,
}

impl HistorySteps {
    pub fn new(history: Arc<History>) -> Self {
        Self { history }
    }
}

fn text_of(entry: &Map<String, Value>, key: &str) -> String {
    match entry.get(key) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    }
}

impl HistoryPort for HistorySteps {
    fn recorded_since(&self, since: f64) -> Vec<HistoryRef> {
        // `float(e.get("at") or 0) >= since`, in History's order (newest first).
        self.history
            .entries(None)
            .into_iter()
            .filter_map(|entry| {
                let at = entry.get("at").and_then(Value::as_f64).unwrap_or(0.0);
                (at >= since).then(|| HistoryRef {
                    id: text_of(&entry, "id"),
                    kind: text_of(&entry, "kind"),
                    title: text_of(&entry, "title"),
                    at,
                })
            })
            .collect()
    }

    fn restore(&self, id: &str, which: &str) -> Result<String, String> {
        let out = self.history.restore(id, which, false);
        if out.ok {
            Ok(out.message)
        } else {
            Err(out.message)
        }
    }

    fn begin_group(&self, title: &str, which: &str, ids: &[String]) -> String {
        let mut named = Map::new();
        named.insert("title".into(), Value::String(title.to_owned()));
        let mut extra = Map::new();
        extra.insert("of".into(), json!(ids.first().cloned().unwrap_or_default()));
        extra.insert("ofAll".into(), json!(ids));
        extra.insert("restore".into(), json!(which));
        self.history.begin_group(
            &self.history.restore_title(&named, which),
            "modules",
            Some(extra),
        )
    }

    fn end_group(&self, token: &str) {
        self.history.end_group(token);
    }
}

/// The module-store side of Copy, Restore and Swap, for one operation.
pub struct StoreWorld<'a> {
    pub packs: &'a dyn PackPort,
    pub sticks: &'a dyn StickPort,
    pub swap: &'a dyn SwapStore,
    pub gmap: &'a dyn GmapEnv,
}

/// The Device Library's owner.
pub struct LibraryHost {
    library: Arc<Library>,
    profiles: Profiles,
    steps: Arc<Steps>,
    profile: Arc<ProfileHost>,
    /// What `profiles` reads, kept to list the saved profiles one file at a time.
    files: Arc<dyn ProfileFiles>,
    record: Arc<dyn ProfileHistory>,
    open: Arc<dyn OpenProfile>,
}

/// The profile files with only one of them listed: asks of one profile of
/// `saved_profiles_using` without reading the others.
struct OnePath {
    inner: Arc<dyn ProfileFiles>,
    path: String,
}

impl ProfileFiles for OnePath {
    fn profile_files(&self) -> std::io::Result<Vec<String>> {
        Ok(vec![self.path.clone()])
    }
    fn recent(&self) -> Vec<String> {
        Vec::new()
    }
    fn is_file(&self, path: &str) -> bool {
        self.inner.is_file(path)
    }
    fn read(&self, path: &str) -> std::io::Result<Vec<u8>> {
        self.inner.read(path)
    }
    fn write(&self, path: &str, bytes: &[u8]) -> std::io::Result<()> {
        self.inner.write(path, bytes)
    }
    fn key(&self, path: &str) -> String {
        self.inner.key(path)
    }
}

impl LibraryHost {
    /// The Library over its folder (`fs`), what the program knows (`env`), the open
    /// profile, the profile files and History. Each Library change is a History entry of
    /// its own (`device_library._finish`) in `history`; Clear History empties the Undo and
    /// Redo steps (`history.add_cleared_listener(_history_cleared)`).
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        fs: Box<dyn LibraryFs>,
        env: Box<dyn LibraryEnv>,
        clock: Arc<dyn Clock>,
        profile: Arc<ProfileHost>,
        files: Arc<dyn ProfileFiles>,
        record: Arc<dyn ProfileHistory>,
        steps_history: Arc<dyn HistoryPort>,
        history: Option<&Arc<History>>,
    ) -> Self {
        let open: Arc<dyn OpenProfile> = Arc::clone(&profile) as Arc<dyn OpenProfile>;
        let named = Arc::clone(&profile);
        let (kept_files, kept_record, kept_open) =
            (Arc::clone(&files), Arc::clone(&record), Arc::clone(&open));
        let mut profiles = Profiles::new(files, open, record)
            .with_names(move |device| named.connected_name(device));
        profiles.ctx = profile.load_context();
        let steps = Arc::new(Steps::new(steps_history));
        let mut library = Library::new(fs, env, clock);
        if let Some(history) = history {
            library = library.with_recorder(Arc::new(HistoryRecorder(Arc::downgrade(history))));
            let weak: Weak<Steps> = Arc::downgrade(&steps);
            history.add_cleared_listener(move || {
                if let Some(steps) = weak.upgrade() {
                    steps.clear();
                }
            });
        }
        let host = Self {
            library: Arc::new(library),
            profiles,
            steps,
            profile,
            files: kept_files,
            record: kept_record,
            open: kept_open,
        };
        host.follow_renames();
        host
    }

    /// Save Profile As tells the Library the open profile's old and new path (10 S41), so
    /// Undo and Redo of a Copy, Swap or Change vJoy Output follow the profile. A record that
    /// can't be written is logged: the Save As is never held up by it.
    fn follow_renames(&self) {
        let library = Arc::downgrade(&self.library);
        let open = Arc::clone(&self.open);
        self.profile.on_path_renamed(move |from, to| {
            let Some(library) = library.upgrade() else {
                return;
            };
            // Told after the profile's lock is let go, so reading which one is open can't wait.
            let model = gremlin_core::library_profiles::open_model_of(open.as_ref());
            let kept = library.note_profile_renamed(from, to, &model.unwrap_or_default());
            if !kept.ok {
                log::warn!(
                    target: "system",
                    "Device Library: the profile's new path wasn't kept ({})",
                    kept.error
                );
            }
        });
    }

    /// Tests: the Library with its own clock zone and keys.
    #[cfg(test)]
    pub fn with_library(mut self, f: impl FnOnce(Library) -> Library) -> Self {
        let library = Arc::try_unwrap(self.library)
            .ok()
            .expect("the Library is not shared yet");
        self.library = Arc::new(f(library));
        self.follow_renames();
        self
    }

    /// The Library's list, setups and packs.
    pub fn library(&self) -> &Library {
        &self.library
    }

    /// The same Library, shared (the search index's Device Library source reads it).
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "used by the Qt program (feature qt)")
    )]
    pub fn library_shared(&self) -> Arc<Library> {
        Arc::clone(&self.library)
    }

    /// The profiles a Library change edits (the open one in memory, the others on disk).
    pub fn profiles(&self) -> &Profiles {
        &self.profiles
    }

    /// This session's Undo and Redo steps.
    pub fn steps(&self) -> &Steps {
        &self.steps
    }

    /// The open profile's owner.
    pub fn profile(&self) -> &Arc<ProfileHost> {
        &self.profile
    }

    fn build<'a>(&'a self, world: &'a StoreWorld<'a>) -> LibraryBuild<'a> {
        LibraryBuild {
            lib: &self.library,
            env: world.gmap,
            profiles: &self.profiles,
        }
    }

    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the program's Library wiring (feature qt)")
    )]
    /// `device_library.autosave(name, guid, trigger, reason, profiles)` (S16-S20): an autosave
    /// of the stick, one per profile the action changes. Not `ok`: the caller must not go on.
    pub fn autosave(
        &self,
        world: &StoreWorld<'_>,
        name: &str,
        guid: &str,
        trigger: &str,
        reason: &str,
        profiles: &[String],
    ) -> LibResult {
        self.build(world)
            .autosave(name, guid, trigger, reason, profiles)
    }

    /// Copy to Another Stick (S22-S25): `library_copy.copy`.
    #[allow(clippy::too_many_arguments)]
    pub fn copy(
        &self,
        world: &StoreWorld<'_>,
        setup_key: &str,
        target_name: &str,
        target_guid: &str,
        parts: &[String],
        profiles: &[String],
        modes: &[String],
        choices: &Choices,
    ) -> OpResult {
        let build = self.build(world);
        self.copier(world, &build).copy(
            setup_key,
            target_name,
            target_guid,
            parts,
            profiles,
            modes,
            choices,
        )
    }

    /// What Make Active would do (S81, S48, S69): `Copier::plan_active`.
    pub fn plan_active(
        &self,
        world: &StoreWorld<'_>,
        setup_key: &str,
        choices: &Choices,
    ) -> OpResult {
        let build = self.build(world);
        self.copier(world, &build).plan_active(setup_key, choices)
    }

    /// Make Active (S81): `Copier::make_active`; `edits` is what to do with the stick's
    /// edits since the active configuration was saved ("new", "replace", "drop" or "").
    pub fn make_active(
        &self,
        world: &StoreWorld<'_>,
        setup_key: &str,
        choices: &Choices,
        edits: &str,
    ) -> OpResult {
        let build = self.build(world);
        self.copier(world, &build)
            .make_active(setup_key, choices, edits)
    }

    /// Swap with Another Stick (S26-S28): `library_swap.swap`.
    pub fn swap(
        &self,
        world: &StoreWorld<'_>,
        first: &Stick,
        second: &Stick,
        parts: &[String],
        profiles: &[String],
    ) -> OpResult {
        let build = self.build(world);
        Swapper {
            lib: &self.library,
            profiles: &self.profiles,
            build: &build,
            store: world.swap,
        }
        .swap(first, second, parts, profiles)
    }

    fn copier<'a>(&'a self, world: &'a StoreWorld<'a>, build: &'a LibraryBuild<'a>) -> Copier<'a> {
        Copier {
            lib: &self.library,
            profiles: &self.profiles,
            packs: world.packs,
            build,
            sticks: world.sticks,
        }
    }

    fn swapper<'a>(
        &'a self,
        world: &'a StoreWorld<'a>,
        build: &'a LibraryBuild<'a>,
    ) -> Swapper<'a> {
        Swapper {
            lib: &self.library,
            profiles: &self.profiles,
            build,
            store: world.swap,
        }
    }

    /// What Copy would do (S23): `library_copy.plan_copy`.
    #[allow(clippy::too_many_arguments)]
    pub fn plan_copy(
        &self,
        world: &StoreWorld<'_>,
        setup_key: &str,
        target_name: &str,
        target_guid: &str,
        parts: &[String],
        profiles: &[String],
        modes: &[String],
        choices: &Choices,
    ) -> OpResult {
        let build = self.build(world);
        self.copier(world, &build).plan_copy(
            setup_key,
            target_name,
            target_guid,
            parts,
            profiles,
            modes,
            choices,
        )
    }

    /// `library_copy.plan_output` (S30-S31).
    pub fn plan_output(
        &self,
        world: &StoreWorld<'_>,
        name: &str,
        guid: &str,
        moves: &BTreeMap<i64, i64>,
        other: bool,
        profiles: &[String],
    ) -> OpResult {
        let build = self.build(world);
        self.copier(world, &build)
            .plan_output(name, guid, moves, other, profiles)
    }

    /// `library_copy.change_output` (S30-S32).
    pub fn change_output(
        &self,
        world: &StoreWorld<'_>,
        name: &str,
        guid: &str,
        moves: &BTreeMap<i64, i64>,
        other: bool,
        profiles: &[String],
    ) -> OpResult {
        let build = self.build(world);
        self.copier(world, &build)
            .change_output(name, guid, moves, other, profiles)
    }

    /// `library_copy.undo_change` (`last`: the change as `last_change` gave it) and
    /// `undo_last` (None). `anyway`: the user said yes to its question (files saved again
    /// since the change, S41, question 8 a).
    pub fn undo_change(
        &self,
        world: &StoreWorld<'_>,
        last: Option<&Map<String, Value>>,
        anyway: bool,
    ) -> OpResult {
        let build = self.build(world);
        let copier = self.copier(world, &build);
        if anyway {
            copier.undo_change_anyway(last)
        } else {
            copier.undo_change(last)
        }
    }

    /// The profiles of the change `last`, under the names they have now (S41, Redo).
    pub fn follow_profiles(
        &self,
        world: &StoreWorld<'_>,
        paths: &[String],
        last: &Map<String, Value>,
    ) -> Vec<String> {
        let build = self.build(world);
        self.copier(world, &build).follow_profiles(paths, last)
    }

    /// `library_swap.plan_swap` (S27).
    pub fn plan_swap(
        &self,
        world: &StoreWorld<'_>,
        first: &Stick,
        second: &Stick,
        profiles: &[String],
        parts: &[String],
    ) -> OpResult {
        let build = self.build(world);
        self.swapper(world, &build)
            .plan_swap(first, second, parts, profiles)
    }

    /// Save Configuration to Library (S75): one configuration of the device with the
    /// bindings of `profile` (None: none). It becomes the active one when its bindings
    /// come from the open profile or it has none.
    pub fn save_configuration(
        &self,
        world: &StoreWorld<'_>,
        name: &str,
        guid: &str,
        profile: Option<&str>,
        title: &str,
        description: &str,
    ) -> LibResult {
        let build = self.build(world);
        let from_open = match profile {
            None => true,
            Some(path) => self.profiles.is_open_path(path),
        };
        if !from_open {
            return build.save_configuration(name, guid, profile, title, description);
        }
        // The save and its mark are one History entry.
        let mut out = LibResult::default();
        self.library.changing_together(|| {
            out = build.save_configuration(name, guid, profile, title, description);
            if !out.ok {
                return out.error.clone();
            }
            let (Some(device), Some(setup)) = (
                out.setups.first().map(|s| s.device.clone()),
                out.keys.first().cloned(),
            ) else {
                return String::new();
            };
            let open = self.profiles.open_path().unwrap_or_default();
            let marked = self
                .copier(world, &build)
                .mark_active(&device, &setup, &open);
            if !marked.ok {
                out.warnings.push(format!(
                    "It was saved, but couldn't be made the active configuration: {}",
                    marked.error
                ));
            }
            String::new()
        });
        out
    }

    /// What the stick has been edited since its active configuration was saved (S82).
    pub fn edited(&self, world: &StoreWorld<'_>, device: &DeviceRow) -> Option<Edited> {
        let build = self.build(world);
        self.copier(world, &build).edited(device)
    }

    /// The saved profiles that may hold bindings (the profiles folder and the Recent list,
    /// each file once), without the open one.
    pub fn saved_profile_paths(&self) -> Vec<String> {
        let open = self.profiles.open_path().unwrap_or_default();
        let mut seen = std::collections::HashSet::new();
        let mut found = Vec::new();
        let listed = self.files.profile_files().unwrap_or_default();
        for path in listed.into_iter().chain(self.files.recent()) {
            let key = self.files.key(&path);
            if !open.is_empty() && key == self.files.key(&open) {
                continue;
            }
            if seen.insert(key) {
                found.push(path);
            }
        }
        found
    }

    /// `saved_profiles_using` for one saved profile and one device: its row, when it has
    /// bindings for the device (or can't be read and names it); reads only that file.
    pub fn saved_profile_row(&self, path: &str, guid: &str) -> Option<ProfileRow> {
        let mut one = Profiles::new(
            Arc::new(OnePath {
                inner: Arc::clone(&self.files),
                path: path.to_owned(),
            }),
            Arc::clone(&self.open),
            Arc::clone(&self.record),
        );
        one.ctx = self.profile.load_context();
        one.saved_profiles_using(&[guid.to_owned()], "")
            .into_iter()
            .next()
    }

    /// The saved profile, other than the open one, whose bindings a stick's settings now are
    /// read with ([`bindings_home`]); None: the open profile, also for an active mark whose own
    /// profile is gone, unreadable or another never-saved one. For `now_stamp` and
    /// `current_pack` alike.
    pub(crate) fn named_profile(&self, device: &DeviceRow) -> Option<String> {
        let home = bindings_home(&self.profiles, device.active.as_ref()?);
        let path = home.path.filter(|_| home.own)?;
        (!self.profiles.is_open_path(&path)).then_some(path)
    }

    /// The module and bindings digests of the stick now, with the profile `named_profile`
    /// chooses: what a cached read of its settings is good for.
    pub fn now_stamp(&self, world: &StoreWorld<'_>, device: &DeviceRow) -> Option<String> {
        let build = self.build(world);
        let named = self
            .named_profile(device)
            .unwrap_or_else(|| self.profiles.open_path().unwrap_or_default());
        let now = self.copier(world, &build).now(device, &named)?;
        Some(format!("{}|{}", now.module, now.bindings))
    }

    /// The device's settings now as a device file, with the bindings of the profile its
    /// active configuration names, else of the open one (S78, S79).
    pub fn current_pack(
        &self,
        world: &StoreWorld<'_>,
        device_key: &str,
    ) -> Result<CurrentPack, String> {
        let build = self.build(world);
        let named = self
            .library
            .device(device_key)
            .and_then(|row| self.named_profile(&row));
        if let Some(named) = named {
            let mut built = None;
            let read = self.profiles.read(&named, &mut |model| {
                built = Some(build.current_pack(device_key, Some(model)));
            });
            if let (Ok(()), Some(built)) = (read, built) {
                return built;
            }
        }
        self.profile
            .with_open(|model| build.current_pack(device_key, Some(&*model)))
    }

    /// `device_library.export_setup` (S14).
    pub fn export_setup(
        &self,
        world: &StoreWorld<'_>,
        key: &str,
        dest: &Path,
        port: &DiskExport,
    ) -> Exported {
        self.build(world).export_setup(key, dest, port)
    }

    /// `device_library.export_current` (S44), the open profile's bindings in it: the pack is
    /// built while the open profile is held, then written after it is let go (the write runs
    /// through `background`, which turns the event loop; LIB-BG-PACKS).
    pub fn export_current(
        &self,
        world: &StoreWorld<'_>,
        key: &str,
        dest: &Path,
        port: &DiskExport,
    ) -> Exported {
        let build = self.build(world);
        let built = self
            .profile
            .with_open(|open| build.current_pack(key, Some(&*open)));
        build.export_current(key, dest, built, port)
    }
}

/// How long a refresh waits for the others asked in the same burst of changes.
pub const REFRESH_BUNDLE: Duration = Duration::from_millis(300);

/// `refresh`, asked any number of times, runs at most once per [`REFRESH_BUNDLE`], on a
/// timer of `clock`: an open Device Library follows every change of the open profile or of
/// the bindings (S82) without reading the list for each of a burst's notices.
#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "the program's Library wiring (feature qt)")
)]
pub fn bundled(
    clock: Arc<dyn Clock>,
    refresh: Arc<dyn Fn() + Send + Sync>,
) -> Arc<dyn Fn() + Send + Sync> {
    let waiting = Arc::new(AtomicBool::new(false));
    Arc::new(move || {
        if waiting.swap(true, Ordering::SeqCst) {
            return;
        }
        let (done, run) = (Arc::clone(&waiting), Arc::clone(&refresh));
        let timer = clock.call_after(
            "Device Library follow",
            REFRESH_BUNDLE,
            Box::new(move || {
                done.store(false, Ordering::SeqCst);
                run();
            }),
        );
        if !timer.is_alive() {
            // No timer could be made: the next ask tries again.
            waiting.store(false, Ordering::SeqCst);
        }
    })
}

#[cfg(test)]
pub(crate) mod tests;
