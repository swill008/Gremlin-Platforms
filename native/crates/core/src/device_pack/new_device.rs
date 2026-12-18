// SPDX-License-Identifier: GPL-3.0-only

//! A pack imported as a new device (`gremlin/device_pack.py`: `_new_target`,
//! `preview_new`, `import_as_new`; `gremlin/modules/device_zip.py`: `has_folder`,
//! `import_device`).

use super::undo::remove_made_dir;
use super::*;
use crate::imported_setup::{Mark, IMPORT_MARK};

/// Who `device_zip.import_device` names in History (`_WHO`).
const IMPORT_WHO: &str = "Device Export";

/// What `import_device` writes besides the folder (`pieces["module"]`).
#[derive(Debug, Clone)]
pub enum ModulePiece {
    /// Absent: the file's own module document.
    Own,
    /// `None`: no module file.
    NoFile,
    /// The module document to write.
    Doc(Doc),
}

/// `import_device`'s `pieces`: the window's ticks (`None` as a whole: everything).
#[derive(Debug, Clone)]
pub struct ImportPieces {
    pub module: ModulePiece,
    /// The picture files to write; `None` (absent): the ones the written module names.
    pub pictures: Option<Vec<String>>,
}

/// `import_device`'s answer.
#[derive(Debug, Clone, Default)]
pub struct ImportDevice {
    /// The device's id key ("" when refused).
    pub key: String,
    /// "" or why not (or what was left out).
    pub error: String,
    /// The folder this import made (None: it was there already, or none was made).
    pub folder: Option<PathBuf>,
    /// Every file it wrote as (path, None): none was there before.
    pub written: Vec<Written>,
}

/// `device_zip.has_folder`: a .gmap holds a device folder (module.json and pictures); one
/// without a "folder" part holds only bindings.
fn has_folder(label: &Value) -> bool {
    match label.get("parts") {
        Some(Value::Array(parts)) => parts.iter().any(|p| p.as_str() == Some("folder")),
        _ => true,
    }
}

/// `device_zip._picture_name`: the file name a "pictures/<file>" ref stands for.
fn zip_picture_name(reference: &str) -> String {
    let text = reference.replace('\\', "/");
    match text.strip_prefix("pictures/") {
        Some(name) if !name.is_empty() && !name.contains('/') => name.to_owned(),
        _ => String::new(),
    }
}

/// `device_zip.braced_guid`.
fn braced_guid(text: &str) -> String {
    let h: String = text.trim().replace(['{', '}', '-'], "").to_uppercase();
    let at = |a: usize, b: usize| h.get(a..b.min(h.len())).unwrap_or("").to_owned();
    format!(
        "{{{}-{}-{}-{}-{}}}",
        at(0, 8),
        at(8, 12),
        at(12, 16),
        at(16, 20),
        h.get(20..).unwrap_or("")
    )
}

fn guid_like(text: &str) -> bool {
    let plain: String = text.trim().replace(['{', '}', '-'], "");
    plain.len() == 32 && plain.chars().all(|c| c.is_ascii_hexdigit())
}

/// `_new_target`'s answer: the name and id of the new device.
type NewTarget = (String, String);

