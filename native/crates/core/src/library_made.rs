// SPDX-License-Identifier: GPL-3.0-only

//! What a Copy or Make Active made outside the stick (10 S41): Logical Device and OSC inputs, OSC
//! targets, modes, sounds, an output module it replaced. The change keeps it in `library.json`
//! (`lastChange`, "detail"), so its Undo can take it back after a restart too. The rules are
//! Restore Import's (08 S79, `device_pack::ImportUndo`): what is used by now stays; its files
//! go back by the one Undo owner's rules (`files.rs`, `crate::import_undo`; user 2026-12-21,
//! questions 6 a, 8 a-11 a). A Make Active also keeps which configuration was active before it
//! (10 S82).

use std::collections::BTreeSet;
use std::path::Path;

use base64::Engine as _;
use serde_json::{json, Map, Value};

use crate::device_pack::{has_actions, ApplyOutcome, PackStore, PackWorld};
use crate::event::{InputType, UUID_LOGICAL_DEVICE};
use crate::file_refs::{kept, SOUNDS};
use crate::import_undo::{logical_kept_note, mark_of as file_mark, osc_kept_note};
use crate::library::Active;
use crate::library_copy::Edited;
use crate::module_folders::dir_id;
use crate::modules::{norm_id, ID_FILE, MODULE_FILE, UUID_OSC};
use crate::pack_refs::{refs_of, PackRef};
use crate::profile_model::{actions::et_tostring, ProfileModel};

mod files;

/// The keys of the records in a change's "detail".
const KEY: &str = "made";
const ACTIVE_KEY: &str = "active";

/// A file outside what the stick's autosave puts back.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MadeFile {
    /// The id of the device whose folder it is in: the folder may be renamed since.
    pub device: String,
    /// Its path in that folder ("sounds/beep.wav").
    pub file: String,
    /// The folder's name when the change wrote it, for the messages.
    pub folder: String,
    /// What it held before (None: the change made it).
    pub before: Option<Vec<u8>>,
    /// The mark of what the change wrote, to see a later edit.
    pub wrote: String,
}

