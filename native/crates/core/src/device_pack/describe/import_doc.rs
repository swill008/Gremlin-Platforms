// SPDX-License-Identifier: GPL-3.0-only

//! `PackImport`'s describe and preview answers: `describe_zip`, `preview_import`, `preview_new`, `_titles`, `_pack_drivers`.

use super::super::*;
use super::driver_text::{action_blocks, driver_notes, moved_actions, needs};
use super::item_rows::{clip, item, zip_pictures};
use super::sections::{is_checks, section, split_sections};
use super::wire_text::wire_lines;

fn strings_value(items: &[String]) -> Value {
    Value::Array(items.iter().cloned().map(Value::String).collect())
}

/// `shown_photo_ref`'s bottom background picture: `device_photo_ref`.
pub(super) fn bottom_photo_ref(doc: &Doc) -> String {
    doc.get("nodes")
        .and_then(Value::as_array)
        .and_then(|nodes| {
            nodes.iter().find(|n| {
                is_background(n) && n.get("shape").and_then(Value::as_str) == Some("image")
            })
        })
        .map(|n| normal_ref(&n.get("src").map(py_str).unwrap_or_default()))
        .unwrap_or_default()
}

/// `visible_background(doc)` is not empty: a background node that is not hidden.
fn has_visible_background(doc: &Doc) -> bool {
    doc.get("nodes")
        .and_then(Value::as_array)
        .is_some_and(|nodes| {
            nodes
                .iter()
                .any(|n| is_background(n) && !n.get("hidden").is_some_and(truthy))
        })
}

/// The shown names of rows ("label", else "uid").
fn row_labels(rows: &[Doc], keys: &[&str]) -> Vec<String> {
    rows.iter()
        .map(|row| {
            let wanted: Vec<Option<&Value>> = keys.iter().map(|k| row.get(*k)).collect();
            first_text(&wanted)
        })
        .collect()
}

impl<'a> PackImport<'a> {
    /// Why the import of these pieces can't be done, in words ("" when it can): the same
    /// refusals `apply_zip` makes, asked before the question (G1).
    fn preview_refusal(&self, loaded: &Loaded, target: &str, selection: &Selection) -> String {
        if target.is_empty() {
            return "Choose the device this file is for.".to_owned();
        }
        let exported = first_text(&[
            pack_label(&loaded.doc).get("exportedName"),
            loaded.doc.get("device"),
        ])
        .trim()
        .to_owned();
        let doc_dir = doc_direction(&loaded.doc, &exported);
        if !exported.is_empty() && doc_dir != self.direction_for(target) {
            return if doc_dir == "dest" {
                "This file is for a vJoy, so it can't be imported onto a stick."
            } else {
                "This file is for a stick, so it can't be imported onto a vJoy."
            }
            .to_owned();
        }
        output_clash(&loaded.outputs, selection, &|n| {
            self.store.folder_name_for(n)
        })
    }

    /// The refusal `import_device` makes for a new device whose id already has a folder, said
    /// before the question ("" when a new folder can be made). `preview_new` adds it as
    /// `refused`.
    pub(in crate::device_pack) fn refusal_as_new(&self, name: &str, guid: &str) -> String {
        let key = self.store.id_key(name, guid);
        let Some(found) = self.store.existing_device_folder(name, guid, &key) else {
            return String::new();
        };
        if !found.join("module.json").is_file() {
            return String::new();
        }
        let shown = self.store.shown_name_of(name, guid);
        let folder_name = found
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        format!(
            "Nothing was imported: {shown} already has a device folder, {folder_name}. \
             Delete it first, or import the file onto another device."
        )
    }

    /// `store.shown_photo_ref(doc, exists)`.
    pub fn shown_photo_ref(&self, doc: &Doc, exists: &dyn Fn(&str) -> bool) -> String {
        if self.store.makes_device_photo(doc) {
            let image = device_image_ref(doc);
            if !image.is_empty() && exists(&image) {
                return image;
            }
            let reference = picture_ref(DEVICE_PHOTO);
            if has_visible_background(doc) && exists(&reference) {
                return reference;
            }
        }
        bottom_photo_ref(doc)
    }

    /// `store.suggest_device_name(exported)`: the one known device of this name, or "".
    fn suggest_name(&self, exported: &str) -> String {
        let want = collapse(exported).to_lowercase();
        if want.is_empty() {
            return String::new();
        }
        let hits: Vec<String> = self
            .store
            .known_devices()
            .into_iter()
            .map(|known| known.name)
            .filter(|n| collapse(n).to_lowercase() == want)
            .collect();
        if hits.len() == 1 {
            hits[0].clone()
        } else {
            String::new()
        }
    }