impl<'a> PackImport<'a> {
    /// `device_zip.import_device`: unpacks a .gmap into a new device folder. The device is
    /// `target_name`/`target_guid`, else the one the file was exported from. A folder name
    /// taken by another device gets "(2)" (03 S132); a device that already has a module
    /// file is refused (nothing is replaced).
    ///
    /// History names the module file's write "Device Export", as Python does.
    pub fn import_device(
        &self,
        bytes: &[u8],
        target_name: &str,
        target_guid: &str,
        pieces: Option<&ImportPieces>,
    ) -> ImportDevice {
        let refuse = |error: String| ImportDevice {
            error,
            ..ImportDevice::default()
        };
        let pack = match DevicePack::read(bytes) {
            Ok(p) => p,
            Err(e) => return refuse(error_text(e)),
        };
        if let Some(wires) = &pack.wires {
            let problem = wires_problem(wires);
            if !problem.is_empty() {
                return refuse(plain_pack_problem(
                    &problem.replace("wires.json", "bindings/wires.json"),
                ));
            }
        }
        let label = &pack.gmap;
        let name = collapse(&{
            let given = target_name.to_owned();
            if given.is_empty() {
                first_text(&[label.get("deviceName"), label.get("device")])
            } else {
                given
            }
        });
        if name.is_empty() {
            return refuse("This file has no device name, so it can't be imported.".into());
        }
        let mut guid = target_guid.trim().to_owned();
        if guid.is_empty() && target_name.is_empty() {
            let exported = label.get("id").map(py_str).unwrap_or_default();
            let exported = exported.trim();
            if guid_like(exported) {
                guid = braced_guid(exported);
            }
        }
        let key = self.store.id_key(&name, &guid);
        if !has_folder(label) {
            // Only bindings (a Device Library setup of a stick with no module file): no
            // device folder is made; the caller puts the bindings in.
            return ImportDevice {
                key,
                ..ImportDevice::default()
            };
        }
        let existing = self.store.existing_device_folder(&name, &guid, &key);
        if let Some(found) = &existing {
            if found.join("module.json").is_file() {
                let shown = self.store.shown_name_of(&name, &guid);
                let folder_name = found
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                return refuse(format!(
                    "Nothing was imported: {shown} already has a device folder, {folder_name}. \
                     Delete it first, or import the file onto another device."
                ));
            }
        }
        // The module piece: `pieces["module"]` absent or the file's own.
        let own_doc = match &pack.module {
            Some(Value::Object(m)) => Some(m.clone()),
            _ => None,
        };
        let (write_module, doc, raw): (bool, Option<Doc>, &[u8]) = match pieces {
            Some(p) => match &p.module {
                ModulePiece::Own => (true, own_doc, &pack.module_bytes),
                ModulePiece::NoFile => (false, None, &[]),
                ModulePiece::Doc(d) => (true, Some(d.clone()), &[]),
            },
            None => (true, own_doc, &pack.module_bytes),
        };
        // A "module" piece that is the doc itself (`isinstance(doc, dict)`); a damaged
        // pack's module is None: its bytes are written as they were.
        let wanted: BTreeSet<String> = match pieces.and_then(|p| p.pictures.as_ref()) {
            Some(list) => list.iter().cloned().collect(),
            None => {
                if pieces.is_none() || (write_module && doc.is_none()) {
                    pack.pictures.keys().cloned().collect()
                } else if let Some(d) = &doc {
                    named_refs(d)
                        .iter()
                        .map(|r| zip_picture_name(&normal_ref(r)))
                        .collect()
                } else {
                    BTreeSet::new()
                }
            }
        };
        let files: Vec<(&String, &Vec<u8>)> = pack
            .pictures
            .iter()
            .filter(|(f, _)| wanted.contains(*f))
            .collect();
        let (base, made) =
            match self
                .store
                .new_device_folder(&name, &guid, &key, existing.as_deref())
            {
                Ok(done) => done,
                Err(e) => return refuse(format!("The device folder couldn't be created: {e}.")),
            };
        let pictures = base.join(PICTURES);
        // Every file this import writes, for Undo Import (none was there before).
        let mut written: Vec<Written> = Vec::new();
        let outcome = (|| -> Result<(), String> {
            for (file, data) in &files {
                written.push((pictures.join(file), None));
                self.store
                    .put_picture_at(&pictures.join(file), data)
                    .map_err(|e| e.to_string())?;
            }
            if write_module {
                let module_path = base.join("module.json");
                written.push((module_path.clone(), None));
                match doc {
                    None => self
                        .store
                        .write_file(&module_path, raw)
                        .map_err(|e| e.to_string())?,
                    Some(mut d) => {
                        d.insert("device".into(), name.clone().into());
                        if !guid.is_empty() && !is_output_name(&name) {
                            d.insert("boundGuidLocal".into(), guid.clone().into());
                        }
                        self.store
                            .replace(&module_path, module_text(&d).as_bytes(), IMPORT_WHO, false)
                            .map_err(|e| e.to_string())?;
                    }
                }
            }
            Ok(())
        })();
        if let Err(e) = outcome {
            let folder_name = base
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            return ImportDevice {
                error: format!("The device folder {folder_name} couldn't be written: {e}."),
                folder: made,
                written,
                ..ImportDevice::default()
            };
        }
        ImportDevice {
            key,
            error: String::new(),
            folder: made,
            written,
        }
    }

    /// The setup of a stick that isn't plugged in here waits for one of its kind (03 S153): its
    /// folder says who made the file, the file's name and today's date. A device of the program
    /// (OSC, the Logical Device, a vJoy) and one with no id are never marked.
    fn mark_imported(&self, folder: &Path, pack: &str, name: &str, guid: &str) {
        let here = |live: &LiveDevice| guid_key(&live.guid) == guid_key(guid);
        if !guid_like(guid)
            || !self.store.device_kind(guid, name).is_empty()
            || is_output_name(name)
            || self.store.live_devices().iter().any(here)
        {
            return;
        }
        let from = self
            .load(pack)
            .map(|loaded| first_text(&[pack_label(&loaded.doc).get("author")]))
            .unwrap_or_default();
        let stamp = self.store.archive_stamp();
        let mark = Mark {
            from,
            file: path_name(pack),
            at: stamp.split('_').next().unwrap_or_default().to_owned(),
        };
        let id_file = folder.join(crate::modules::ID_FILE);
        let mut doc = crate::modules::read_json_quiet(&id_file);
        if doc.is_empty() {
            return;
        }
        doc.insert(IMPORT_MARK.into(), mark.to_value());
        let mut text = crate::device_zip::dumps_indent2(&Value::Object(doc));
        text.push('\n');
        if let Err(error) = self.store.write_file(&id_file, text.as_bytes()) {
            log::warn!(
                target: "system",
                "{} could not be written: {error}",
                id_file.display()
            );
        }
        self.store.dirs_changed();
    }