impl MadeFile {
    fn id(&self) -> String {
        format!("{}/{}", norm_id(&self.device), self.file.to_lowercase())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Made {
    /// Permanent ids.
    pub logical: Vec<String>,
    pub osc: Vec<String>,
    pub osc_targets: Vec<String>,
    /// Each profile's path ("" while it was never saved) and its new modes, in the order made.
    pub modes: Vec<(String, Vec<String>)>,
    pub files: Vec<MadeFile>,
    /// The ids of the device folders the change made: Undo removes them once nothing else is
    /// in them (question 6 a).
    pub dirs: Vec<String>,
}

/// The configuration that was active before a change, and what was edited since it was saved.
#[derive(Debug, Clone, PartialEq)]
pub struct WasActive {
    pub mark: Active,
    pub edited: Edited,
}

/// A Make Active, for its Undo.
#[derive(Debug, Clone, PartialEq)]
pub struct ActiveMove {
    /// The device's key in the Library.
    pub device: String,
    /// What was active before (None: nothing).
    pub from: Option<WasActive>,
    /// What was done with the edits ("new", "replace", "drop" or ""), for the Redo.
    pub edits: String,
    /// The configuration made from the user's edits.
    pub kept: Option<KeptEdits>,
    /// The configuration the edits replaced.
    pub replaced: Option<Replaced>,
}

/// A configuration made from the user's edits, as it was made: Undo leaves it when the user
/// changed it since.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptEdits {
    pub key: String,
    pub name: String,
    pub description: String,
    pub made: String,
}

/// A configuration whose contents are the user's edits now.
#[derive(Debug, Clone, PartialEq)]
pub struct Replaced {
    /// The autosaved configuration with its earlier contents.
    pub held: String,
    /// The mark of the edits it holds: what the stick is compared with if they stay in it.
    pub mark: Active,
}

fn text(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn mark_json(mark: &Active) -> Value {
    crate::library::active_json(mark)
}

fn mark_of(v: &Value) -> Active {
    Active {
        setup: text(v, "setup"),
        profile: text(v, "profile"),
        module: text(v, "module"),
        bindings: text(v, "bindings"),
        model: text(v, "model"),
    }
}

impl ActiveMove {
    fn json(&self) -> Value {
        let from = self.from.as_ref().map(|was| {
            let mut from = mark_json(&was.mark);
            from["editedModule"] = json!(was.edited.module);
            from["editedBindings"] = json!(was.edited.bindings);
            from
        });
        let kept = self.kept.as_ref().map(
            |k| json!({"key": k.key, "name": k.name, "description": k.description, "made": k.made}),
        );
        let replaced = self
            .replaced
            .as_ref()
            .map(|r| json!({"held": r.held, "mark": mark_json(&r.mark)}));
        json!({"device": self.device, "from": from, "edits": self.edits,
               "kept": kept, "replaced": replaced})
    }

    /// The record of a change (`lastChange`); None for one that isn't a Make Active.
    pub fn of_change(change: &Map<String, Value>) -> Option<ActiveMove> {
        let held = change.get("detail")?.get(ACTIVE_KEY)?;
        let yes = |v: &Value, key: &str| v.get(key).and_then(Value::as_bool).unwrap_or(false);
        let part = |key: &str| held.get(key).filter(|v| v.is_object());
        Some(ActiveMove {
            device: text(held, "device"),
            from: part("from").map(|f| WasActive {
                mark: mark_of(f),
                edited: Edited {
                    setup: text(f, "setup"),
                    module: yes(f, "editedModule"),
                    bindings: yes(f, "editedBindings"),
                },
            }),
            edits: text(held, "edits"),
            kept: part("kept").map(|k| KeptEdits {
                key: text(k, "key"),
                name: text(k, "name"),
                description: text(k, "description"),
                made: text(k, "made"),
            }),
            replaced: part("replaced").map(|r| Replaced {
                held: text(r, "held"),
                mark: mark_of(&r["mark"]),
            }),
        })
    }
}

/// A change's "detail": what it made, and what was active before it (None: neither).
pub fn change_detail(made: &Made, moved: Option<&ActiveMove>) -> Option<Value> {
    let mut detail = made.detail();
    if let Some(moved) = moved {
        let whole = detail.get_or_insert_with(|| json!({}));
        whole[ACTIVE_KEY] = moved.json();
    }
    detail
}

/// What was taken back.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TakenBack {
    pub notes: Vec<String>,
    /// The Logical Device lost inputs.
    pub logical: bool,
}

/// An input made: its permanent id, its kind and number now.
type Row = (String, InputType, i64);

/// The rows an action names: by the permanent id, else by kind and number.
fn named(rows: &[Row], uid: &str, kind: &str, number: i64) -> Vec<String> {
    rows.iter()
        .filter(|(row, row_kind, row_number)| {
            if uid.is_empty() {
                row_kind.name() == kind && *row_number == number
            } else {
                row.eq_ignore_ascii_case(uid)
            }
        })
        .map(|(row, _, _)| row.clone())
        .collect()
}

/// The device folder a file is in: the nearest one above it with a `device.json`.
fn device_folder(path: &Path) -> Option<&Path> {
    path.ancestors()
        .skip(1)
        .find(|folder| folder.join(ID_FILE).is_file())
}

fn texts(v: &Value, key: &str) -> Vec<String> {
    v.get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|t| t.as_str().map(str::to_owned))
        .collect()
}

impl Made {
    pub fn is_empty(&self) -> bool {
        *self == Made::default()
    }

