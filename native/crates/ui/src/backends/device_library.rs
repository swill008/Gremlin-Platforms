// SPDX-License-Identifier: GPL-3.0-only

//! LIB-VIEW: the Device Library window's Rust backend (10 S1-S53), the
//! [`Backend`] the `DeviceLibraryModel` calls by method name over the J1 owners. It calls the
//! Library owners (copy, swap, profiles, undo, history and forget).
//!
//! What it does itself: the dispatch by name, the arguments read as the model sends them
//! (JSON), and each answer as a JSON dict (`ok`, `error` and any extra fields,
//! [`gremlin_core::library_json`]). What it takes from the program is
//! [`LibraryOwners`], one method for each owner call the model makes, over the core owners
//! ([`gremlin_core::library::Library`], `library_build`, `library_copy`, `library_swap`,
//! `library_profiles`, History); the app implements it over its real owners
//! (`app::library_owners`).

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use gremlin_core::library::{DeviceRow, LibResult};
use gremlin_core::library_build::Exported;
use gremlin_core::library_copy::{Choices, OpResult};
use gremlin_core::library_json::{device_json, profile_json, removal_json, setup_json};
use gremlin_core::library_profiles::ProfileRow;
use serde_json::{json, Map, Value};

use crate::device_library_ops::{Backend, Failure, LibraryError};

/// The folder of the Library and what `settings()` carries beyond the list's own settings.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub keep: i64,
    pub default_parts: Vec<String>,
    /// `str(folder())`.
    pub folder: String,
}

/// What `set_settings` is given (`keep`, `default_parts`, `folder`: each only when set).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SettingsChange {
    pub keep: Option<i64>,
    pub default_parts: Option<Vec<String>>,
    /// A new folder: the Library is moved into it (Move…, S36).
    pub folder: Option<String>,
}

/// The owners the Device Library window reads and changes through. Every method is the
/// owner call the window's backend makes, named alike.
pub trait LibraryOwners: Send + Sync {
    /// `getattr(api, name, None) is not None` for `history`, `forget`, `vjoy_ids`,
    /// `undo_change` (`copy.undo_change`) and the rest the backend names.
    fn has(&self, name: &str) -> bool;

    // History (`library_undo`, `history`)
    /// `library_undo.started()`: the program clock's seconds.
    fn started(&self) -> f64;
    /// `library_undo.recorded_since(since)`: History's entries from then, newest first.
    fn recorded_since(&self, since: f64) -> Vec<Map<String, Value>>;
    /// `library_undo.put_back(ids, which, title)`: the notes, or why it failed.
    fn put_back(&self, ids: &[String], which: &str, title: &str) -> Result<Vec<String>, String>;
    /// `history.begin_group(title)`'s token ("" when one is open).
    fn begin_group(&self, title: &str) -> String;
    fn end_group(&self, token: &str);

