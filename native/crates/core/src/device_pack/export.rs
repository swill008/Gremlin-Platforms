// SPDX-License-Identifier: GPL-3.0-only

//! The Device Pack export side (`gremlin/device_pack.py`: `export_refusal`, `_read_doc`,
//! `pack_devices`, `pack_modes`, `_ids_named`, `plan_pack`, `build_pack`, `write_pack`,
//! `save_pack`, `assemble`). The `.gmap` itself is `device_zip::build_gmap` (the one writer);
//! this is what Export reads before it (the plan) and what it does after it (the save and
//! the read back).
//!
//! What is behind a trait: [`ExportWorld`] (the live sticks, the device list, the pictures'
//! resolver, the activity trace), [`PackStore`] (module files), [`GmapEnv`] (the `.gmap`'s
//! reads) and [`ExportPort`] (the file the user picked).

use serde_json::json;

use super::*;
use crate::device_zip::{self, GmapEnv, GmapOptions, WireEnv};
use crate::library_build::{self, ExportPort, SaveFailure};
use crate::profile_model::ProfileModel;

/// What Export reads that is neither a module file nor the `.gmap`'s own reads.
pub trait ExportWorld {
    /// `store.live_devices()` as (`device.name`, `guid_text(device.device_guid)`).
    fn live_device_names(&self) -> Vec<(String, String)>;
    /// `store.known_devices()`: `{name, guid, connected, hasFile, fileName, label}` rows.
    fn known_devices(&self) -> Vec<Doc>;
    /// `HardwareProfile._resolver_for(name, guid)(reference)`: the picture's file.
    fn resolve(&self, name: &str, guid: &str, reference: &str) -> Option<PathBuf>;
    /// `activity_log.trace("SAVE", WHO, function, path, result)`.
    fn trace_save(&self, function: &str, path: &Path, result: &str);
}

/// `plan_pack`'s plan: everything Export takes from the profile and the module files.
#[derive(Debug, Clone, PartialEq)]
pub struct ExportPlan {
    pub device: String,
    pub guid: String,
    pub wires: Value,
    pub modes: Option<Vec<String>>,
    pub made_by: String,
    pub note: String,
    pub photo_path: String,
    /// No profile was open: the file has no wires, and the window says so (G2).
    pub no_profile: bool,
    /// What Export left out of the wires (unfinished actions, Send OSC targets OSC lacks).
    pub left_out: Vec<String>,
}

impl ExportPlan {
    /// The plan as Python's dict (`device`, `guid`, `wires`, `modes`, `madeBy`, `note`,
    /// `photoPath`).
    pub fn to_value(&self) -> Value {
        json!({
            "device": self.device,
            "guid": self.guid,
            "wires": self.wires,
            "modes": self.modes,
            "madeBy": self.made_by,
            "note": self.note,
            "photoPath": self.photo_path,
        })
    }
}

/// `build_pack`'s `info`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportInfo {
    pub device: String,
    pub photo_path: String,
    /// The size of the file that will be written, everything in it: the module, its pictures,
    /// the wires and the output modules of the ticked modes (G4).
    pub bytes: usize,
    pub size_text: String,
    /// No profile was open, so the file has no wires.
    pub no_profile: bool,
    /// What Export left out, as sentences ("2 unfinished actions (Play Sound on Button 3)").
    pub left_out: Vec<String>,
}

impl ExportInfo {
    /// Python's dict; `noProfile` and `leftOut` are there only when they say something.
    pub fn to_value(&self) -> Value {
        let mut value = json!({
            "device": self.device,
            "photoPath": self.photo_path,
            "bytes": self.bytes,
            "sizeText": self.size_text,
        });
        if self.no_profile {
            value["noProfile"] = json!(true);
        }
        if !self.left_out.is_empty() {
            value["leftOut"] = json!(self.left_out);
        }
        value
    }
}

/// The picture of what Export refuses to write: too big for one file (D-XI-FIXES 3).
fn too_big_text(unpacked: u64) -> String {
    let mb = 1024 * 1024;
    format!(
        "This device is too big for one file: {} MB, and the limit is {} MB. {NOT_WRITTEN}",
        unpacked.div_ceil(mb),
        crate::stores::PACK_MAX_UNPACKED / mb
    )
}

/// What a build says when nothing was written (it needs no "Export failed." before it).
const NOT_WRITTEN: &str = "Nothing was exported.";