    /// What one import made. `stick`: the folder it went onto, whose module file and earlier
    /// pictures the autosave puts back (a picture it added is recorded: the autosave doesn't
    /// know it, question 6 a); `profile`: the path of the profile its wires went into.
    pub fn of(out: &ApplyOutcome, stick: &Path, profile: &str) -> Made {
        let mut made = Made::default();
        if let Some(wires) = &out.wires {
            made.logical.clone_from(&wires.logical);
            made.osc.clone_from(&wires.osc);
            made.osc_targets.clone_from(&wires.osc_targets);
            if !wires.modes.is_empty() {
                made.modes.push((profile.to_owned(), wires.modes.clone()));
            }
        }
        for (path, before) in &out.files {
            let Some(folder) = device_folder(path) else {
                continue;
            };
            let Ok(file) = path.strip_prefix(folder) else {
                continue;
            };
            let autosaved = before.is_some() || file == Path::new(MODULE_FILE);
            if folder == stick && !file.starts_with(SOUNDS) && autosaved {
                continue;
            }
            made.files.push(MadeFile {
                device: dir_id(folder),
                file: file.to_string_lossy().replace('\\', "/"),
                folder: folder
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                before: before.clone(),
                wrote: std::fs::read(path).map_or_else(|_| String::new(), |b| file_mark(&b)),
            });
        }
        for dir in &out.made_dirs {
            let id = dir_id(dir);
            if !id.is_empty() && !made.dirs.contains(&id) {
                made.dirs.push(id);
            }
        }
        made
    }

    pub fn add(&mut self, other: &Made) {
        fn join(into: &mut Vec<String>, more: &[String]) {
            for item in more {
                if !into.contains(item) {
                    into.push(item.clone());
                }
            }
        }
        join(&mut self.logical, &other.logical);
        join(&mut self.osc, &other.osc);
        join(&mut self.osc_targets, &other.osc_targets);
        join(&mut self.dirs, &other.dirs);
        for (path, modes) in &other.modes {
            match self.modes.iter_mut().find(|(p, _)| p == path) {
                Some((_, held)) => join(held, modes),
                None => self.modes.push((path.clone(), modes.clone())),
            }
        }
        for file in &other.files {
            match self.files.iter_mut().find(|f| f.id() == file.id()) {
                // Written twice by one change: what it held before the first time counts.
                Some(held) => held.wrote.clone_from(&file.wrote),
                None => self.files.push(file.clone()),
            }
        }
    }

    /// The change's "detail" (None: nothing was made).
    pub fn detail(&self) -> Option<Value> {
        if self.is_empty() {
            return None;
        }
        let modes: Vec<Value> = self
            .modes
            .iter()
            .map(|(path, modes)| json!({"profile": path, "modes": modes}))
            .collect();
        let files: Vec<Value> = self
            .files
            .iter()
            .map(|f| {
                let before = f
                    .before
                    .as_ref()
                    .map(|b| base64::engine::general_purpose::STANDARD.encode(b));
                json!({"device": f.device, "file": f.file, "folder": f.folder,
                       "before": before, "wrote": f.wrote})
            })
            .collect();
        Some(json!({KEY: {
            "logical": self.logical,
            "osc": self.osc,
            "oscTargets": self.osc_targets,
            "modes": modes,
            "files": files,
            "dirs": self.dirs,
        }}))
    }

    /// The record of a change (`lastChange`); empty for a change that has none.
    pub fn of_change(change: &Map<String, Value>) -> Made {
        let Some(held) = change.get("detail").and_then(|d| d.get(KEY)) else {
            return Made::default();
        };
        let list = |key: &str| {
            held.get(key)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
        };
        Made {
            logical: texts(held, "logical"),
            osc: texts(held, "osc"),
            osc_targets: texts(held, "oscTargets"),
            modes: list("modes")
                .map(|m| (text(m, "profile"), texts(m, "modes")))
                .collect(),
            files: list("files")
                .filter_map(|f| {
                    let before = match f.get("before").and_then(Value::as_str) {
                        // A record that can't be read is no reason to delete or replace a file.
                        Some(b) => Some(base64::engine::general_purpose::STANDARD.decode(b).ok()?),
                        None => None,
                    };
                    Some(MadeFile {
                        device: text(f, "device"),
                        file: text(f, "file"),
                        folder: text(f, "folder"),
                        before,
                        wrote: text(f, "wrote"),
                    })
                })
                .collect(),
            dirs: texts(held, "dirs"),
        }
    }

