// SPDX-License-Identifier: GPL-3.0-only

//! `PackImport`: writing the module file and the pictures, the nothing-to-import check, put-back. Moved out of `device_pack.rs`, no change.

use crate::profile_model::actions::et_tostring;
use crate::profile_model::Controls;
use crate::profile_model::ProfileModel;
use serde_json::Map;
use serde_json::Value;
use std::collections::BTreeMap;
use std::collections::HashSet;
use std::io;
use std::path::Path;
use std::path::PathBuf;

use super::*;

// ---- writing files ------------------------------------------------------------------

impl<'a> PackImport<'a> {
    /// `store.unique_archive(path, stem)`: a free `<folder>/imported/<stem> <stamp>.json`.
    pub(super) fn unique_archive(&self, folder: &Path, stem: &str) -> PathBuf {
        let stamp = self.store.archive_stamp();
        let base = folder.join(IMPORTED);
        let mut found = base.join(format!("{stem} {stamp}.json"));
        let mut number = 2;
        while found.exists() {
            found = base.join(format!("{stem} {stamp}_{number}.json"));
            number += 1;
        }
        found
    }

    /// `_write_module`: writes one module file, keeping the previous one in its device
    /// folder's `imported/`. Returns the backup's name ("" for a new file).
    pub(super) fn write_module(
        &self,
        dest: &Path,
        merged: &Doc,
        record: &mut Vec<Written>,
    ) -> io::Result<String> {
        let previous = if dest.is_file() {
            Some(std::fs::read(dest)?)
        } else {
            None
        };
        let mut backup_name = String::new();
        if let Some(previous) = &previous {
            let folder = dest.parent().unwrap_or_else(|| Path::new(""));
            let backup = self.unique_archive(folder, "module");
            self.store.replace(&backup, previous, WHO, false)?;
            backup_name = backup
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
        }
        record.push((dest.to_path_buf(), previous));
        self.store
            .replace(dest, module_text(merged).as_bytes(), WHO, false)?;
        Ok(backup_name)
    }

    /// `_write_pictures`: writes the ticked pictures the doc names into the device
    /// folder's `pictures/`, and points the doc's refs at them. An image here with the same
    /// name and other bytes is never replaced: the incoming one gets a free name
    /// ("name (2).png"), so the chips that use the image here keep it. The same image again
    /// is not written twice.
    pub(super) fn write_pictures(
        &self,
        base: &Path,
        files: &Pictures,
        chosen: &HashSet<String>,
        doc: &mut Doc,
        record: &mut Vec<Written>,
        image: bool,
    ) -> io::Result<BTreeMap<String, String>> {
        let mut written: BTreeMap<String, String> = BTreeMap::new();
        let (targets, image_arc) = picture_targets(base, files, chosen, doc, image);
        let mut taken: HashSet<PathBuf> = targets.iter().map(|(_, d)| d.clone()).collect();
        for (arc, dest) in &targets {
            let Some(data) = files.get(arc) else {
                continue;
            };
            let mut at = dest.clone();
            if dest.is_file() {
                if std::fs::read(dest)? == *data {
                    written.insert(arc.clone(), file_name_of(dest));
                    continue;
                }
                at = free_picture_path(dest, &taken);
                taken.insert(at.clone());
            }
            record.push((at.clone(), None));
            self.store.put_picture_at(&at, data)?;
            written.insert(arc.clone(), file_name_of(&at));
        }
        point_pictures_at(doc, &written, &image_arc);
        self.take_device_photo(base, files, doc, record)?;
        Ok(written)
    }