    // The Library
    fn devices(&self) -> Vec<DeviceRow>;
    fn settings(&self) -> Settings;
    /// `set_settings`: what could not be done.
    fn set_settings(&self, change: &SettingsChange) -> Result<(), LibraryError>;
    fn note_seen(&self, guids: &[String]);
    /// `inputs(key)`: `{"buttons", "axes", "hats", "from"}` or `{}`.
    fn inputs(&self, key: &str) -> Value;
    /// `photo(setup_key)`: a file to show, or "".
    fn photo(&self, key: &str) -> String;
    /// `device_photo(folder)`: a file URL, or "".
    fn device_photo(&self, folder: &str) -> String;
    fn search(&self, text: &str) -> Vec<String>;
    fn size_bytes(&self) -> u64;
    fn removal_plan(&self, key: &str) -> LibResult;
    fn last_change(&self) -> Option<Map<String, Value>>;
    fn rename(&self, key: &str, name: &str) -> LibResult;
    fn reset_name(&self, key: &str) -> LibResult;
    fn describe(&self, key: &str, text: &str) -> LibResult;
    /// An autosaved configuration becomes the user's own under this name and description
    /// (10 S75).
    fn keep(&self, key: &str, title: &str, description: &str) -> LibResult;
    /// Save Configuration to Library (10 S75): `profile` None keeps no bindings.
    fn save_configuration(
        &self,
        name: &str,
        guid: &str,
        profile: Option<&str>,
        title: &str,
        description: &str,
    ) -> LibResult;
    fn export_setup(&self, key: &str, dest: &Path) -> Exported;
    /// What a device file would add (10 S76): its texts, what it holds and the stick it
    /// belongs to; `{ok, error, ...}`.
    fn look_at_file(&self, path: &Path) -> Value;
    /// Import Device (10 S76): stored onto the stick `(name, guid)` ("" and "": a separate
    /// device), with the texts typed.
    fn import_configuration(
        &self,
        path: &Path,
        stick: &(String, String),
        texts: &(String, String, String),
    ) -> LibResult;
    /// A configuration's or a device's settings now, read for looking (10 S78): the
    /// answer's JSON with `ok`, `error` and `key`.
    fn contents(&self, key: &str) -> Value;
    /// The Device Map of a configuration or of a device now, `show` "does" or "names".
    fn map_doc(&self, key: &str, mode: &str, show: &str) -> Value;
    /// Every difference between two configurations ("now:<device key>" is a stick's
    /// settings now).
    fn compare(&self, left: &str, right: &str) -> Value;
    /// What the stick has been edited since its active configuration was saved:
    /// `{setup, module, bindings}`, or `{}`.
    fn edited(&self, device_key: &str) -> Value;
    /// A configuration's shown title (its name, or its date).
    fn title_of(&self, setup_key: &str) -> String;
    fn delete(&self, key: &str) -> LibResult;
    fn remove_device(&self, key: &str) -> LibResult;
    fn delete_saved_setups(&self, key: &str) -> LibResult;
    fn delete_many(&self, keys: &[String]) -> LibResult;
    fn export_current(&self, key: &str, dest: &Path) -> Exported;
    fn tidy_preview(&self, months: u32) -> Vec<(String, String, u64)>;
    fn tidy(&self, keys: &[String]) -> LibResult;

    // Copy, Swap and Change vJoy Output (`library_copy`, `library_swap`)
    #[allow(clippy::too_many_arguments)]
    fn plan_copy(
        &self,
        source: &str,
        name: &str,
        guid: &str,
        parts: &[String],
        paths: &[String],
        modes: &[String],
        choices: &Choices,
    ) -> OpResult;
    #[allow(clippy::too_many_arguments)]
    fn copy(
        &self,
        source: &str,
        name: &str,
        guid: &str,
        parts: &[String],
        paths: &[String],
        modes: &[String],
        choices: &Choices,
    ) -> OpResult;
    fn plan_output(
        &self,
        name: &str,
        guid: &str,
        moves: &BTreeMap<i64, i64>,
        other: bool,
        paths: &[String],
    ) -> OpResult;
    fn change_output(
        &self,
        name: &str,
        guid: &str,
        moves: &BTreeMap<i64, i64>,
        other: bool,
        paths: &[String],
    ) -> OpResult;
    /// ONE-TIME (OT-8): the file of a stored configuration ("" when the owner can't say), for the
    /// update window of a configuration in the old layout (16 S303).
    fn pack_path(&self, _key: &str) -> String {
        String::new()
    }
    /// What Make Active would do (10 S81, S48, S69).
    fn plan_active(&self, key: &str, choices: &Choices) -> OpResult;
    /// Make Active; `edits` is "new", "replace", "drop" or "".
    fn make_active(&self, key: &str, choices: &Choices, edits: &str) -> OpResult;
    /// `anyway`: the user said yes to its question (files saved again since, 10 S41).
    fn undo_change(&self, change: Option<&Map<String, Value>>, anyway: bool) -> OpResult;
    /// The profiles of the change `last`, under the names they have now (10 S41).
    fn follow_profiles(&self, paths: &[String], last: &Map<String, Value>) -> Vec<String>;
    fn undo_last(&self) -> OpResult;
    fn plan_swap(
        &self,
        first: &(String, String),
        second: &(String, String),
        parts: &[String],
        paths: &[String],
    ) -> OpResult;
    fn swap(
        &self,
        first: &(String, String),
        second: &(String, String),
        parts: &[String],
        paths: &[String],
    ) -> OpResult;

