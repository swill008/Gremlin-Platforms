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

use std::sync::{Arc, Weak};

use gremlin_core::clock::Clock;
use gremlin_core::device_zip::GmapEnv;
use gremlin_core::history::History;
use gremlin_core::library::{HistoryPort, HistoryRef, Library, LibraryEnv, LibraryFs, Steps};
use gremlin_core::library_build::LibraryBuild;
use gremlin_core::library_copy::{Copier, OpResult, PackPort, StickPort};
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
// TEMP (TMP-56): removed at J3 (the switch: the module-store ports are built with the store's folder rules)
#[cfg_attr(
    test,
    allow(
        dead_code,
        reason = "the store ports' module-store implementations come with the store's folder rules (RUST-LIBRARY-PROFILE-OPS)"
    )
)]
pub struct StoreWorld<'a> {
    pub packs: &'a dyn PackPort,
    pub sticks: &'a dyn StickPort,
    pub swap: &'a dyn SwapStore,
    pub gmap: &'a dyn GmapEnv,
}

/// The Device Library's owner.
pub struct LibraryHost {
    library: Library,
    profiles: Profiles,
    steps: Arc<Steps>,
    profile: Arc<ProfileHost>,
}

impl LibraryHost {
    /// The Library over its folder (`fs`), what the program knows (`env`), the open
    /// profile, the profile files and History. Clear History empties the Undo and Redo
    /// steps (`history.add_cleared_listener(_history_cleared)`).
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        fs: Box<dyn LibraryFs>,
        env: Box<dyn LibraryEnv>,
        clock: Arc<dyn Clock>,
        profile: Arc<ProfileHost>,
        files: Arc<dyn ProfileFiles>,
        record: Arc<dyn ProfileHistory>,
        steps_history: Arc<dyn HistoryPort>,
        history: Option<&History>,
    ) -> Self {
        let open: Arc<dyn OpenProfile> = Arc::clone(&profile) as Arc<dyn OpenProfile>;
        let named = Arc::clone(&profile);
        let mut profiles = Profiles::new(files, open, record)
            .with_names(move |device| named.connected_name(device));
        profiles.ctx = profile.load_context();
        let steps = Arc::new(Steps::new(steps_history));
        if let Some(history) = history {
            let weak: Weak<Steps> = Arc::downgrade(&steps);
            history.add_cleared_listener(move || {
                if let Some(steps) = weak.upgrade() {
                    steps.clear();
                }
            });
        }
        Self {
            library: Library::new(fs, env, clock),
            profiles,
            steps,
            profile,
        }
    }

    /// The Library's list, setups and packs.
    pub fn library(&self) -> &Library {
        &self.library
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

    // TEMP (TMP-56): removed at J3 (the switch: the module-store ports are built with the store's folder rules)
    #[cfg_attr(
        test,
        allow(
            dead_code,
            reason = "the store ports' module-store implementations come with the store's folder rules (RUST-LIBRARY-PROFILE-OPS)"
        )
    )]
    fn build<'a>(&'a self, world: &'a StoreWorld<'a>) -> LibraryBuild<'a> {
        LibraryBuild {
            lib: &self.library,
            env: world.gmap,
            profiles: &self.profiles,
        }
    }

    // TEMP (TMP-56): removed at J3 (the switch: the module-store ports are built with the store's folder rules)
    #[cfg_attr(
        test,
        allow(
            dead_code,
            reason = "the store ports' module-store implementations come with the store's folder rules (RUST-LIBRARY-PROFILE-OPS)"
        )
    )]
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
    ) -> OpResult {
        let build = self.build(world);
        Copier {
            lib: &self.library,
            profiles: &self.profiles,
            packs: world.packs,
            build: &build,
            sticks: world.sticks,
        }
        .copy(setup_key, target_name, target_guid, parts, profiles, modes)
    }

    // TEMP (TMP-56): removed at J3 (the switch: the module-store ports are built with the store's folder rules)
    #[cfg_attr(
        test,
        allow(
            dead_code,
            reason = "the store ports' module-store implementations come with the store's folder rules (RUST-LIBRARY-PROFILE-OPS)"
        )
    )]
    /// Restore to This Stick (S48): `library_copy.restore_to_stick`.
    pub fn restore_to_stick(&self, world: &StoreWorld<'_>, setup_key: &str) -> OpResult {
        let build = self.build(world);
        Copier {
            lib: &self.library,
            profiles: &self.profiles,
            packs: world.packs,
            build: &build,
            sticks: world.sticks,
        }
        .restore_to_stick(setup_key)
    }

    // TEMP (TMP-56): removed at J3 (the switch: the module-store ports are built with the store's folder rules)
    #[cfg_attr(
        test,
        allow(
            dead_code,
            reason = "the store ports' module-store implementations come with the store's folder rules (RUST-LIBRARY-PROFILE-OPS)"
        )
    )]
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
}

#[cfg(test)]
mod tests;