    /// Whether Import onto the existing device `target` would change nothing, on the device
    /// or in the profile (08 S116). The module file, the pictures and the output modules are
    /// worked out as the import works them out and compared with the files; the wires are
    /// worked out by the import's own `apply_wires` on a copy of the profile, and the copy's
    /// text is compared with the profile's. What can't be compared for certain counts as a
    /// change: Logical Device or OSC inputs the import would create, a profile that isn't
    /// open, a file that is damaged or missing, and any wire the import would give a new id.
    #[allow(clippy::too_many_arguments)]
    pub fn changes_nothing(
        &self,
        loaded: &Loaded,
        target: &str,
        target_guid: &str,
        guid: &str,
        selection: &Selection,
        chosen: &HashSet<String>,
        plan: &Plan,
        limits: Option<&Controls>,
        profile: Option<&ProfileModel>,
    ) -> bool {
        let doc = &loaded.doc;
        let touches_input = INPUT_KEYS.iter().any(|k| chosen.contains(*k))
            || chosen
                .iter()
                .any(|i| i.starts_with("pic:") && picture_is_input(i, doc));
        let wires = !plan.modes.is_empty();
        let outputs = loaded.outputs.iter().any(|o| {
            let prefix = format!("out:{}.", self.output_slug(o));
            chosen.iter().any(|i| {
                i.starts_with(&prefix) || (i.starts_with("pic:") && picture_is_input(i, o))
            })
        });
        if !touches_input && !wires && !outputs {
            return false;
        }
        let tree = tree_of(&loaded.wires);
        let mut id_moves: Vec<(String, String)> = Vec::new();
        if wires {
            let Some(profile) = profile else {
                return false;
            };
            // The window names the device by its name alone when it wasn't opened from a card:
            // `guid` is then the one the store found, as for the import itself.
            // Logical Device inputs are made only when "Create missing" is ticked: with it off
            // the import leaves them alone, so they are no change. OSC's are always added.
            if guid.is_empty()
                || (selection.create_logical && !plan.missing_logical.is_empty())
                || !plan.missing_osc.is_empty()
                || !plan.osc_targets.is_empty()
            {
                return false;
            }
            // A program the user linked by hand is a change.
            if !selection.links.is_empty() {
                return false;
            }
            // The unfinished actions an input uses come along, so the copy reads back whole.
            let Ok(mut copy) = ProfileModel::load(
                &profile.xml_text_keeping_unfinished(),
                None,
                &crate::profile_model::LoadContext::default(),
            ) else {
                return false;
            };
            // The user's own exported file names its programs and sounds another way than the
            // profile does: both sides are put in the same words first.
            let words = self.same_words(loaded, plan, profile);
            move_library(&mut copy, &words);
            let plan = &Plan {
                actions: moved_blocks(&plan.actions, &words),
                ..plan.clone()
            };
            let Some(before) = profile_parts(&copy) else {
                return false;
            };
            let moves = output_moves(&loaded.outputs, &selection.outputs, &|n| {
                self.store.folder_name_for(n)
            });
            id_moves = self.action_id_moves(plan, &tree, guid, Some(&copy), &moves);
            if !id_moves.is_empty() {
                // An action id here is taken by an action that stays: a new id each time.
                return false;
            }
            let (_, undo) = self.apply_wires(
                plan,
                &tree,
                guid,
                target,
                &moves,
                false,
                Some(&mut copy),
                &id_moves,
            );
            if undo.is_none() || profile_parts(&copy).as_ref() != Some(&before) {
                return false;
            }
        }
        if touches_input {
            let arg_guid = if target_guid.is_empty() { "" } else { guid };
            let dest = self
                .store
                .module_file(target, &self.guid_by_name(target, arg_guid));
            if !self.store.damage_of(&dest).is_empty() {
                return false;
            }
            let incoming = feedback_moved(doc, &id_moves);
            if !self.module_matches(
                loaded, &incoming, &dest, chosen, "in.", target, guid, limits,
            ) {
                return false;
            }
        }
        for output in &loaded.outputs {
            let prefix = format!("out:{}.", self.output_slug(output));
            if !chosen.iter().any(|i| {
                i.starts_with(&prefix) || (i.starts_with("pic:") && picture_is_input(i, output))
            }) {
                continue;
            }
            let slug = self.output_slug(output);
            let out_label = dict_of(output.get("pack"));
            let wanted_name = selection
                .outputs
                .get(&slug)
                .filter(|n| !n.is_empty())
                .cloned()
                .unwrap_or_else(|| {
                    first_text(&[out_label.get("exportedName"), output.get("device")])
                });
            let out_name = collapse(&wanted_name);
            if out_name.is_empty()
                || doc_direction(output, &out_name) != self.direction_for(&out_name)
            {
                return false;
            }
            let out_guid = self
                .store
                .match_known_device(&out_name, "")
                .map(|m| m.guid)
                .unwrap_or_default();
            let dest = self
                .store
                .module_file(&out_name, &self.guid_by_name(&out_name, ""));
            if !self.store.damage_of(&dest).is_empty() {
                return false;
            }
            let number = vjoy_number(&out_name);
            let out_limits = self.vjoy_limits(number);
            if !self.module_matches(
                loaded,
                output,
                &dest,
                chosen,
                &prefix,
                &out_name,
                &out_guid,
                out_limits.as_ref(),
            ) {
                return false;
            }
        }
        true
    }

    /// The output module's folder name in the file (its label's slug, else its device's).
    pub(super) fn output_slug(&self, output: &Doc) -> String {
        let label = dict_of(output.get("pack"));
        let slug = first_text(&[label.get("slug")]);
        if slug.is_empty() {
            self.store
                .folder_name_for(&output.get("device").map(py_str).unwrap_or_default())
        } else {
            slug
        }
    }