    // Profiles (`library_profiles`)
    fn open_profile_row(&self, guids: &[String], always_open: bool) -> Option<ProfileRow>;
    fn saved_profiles_using(&self, guids: &[String], open_path: &str) -> Vec<ProfileRow>;
    /// `library_profiles.responsive()` entered: steps run on the main thread keep the
    /// event loop going.
    fn responsive_enter(&self);
    fn responsive_exit(&self);

    // The rest
    /// `device_forget.forget_device(name, guid)`.
    fn forget(&self, name: &str, guid: &str);
    /// `output.vjoy_ids()`.
    fn vjoy_ids(&self) -> Vec<i64>;
    /// `window_placement.split_ratio(name, default)`.
    fn split_ratio(&self, name: &str, default: f64) -> f64;
    /// `window_placement.save_split(name, value)`.
    fn save_split(&self, name: &str, value: f64);
}

/// The Device Library window's backend over [`LibraryOwners`].
pub struct RustLibraryBackend {
    owners: Arc<dyn LibraryOwners>,
}

fn text(args: &[Value], at: usize) -> String {
    match args.get(at) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    }
}

fn texts(args: &[Value], at: usize) -> Vec<String> {
    match args.get(at) {
        Some(Value::Array(list)) => list
            .iter()
            .map(|v| match v {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn flag(args: &[Value], at: usize) -> bool {
    match args.get(at) {
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|f| f != 0.0),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(o)) => !o.is_empty(),
        _ => false,
    }
}

fn number(args: &[Value], at: usize) -> f64 {
    args.get(at).and_then(Value::as_f64).unwrap_or(0.0)
}

/// `(name, guid)` of a stick the model sends as a two-item array.
fn stick(args: &[Value], at: usize) -> (String, String) {
    let list = texts(args, at);
    (
        list.first().cloned().unwrap_or_default(),
        list.get(1).cloned().unwrap_or_default(),
    )
}

/// `{int(a): int(b)}`.
fn moves(args: &[Value], at: usize) -> BTreeMap<i64, i64> {
    let int = |v: Option<&Value>| match v {
        Some(Value::Number(n)) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
        Some(Value::String(s)) => s.trim().parse().ok(),
        _ => None,
    };
    let mut out = BTreeMap::new();
    if let Some(Value::Array(pairs)) = args.get(at) {
        for pair in pairs {
            if let (Some(a), Some(b)) = (int(pair.get(0)), int(pair.get(1))) {
                out.insert(a, b);
            }
        }
    }
    out
}

fn object(map: Map<String, Value>) -> Value {
    Value::Object(map)
}

fn list_of(items: &[String]) -> Value {
    Value::Array(items.iter().map(|s| json!(s)).collect())
}

impl RustLibraryBackend {
    pub fn new(owners: Arc<dyn LibraryOwners>) -> Arc<Self> {
        Arc::new(Self { owners })
    }

    /// `device_pack.save_pack`'s answer added to the `ok` / `error` answer.
    fn exported(out: &Exported) -> Value {
        let mut map = gremlin_core::library_json::result_map(out.ok, &out.error, &[], &[]);
        if out.ok {
            map.insert("path".into(), json!(out.path));
            map.insert("folderUrl".into(), json!(out.folder_url));
            map.insert("device".into(), json!(out.device));
            map.insert("sizeText".into(), json!(out.size_text));
        }
        object(map)
    }

    /// ONE-TIME (OT-8): a configuration in the old layout is refused with the program's one
    /// sentence (10 S85); the answer then also says `old_layout: true` and the configuration's
    /// file (16 S303), so the page runs `mainWindow.convertOne(path, then)` and the update window
    /// opens with it.
    fn with_old_layout(out: &OpResult, path: String, mut answer: Value) -> Value {
        if !out.ok && out.error == gremlin_core::error::OLD_LAYOUT_SENTENCE {
            if let Value::Object(map) = &mut answer {
                map.insert("old_layout".into(), json!(true));
                map.insert("path".into(), json!(path));
            }
        }
        answer
    }

    /// A Copy, Restore, Undo or Change vJoy Output answer: `autosaves`, `changed` and
    /// `failed` when it got as far as keeping them.
    fn done(out: &OpResult) -> Value {
        let mut map = out.json();
        let reached = out.ok
            || !out.autosaves.is_empty()
            || !out.changed.is_empty()
            || !out.failed.is_empty();
        if reached {
            map.insert("autosaves".into(), list_of(&out.autosaves));
            map.insert("changed".into(), list_of(&out.changed));
            map.insert("failed".into(), list_of(&out.failed));
        }
        object(map)
    }

    fn plan_of_copy(out: &OpResult) -> Value {
        let mut map = out.json();
        if out.ok {
            map.insert("target".into(), json!(out.target));
            map.insert("source".into(), json!(out.source));
            map.insert("items".into(), list_of(&out.items));
            map.insert(
                "modes".into(),
                Value::Array(
                    out.modes
                        .iter()
                        .map(|m| json!({"name": m.name, "count": m.count}))
                        .collect(),
                ),
            );
            map.insert("profiles".into(), list_of(&out.profiles));
            map.extend(out.before.json());
            if let Some(holds) = &out.holds {
                map.insert("holds".into(), list_of(holds));
                map.insert(
                    "sourceModes".into(),
                    list_of(out.source_modes.as_deref().unwrap_or_default()),
                );
            }
        }
        object(map)
    }

    /// Make Active's plan: the Restore plan's facts, what the stick was edited since the
    /// active configuration was saved and the modes its bindings replace.
    fn plan_of_active(out: &OpResult, title_of: &dyn Fn(&str) -> String) -> Value {
        let mut map = match Self::plan_of_copy(out) {
            Value::Object(map) => map,
            _ => Map::new(),
        };
        if out.ok {
            let edited = out.edited.as_ref().map_or(Value::Null, |edited| {
                json!({
                    "setup": edited.setup,
                    "title": title_of(&edited.setup),
                    "module": edited.module,
                    "bindings": edited.bindings,
                })
            });
            map.insert("edited".into(), edited);
            map.insert("replacedModes".into(), list_of(&out.replaced_modes));
        }
        object(map)
    }

    fn plan_of_output(out: &OpResult) -> Value {
        let mut map = out.json();
        if out.ok {
            map.insert(
                "rows".into(),
                Value::Array(
                    out.rows
                        .iter()
                        .map(|r| {
                            json!({
                                "vjoy": r.vjoy,
                                "inputs": r.inputs,
                                "to": r.to,
                                "changes": r.changes,
                                "text": r.text,
                            })
                        })
                        .collect(),
                ),
            );
            map.insert(
                "others".into(),
                Value::Array(
                    out.others
                        .iter()
                        .map(|r| {
                            json!({
                                "guid": r.guid,
                                "name": r.name,
                                "vjoy": r.vjoy,
                                "to": r.to,
                                "inputs": r.inputs,
                            })
                        })
                        .collect(),
                ),
            );
            let moved: Map<String, Value> = out
                .moves
                .iter()
                .map(|(from, to)| (from.to_string(), json!(to)))
                .collect();
            map.insert("moves".into(), Value::Object(moved));
        }
        object(map)
    }

    fn swapped(out: &OpResult) -> Value {
        let mut map = out.json();
        if out.ok {
            map.insert("autosaves".into(), list_of(&out.autosaves));
            map.insert("label".into(), json!(out.label));
        } else if !out.autosaves.is_empty() {
            map.insert("autosaves".into(), list_of(&out.autosaves));
        }
        object(map)
    }

    fn lib(out: &LibResult) -> Value {
        object(out.json())
    }

    fn call_inner(&self, method: &str, args: &[Value]) -> Result<Value, Failure> {
        let o = &self.owners;
        Ok(match method {
            "has" => json!(o.has(&text(args, 0))),
            "started" => json!(o.started()),
            "recorded_since" => Value::Array(
                o.recorded_since(number(args, 0))
                    .into_iter()
                    .map(Value::Object)
                    .collect(),
            ),
            "put_back" => {
                let ids = texts(args, 0);
                match o.put_back(&ids, &text(args, 1), &text(args, 2)) {
                    Ok(notes) => json!({"ok": true, "notes": notes}),
                    Err(error) => json!({"ok": false, "error": error}),
                }
            }
            "begin_group" => json!(o.begin_group(&text(args, 0))),
            "end_group" => {
                o.end_group(&text(args, 0));
                Value::Null
            }
            "devices" => Value::Array(o.devices().iter().map(device_json).collect()),
            "settings" => {
                let s = o.settings();
                json!({"keep": s.keep, "default_parts": s.default_parts, "folder": s.folder})
            }
            "note_seen" => {
                o.note_seen(&texts(args, 0));
                Value::Null
            }
            "inputs" => o.inputs(&text(args, 0)),
            "photo" => json!(o.photo(&text(args, 0))),
            "device_photo" => json!(o.device_photo(&text(args, 0))),
            "search" => list_of(&o.search(&text(args, 0))),
            "size_bytes" => json!(o.size_bytes()),
            "removal_plan" => {
                let out = o.removal_plan(&text(args, 0));
                let mut map = out.json();
                if out.ok {
                    if let Some(plan) = &out.removal {
                        for (key, value) in removal_json(plan) {
                            map.insert(key.into(), value);
                        }
                    }
                }
                object(map)
            }
            "last_change" => o.last_change().map_or(Value::Null, Value::Object),
            "rename" => Self::lib(&o.rename(&text(args, 0), &text(args, 1))),
            "reset_name" => Self::lib(&o.reset_name(&text(args, 0))),
            "describe" => Self::lib(&o.describe(&text(args, 0), &text(args, 1))),
            "keep" => Self::lib(&o.keep(&text(args, 0), &text(args, 1), &text(args, 2))),
            "save_configuration" => {
                // A profile path of "" or null: no bindings; "." is the open profile that
                // was never saved.
                let profile = Some(text(args, 2)).filter(|p| !p.is_empty());
                let out = o.save_configuration(
                    &text(args, 0),
                    &text(args, 1),
                    profile.as_deref(),
                    &text(args, 3),
                    &text(args, 4),
                );
                let mut map = out.json();
                if out.ok {
                    map.insert(
                        "setups".into(),
                        Value::Array(out.setups.iter().map(setup_json).collect()),
                    );
                    map.insert(
                        "setup".into(),
                        out.setups.first().map_or(Value::Null, setup_json),
                    );
                    map.insert("keys".into(), list_of(&out.keys));
                    map.insert("device".into(), json!(out.device));
                    map.insert("paths".into(), list_of(&out.paths));
                }
                object(map)
            }
            "export_setup" => {
                Self::exported(&o.export_setup(&text(args, 0), Path::new(&text(args, 1))))
            }
            "export_current" => {
                Self::exported(&o.export_current(&text(args, 0), Path::new(&text(args, 1))))
            }
            "look_at_file" => o.look_at_file(Path::new(&text(args, 0))),
            "import_configuration" => {
                let out = o.import_configuration(
                    Path::new(&text(args, 0)),
                    &(text(args, 1), text(args, 2)),
                    &(text(args, 3), text(args, 4), text(args, 5)),
                );
                let mut map = out.json();
                if out.ok {
                    map.insert(
                        "setup".into(),
                        out.setups.first().map_or(Value::Null, setup_json),
                    );
                    map.insert("device".into(), json!(out.device));
                }
                object(map)
            }
            "contents" => o.contents(&text(args, 0)),
            "map_doc" => o.map_doc(&text(args, 0), &text(args, 1), &text(args, 2)),
            "compare" => o.compare(&text(args, 0), &text(args, 1)),
            "edited" => o.edited(&text(args, 0)),
            "delete" => Self::lib(&o.delete(&text(args, 0))),
            "remove_device" => {
                let out = o.remove_device(&text(args, 0));
                let mut map = out.json();
                if !out.ok && out.module_file {
                    map.insert("module_file".into(), json!(true));
                }
                object(map)
            }
            "delete_saved_setups" => Self::lib(&o.delete_saved_setups(&text(args, 0))),
            "delete_many" => {
                let out = o.delete_many(&texts(args, 0));
                let mut map = out.json();
                map.insert("removed".into(), list_of(&out.removed));
                map.insert(
                    "refused".into(),
                    Value::Array(
                        out.refused
                            .iter()
                            .map(|(key, error)| json!({"key": key, "error": error}))
                            .collect(),
                    ),
                );
                object(map)
            }
            "tidy_preview" => {
                let months = args.first().and_then(Value::as_i64).unwrap_or(0).max(0);
                Value::Array(
                    o.tidy_preview(u32::try_from(months).unwrap_or(u32::MAX))
                        .into_iter()
                        .map(|(key, label, bytes)| json!({"key": key, "label": label, "bytes": bytes}))
                        .collect(),
                )
            }
            "tidy" => {
                // `removed` is the count, which `Library::tidy` carries as its one note.
                let out = o.tidy(&texts(args, 0));
                let mut map = out.json();
                let count: i64 = out.notes.first().and_then(|n| n.parse().ok()).unwrap_or(0);
                map.insert("notes".into(), json!([]));
                map.insert("removed".into(), json!(count));
                object(map)
            }
            "set_settings" => {
                let values = match args.first() {
                    Some(Value::Object(m)) => m.clone(),
                    _ => Map::new(),
                };
                let change = SettingsChange {
                    keep: values.get("keep").and_then(|v| match v {
                        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
                        Value::String(s) => s.trim().parse().ok(),
                        _ => None,
                    }),
                    default_parts: values
                        .get("default_parts")
                        .map(|_| texts(&[values["default_parts"].clone()], 0)),
                    folder: values
                        .get("folder")
                        .and_then(Value::as_str)
                        .map(|s| s.trim().to_owned())
                        .filter(|s| !s.is_empty()),
                };
                o.set_settings(&change)?;
                Value::Null
            }
            "plan_copy" => {
                let planned = o.plan_copy(
                    &text(args, 0),
                    &text(args, 1),
                    &text(args, 2),
                    &texts(args, 3),
                    &texts(args, 4),
                    &texts(args, 5),
                    &Choices::of(args.get(6)),
                );
                Self::with_old_layout(
                    &planned,
                    o.pack_path(&text(args, 0)),
                    Self::plan_of_copy(&planned),
                )
            }
            "copy" => {
                // Copy and Restore share this path (10 S69): a source in the old layout answers
                // with the flag and its file (16 S303).
                let copied = o.copy(
                    &text(args, 0),
                    &text(args, 1),
                    &text(args, 2),
                    &texts(args, 3),
                    &texts(args, 4),
                    &texts(args, 5),
                    &Choices::of(args.get(6)),
                );
                Self::with_old_layout(&copied, o.pack_path(&text(args, 0)), Self::done(&copied))
            }
            "plan_output" => Self::plan_of_output(&o.plan_output(
                &text(args, 0),
                &text(args, 1),
                &moves(args, 2),
                flag(args, 3),
                &texts(args, 4),
            )),
            "change_output" => Self::done(&o.change_output(
                &text(args, 0),
                &text(args, 1),
                &moves(args, 2),
                flag(args, 3),
                &texts(args, 4),
            )),
            "plan_active" => {
                let planned = o.plan_active(&text(args, 0), &Choices::of(args.get(1)));
                Self::with_old_layout(
                    &planned,
                    o.pack_path(&text(args, 0)),
                    Self::plan_of_active(&planned, &|key| o.title_of(key)),
                )
            }
            "make_active" => {
                let made = o.make_active(&text(args, 0), &Choices::of(args.get(1)), &text(args, 2));
                Self::with_old_layout(&made, o.pack_path(&text(args, 0)), Self::done(&made))
            }
            "undo_change" => {
                let change = match args.first() {
                    Some(Value::Object(m)) => Some(m),
                    _ => None,
                };
                Self::done(&o.undo_change(change, flag(args, 1)))
            }
            "follow_profiles" => match args.get(1) {
                Some(Value::Object(last)) => json!(o.follow_profiles(&texts(args, 0), last)),
                _ => json!(texts(args, 0)),
            },
            "undo_last" => Self::done(&o.undo_last()),
            "plan_swap" => {
                let out = o.plan_swap(
                    &stick(args, 0),
                    &stick(args, 1),
                    &texts(args, 2),
                    &texts(args, 3),
                );
                object(out.json())
            }
            "swap" => Self::swapped(&o.swap(
                &stick(args, 0),
                &stick(args, 1),
                &texts(args, 2),
                &texts(args, 3),
            )),
            "open_profile_row" => o
                .open_profile_row(&texts(args, 0), flag(args, 1))
                .map_or(Value::Null, |r| profile_json(&r)),
            "saved_profiles_using" => Value::Array(
                o.saved_profiles_using(&texts(args, 0), &text(args, 1))
                    .iter()
                    .map(profile_json)
                    .collect(),
            ),
            "responsive_enter" => {
                o.responsive_enter();
                Value::Null
            }
            "responsive_exit" => {
                o.responsive_exit();
                Value::Null
            }
            "forget" => {
                o.forget(&text(args, 0), &text(args, 1));
                Value::Null
            }
            "vjoy_ids" => json!(o.vjoy_ids()),
            "split_ratio" => json!(o.split_ratio(&text(args, 0), number(args, 1))),
            "save_split" => {
                o.save_split(&text(args, 0), number(args, 1));
                Value::Null
            }
            _ => {
                return Err(LibraryError::NoSuchPart(format!(
                    "the Library backend has no call '{method}'"
                ))
                .into())
            }
        })
    }
}

impl Backend for RustLibraryBackend {
    fn call(&self, method: &str, args: Vec<Value>) -> Result<Value, Failure> {
        self.call_inner(method, &args)
    }
}

/// A new `DeviceLibraryModel` over `owners` as a `QObject*` address, for
/// `new_device_library_model` (each window makes its own model).
#[cfg(feature = "qt_base")]
pub fn new_model(owners: Arc<dyn LibraryOwners>) -> usize {
    crate::device_library_model::new_address(RustLibraryBackend::new(owners))
}

/// Installs what the Library models need from History: its Clear empties every model's Undo
/// steps (`history.add_cleared_listener(_history_cleared)`); the app calls it once at start-up.
#[cfg(feature = "qt_base")]
pub fn install(history: &gremlin_core::history::History) {
    history.add_cleared_listener(crate::device_library_model::history_cleared);
}

#[cfg(test)]
mod old_layout_tests {
    use super::*;
    use gremlin_core::error::OLD_LAYOUT_SENTENCE;

    /// 10 S85, 16 S303: Make Active of a configuration in the old layout answers the sentence
    /// with `old_layout: true` and the file; any other refusal and a success are left as they
    /// were. Fails on the old code: there is no such flag.
    #[test]
    fn make_active_of_an_old_configuration_answers_old_layout_with_the_file() {
        let old = OpResult::fail(OLD_LAYOUT_SENTENCE);
        let answer = RustLibraryBackend::with_old_layout(
            &old,
            "C:/Data/Device Library/x.gmap".to_owned(),
            RustLibraryBackend::done(&old),
        );
        assert_eq!(answer["old_layout"], true);
        assert_eq!(answer["path"], "C:/Data/Device Library/x.gmap");
        assert_eq!(answer["error"], OLD_LAYOUT_SENTENCE);
        for other in [OpResult::fail("Something else."), OpResult::good()] {
            let answer = RustLibraryBackend::with_old_layout(
                &other,
                "p".to_owned(),
                RustLibraryBackend::done(&other),
            );
            assert!(answer.get("old_layout").is_none(), "{answer}");
        }
    }
}