/// The vJoy number of an output module name ("vJoy 3"); 0 for any other.
fn vjoy_number_of(name: &str) -> i64 {
    if crate::modules::is_output_name(name) && !name.to_lowercase().contains("xbox") {
        i64::from(crate::modules::vjoy_id_from_name(name))
    } else {
        0
    }
}

const NO_FILE: &str = "This device has no module file yet, so there's nothing to export.";
const TWINS_TAIL: &str = ". Export it from the Device Library, where each one has its own id.";

/// `" ".join(text.split())`.
fn fold(text: &str) -> String {
    text.split(crate::pytext::is_space)
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// `str(value or "")`.
fn text_or_empty(value: Option<&Value>) -> String {
    if device_zip::truthy(value) {
        crate::py_repr::value_str(value.unwrap_or(&Value::Null))
    } else {
        String::new()
    }
}

/// `pack_modes`' inputs: the mode of each of the device's inputs and whether it has
/// actions; `None` when there is no profile or `guid` is not an id.
pub fn pack_mode_inputs(profile: Option<&ProfileModel>, guid: &str) -> Option<Vec<(String, bool)>> {
    let profile = profile?;
    let want = device_zip::guid_hex(guid)?;
    Some(
        profile
            .inputs()
            .filter(|item| crate::modules::guid_key(&item.device_id) == want)
            .map(|item| (item.mode.clone(), !item.bindings.is_empty()))
            .collect(),
    )
}

/// `pack_modes`: the modes the device has actions in, `[{name, count}]` by name.
pub fn pack_modes(profile: Option<&ProfileModel>, guid: &str) -> Value {
    let mut counts: std::collections::BTreeMap<String, i64> = std::collections::BTreeMap::new();
    for (mode, has_actions) in pack_mode_inputs(profile, guid).unwrap_or_default() {
        if has_actions {
            let mode = if mode.is_empty() {
                "Default".to_owned()
            } else {
                mode
            };
            *counts.entry(mode).or_insert(0) += 1;
        }
    }
    Value::Array(
        counts
            .into_iter()
            .map(|(name, count)| json!({"name": name, "count": count}))
            .collect(),
    )
}

/// The Device Pack export over its owners.
pub struct PackExport<'a> {
    pub store: &'a dyn PackStore,
    pub env: &'a dyn GmapEnv,
    pub world: &'a dyn ExportWorld,
    pub port: &'a dyn ExportPort,
}