    /// `_new_target`: the "As a new device" target: (name, id); the file's device unless
    /// `target_name` / the selection's `target_guid` name another (its id is the file's:
    /// the wires come along even when the device isn't connected).
    fn new_target(
        &self,
        pack: &str,
        target_name: &str,
        selection: &Selection,
    ) -> Result<NewTarget, String> {
        let loaded = self.load(pack)?;
        let label = pack_label(&loaded.doc);
        let given = if target_name.is_empty() {
            first_text(&[label.get("exportedName")])
        } else {
            target_name.to_owned()
        };
        let name = collapse(&given);
        if name.is_empty() {
            return Err("This file has no device name, so it can't be imported.".into());
        }
        let own = selection.target_guid.trim();
        let guid = if own.is_empty() {
            first_text(&[label.get("exportedGuid")])
        } else {
            own.to_owned()
        };
        Ok((name, guid))
    }

    /// `preview_new`: `preview_import` for the "As a new device" target (D-FIXLIST-B2 3a):
    /// nothing here is replaced; the pieces and modes it brings.
    pub fn preview_new(
        &self,
        pack: &str,
        target_name: &str,
        selection: &Selection,
        profile: Option<&ProfileModel>,
    ) -> Result<Doc, String> {
        let (name, guid) = match self.new_target(pack, target_name, selection) {
            Ok(t) => t,
            Err(e) => {
                let mut d = Doc::new();
                d.insert("ok".into(), false.into());
                d.insert("error".into(), e.into());
                return Ok(d);
            }
        };
        let mut result = self.preview_import(pack, &name, selection, &guid, profile)?;
        if result.get("ok").is_some_and(truthy) {
            result.insert("target".into(), "new".into());
            result.insert("folder".into(), "".into());
            result.insert("hasModuleFile".into(), false.into());
            // The import makes a new folder, so a file the existing device already holds is
            // still a change (gripe 11): never "Import Ignored" here.
            result.insert("unchanged".into(), false.into());
            let refused = self.refusal_as_new(&name, &guid);
            if !refused.is_empty() {
                result.insert("refused".into(), refused.into());
            }
        }
        Ok(result)
    }

    /// `import_as_new`: imports a .gmap as a new device (D-FIXLIST-B2 3a):
    /// `import_device` makes the new device folder ("(2)" for a name another device's
    /// folder has, 03 S132; refused when the device, by its id, already has one: it is
    /// that device), then the ticked pieces go in as on a device with no file (`apply_zip`
    /// fresh). Restore Import removes the folder it made, the files and the wires.
    ///
    /// Returns the outcome and the folder name Python puts in `result["folder"]` (empty
    /// when the import failed).
    pub fn import_as_new(
        &self,
        undo: &mut ImportUndo,
        profile_token: &str,
        pack: &str,
        target_name: &str,
        selection: &Selection,
        profile: Option<&mut ProfileModel>,
    ) -> (ApplyOutcome, String) {
        let fail = |e: String| (ApplyOutcome::fail(e), String::new());
        let (name, guid) = match self.new_target(pack, target_name, selection) {
            Ok(t) => t,
            Err(e) => return fail(e),
        };
        if selection.items.is_empty() {
            return fail("Tick at least one piece to import.".into());
        }
        let bytes = match std::fs::read(pack) {
            Ok(b) => b,
            Err(e) => return fail(read_failure(&e, pack)),
        };
        // A refused import makes no folder and writes nothing.
        let why = self.refusal(&bytes, &name, &guid, selection, profile.as_deref());
        if !why.is_empty() {
            return fail(why);
        }
        let pieces = ImportPieces {
            module: ModulePiece::NoFile,
            pictures: Some(Vec::new()),
        };
        let made = self.import_device(&bytes, &name, &guid, Some(&pieces));
        if !made.error.is_empty() {
            return fail(made.error);
        }
        // A stick whose new folder is "<name> (N)" is named so in its module file too
        // (02 S13): the same name its twin setting holds.
        // A folder not made yet is asked where it will be.
        let home = made
            .folder
            .clone()
            .unwrap_or_else(|| self.store.device_dir(&name, &guid));
        let device_name = home
            .file_name()
            .and_then(|f| crate::modules::numbered_name_of_folder(&f.to_string_lossy(), &name))
            .unwrap_or_else(|| name.clone());
        let (result, _can) = self.apply_recorded(
            undo,
            profile_token,
            &bytes,
            &device_name,
            selection,
            profile,
            true,
            &guid,
        );
        if !result.ok {
            self.put_back(&made.written);
            if let Some(folder) = &made.folder {
                remove_made_dir(self.store, folder);
            }
            return (result, String::new());
        }
        // apply_zip recorded the pieces; the folder joins the same Undo step.
        undo.add_to_last_import(&made.written, made.folder.as_deref());
        let folder = made
            .folder
            .clone()
            .unwrap_or_else(|| self.store.device_dir(&name, &guid));
        self.mark_imported(&folder, pack, &name, &guid);
        let shown = folder
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        (result, shown)
    }
}