    /// The device here a file goes onto at first (08 S59a): the file's own when its id has a
    /// folder here, else the one device of its name (plugged in, or with a folder). None: there
    /// is none, or there are two of that name and the user picks.
    fn device_for(&self, exported: &str, exported_guid: &str) -> Option<KnownDevice> {
        if !exported_guid.is_empty() && self.has_module_file(exported, exported_guid) {
            let own = self.store.match_known_device(exported, exported_guid);
            return Some(own.unwrap_or_else(|| KnownDevice {
                name: exported.to_owned(),
                guid: exported_guid.to_owned(),
                connected: false,
            }));
        }
        // The second of two sticks is "<name> (2)": the same name all the same (02 S13).
        let plain = |name: &str| {
            let name = collapse(name);
            crate::modules::strip_twin_number(&name).to_lowercase()
        };
        let want = plain(exported);
        // A device only the open profile remembers isn't here.
        let mut here = self.store.known_devices().into_iter().filter(|known| {
            plain(&known.name) == want
                && (known.connected || self.has_module_file(&known.name, &known.guid))
        });
        let only = here.next()?;
        here.next().is_none().then_some(only)
    }

    /// `_has_module_file`: the device has a module file here: by its id when it has one
    /// (a twin of the same name with another id has none), else by its name.
    pub(in crate::device_pack) fn has_module_file(&self, name: &str, guid: &str) -> bool {
        if !guid.is_empty() {
            let key = self.store.id_key(name, guid);
            return self
                .store
                .dir_of_id(&key)
                .is_some_and(|dir| dir.join("module.json").is_file());
        }
        self.store.module_file(name, "").is_file()
    }

    /// `_pack_drivers`: the drivers the whole pack needs (its wires and output modules).
    fn pack_drivers(&self, loaded: &Loaded) -> Result<Vec<String>, String> {
        let actions: Vec<String> = loaded
            .wires
            .get("actions")
            .and_then(Value::as_array)
            .map(|a| a.iter().map(py_str).collect())
            .unwrap_or_default();
        let (mut vjoys, mut xbox) = needs(&actions)?;
        for output in &loaded.outputs {
            let label = pack_label(output);
            let name = first_text(&[label.get("exportedName"), output.get("device")]);
            let number = vjoy_number(&name);
            if number != 0 {
                vjoys.insert(number);
            } else if name.to_lowercase().contains("xbox") {
                xbox = true;
            }
        }
        Ok(driver_notes(self.world, &vjoys, xbox))
    }