impl PackExport<'_> {
    /// `export_refusal(path)`: why a device's module file can't be exported ("" when it can).
    pub fn export_refusal(&self, path: &Path) -> String {
        if !path.is_file() {
            return NO_FILE.to_owned();
        }
        let reason = self.store.damage_of(path);
        if reason.is_empty() {
            return String::new();
        }
        // A file another program has open for a moment is not a damaged file (G14).
        if device_zip::module_busy_now(&reason) {
            return format!(
                "The module file {} can't be read right now: another program may have it \
                 open. Try again in a moment.",
                shown_path(path)
            );
        }
        format!(
            "The module file {} is damaged and can't be read, so it can't be exported. To go on, \
             choose Start Fresh on the device's card. The program keeps the damaged file.",
            shown_path(path)
        )
    }

    /// `_read_doc(path)`: a module file's content; `None` when missing, damaged or empty.
    fn read_doc(&self, path: &Path) -> Option<Doc> {
        if !path.is_file() || !self.store.damage_of(path).is_empty() {
            return None;
        }
        let text = std::fs::read_to_string(path).ok()?;
        match crate::pyjson::parse(&text).ok()? {
            Value::Object(map) if !map.is_empty() => Some(map),
            _ => None,
        }
    }

    /// `pack_devices()`: the device list with `damaged`, `canExport` and `label`.
    pub fn pack_devices(&self) -> Vec<Doc> {
        let mut rows = self.world.known_devices();
        for row in rows.iter_mut() {
            let name = text_or_empty(row.get("name"));
            let has_file = device_zip::truthy(row.get("hasFile"));
            let mut damaged = false;
            let mut busy = false;
            if has_file {
                let guid = text_or_empty(row.get("guid"));
                let path = self.store.module_file(&name, &guid);
                let reason = self.store.damage_of(&path);
                busy = device_zip::module_busy_now(&reason);
                damaged = !reason.is_empty() && !busy;
            }
            row.insert("damaged".into(), Value::Bool(damaged));
            row.insert("canExport".into(), Value::Bool(has_file && !damaged));
            let label = text_or_empty(row.get("label"));
            let base = if label.is_empty() { name } else { label };
            let shown = if damaged {
                format!("{base} (file damaged)")
            } else if busy {
                format!("{base} (file in use)")
            } else {
                base
            };
            row.insert("label".into(), Value::String(shown));
        }
        rows
    }

    /// `_ids_named(name, profile)`: {id key: id} of every device called `name`, plugged in
    /// now or in the profile's device list.
    fn ids_named(&self, name: &str, profile: Option<&ProfileModel>) -> Vec<(String, String)> {
        let want = crate::pytext::casefold(&fold(name));
        let mut found: Vec<(String, String)> = Vec::new();
        let mut add = |label: &str, guid: &str| {
            let text = guid.trim();
            let text = if text.is_empty() || text.eq_ignore_ascii_case("none") {
                ""
            } else {
                text
            };
            let key = crate::modules::stored_guid_key(text);
            if !text.is_empty()
                && !key.is_empty()
                && crate::pytext::casefold(&fold(label)) == want
                && !found.iter().any(|(k, _)| *k == key)
            {
                found.push((key, text.to_owned()));
            }
        };
        for (label, guid) in self.world.live_device_names() {
            add(&label, &guid);
        }
        if let Some(profile) = profile {
            for device in &profile.document().devices {
                add(&device.device_name, &device.device_id);
            }
        }
        found
    }

    /// `plan_pack`: what Export takes from the open profile and the module files, or why the
    /// device can't be exported (`Err`: the text Python returns).
    pub fn plan_pack(
        &self,
        device_name: &str,
        modes: Option<&[String]>,
        notes: &Doc,
        profile: Option<&ProfileModel>,
        guid: &str,
        wire_env: &dyn WireEnv,
    ) -> Result<ExportPlan, String> {
        let name = fold(device_name);
        if name.is_empty() {
            return Err("Choose a device.".to_owned());
        }
        let mut guid = guid.to_owned();
        if guid.is_empty() {
            // The name stands for one device only when exactly one has it (03 S90a).
            let ids = self.ids_named(&name, profile);
            if ids.len() > 1 {
                return Err(format!("More than one device is called {name}{TWINS_TAIL}"));
            }
            guid = ids.first().map(|(_, g)| g.clone()).unwrap_or_default();
        }
        if guid.is_empty() {
            guid = self
                .store
                .match_known_device(&name, "")
                .map(|m| m.guid)
                .unwrap_or_default();
        }
        // With its id, its own file (twins share a name).
        let path = self.store.module_file(&name, &guid);
        let refused = self.export_refusal(&path);
        if !refused.is_empty() {
            return Err(refused);
        }
        let Some(doc) = self.read_doc(&path) else {
            return Err(NO_FILE.to_owned());
        };
        // A vJoy used as an input is kept in the profile under the vJoy's own id (A4-8).
        let wires_guid = match vjoy_number_of(&name) {
            n if n > 0 && guid.is_empty() => wire_env.vjoy_guid(n),
            _ => guid.clone(),
        };
        let collected = match profile {
            Some(profile) => {
                device_zip::collect_wires_report(profile, &wires_guid, modes, wire_env)
            }
            None => device_zip::Collected {
                wires: json!({"modes": [], "actions": [], "outputs": [], "tree": {}}),
                left_out: Vec::new(),
            },
        };
        // The preview's picture: the device's background picture, else the bottom one.
        let exists = |reference: &str| self.world.resolve(&name, &guid, reference).is_some();
        let photo_ref = PackImport::new(self.store, &NoWorld).shown_photo_ref(&doc, &exists);
        let photo = if photo_ref.is_empty() {
            None
        } else {
            self.world.resolve(&name, &guid, &photo_ref)
        };
        Ok(ExportPlan {
            device: name,
            guid,
            wires: collected.wires,
            modes: modes.map(|m| m.to_vec()),
            made_by: fold(&text_or_empty(notes.get("author"))),
            note: crate::pytext::strip(&text_or_empty(notes.get("note"))).to_owned(),
            photo_path: photo.map(|p| p.display().to_string()).unwrap_or_default(),
            no_profile: profile.is_none(),
            left_out: collected.left_out,
        })
    }

    /// `build_pack(plan)`: the `.gmap` of a plan; `Err` is `OSError(text)`.
    pub fn build_pack(&self, plan: &ExportPlan) -> Result<(Vec<u8>, ExportInfo), String> {
        crate::trace_response::timed("pack.export_build", || self.build_pack_steps(plan))
    }

    fn build_pack_steps(&self, plan: &ExportPlan) -> Result<(Vec<u8>, ExportInfo), String> {
        let opts = GmapOptions {
            made_by: &plan.made_by,
            note: &plan.note,
            modes: plan.modes.as_deref(),
            ..GmapOptions::default()
        };
        let (members, lost) = device_zip::gmap_members_report(
            self.env,
            &plan.device,
            &plan.guid,
            Some(&plan.wires),
            &opts,
        )?;
        // The limit is checked on what will be written, before anything is (D-XI-FIXES 3).
        let unpacked: u64 = members.iter().map(|(_, bytes)| bytes.len() as u64).sum();
        if unpacked > crate::stores::PACK_MAX_UNPACKED {
            return Err(too_big_text(unpacked));
        }
        let data = crate::stores::PackMembers { members }
            .write()
            .map_err(|e| e.to_string())?;
        // Nothing that names the user leaves, and no image keeps hidden details (08 S138).
        let data = crate::share_file::clean(&data, &self.port.places())?;
        let mut left_out = plan.left_out.clone();
        left_out.extend(lost);
        let info = ExportInfo {
            device: plan.device.clone(),
            photo_path: plan.photo_path.clone(),
            bytes: data.len(),
            size_text: library_build::size_text(data.len()),
            no_profile: plan.no_profile,
            left_out,
        };
        Ok((data, info))
    }

    /// `write_pack(plan, dest)`: builds the plan's `.gmap` and saves it; Python's dict.
    pub fn write_pack(&self, plan: &ExportPlan, dest: &Path) -> Value {
        match self.build_pack(plan) {
            Ok((data, info)) => self.save_pack(&data, &info, dest),
            Err(why) if why.ends_with(NOT_WRITTEN) => json!({"ok": false, "error": why}),
            Err(why) => json!({"ok": false, "error": format!("Export failed. {why}")}),
        }
    }

    /// `save_pack(data, info, dest)`: written through the port, then read back; Python's
    /// dict.
    pub fn save_pack(&self, data: &[u8], info: &ExportInfo, dest: &Path) -> Value {
        crate::trace_response::timed("pack.export_write", || {
            self.save_pack_steps(data, info, dest)
        })
    }

    fn save_pack_steps(&self, data: &[u8], info: &ExportInfo, dest: &Path) -> Value {
        // Written to a temporary file, read back there, and only then renamed over the old
        // file: a file this program can't read never replaces a good one (D-XI-FIXES 3).
        if let Err(failure) = self
            .port
            .write_checked(dest, data, &library_build::readable_pack)
        {
            let result = match failure {
                SaveFailure::NotWritten(_) => "error",
                SaveFailure::Unreadable(_) => "unreadable",
            };
            self.world.trace_save("exportPack", dest, result);
            return json!({
                "ok": false,
                "error": library_build::save_failure_text(self.port, dest, &failure),
            });
        }
        self.world.trace_save("exportPack", dest, "ok");
        let mut result = json!({
            "ok": true,
            "path": dest.display().to_string(),
            "folderUrl": dest.parent().map(library_build::as_uri).unwrap_or_default(),
            "device": info.device,
            "sizeText": info.size_text,
        });
        if !info.left_out.is_empty() {
            result["leftOut"] = json!(info.left_out);
        }
        result
    }

    /// `assemble(...)`: the `.gmap` of one device; `Err`: why not.
    pub fn assemble(
        &self,
        device_name: &str,
        modes: Option<&[String]>,
        notes: &Doc,
        profile: Option<&ProfileModel>,
        guid: &str,
        wire_env: &dyn WireEnv,
    ) -> Result<(Vec<u8>, ExportInfo), String> {
        let plan = self.plan_pack(device_name, modes, notes, profile, guid, wire_env)?;
        self.build_pack(&plan)
    }
}

#[cfg(test)]
#[path = "export_tests.rs"]
mod tests;
