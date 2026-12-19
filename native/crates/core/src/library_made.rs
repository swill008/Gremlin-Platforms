// SPDX-License-Identifier: GPL-3.0-only

//! What a Copy or Make Active made outside the stick (10 S41): Logical Device and OSC inputs, OSC
//! targets, modes, sounds, an output module it replaced. The change keeps it in `library.json`
//! (`lastChange`, "detail"), so its Undo can take it back after a restart too. The rules are
//! Restore Import's (08 S79, `device_pack::ImportUndo`): what is used by now stays. A Make
//! Active also keeps which configuration was active before it (10 S82).

use std::collections::BTreeSet;
use std::path::Path;

use base64::Engine as _;
use serde_json::{json, Map, Value};

use crate::device_pack::{has_actions, shown_path, ApplyOutcome, PackStore, PackWorld, WHO};
use crate::event::{InputType, UUID_LOGICAL_DEVICE};
use crate::file_refs::{kept, SOUNDS};
use crate::fingerprint::sha1_hex;
use crate::library::Active;
use crate::library_copy::Edited;
use crate::module_folders::dir_id;
use crate::modules::{norm_id, ID_FILE, UUID_OSC};
use crate::pack_refs::{refs_of, PackRef};
use crate::profile_model::{actions::et_tostring, ProfileModel};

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
    json!({"setup": mark.setup, "profile": mark.profile, "module": mark.module,
           "bindings": mark.bindings})
}

fn mark_of(v: &Value) -> Active {
    Active {
        setup: text(v, "setup"),
        profile: text(v, "profile"),
        module: text(v, "module"),
        bindings: text(v, "bindings"),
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

fn mark(bytes: &[u8]) -> String {
    sha1_hex(bytes, 40)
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

    /// What one import made. `stick`: the folder it went onto, whose module file and images the
    /// autosave puts back; `profile`: the path of the profile its wires went into.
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
            if folder == stick && !file.starts_with(SOUNDS) {
                continue;
            }
            made.files.push(MadeFile {
                device: dir_id(folder),
                file: file.to_string_lossy().replace('\\', "/"),
                before: before.clone(),
                wrote: std::fs::read(path).map_or_else(|_| String::new(), |b| mark(&b)),
            });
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
                json!({"device": f.device, "file": f.file, "before": before, "wrote": f.wrote})
            })
            .collect();
        Some(json!({KEY: {
            "logical": self.logical,
            "osc": self.osc,
            "oscTargets": self.osc_targets,
            "modes": modes,
            "files": files,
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
                        before,
                        wrote: text(f, "wrote"),
                    })
                })
                .collect(),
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

    /// Takes back everything but the modes (they are the profile's) and what is in `used`.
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
        say_stays(&mut out.notes, "on the Logical Device", &mut stays);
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
        say_stays(&mut out.notes, "on OSC", &mut stays);
        for id in self.osc_targets.iter().filter(|id| !used.contains(*id)) {
            world.osc_target_remove(id);
        }
        let saved = [
            osc.then(|| world.osc_save()),
            out.logical.then(|| world.logical_save()),
        ];
        out.notes
            .extend(saved.into_iter().flatten().filter_map(Result::err));
        for file in self.files.iter().rev() {
            let Some(path) = store.dir_of_id(&file.device).map(|d| d.join(&file.file)) else {
                continue;
            };
            let now = std::fs::read(&path).ok();
            if now.is_none() && file.before.is_none() {
                continue;
            }
            if used.contains(&file.id()) {
                stays.push(shown_path(&path));
                continue;
            }
            if now.is_some_and(|b| mark(&b) != file.wrote) {
                out.notes.push(format!(
                    "{} was changed since, so it stays as it is.",
                    shown_path(&path)
                ));
                continue;
            }
            let done = match &file.before {
                None => store.delete_path(&path),
                Some(bytes) => store.replace(&path, bytes, WHO, true),
            };
            if done.is_err() {
                out.notes
                    .push(format!("{} couldn't be restored.", shown_path(&path)));
            }
        }
        say_stays(&mut out.notes, "in their folder", &mut stays);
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

fn say_stays(notes: &mut Vec<String>, place: &str, names: &mut Vec<String>) {
    if !names.is_empty() {
        notes.push(format!(
            "These stay {place} because actions use them now: {}.",
            names.join(", ")
        ));
        names.clear();
    }
}