    /// Whether the module file at `dest` already is what the import would write there from
    /// `incoming`: the merged module text and the pictures it writes, byte for byte.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn module_matches(
        &self,
        loaded: &Loaded,
        incoming: &Doc,
        dest: &Path,
        chosen: &HashSet<String>,
        prefix: &str,
        name: &str,
        guid: &str,
        limits: Option<&Controls>,
    ) -> bool {
        let Some(existing) = self.read_doc(dest) else {
            return false;
        };
        let Ok((mut merged, _)) = self.merge_module(
            Some(&existing),
            incoming,
            chosen,
            prefix,
            name,
            guid,
            limits,
        ) else {
            return false;
        };
        let base = dest.parent().unwrap_or_else(|| Path::new(""));
        let image = chosen.contains(&format!("{prefix}image"));
        let (targets, image_arc) = picture_targets(base, &loaded.files, chosen, &merged, image);
        let same_bytes = |path: &Path, data: &[u8]| std::fs::read(path).is_ok_and(|b| b == data);
        let mut written: BTreeMap<String, String> = BTreeMap::new();
        for (arc, at) in &targets {
            let Some(data) = loaded.files.get(arc) else {
                continue;
            };
            if !same_bytes(at, data) {
                return false;
            }
            written.insert(
                arc.clone(),
                at.file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
            );
        }
        point_pictures_at(&mut merged, &written, &image_arc);
        // Only a photo the import would write counts (the same test `take_device_photo` uses).
        if let Some(data) = self.photo_to_write(base, &loaded.files, &merged) {
            if !same_bytes(&base.join(PICTURES).join(DEVICE_PHOTO), data) {
                return false;
            }
        }
        same_document(&existing, &merged)
    }

    /// The pack's device photo when the import writes it: there is one, a background is
    /// visible and the photo's key matches that background (08 S75). One test for the import
    /// and for "would change nothing", so the two always agree.
    pub(super) fn photo_to_write<'f>(
        &self,
        base: &Path,
        files: &'f Pictures,
        doc: &Doc,
    ) -> Option<&'f [u8]> {
        let data = files.get(DEVICE_PHOTO).filter(|d| !d.is_empty())?;
        let visible = doc.get("nodes").and_then(Value::as_array).is_some_and(|n| {
            n.iter()
                .any(|v| is_background(v) && !v.get("hidden").is_some_and(truthy))
        });
        (visible && self.store.photo_key_matches(data, doc, base)).then_some(data.as_slice())
    }

    /// `_take_device_photo`: the pack's background picture goes in the device folder when
    /// it matches the background the import leaves (08 S75).
    pub(super) fn take_device_photo(
        &self,
        base: &Path,
        files: &Pictures,
        doc: &Doc,
        record: &mut Vec<Written>,
    ) -> io::Result<()> {
        let Some(data) = self.photo_to_write(base, files, doc) else {
            return Ok(());
        };
        let dest = base.join(PICTURES).join(DEVICE_PHOTO);
        let previous = if dest.is_file() {
            Some(std::fs::read(&dest)?)
        } else {
            None
        };
        record.push((dest, previous));
        self.store.write_device_photo(base, data)
    }

    /// `_put_back`: puts files back as they were before a failed import wrote them.
    pub(super) fn put_back(&self, files: &[Written]) {
        for (path, previous) in files.iter().rev() {
            let _ = match previous {
                None => self.store.delete_path(path),
                Some(bytes) => self.store.replace(path, bytes, WHO, true),
            };
            undo::drop_empty_sounds(path);
        }
    }
}

/// Whether the module file `existing` already holds what an import would write (`merged`):
/// the two documents are compared, not their text. The binding (this PC's own name and id of
/// the device, which no file carries), spaces in the device's name, what the merge only fills
/// in when the file lacks it (empty claim lists and names, empty calibration) and the order of
/// the claim's lists and of the keys are not a difference.
pub(super) fn same_document(existing: &Doc, merged: &Doc) -> bool {
    fn tidy(doc: &Doc, like: &Doc) -> Doc {
        let mut out = doc.clone();
        for key in ["boundName", "boundGuidLocal"] {
            out.shift_remove(key);
        }
        if let Some(Value::String(name)) = out.get_mut("device") {
            *name = collapse(name);
        }
        let empty_object =
            |v: Option<&Value>| v.and_then(Value::as_object).is_some_and(Map::is_empty);
        if !like.contains_key("calibration") && empty_object(out.get("calibration")) {
            out.shift_remove("calibration");
        }
        let held = dict_of(like.get("claim"));
        if let Some(Value::Object(claim)) = out.get_mut("claim") {
            for key in ["buttons", "axes", "hats", "keys"] {
                let empty = claim
                    .get(key)
                    .and_then(Value::as_array)
                    .is_some_and(Vec::is_empty);
                if empty && !held.contains_key(key) {
                    claim.shift_remove(key);
                } else if let Some(Value::Array(items)) = claim.get_mut(key) {
                    items.sort_by_key(|v| py_int(v).unwrap_or(0));
                }
            }
            if !held.contains_key("friendly") && empty_object(claim.get("friendly")) {
                claim.shift_remove("friendly");
            }
        }
        out
    }
    tidy(existing, existing) == tidy(merged, existing)
}