    /// What of this the profile uses now: permanent ids, target ids and [`MadeFile::id`]s.
    pub fn used_by(&self, profile: &ProfileModel, world: &dyn PackWorld) -> BTreeSet<String> {
        let logical: Vec<Row> = self
            .logical
            .iter()
            .filter_map(|uid| {
                let (kind, number) = world.logical_ident_of_uid(uid)?;
                Some((uid.clone(), kind, number))
            })
            .collect();
        let osc: Vec<Row> = self
            .osc
            .iter()
            .filter_map(|uid| {
                let ((kind, number), _) = world.osc_row_of_uid(uid)?;
                Some((uid.clone(), InputType::from_name(&kind).ok()?, number))
            })
            .collect();
        let mut used = BTreeSet::new();
        for (device, rows) in [(UUID_LOGICAL_DEVICE, &logical), (UUID_OSC, &osc)] {
            for (uid, kind, number) in rows {
                if has_actions(profile, device, *kind, *number) {
                    used.insert(uid.clone());
                }
            }
        }
        for found in profile
            .library()
            .iter()
            .flat_map(|action| refs_of(&et_tostring(action)))
        {
            match found {
                PackRef::Logical { uid, kind, number } => {
                    used.extend(named(&logical, &uid, &kind, number));
                }
                PackRef::Osc { uid, kind, number } => {
                    used.extend(named(&osc, &uid, &kind, number));
                }
                PackRef::OscTarget { id, .. } => {
                    used.insert(id);
                }
                PackRef::Sound(path) => {
                    if let Some(sound) = kept(&path) {
                        let file = MadeFile {
                            device: sound.device,
                            file: format!("{SOUNDS}/{}", sound.file),
                            ..MadeFile::default()
                        };
                        used.insert(file.id());
                    }
                }
                _ => {}
            }
        }
        used
    }

    /// Takes back everything but the modes (they are the profile's) and what is in `used`. Its
    /// files go back by the one Undo owner's rules (`files.rs`); a file saved again since is
    /// asked about before this runs ([`Made::changed_since`], question 8 a).
    pub fn take_back(
        &self,
        used: &BTreeSet<String>,
        store: &dyn PackStore,
        world: &dyn PackWorld,
    ) -> TakenBack {
        let mut out = TakenBack::default();
        let mut stays: Vec<String> = Vec::new();
        for uid in &self.logical {
            // By its permanent id: the number may have changed since.
            let Some((kind, number)) = world.logical_ident_of_uid(uid) else {
                continue;
            };
            if used.contains(uid) {
                stays.push(control(kind.name(), number));
                continue;
            }
            world.logical_delete(kind, number);
            out.logical = true;
        }
        if !stays.is_empty() {
            out.notes.push(logical_kept_note(&stays));
            stays.clear();
        }
        let mut osc = false;
        for uid in &self.osc {
            let Some((_, label)) = world.osc_row_of_uid(uid) else {
                continue;
            };
            if used.contains(uid) {
                stays.push(label);
                continue;
            }
            world.osc_delete(uid);
            osc = true;
        }
        if !stays.is_empty() {
            out.notes.push(osc_kept_note(&stays));
        }
        for id in self.osc_targets.iter().filter(|id| !used.contains(*id)) {
            world.osc_target_remove(id);
        }
        let saved = [
            osc.then(|| world.osc_save()),
            out.logical.then(|| world.logical_save()),
        ];
        out.notes
            .extend(saved.into_iter().flatten().filter_map(Result::err));
        self.put_files_back(used, store, &mut out.notes);
        out
    }
}

fn control(kind: &str, number: i64) -> String {
    let mut chars = kind.chars();
    let first = chars.next().map(|c| c.to_ascii_uppercase());
    format!(
        "{}{} {number}",
        first.map(String::from).unwrap_or_default(),
        chars.as_str()
    )
}