    /// `describe_zip(path)`: what the Device Pack window lists for the pack, or why it
    /// can't be read (`Err`). Read only, so anything unexpected in the pack is a refusal.
    pub fn describe(&self, pack: &str) -> Result<Doc, String> {
        let loaded = self.load(pack)?;
        let doc = &loaded.doc;
        let newer = too_new(doc);
        if !newer.is_empty() {
            return Err(newer);
        }
        let label = pack_label(doc);
        let exported = first_text(&[label.get("exportedName"), doc.get("device")])
            .trim()
            .to_owned();
        if exported.is_empty() {
            return Err("This file has no device name, so it can't be imported.".into());
        }
        let urls = self.store.stage_images(&loaded.files);
        let pictures = zip_pictures(doc, &urls);
        // The preview: the device's background picture (07 S157), the bottom background
        // picture when the file has none (07 S127).
        let photo_arc =
            path_name(&self.shown_photo_ref(doc, &|r| urls.contains_key(&path_name(r))));
        let mut sections: Vec<Doc> = Vec::new();
        let (module_rows, map_rows, setting_rows) =
            split_sections(doc, &pictures, "in.", Some(&urls), self.world);
        if !module_rows.is_empty() {
            sections.push(section("input", "Input module", module_rows));
        }
        if !map_rows.is_empty() {
            sections.push(section("map", "Device map", map_rows));
        }
        if !setting_rows.is_empty() {
            sections.push(section("mapset", "Map settings", setting_rows));
        }
        let tree = dict_of(loaded.wires.get("tree"));
        let library = crate::device_zip::action_library(&action_blocks(&loaded.wires));
        let mut wire_items: Vec<Doc> = Vec::new();
        for mode in loaded
            .wires
            .get("modes")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_object)
        {
            let name = {
                let n = first_text(&[mode.get("name")]);
                if n.is_empty() {
                    "Default".to_owned()
                } else {
                    n
                }
            };
            let lines = wire_lines(mode, &library, self.world);
            if lines.is_empty() {
                continue;
            }
            let parent = first_text(&[tree.get(&name)]);
            let title = if parent.is_empty() {
                name.clone()
            } else {
                format!("{name} (under {parent})")
            };
            wire_items.push(item(
                &format!("wire:{name}"),
                &title,
                &clip(&lines),
                true,
                "text",
            ));
        }
        if !wire_items.is_empty() {
            sections.push(section("wires", "Actions", wire_items));
        }
        for output in &loaded.outputs {
            let out_label = pack_label(output);
            let out_name = {
                let n = first_text(&[out_label.get("exportedName"), output.get("device")])
                    .trim()
                    .to_owned();
                if n.is_empty() {
                    "Output".to_owned()
                } else {
                    n
                }
            };
            let slug = {
                let s = first_text(&[out_label.get("slug")]);
                if s.is_empty() {
                    self.store
                        .folder_name_for(&output.get("device").map(py_str).unwrap_or_default())
                } else {
                    s
                }
            };
            let out_pictures = zip_pictures(output, &urls);
            let (a, b, c) = split_sections(
                output,
                &out_pictures,
                &format!("out:{slug}."),
                Some(&urls),
                self.world,
            );
            let rows: Vec<Doc> = a.into_iter().chain(b).chain(c).collect();
            let suggested = self.suggest_name(&out_name);
            let mut s = section(&format!("out:{slug}"), &out_name, rows);
            s.insert("kind".into(), "output".into());
            s.insert(
                "target".into(),
                if suggested.is_empty() {
                    out_name.clone()
                } else {
                    suggested
                }
                .into(),
            );
            sections.push(s);
        }
        let photo_url = if photo_arc.is_empty() {
            String::new()
        } else {
            urls.get(&photo_arc).cloned().unwrap_or_default()
        };
        let exported_guid = first_text(&[label.get("exportedGuid")]);
        let modes: Vec<Value> = loaded
            .wires
            .get("modes")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_object)
            .map(|m| {
                let n = first_text(&[m.get("name")]);
                Value::String(if n.is_empty() {
                    "Default".to_owned()
                } else {
                    n
                })
            })
            .collect();
        let drivers = self
            .pack_drivers(&loaded)
            .map_err(|e| plain_pack_problem(&e))?;
        let mut out = Doc::new();
        out.insert("ok".into(), true.into());
        out.insert("exportedName".into(), exported.clone().into());
        out.insert("exportedGuid".into(), exported_guid.clone().into());
        out.insert("suggestedName".into(), self.suggest_name(&exported).into());
        out.insert("photoUrl".into(), photo_url.into());
        out.insert("direction".into(), doc_direction(doc, &exported).into());
        out.insert(
            "sections".into(),
            Value::Array(
                sections
                    .into_iter()
                    .filter(|s| s.get("items").is_some_and(truthy))
                    .map(Value::Object)
                    .collect(),
            ),
        );
        out.insert("drivers".into(), strings_value(&drivers));
        // Import's default target: this device, else "As a new device" (08 S59a).
        out.insert(
            "match".into(),
            self.device_for(&exported, &exported_guid)
                .map_or(Value::Null, |here| {
                    let mut row = Doc::new();
                    row.insert("name".into(), here.name.into());
                    row.insert("guid".into(), here.guid.into());
                    Value::Object(row)
                }),
        );
        out.insert("madeBy".into(), first_text(&[label.get("author")]).into());
        out.insert("note".into(), first_text(&[label.get("note")]).into());
        out.insert("modes".into(), Value::Array(modes));
        let mut notes = Doc::new();
        for key in ["author", "note", "exportedOn", "program"] {
            notes.insert(key.into(), first_text(&[label.get(key)]).into());
        }
        out.insert("notes".into(), Value::Object(notes));
        Ok(out)
    }

    /// `_titles`: the pieces' names for the warning, per section.
    fn titles(
        &self,
        pack: &str,
        chosen: &HashSet<String>,
        outputs: &BTreeMap<String, String>,
    ) -> Vec<String> {
        let Ok(described) = self.describe(pack) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for section in described
            .get("sections")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_object)
        {
            // Wires are listed per mode, with their counts, by the warning.
            if section.get("id").and_then(Value::as_str) == Some("wires") {
                continue;
            }
            // Checked controls are added, not replaced: said on their own line (addsChecks).
            let names: Vec<String> = section
                .get("items")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_object)
                .filter(|it| {
                    let id = it.get("id").map(py_str).unwrap_or_default();
                    chosen.contains(&id) && !is_checks(&id)
                })
                .map(|it| it.get("title").map(py_str).unwrap_or_default())
                .collect();
            if !names.is_empty() {
                // An output put on another vJoy is listed under the name it goes to (G3).
                let slug = section
                    .get("id")
                    .map(py_str)
                    .and_then(|id| id.strip_prefix("out:").map(str::to_owned));
                let moved = slug
                    .and_then(|slug| outputs.get(&slug).cloned())
                    .filter(|target| !target.trim().is_empty());
                out.push(format!(
                    "{}: {}",
                    moved.unwrap_or_else(|| section.get("title").map(py_str).unwrap_or_default()),
                    names.join(", ")
                ));
            }
        }
        out
    }

    /// `preview_import`: what Import would replace, for the warning before it. `target_guid`
    /// (or the selection's): the chosen row's id, which decides the device when twins share
    /// a name (08 S106a). `profile`: the open profile (None: none is open).
    pub fn preview_import(
        &self,
        pack: &str,
        target_name: &str,
        selection: &Selection,
        target_guid: &str,
        profile: Option<&ProfileModel>,
    ) -> Result<Doc, String> {
        let fail = |error: String| {
            let mut d = Doc::new();
            d.insert("ok".into(), false.into());
            d.insert("error".into(), error.into());
            d
        };
        let mut target = collapse(target_name);
        let target_guid = {
            let given = target_guid.trim();
            if given.is_empty() {
                selection.target_guid.trim().to_owned()
            } else {
                given.to_owned()
            }
        };
        let loaded = match self.load(pack) {
            Ok(l) => l,
            Err(e) => return Ok(fail(e)),
        };
        let newer = too_new(&loaded.doc);
        if !newer.is_empty() {
            return Ok(fail(newer));
        }
        let chosen: HashSet<String> = selection.items.iter().cloned().collect();
        let found = if target_guid.is_empty() {
            self.store.match_known_device(&target, "")
        } else {
            let m = self
                .store
                .match_known_device(&target, &target_guid)
                .unwrap_or(KnownDevice {
                    name: target.clone(),
                    guid: target_guid.clone(),
                    connected: false,
                });
            if !m.name.is_empty() {
                target = m.name.clone();
            }
            Some(m)
        };
        let guid = found.map(|m| m.guid).unwrap_or_default();
        let limits = self.target_limits(&guid);
        let plan = self.plan_wires(&loaded, &chosen, limits.as_ref());
        let mut here: HashMap<String, i64> = HashMap::new();
        let profile_open = profile.is_some();
        if let (Some(profile), Some(uid)) = (profile, parse_guid(&guid)) {
            for input in profile.inputs().filter(|i| i.device_id == uid) {
                let mode = mode_or_default(input);
                if plan.modes.iter().any(|m| m == mode) && !input.bindings.is_empty() {
                    *here.entry(mode.to_owned()).or_insert(0) += 1;
                }
            }
        }
        let mut left_out = plan.left_out.clone();
        if let Some(limits) = limits.as_ref().filter(|_| chosen.contains("in.checks")) {
            let (buttons, axes, hats) = checked_ids(&loaded.doc);
            for (word, ids) in [("Button", &buttons), ("Axis", &axes), ("Hat", &hats)] {
                let have = limits.get(&word.to_lowercase());
                for number in ids.iter().filter(|n| !have.is_some_and(|h| h.contains(n))) {
                    let label = if word == "Axis" {
                        axis_name_in(&loaded.doc, *number)
                    } else {
                        format!("{word} {number}")
                    };
                    if !left_out.contains(&label) {
                        left_out.push(label);
                    }
                }
            }
        }
        let moves = output_moves(&loaded.outputs, &selection.outputs, &|n| {
            self.store.folder_name_for(n)
        });
        let driver_text = (|| -> Result<Vec<String>, String> {
            let moved = moved_actions(&plan.actions, &moves);
            let (mut vjoys, mut xbox) = needs(&moved)?;
            for output in &loaded.outputs {
                let label = pack_label(output);
                let slug = {
                    let s = first_text(&[label.get("slug")]);
                    if s.is_empty() {
                        self.store
                            .folder_name_for(&output.get("device").map(py_str).unwrap_or_default())
                    } else {
                        s
                    }
                };
                if !chosen
                    .iter()
                    .any(|i| i.starts_with(&format!("out:{slug}.")))
                {
                    continue;
                }
                let name = {
                    let t = selection.outputs.get(&slug).cloned().unwrap_or_default();
                    if t.is_empty() {
                        first_text(&[label.get("exportedName")])
                    } else {
                        t
                    }
                };
                let number = vjoy_number(&name);
                if number != 0 {
                    vjoys.insert(number);
                } else if name.to_lowercase().contains("xbox") {
                    xbox = true;
                }
            }
            Ok(driver_notes(self.world, &vjoys, xbox))
        })();
        let drivers = driver_text?;
        let mut out = Doc::new();
        out.insert("drivers".into(), strings_value(&drivers));
        out.insert("ok".into(), true.into());
        out.insert("device".into(), target.clone().into());
        out.insert(
            "pieces".into(),
            strings_value(&self.titles(pack, &chosen, &selection.outputs)),
        );
        // Checked controls are added to the ones checked here (08 Q3).
        out.insert(
            "addsChecks".into(),
            chosen.iter().any(|i| is_checks(i)).into(),
        );
        out.insert(
            "modes".into(),
            Value::Array(
                plan.modes
                    .iter()
                    .map(|name| {
                        let mut m = Doc::new();
                        m.insert("name".into(), name.clone().into());
                        m.insert("here".into(), here.get(name).copied().unwrap_or(0).into());
                        m.insert("pack".into(), plan.count(name).into());
                        Value::Object(m)
                    })
                    .collect(),
            ),
        );
        let has_file = if target.is_empty() {
            false
        } else {
            let arg = if target_guid.is_empty() {
                ""
            } else {
                guid.as_str()
            };
            self.store
                .module_file(&target, &self.guid_by_name(&target, arg))
                .is_file()
        };
        out.insert("hasModuleFile".into(), has_file.into());
        out.insert("profileOpen".into(), profile_open.into());
        out.insert(
            "missingLogical".into(),
            Value::Array(
                plan.missing_logical
                    .iter()
                    .map(|(kind, number, _)| {
                        Value::String(format!("{} {number}", capitalize(kind)))
                    })
                    .collect(),
            ),
        );
        out.insert("leftOut".into(), strings_value(&left_out));
        out.insert(
            "moves".into(),
            Value::Array(
                [("vJoy", &moves.vjoys), ("Xbox 360", &moves.xboxes)]
                    .into_iter()
                    .flat_map(|(what, list)| list.iter().map(move |(a, b)| (what, a, b)))
                    .map(|(what, a, b)| {
                        let mut m = Doc::new();
                        m.insert("from".into(), format!("{what} {a}").into());
                        m.insert("to".into(), format!("{what} {b}").into());
                        Value::Object(m)
                    })
                    .collect(),
            ),
        );
        out.insert("deviceKnown".into(), limits.is_some().into());
        // What the importer needs to know before it presses Import (D-XI-FIXES 6, 7, 4, 16).
        out.insert(
            "refused".into(),
            self.preview_refusal(&loaded, &target, selection).into(),
        );
        out.insert(
            "missingOsc".into(),
            strings_value(&row_labels(&plan.missing_osc, &["label", "uid"])),
        );
        out.insert(
            "oscTargets".into(),
            strings_value(&row_labels(&plan.osc_targets, &["name", "id"])),
        );
        out.insert(
            "otherDevices".into(),
            strings_value(&self.other_device_names(&plan, &guid)),
        );
        let wrong_modes = profile.map_or_else(Vec::new, |open| {
            match_modes(open, &plan, &tree_of(&loaded.wires))
                .0
                .wrong_modes
        });
        out.insert("wrongModes".into(), strings_value(&wrong_modes));
        let moved = moved_actions(&action_blocks(&loaded.wires), &moves);
        out.insert(
            "facts".into(),
            self.facts(&loaded, &plan, selection).to_value(),
        );
        // The wire sentences after the outputs move.
        let library = crate::device_zip::action_library(&moved);
        let wires: Vec<Value> = loaded
            .wires
            .get("modes")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_object)
            .map(|mode| {
                let mut row = Doc::new();
                let name = first_text(&[mode.get("name")]);
                row.insert(
                    "name".into(),
                    if name.is_empty() {
                        "Default".to_owned()
                    } else {
                        name
                    }
                    .into(),
                );
                row.insert(
                    "lines".into(),
                    strings_value(&wire_lines(mode, &library, self.world)),
                );
                Value::Object(row)
            })
            .collect();
        out.insert("wireLines".into(), Value::Array(wires));
        // Import would change nothing on the device: the window says so (08 S116).
        let unchanged = self.changes_nothing(
            &loaded,
            &target,
            &target_guid,
            &guid,
            selection,
            &chosen,
            &plan,
            limits.as_ref(),
            profile,
        );
        out.insert("unchanged".into(), unchanged.into());
        Ok(out)
    }
}
