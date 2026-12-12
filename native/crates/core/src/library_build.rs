// SPDX-License-Identifier: GPL-3.0-only

//! [`BuildPort`] over the Device Library and the `.gmap` build chain: the glue
//! `gremlin/device_library.py` has in `autosave`, `save_setup`, `_keep` and
//! `current_pack`. The first half of `_keep` (build and read back each pack) is
//! [`device_zip::keep_drafts`]; the second half (write, read back, list, limit) is
//! [`Library::keep_setups`]. Nothing here touches the disk itself.
//!
//! Spec: `claude/program-map/10-device-library.md` (S12, S16-S20, S22).
//!
//! Python reads the list (`_load`) before it reads the profiles, so a damaged list is
//! reported before a profile that can't be read; `keep` checks it first the same way.

use crate::device_zip::{self, GmapEnv, KeepRequest};
use crate::library::{LibResult, Library};
use crate::library_copy::{BuildPort, CurrentPack, ProfilePort};
use crate::profile_model::ProfileModel;

/// The Device Library with what builds a stick's `.gmap`.
pub struct LibraryBuild<'a> {
    pub lib: &'a Library,
    pub env: &'a dyn GmapEnv,
    pub profiles: &'a dyn ProfilePort,
}

impl LibraryBuild<'_> {
    /// `_keep` (the part `autosave` and `save_setup` share): drafts, then the list.
    #[allow(clippy::too_many_arguments)]
    fn keep(
        &self,
        name: &str,
        guid: &str,
        paths: &[String],
        origin: &str,
        own: bool,
        reason: &str,
        parts: Option<&[String]>,
        mark_deleted: bool,
        keep_damaged: bool,
    ) -> LibResult {
        let own_name = self.lib.own_name(name, guid);
        if own_name.is_empty() {
            return bad("Choose a device.");
        }
        let title = if origin == "autosave" {
            format!("Autosave: {reason}")
        } else {
            let shown = self.lib.shown(&own_name, guid);
            let shown = if shown.is_empty() {
                own_name.as_str()
            } else {
                &shown
            };
            format!("Saved {shown} to the Device Library")
        };
        // Python reads the list first: a damaged one is reported before any profile.
        let damaged = self.lib.list_error();
        if !damaged.is_empty() {
            return bad(damaged);
        }
        let req = KeepRequest {
            origin,
            own,
            reason,
            parts,
            name: "",
            keep_damaged,
        };
        let drafts =
            match device_zip::keep_drafts(self.env, self.profiles, &own_name, guid, paths, &req) {
                Ok(d) => d,
                Err(e) => return bad(e),
            };
        self.lib
            .keep_setups(&own_name, guid, &drafts, mark_deleted, &title)
    }

    /// `save_setup` (S12): a saved setup of the device, one per profile in `paths`
    /// (none: the module file only). `parts` None keeps every part.
    pub fn save_setup(
        &self,
        name: &str,
        guid: &str,
        paths: &[String],
        own: bool,
        reason: &str,
        parts: Option<&[String]>,
    ) -> LibResult {
        self.keep(
            name,
            guid,
            paths,
            if own { "user" } else { "autosave" },
            own,
            reason,
            parts,
            false,
            false,
        )
    }
}

fn bad(error: impl Into<String>) -> LibResult {
    LibResult {
        ok: false,
        error: error.into(),
        ..LibResult::default()
    }
}

impl BuildPort for LibraryBuild<'_> {
    /// `autosave` (S16-S20).
    fn autosave(
        &self,
        name: &str,
        guid: &str,
        trigger: &str,
        reason: &str,
        profiles: &[String],
    ) -> LibResult {
        let plan = match Library::autosave_plan(trigger, reason) {
            Ok(p) => p,
            Err(e) => return bad(e),
        };
        let paths: &[String] = if plan.with_profiles { profiles } else { &[] };
        let mut out = self.keep(
            name,
            guid,
            paths,
            "autosave",
            false,
            &plan.reason,
            plan.parts.as_deref(),
            plan.mark_deleted,
            true,
        );
        if !out.ok {
            out.error = format!("The autosave could not be kept: {}", out.error);
        }
        out
    }

    /// `current_pack` (S22): the device's checks, then its settings built in memory.
    fn current_pack(
        &self,
        key: &str,
        profile: Option<&ProfileModel>,
    ) -> Result<CurrentPack, String> {
        let Some(row) = self.lib.device(key) else {
            return Err("That device is no longer in the Device Library.".into());
        };
        if row.module.is_empty() && row.state != "connected" {
            return Err(format!(
                "{} has no settings here now: copy one of its saved setups instead.",
                row.name
            ));
        }
        let own = if row.own_name.is_empty() {
            row.name.as_str()
        } else {
            row.own_name.as_str()
        };
        device_zip::current_pack(self.env, own, &row.guid, profile)
    }
}

#[cfg(test)]
mod tests;
