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
//! OSC rows an import adds to) is [`StoreWorld`], given by the caller for each operation.
//! RUST-LIBRARY-PROFILE-OPS: their implementations over the module store wait for the
//! store's folder rules (`store.module_file`, `id_key`, `dir_of_id`), which no Rust owner
//! has yet.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Weak};

use gremlin_core::clock::Clock;
use gremlin_core::device_zip::GmapEnv;
use gremlin_core::history::History;
use gremlin_core::library::{
    HistoryPort, HistoryRecorder, HistoryRef, LibResult, Library, LibraryEnv, LibraryFs, Steps,
};
use gremlin_core::library_build::{DiskExport, Exported, LibraryBuild};
use gremlin_core::library_copy::{BuildPort, Choices, Copier, OpResult, PackPort, StickPort};
use gremlin_core::library_profiles::{OpenProfile, ProfileFiles, ProfileHistory, Profiles};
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
        };
        host.follow_renames();
        host
    }

    /// Save Profile As tells the Library the open profile's old and new path (10 S41), so
    /// Undo and Redo of a Copy, Swap or Change vJoy Output follow the profile. A record that
    /// can't be written is logged: the Save As is never held up by it.
    fn follow_renames(&self) {
        let library = Arc::downgrade(&self.library);
        self.profile.on_path_renamed(move |from, to| {
            let Some(library) = library.upgrade() else {
                return;
            };
            let kept = library.note_profile_renamed(from, to);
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
    #[cfg_attr(not(feature = "qt"), allow(dead_code, reason = "the Qt program (J3)"))]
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

    /// What Restore to This Stick would do (S48, S69).
    pub fn plan_restore(
        &self,
        world: &StoreWorld<'_>,
        setup_key: &str,
        choices: &Choices,
    ) -> OpResult {
        let build = self.build(world);
        self.copier(world, &build).plan_restore(setup_key, choices)
    }

    /// Restore to This Stick (S48): `library_copy.restore_to_stick`.
    pub fn restore_to_stick(
        &self,
        world: &StoreWorld<'_>,
        setup_key: &str,
        choices: &Choices,
    ) -> OpResult {
        let build = self.build(world);
        self.copier(world, &build)
            .restore_to_stick(setup_key, choices)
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
    /// `undo_last` (None).
    pub fn undo_change(
        &self,
        world: &StoreWorld<'_>,
        last: Option<&Map<String, Value>>,
    ) -> OpResult {
        let build = self.build(world);
        self.copier(world, &build).undo_change(last)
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

    /// `device_library.save_setup` (S12): a saved setup of the device, one per profile in
    /// `profiles` (none: the module file only).
    pub fn save_setup(
        &self,
        world: &StoreWorld<'_>,
        name: &str,
        guid: &str,
        profiles: &[String],
    ) -> LibResult {
        self.build(world)
            .save_setup(name, guid, profiles, true, "", None)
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

#[cfg(test)]
mod tests;