/// What the profile's saved text would hold, order aside: its actions, its inputs and its
/// modes. The profile is written with its own writer and read again, so what is compared is
/// what Save and a later Load would give (white space, the actions no input uses, inputs
/// with no wires, the order a replaced device's inputs and actions come back in), not how
/// the elements were built in memory. None: the text doesn't read back.
pub(super) fn profile_parts(
    profile: &ProfileModel,
) -> Option<(Vec<String>, Vec<String>, Vec<String>)> {
    let again = ProfileModel::load(
        &profile.xml_text_keeping_unfinished(),
        None,
        &crate::profile_model::LoadContext::default(),
    )
    .ok()?;
    let mut actions: Vec<String> = again.library().iter().map(et_tostring).collect();
    actions.sort();
    let mut inputs: Vec<String> = again.inputs().map(input_xml).collect();
    inputs.sort();
    let mut modes = again.mode_names();
    modes.sort();
    Some((actions, inputs, modes))
}

/// The pictures an import writes into a device folder: (name in the file, where it goes),
/// and the device image's name in the file ("" when it isn't taken).
pub(super) fn picture_targets(
    base: &Path,
    files: &Pictures,
    chosen: &HashSet<String>,
    doc: &Doc,
    image: bool,
) -> (Vec<(String, PathBuf)>, String) {
    let folder = base.join(PICTURES);
    let mut wanted: HashSet<String> = chosen
        .iter()
        .filter_map(|i| i.strip_prefix("pic:").map(str::to_owned))
        .collect();
    let mut used: HashSet<String> = HashSet::new();
    let nodes = doc
        .get("nodes")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    for node in nodes.iter().filter(|n| n.is_object()) {
        let name = path_name(&node.get("src").map(py_str).unwrap_or_default());
        if !name.is_empty() {
            used.insert(name);
        }
    }
    let image_arc = if image {
        path_name(&device_image_ref(doc))
    } else {
        String::new()
    };
    if !image_arc.is_empty() {
        wanted.insert(image_arc.clone());
        used.insert(image_arc.clone());
    }
    let mut out = Vec::new();
    for (arc, _) in files.iter() {
        if arc.replace('\\', "/").contains('/') {
            continue;
        }
        if !wanted.contains(arc) || !used.contains(arc) {
            continue;
        }
        out.push((arc.clone(), folder.join(safe_picture_name(arc, arc))));
    }
    (out, image_arc)
}

pub(super) fn file_name_of(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// A picture path next to `dest` that nothing uses: "name (2).png", "name (3).png"...
pub(super) fn free_picture_path(dest: &Path, taken: &HashSet<PathBuf>) -> PathBuf {
    let name = file_name_of(dest);
    let (stem, ext) = (stem_of(&name).to_owned(), suffix_of(&name).to_owned());
    let mut number = 2;
    loop {
        let found = dest.with_file_name(format!("{stem} ({number}){ext}"));
        if !found.exists() && !taken.contains(&found) {
            return found;
        }
        number += 1;
    }
}

/// Points the map's chips and the device image at the pictures just written.
pub(super) fn point_pictures_at(
    doc: &mut Doc,
    written: &BTreeMap<String, String>,
    image_arc: &str,
) {
    if let Some(nodes) = doc.get_mut("nodes").and_then(Value::as_array_mut) {
        for node in nodes.iter_mut().filter(|n| n.is_object()) {
            let key = path_name(&node.get("src").map(py_str).unwrap_or_default());
            if let Some(file) = written.get(&key) {
                node["src"] = picture_ref(file).into();
            }
        }
    }
    if let Some(file) = written.get(image_arc) {
        doc.insert(DEVICE_IMAGE_KEY.into(), picture_ref(file).into());
    }
}

pub(super) fn picture_is_input(item: &str, doc: &Doc) -> bool {
    let arc = item.strip_prefix("pic:").unwrap_or("");
    doc.get("nodes")
        .and_then(Value::as_array)
        .is_some_and(|nodes| {
            nodes.iter().any(|n| {
                n.is_object() && path_name(&n.get("src").map(py_str).unwrap_or_default()) == arc
            })
        })
}

pub(super) fn damaged_text(path: &Path) -> String {
    format!(
        "Nothing was imported because the module file {} is damaged. To go on, choose \
         Start Fresh on the device's card. The program keeps the damaged file.",
        shown_path(path)
    )
}
