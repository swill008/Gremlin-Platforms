// SPDX-License-Identifier: GPL-3.0-only

//! Export / Import Device, the model's rules (08 S49-S51, S72-S79, S106-S107; moved from the
//! Device Pack slots of the hardware profile code: `packDevices`,
//! `peekPackDeviceById`, `peekPackZip`, `exportPack`, `exportPackAsync`, `importPack`,
//! `previewPackImport`, `undoPackImport`, `keepPackImport`, `dropPackPreview`,
//! `canUndoPackImport`, `defaultExportUrl`, `exportFolderUrl`, `_pack_options`, `_pack_dest`,
//! `_import_pack`, `_autosave_before_pack`, `_pack_in_background`, `_pack_done`).
//!
//! No Qt. Every slot returns the JSON text the saved answers hold (`json.dumps` of the same dict,
//! same key order). What the slots decide lives here: the options and selection reading,
//! the destination rule, the default selection of a plain import, the order of the owner
//! calls, the exporting flag and its signals, the error texts, and what is logged. Where
//! the old slot raises, the slot returns a [`PackError`]; the model layer
//! turns it into what a failing QML slot does (a message on the log; the QML call yields
//! `undefined`) (RUST-H8-SLOT-RAISE).
//!
//! The owners behind [`PackBackend`] are not here: the device store, the Device Pack
//! reader and writer, the autosave, the threads and the disk. The file dialogs, the
//! clipboard, the photo images and "Show Folder" stay in the model layer; the QML window's
//! own step flow stays QML.
//!
//! # Contract for the cxx-qt model (part b)
//!
//! One QObject `DevicePackModel` (QML name `HardwareProfile` while the Device Mapping
//! Editor's model is `HardwareProfile`: the Device Pack slots live apart from it, so the QML window
//! `DialogDevicePack.qml` gets its own `ModelFactory.create("DevicePackModel", ...)`;
//! the QML changes `_hw` to that object, nothing else in the window changes). It owns a
//! `DevicePackRules<RealBackend>`. Slots, all `QString` in and out, same names and
//! argument order as the old program: `packDevices()`, `peekPackDeviceById(name, guid)`,
//! `peekPackZip(url)`, `exportPack(name, destUrl, options)`,
//! `exportPackAsync(name, destUrl, options)`, `importPack(url, targetName, selection)`,
//! `previewPackImport(url, targetName, selection)`, `undoPackImport()` and
//! `undoPackImport(force)`, `keepPackImport()`, `dropPackPreview()`, `canUndoPackImport()`
//! (bool), `exportFolderUrl()`, `defaultExportUrl(name, guid)`,
//! `showFolder(url)` (QDesktopServices, model layer only). Property `packExporting` (bool,
//! notify `packExportingChanged`); signals `packExportingChanged()` and
//! `packExported(QString)`.
//!
//! - After every slot call `take_events()`: `PackExportingChanged` and `PackExported(text)`
//!   become the signals in that order; `LogException(text, why)` becomes an error line on
//!   target `system` (the text, then `why` as `<what>: <detail>`).
//! - A slot returning `Err(PackError)` is an uncaught failure: log it the way
//!   a failing slot is logged (the model layer's `RUST-H8-SLOT-RAISE` handler) and
//!   return an empty string / `false` / nothing. No result text is invented.
//! - `exportPackAsync`: `PackBackend::start_export(plan, dest)` starts a program thread
//!   (`gremlin_core::threads`) that runs `write_pack(plan, dest)`, then calls
//!   `worker_result(written, dest, &mut log)` for the text (push the `log` events to the
//!   log from that thread) and hands the text to the main thread by a queued
//!   signal that calls `pack_done(text)`. If the window closed, drop the text (the old program's
//!   `except RuntimeError`).
//! - `RealBackend` is the only place that touches owners: `Path.is_file`, the module store
//!   (`known_devices`, `module_file`, `damage_of`, `match_known_device`, `read_path`,
//!   `is_inside`, `shown_photo_ref`, `named_refs`, `shown_name_of`, `folder_name_for`,
//!   `direction_for`, the resolver for a device's pictures), `util.export_dir`, the open
//!   profile (`profile_inputs`: the inputs of the device whose id is `guid`; `None` when
//!   no profile or not an id), the autosave (`_autosave(name, guid, "pack", label, paths)`),
//!   `describe_zip` and `preview_*`/`apply_zip`/`import_as_new`/`undo_import` (core
//!   `device_pack`), and the export side (`assemble`, `plan_pack`, `write_pack`,
//!   `save_pack`, `export_failure`; not in core yet, see page 14). `assemble`/`plan_pack`
//!   hand back a handle the backend keeps (`Assembled::Built(u64)`).
//! - Strings are paths in `str(WindowsPath)` form (backslashes); URLs only cross the QML
//!   edge and are handled by [`paths`].

use std::collections::{BTreeMap, HashSet};

use gremlin_core::library_build::size_text;
use gremlin_core::py_repr::{float_repr, str_repr};
use gremlin_core::pyjson::{self, Style};
use gremlin_core::pytext;
use serde_json::{json, Map, Value};

mod error;
pub mod paths;

pub use error::PackError;

type Doc = Map<String, Value>;
/// An owner call: `Err` is what went wrong (a slot that gets one stops and logs it).
pub type R<T> = Result<T, PackError>;

/// A line for the log (target `system`), in order with the signals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// An error line: the text, then what went wrong (`<what>: <detail>`). Also an export
    /// worker that could not start ([`PackError::Thread`]).
    LogException(String, PackError),
    PackExportingChanged,
    /// `packExported(result JSON)`.
    PackExported(String),
}

/// `device_pack.assemble` / `plan_pack`: why not, or the built thing (kept by the backend).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Assembled {
    Refused(String),
    Built(u64),
}

/// What the worker does with `write_pack`'s answer (`_pack_in_background` after the write):
/// the backend calls it on its program thread with itself and the answer or the exception.
pub type Finish = Box<dyn FnOnce(&dyn PackBackend, Result<Value, PackError>) + Send>;

/// What the model does with the worker's log lines, after the backend holds its result:
/// every open window is told on the Qt thread and calls [`DevicePackRules::pack_done`].
pub type Done = Box<dyn FnOnce(Vec<Event>) + Send>;

/// The owners the slots call. `Err` is what went wrong in the owner.
pub trait PackBackend: Send + Sync {
    /// `Path.is_file()`.
    fn is_file(&self, path: &str) -> R<bool>;
    /// `store.is_inside(path)`: the path is in the module folder.
    fn is_inside(&self, path: &str) -> R<bool>;
    /// `util.export_dir()`.
    fn export_dir(&self) -> R<String>;
    /// `store.shown_name_of(name, guid)`.
    fn shown_name_of(&self, name: &str, guid: &str) -> R<String>;
    /// `store.folder_name_for(shown)`.
    fn folder_name_for(&self, shown: &str) -> R<String>;
    /// `store.known_devices()`.
    fn known_devices(&self) -> R<Vec<Doc>>;
    /// `store.module_file(name, guid)`.
    fn module_file(&self, name: &str, guid: &str) -> R<String>;
    /// `store.damage_of(path)`: "" when readable.
    fn damage_of(&self, path: &str) -> R<String>;
    /// `store.match_known_device(name[, guid])`.
    fn match_device(&self, name: &str, guid: Option<&str>) -> R<Option<Doc>>;
    /// `device_pack.export_refusal(path)`.
    fn export_refusal(&self, path: &str) -> R<String>;
    /// `store.read_path(path)` ({} when there is none).
    fn read_module(&self, path: &str) -> R<Doc>;
    /// `path.stat().st_size` (Err: the system's message).
    fn file_size(&self, path: &str) -> R<u64>;
    /// `store.shown_photo_ref(doc, exists)` for the device's own resolver.
    fn shown_photo_ref(&self, name: &str, guid: &str, doc: &Doc) -> R<String>;
    /// `store.named_refs(doc)`.
    fn named_refs(&self, doc: &Doc) -> R<Vec<String>>;
    /// The device's resolver (`_resolver_for`) applied to one reference.
    fn resolve(&self, name: &str, guid: &str, reference: &str) -> R<Option<String>>;
    /// The open profile's inputs for the device: (mode, has actions); `None` when there is no
    /// profile or `guid` is not an id.
    fn profile_inputs(&self, guid: &str) -> R<Option<Vec<(String, bool)>>>;
    /// `device_pack.describe_zip(path)`: the dict, or the string the old program returns.
    fn describe_zip(&self, path: &str) -> R<Value>;
    fn apply_zip(&self, path: &str, target: &str, chosen: &Doc, guid: &str) -> R<Value>;
    fn import_as_new(&self, path: &str, target: &str, chosen: &Doc) -> R<Value>;
    fn preview_import(&self, path: &str, target: &str, chosen: &Doc, guid: &str) -> R<Value>;
    fn preview_new(&self, path: &str, target: &str, chosen: &Doc) -> R<Value>;
    /// `store.direction_for(name, guid)`.
    fn direction_for(&self, name: &str, guid: &str) -> R<String>;
    /// `_autosave(name, guid, "pack", label, _open_profile_paths())`: why not kept, or "".
    fn autosave(&self, name: &str, guid: &str, label: &str) -> R<String>;
    fn undo_import(&self, force: bool) -> R<Value>;
    fn drop_import_undo(&self) -> R<()>;
    fn drop_preview(&self) -> R<()>;
    fn can_undo_import(&self) -> R<bool>;
    /// `assemble(name, resolver, modes, notes, guid=guid)`.
    fn assemble(
        &self,
        name: &str,
        modes: Option<&[String]>,
        notes: &Doc,
        guid: &str,
    ) -> R<Assembled>;
    /// `save_pack(data, info, dest)` of what [`assemble`](Self::assemble) built.
    fn save_pack(&self, built: u64, dest: &str) -> R<Value>;
    /// `plan_pack(...)` (same arguments as assemble).
    fn plan_pack(
        &self,
        name: &str,
        modes: Option<&[String]>,
        notes: &Doc,
        guid: &str,
    ) -> R<Assembled>;
    /// `threads.start(...)` of the background export.
    fn start_export(&self, plan: u64, dest: &str, finish: Finish) -> R<()>;
    /// `QDesktopServices.openUrl(QUrl(folder_url))` (Show Folder after Export).
    fn show_folder(&self, folder_url: &str) -> R<()>;
    /// `write_pack(plan, dest)`: builds, writes and reads back the `.gmap` (the worker's
    /// body; `Err` is what went wrong).
    fn write_pack(&self, plan: u64, dest: &str) -> R<Value>;
    /// `write_failure.export_failure(dest, fallback=...)`.
    fn export_failure(&self, dest: &str, fallback: &str) -> R<String>;
    /// Whether a file is already at `path` (Export asks before replacing one the Save
    /// dialog did not show).
    fn dest_exists(&self, path: &str) -> R<bool>;
    /// Gives back a plan Export held and will not use (the destination was refused).
    fn discard_plan(&self, plan: u64) -> R<()>;
    /// The size of what Export would write now for these modes, or why it can't.
    fn export_size(
        &self,
        name: &str,
        modes: Option<&[String]>,
        notes: &Doc,
        guid: &str,
    ) -> R<Result<usize, String>>;
    /// Whether a profile is open (Export without one writes no wires).
    fn has_profile(&self) -> R<bool>;
    /// The core's refusal of an import, asked before anything is written (not even the
    /// autosave): the plain text, or `None` when the import can go on.
    fn import_refusal(
        &self,
        path: &str,
        target: &str,
        chosen: &Doc,
        guid: &str,
    ) -> R<Option<String>>;
    /// Whether an export is being written. The state is the backend's, not the window's:
    /// a window closed and opened again still shows it.
    fn export_running(&self) -> bool;
    /// Starts the one export at a time: `false` when one is already running.
    fn export_begin(&self) -> bool;
    /// Ends the running export; `Some(text)` keeps its result for a window to take.
    fn export_end(&self, result: Option<String>);
    /// The result of the last export, once (`None` when it was taken or there is none).
    fn export_take_result(&self) -> Option<String>;
}

/// `repr(value)` of a parsed JSON value, held values included (a big integer is its digits,
/// NaN and the infinities are the old program's `nan`, `inf`, `-inf`).
fn value_repr(value: &Value) -> String {
    match value {
        Value::Null => "None".to_owned(),
        Value::Bool(true) => "True".to_owned(),
        Value::Bool(false) => "False".to_owned(),
        Value::Number(n) if n.is_f64() => float_repr(n.as_f64().unwrap_or(0.0)),
        Value::Number(n) => n.to_string(),
        Value::String(s) => match pyjson::held_literal(s) {
            Some("NaN") => "nan".to_owned(),
            Some("Infinity") => "inf".to_owned(),
            Some("-Infinity") => "-inf".to_owned(),
            Some(digits) => digits.to_owned(),
            None => str_repr(s),
        },
        Value::Array(items) => {
            let parts: Vec<String> = items.iter().map(value_repr).collect();
            format!("[{}]", parts.join(", "))
        }
        Value::Object(map) => {
            let parts: Vec<String> = map
                .iter()
                .map(|(k, v)| format!("{}: {}", str_repr(k), value_repr(v)))
                .collect();
            format!("{{{}}}", parts.join(", "))
        }
    }
}

/// `str(value)`: a string as itself, everything else as its repr.
fn value_str(value: &Value) -> String {
    match value {
        Value::String(s) if pyjson::held_literal(s).is_none() => s.clone(),
        other => value_repr(other),
    }
}

static BACKEND: std::sync::Mutex<Option<std::sync::Arc<dyn PackBackend>>> =
    std::sync::Mutex::new(None);

/// Installs the owners the Device Pack models call (replaces an earlier one).
pub fn set_backend(backend: std::sync::Arc<dyn PackBackend>) {
    *BACKEND.lock().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

/// The installed owners (None before the app installs them).
pub fn backend() -> Option<std::sync::Arc<dyn PackBackend>> {
    BACKEND.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn dumps(value: &Value) -> String {
    pyjson::dumps(value, &Style::DEFAULT)
}

fn fail(error: impl Into<String>) -> String {
    dumps(&json!({"ok": false, "error": error.into()}))
}

/// ONE-TIME (OT-8): the file is a Device Pack in the old layout (by shape, 16 S279). A file that
/// can't be read is not one: the import says why in its own way.
fn old_layout_pack(path: &str) -> bool {
    std::fs::read(path).is_ok_and(|bytes| gremlin_core::converter::is_old_layout_pack(&bytes))
}

/// Where Export writes (`pack_dest`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dest {
    Path(String),
    Refused(String),
    /// Asks first: the file named is already there.
    Ask(String),
}

impl Dest {
    /// The answer for a destination that is not a path.
    fn failure(&self) -> String {
        match self {
            Dest::Path(_) => String::new(),
            Dest::Refused(error) => fail(error.clone()),
            Dest::Ask(question) => dumps(&json!({"ok": false, "ask": true, "error": question})),
        }
    }
}

fn busy_text() -> String {
    dumps(&json!({
        "ok": false,
        "busy": true,
        "error": "An export is still being written. Wait for it to finish, then try again.",
    }))
}

/// `replace` of the options text: the user said yes to "Replace <file>?".
fn replace_of(options: &str) -> bool {
    match pyjson::parse(options) {
        Ok(Value::Object(map)) => map.get("replace") == Some(&Value::Bool(true)),
        _ => false,
    }
}

/// `(modes, {author, note}, guid)` from the options text (`_pack_options`).
pub fn pack_options(options: &str) -> (Option<Vec<String>>, Doc, String) {
    let chosen = if pytext::strip(options).is_empty() {
        Value::Object(Doc::new())
    } else {
        pyjson::parse(options).unwrap_or_else(|_| Value::Object(Doc::new()))
    };
    let chosen = match chosen {
        Value::Object(map) => map,
        _ => Doc::new(),
    };
    let modes = match chosen.get("modes") {
        Some(Value::Array(items)) => Some(items.iter().map(value_str).collect()),
        _ => None,
    };
    let guid = match chosen.get("guid") {
        Some(Value::String(text)) => pytext::strip(text).to_owned(),
        _ => String::new(),
    };
    let mut notes = Doc::new();
    notes.insert(
        "author".into(),
        chosen.get("author").cloned().unwrap_or(Value::Null),
    );
    notes.insert(
        "note".into(),
        chosen.get("note").cloned().unwrap_or(Value::Null),
    );
    (modes, notes, guid)
}

/// `pack_modes`: the modes the device has actions in, `[{name, count}]` by name.
pub fn pack_modes(inputs: Option<Vec<(String, bool)>>) -> Value {
    let mut counts: BTreeMap<String, i64> = BTreeMap::new();
    for (mode, has_actions) in inputs.unwrap_or_default() {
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

/// `for x in (value or [])`: what the old program iterates; `Err` is a value that is not a list.
fn iterate(value: Option<&Value>) -> R<Vec<Value>> {
    if !gremlin_core::device_zip::truthy(value) {
        return Ok(Vec::new());
    }
    match value.unwrap_or(&Value::Null) {
        Value::Array(list) => Ok(list.clone()),
        Value::Object(map) => Ok(map.keys().map(|k| Value::String(k.clone())).collect()),
        Value::String(s) if pyjson::held_literal(s).is_none() => {
            Ok(s.chars().map(|c| Value::String(c.to_string())).collect())
        }
        // The text reaches the Import window (inside "The program can't read this file").
        _ => Err(PackError::WrongType(NOT_IN_FORM.to_owned())),
    }
}

/// What the Import window says when the file holds a different kind of value than a part needs.
const NOT_IN_FORM: &str = "the file's contents are not in the expected form";

/// `value.get(key)` where what is not a dict has no such part.
fn get_of<'a>(value: &'a Value, key: &str) -> R<Option<&'a Value>> {
    match value {
        Value::Object(map) => Ok(map.get(key)),
        // The text reaches the Import window (inside "The program can't read this file").
        _ => Err(PackError::NoSuchPart(NOT_IN_FORM.to_owned())),
    }
}

/// What a plain import takes when the window sends no selection: every piece the file
/// has onto the target (`_import_pack`). `Err`: the text of the exception the old program raises
/// there (an item with no id is not found, a section or an item that is not a dict has no such
/// part, a list that is not one is the wrong type).
pub fn default_selection(described: &Value) -> R<Doc> {
    let mut items: Vec<Value> = Vec::new();
    let mut outputs = Doc::new();
    let sections = iterate(get_of(described, "sections")?)?;
    for section in &sections {
        let id = get_of(section, "id")?;
        let id_text = id.map(value_str).unwrap_or_default();
        if let Some(slug) = id_text.strip_prefix("out:") {
            let target = get_of(section, "target")?;
            let title = get_of(section, "title")?;
            let shown = if gremlin_core::device_zip::truthy(target) {
                target.cloned().unwrap_or(Value::Null)
            } else if gremlin_core::device_zip::truthy(title) {
                title.cloned().unwrap_or(Value::Null)
            } else {
                Value::String(String::new())
            };
            outputs.insert(slug.to_owned(), shown);
        }
        for item in iterate(get_of(section, "items")?)? {
            if get_of(&item, "checked")? == Some(&Value::Bool(false)) {
                continue;
            }
            match get_of(&item, "id")? {
                Some(value) => items.push(value.clone()),
                None => return Err(PackError::NotFound("'id'".to_owned())),
            }
        }
    }
    let mut chosen = Doc::new();
    chosen.insert("items".into(), Value::Array(items));
    chosen.insert("outputs".into(), Value::Object(outputs));
    Ok(chosen)
}

/// The Device Pack window model's state and slots.
pub struct DevicePackRules<B: PackBackend + ?Sized> {
    pub backend: std::sync::Arc<B>,
    events: Vec<Event>,
}

impl<B: PackBackend + ?Sized> DevicePackRules<B> {
    pub fn from_arc(backend: std::sync::Arc<B>) -> Self {
        DevicePackRules {
            backend,
            events: Vec::new(),
        }
    }

    /// A backend of this type, shared with the worker threads.
    pub fn new(backend: B) -> Self
    where
        B: Sized,
    {
        Self::from_arc(std::sync::Arc::new(backend))
    }

    /// The signals and log lines since the last call, in order.
    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    /// `packExporting`: the backend's state.
    pub fn pack_exporting(&self) -> bool {
        self.backend.export_running()
    }

    /// The result of an export that ended while no window was open, once ("" when none).
    pub fn take_export_result(&self) -> String {
        self.backend.export_take_result().unwrap_or_default()
    }

    /// `hasOpenProfile`: Export with none writes no wires.
    pub fn has_profile(&self) -> R<bool> {
        self.backend.has_profile()
    }

    /// `exportFolderUrl`.
    pub fn export_folder_url(&self) -> R<String> {
        let dir = self.backend.export_dir()?;
        paths::as_uri(&paths::win_path(&dir))
    }

    /// `defaultExportUrl`: `<export folder>/<the name the program shows>.gmap`; the device's id
    /// brings its alias or twin name (08 AU-64).
    pub fn default_export_url(&self, device_name: &str, device_guid: &str) -> R<String> {
        let folded = paths::fold_spaces(device_name);
        let name = if folded.is_empty() {
            "Device".to_owned()
        } else {
            folded
        };
        let shown = self.backend.shown_name_of(&name, device_guid)?;
        let stem = self.backend.folder_name_for(&shown)?;
        let dir = paths::win_path(&self.backend.export_dir()?);
        let path = paths::join(&dir, &format!("{stem}.gmap"));
        paths::as_uri(&path)
    }

    /// `packDevices`: the list with damaged, canExport and label (08 S106).
    pub fn pack_devices(&self) -> R<String> {
        let mut rows = self.backend.known_devices()?;
        for row in rows.iter_mut() {
            let name = row.get("name").map(text_or_empty).unwrap_or_default();
            let mut damaged = false;
            let has_file = gremlin_core::device_zip::truthy(row.get("hasFile"));
            if has_file {
                let guid = row.get("guid").map(text_or_empty).unwrap_or_default();
                let path = self.backend.module_file(&name, &guid)?;
                damaged = !self.backend.damage_of(&path)?.is_empty();
            }
            row.insert("damaged".into(), Value::Bool(damaged));
            row.insert("canExport".into(), Value::Bool(has_file && !damaged));
            let label = row.get("label");
            let base = if gremlin_core::device_zip::truthy(label) {
                value_str(label.unwrap_or(&Value::Null))
            } else {
                name
            };
            let shown = if damaged {
                format!("{base} (file damaged)")
            } else {
                base
            };
            row.insert("label".into(), Value::String(shown));
        }
        Ok(dumps(&json!({"ok": true, "devices": rows})))
    }

    /// `peekPackDeviceById`.
    pub fn peek_pack_device_by_id(&self, device_name: &str, device_guid: &str) -> R<String> {
        let name = paths::fold_spaces(device_name);
        if name.is_empty() {
            return Ok(dumps(
                &json!({"ok": false, "error": "Choose a device.", "device": device_name}),
            ));
        }
        let mut guid = device_guid.to_owned();
        if guid.is_empty() {
            guid = self.matched_guid(&name)?;
        }
        let path = self.backend.module_file(&name, &guid)?;
        let refused = self.backend.export_refusal(&path)?;
        let doc = if refused.is_empty() {
            self.backend.read_module(&path)?
        } else {
            Doc::new()
        };
        if doc.is_empty() {
            let error = if refused.is_empty() {
                "This device has no module file yet, so there's nothing to export.".to_owned()
            } else {
                refused
            };
            return Ok(dumps(
                &json!({"ok": false, "error": error, "device": device_name}),
            ));
        }
        let mut estimate = self.backend.file_size(&path)?;
        let mut seen: HashSet<String> = HashSet::new();
        let image = self.backend.shown_photo_ref(&name, &guid, &doc)?;
        let photo = if image.is_empty() {
            None
        } else {
            self.backend.resolve(&name, &guid, &image)?
        };
        let mut refs = self.backend.named_refs(&doc)?;
        refs.sort();
        for reference in refs {
            let Some(found) = self.backend.resolve(&name, &guid, &reference)? else {
                continue;
            };
            if !seen.insert(found.to_lowercase()) {
                continue;
            }
            if let Ok(size) = self.backend.file_size(&found) {
                estimate += size;
            }
        }
        let photo_url = match photo {
            Some(path) => paths::as_uri(&path)?,
            None => String::new(),
        };
        let modes = pack_modes(self.backend.profile_inputs(&guid)?);
        Ok(dumps(&json!({
            "ok": true,
            "device": name,
            "photoUrl": photo_url,
            "sizeText": format!("about {}", size_text(estimate as usize)),
            "bytes": estimate,
            "modes": modes,
        })))
    }

    /// The id of the device `store.match_known_device(name)` finds ("" when none).
    fn matched_guid(&self, name: &str) -> R<String> {
        Ok(match self.backend.match_device(name, None)? {
            Some(found) if gremlin_core::device_zip::truthy(found.get("guid")) => {
                found.get("guid").map(value_str).unwrap_or_default()
            }
            _ => String::new(),
        })
    }

    /// `peekPackZip`.
    pub fn peek_pack_zip(&self, zip_url: &str) -> R<String> {
        let src = paths::to_local_path(zip_url);
        if !self.backend.is_file(&src)? {
            return Ok(fail(
                "The program couldn't find that file. Check the file name and try again.",
            ));
        }
        match self.backend.describe_zip(&src)? {
            // ONE-TIME (OT-8): the dialog reads a file before it imports it, so an old-layout
            // pack is met here first: the failure says so with the file (10 S86, 16 S303).
            Value::String(error) if error.contains(gremlin_core::error::OLD_LAYOUT_SENTENCE) => {
                Ok(dumps(&json!({
                    "ok": false,
                    "error": error,
                    "old_layout": true,
                    "path": src,
                })))
            }
            Value::String(error) => Ok(fail(error)),
            described => Ok(dumps(&described)),
        }
    }

    /// `_pack_dest`: where Export writes, why it can't, or a question to ask first. ".gmap"
    /// is added to the name as typed; when that names a file the Save dialog did not ask
    /// about, the user is asked (`replace`: they said yes).
    pub fn pack_dest(&self, dest_url: &str, replace: bool) -> R<Dest> {
        let typed = paths::to_local_path(dest_url);
        let name = paths::name_of(&typed);
        if pytext::strip(&typed).is_empty() || name.is_empty() || name == ".gmap" {
            return Ok(Dest::Refused(
                "The program can't save to that location. Choose another folder.".to_owned(),
            ));
        }
        let dest = paths::with_gmap(&typed);
        if self.backend.is_inside(&dest)? {
            return Ok(Dest::Refused(
                "Save the file outside the module folder.".to_owned(),
            ));
        }
        if !replace && dest != typed && self.backend.dest_exists(&dest)? {
            return Ok(Dest::Ask(format!("Replace {}?", paths::name_of(&dest))));
        }
        Ok(Dest::Path(dest))
    }

    /// `exportPack` (the calling thread).
    pub fn export_pack(&self, device_name: &str, dest_url: &str, options: &str) -> R<String> {
        let (modes, notes, guid) = pack_options(options);
        let handle = match self
            .backend
            .assemble(device_name, modes.as_deref(), &notes, &guid)?
        {
            Assembled::Refused(error) => return Ok(fail(error)),
            Assembled::Built(handle) => handle,
        };
        let dest = match self.pack_dest(dest_url, replace_of(options))? {
            Dest::Path(dest) => dest,
            other => {
                self.backend.discard_plan(handle)?;
                return Ok(other.failure());
            }
        };
        let result = self.backend.save_pack(handle, &dest)?;
        Ok(dumps(&result))
    }

    /// `exportPackAsync`: starts the export, `{ok, started}` at once. One export at a time,
    /// in the backend: a second asks again when the first is done.
    pub fn export_pack_async(
        &mut self,
        device_name: &str,
        dest_url: &str,
        options: &str,
        done: Done,
    ) -> R<String> {
        if self.backend.export_running() {
            return Ok(busy_text());
        }
        let (modes, notes, guid) = pack_options(options);
        let handle = match self
            .backend
            .plan_pack(device_name, modes.as_deref(), &notes, &guid)?
        {
            Assembled::Refused(error) => return Ok(fail(error)),
            Assembled::Built(handle) => handle,
        };
        let dest = match self.pack_dest(dest_url, replace_of(options))? {
            Dest::Path(dest) => dest,
            other => {
                self.backend.discard_plan(handle)?;
                return Ok(other.failure());
            }
        };
        if !self.backend.export_begin() {
            self.backend.discard_plan(handle)?;
            return Ok(busy_text());
        }
        let worker_dest = dest.clone();
        let finish: Finish = Box::new(move |backend, written| {
            let mut log = Vec::new();
            let text = worker_text(backend, written, &worker_dest, &mut log);
            // The result is the backend's first: a window opened again takes it.
            backend.export_end(Some(text));
            done(log);
        });
        if let Err(why) = self.backend.start_export(handle, &dest, finish) {
            self.events.push(Event::LogException(
                "Could not start the export".to_owned(),
                why,
            ));
            self.backend.export_end(None);
            self.backend.discard_plan(handle)?;
            return Ok(fail("The export couldn't start. Try again."));
        }
        self.events.push(Event::PackExportingChanged);
        Ok(dumps(&json!({"ok": true, "started": true})))
    }

    /// `peekPackSize`: the size of what Export would write now for the selected modes.
    pub fn peek_pack_size(&self, device_name: &str, device_guid: &str, options: &str) -> R<String> {
        let name = paths::fold_spaces(device_name);
        if name.is_empty() {
            return Ok(fail("Choose a device."));
        }
        let (modes, notes, option_guid) = pack_options(options);
        let guid = if device_guid.is_empty() {
            option_guid
        } else {
            device_guid.to_owned()
        };
        Ok(
            match self
                .backend
                .export_size(&name, modes.as_deref(), &notes, &guid)?
            {
                Ok(bytes) => dumps(&json!({
                    "ok": true,
                    "bytes": bytes,
                    "sizeText": size_text(bytes),
                })),
                Err(why) => fail(why),
            },
        )
    }

    /// `_pack_done`: an export ended; its result (kept by the backend) is told once, on the
    /// main thread.
    pub fn pack_done(&mut self) {
        let result = self.backend.export_take_result();
        self.events.push(Event::PackExportingChanged);
        if let Some(text) = result {
            self.events.push(Event::PackExported(text));
        }
    }

    /// `importPack`.
    pub fn import_pack(&mut self, zip_url: &str, target_name: &str, selection: &str) -> R<String> {
        let src = paths::to_local_path(zip_url);
        if !self.backend.is_file(&src)? {
            return Ok(fail(
                "The program couldn't find that file. Check the file name and try again.",
            ));
        }
        // ONE-TIME (OT-8): a .gmap in the old layout is not imported (10 S86): the answer says so
        // with the sentence, the flag and the file, and the page runs `mainWindow.convertOne` so
        // the update window opens with that one file (16 S303, S304).
        if old_layout_pack(&src) {
            return Ok(dumps(&json!({
                "ok": false,
                "error": gremlin_core::error::OLD_LAYOUT_SENTENCE,
                "old_layout": true,
                "path": src,
            })));
        }
        match self.import_inner(&src, target_name, selection) {
            Ok(text) => Ok(text),
            Err(why) => {
                self.events.push(Event::LogException(
                    format!("Export / Import Device: import of {src} failed"),
                    why.clone(),
                ));
                Ok(fail(format!(
                    "The program can't read this file ({}). Check that it's a device file (.gmap).",
                    why.detail()
                )))
            }
        }
    }

    /// `_import_pack`; `Err`: what went wrong, for `importPack`'s handler.
    fn import_inner(&self, src: &str, target_name: &str, selection: &str) -> R<String> {
        let chosen: Value =
            if !pytext::strip(selection).is_empty() {
                match pyjson::parse(selection) {
                    Ok(value) => value,
                    Err(_) => return Ok(fail(
                        "The program couldn't read your selection. Choose it again and try again.",
                    )),
                }
            } else {
                let described = self.backend.describe_zip(src)?;
                if let Value::String(error) = &described {
                    return Ok(fail(error.clone()));
                }
                Value::Object(default_selection(&described)?)
            };
        let chosen = match chosen {
            Value::Object(map) => map,
            _ => Doc::new(),
        };
        let target_guid = target_guid_of(&chosen);
        let as_new = chosen.get("target") == Some(&Value::String("new".into()));
        // The core's refusal comes before anything is written, the autosave too.
        if let Some(why) = self
            .backend
            .import_refusal(src, target_name, &chosen, &target_guid)?
        {
            return Ok(fail(why));
        }
        if as_new {
            let result = self.backend.import_as_new(src, target_name, &chosen)?;
            return Ok(dumps(&result));
        }
        let failed = self.autosave_before_pack(src, target_name, &target_guid)?;
        if !failed.is_empty() {
            return Ok(fail(format!("Nothing was imported. {failed}")));
        }
        let result = self
            .backend
            .apply_zip(src, target_name, &chosen, &target_guid)?;
        Ok(dumps(&result))
    }

    /// `_autosave_before_pack`: why the autosave could not be kept, or "".
    pub fn autosave_before_pack(
        &self,
        gmap_path: &str,
        target_name: &str,
        guid: &str,
    ) -> R<String> {
        let mut name = paths::fold_spaces(target_name);
        if name.is_empty() {
            return Ok(String::new());
        }
        let wanted = pytext::strip(guid).to_owned();
        let found_guid = if !wanted.is_empty() {
            let matched = self.backend.match_device(&name, Some(&wanted))?;
            if let Some(found) = &matched {
                if gremlin_core::device_zip::truthy(found.get("name")) {
                    name = found.get("name").map(value_str).unwrap_or_default();
                }
            }
            match &matched {
                Some(found) if gremlin_core::device_zip::truthy(found.get("guid")) => {
                    found.get("guid").map(value_str).unwrap_or_default()
                }
                _ => wanted,
            }
        } else {
            self.matched_guid(&name)?
        };
        if self.backend.direction_for(&name, &found_guid)? != "source" {
            return Ok(String::new());
        }
        let stem = paths::stem_of(gmap_path);
        self.backend.autosave(
            &name,
            &found_guid,
            &format!("Autosave: before Import Device {stem}"),
        )
    }

    /// `previewPackImport`.
    pub fn preview_pack_import(
        &self,
        zip_url: &str,
        target_name: &str,
        selection: &str,
    ) -> R<String> {
        let src = paths::to_local_path(zip_url);
        let chosen = if pytext::strip(selection).is_empty() {
            Value::Object(Doc::new())
        } else {
            match pyjson::parse(selection) {
                Ok(value) => value,
                Err(_) => {
                    return Ok(fail("The program couldn't read the file or your selection. Choose them again and try again."));
                }
            }
        };
        if !self.backend.is_file(&src)? {
            return Ok(fail(
                "The program couldn't find that file. Check the file name and try again.",
            ));
        }
        let chosen = match chosen {
            Value::Object(map) => map,
            _ => Doc::new(),
        };
        let result = if chosen.get("target") == Some(&Value::String("new".into())) {
            self.backend.preview_new(&src, target_name, &chosen)?
        } else {
            let guid = target_guid_of(&chosen);
            self.backend
                .preview_import(&src, target_name, &chosen, &guid)?
        };
        Ok(dumps(&result))
    }

    /// `undoPackImport(force)`.
    pub fn undo_pack_import(&self, force: bool) -> R<String> {
        Ok(dumps(&self.backend.undo_import(force)?))
    }

    /// `keepPackImport`.
    pub fn keep_pack_import(&self) -> R<()> {
        self.backend.drop_import_undo()
    }

    /// `dropPackPreview`.
    pub fn drop_pack_preview(&self) -> R<()> {
        self.backend.drop_preview()
    }

    /// `canUndoPackImport`.
    pub fn can_undo_pack_import(&self) -> R<bool> {
        self.backend.can_undo_import()
    }
}

impl<B: PackBackend> DevicePackRules<B> {
    /// `_pack_in_background`: the text the worker announces (see [`worker_text`]).
    #[cfg(test)]
    pub fn worker_result(&self, written: R<Value>, dest: &str, log: &mut Vec<Event>) -> String {
        worker_text(&*self.backend, written, dest, log)
    }
}

/// `_pack_in_background`: the text the worker announces. `written` is `write(plan, dest)`'s
/// answer, or the exception it raised; the log line goes to `log`.
pub fn worker_text(
    backend: &dyn PackBackend,
    written: R<Value>,
    dest: &str,
    log: &mut Vec<Event>,
) -> String {
    let result = match written {
        Ok(result) => result,
        Err(why) => {
            log.push(Event::LogException(format!("Export of {dest} failed"), why));
            let error = backend
                .export_failure(dest, "the file couldn't be written there")
                .unwrap_or_else(|_| {
                    format!(
                        "The export failed. The program couldn't write {}. Choose another folder and try again.",
                        paths::name_of(&paths::win_path(dest))
                    )
                });
            json!({"ok": false, "error": error})
        }
    };
    dumps(&result)
}

/// `str(chosen.get("targetGuid") or "").strip()`.
fn target_guid_of(chosen: &Doc) -> String {
    let value = chosen.get("targetGuid");
    if gremlin_core::device_zip::truthy(value) {
        pytext::strip(&value.map(value_str).unwrap_or_default()).to_owned()
    } else {
        String::new()
    }
}

/// `str(x or "")` of a row value.
fn text_or_empty(value: &Value) -> String {
    if gremlin_core::device_zip::truthy(Some(value)) {
        value_str(value)
    } else {
        String::new()
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod xi_fix_x5_tests;

#[cfg(test)]
mod old_layout_tests {
    use super::old_layout_pack;

    /// 10 S86, 16 S279: a Device Pack in the old layout is found by its shape; a missing file and
    /// a file of something else are not old. Fails on the old code: `importPack` read any pack.
    #[test]
    fn a_pack_in_the_old_layout_is_found_by_its_shape() {
        let dir = std::env::temp_dir().join(format!("old-pack-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let old = dir.join("old.gmap");
        std::fs::write(
            &old,
            include_bytes!("../../core/src/converter/testdata/imp1_pack_v1.gmap"),
        )
        .unwrap();
        let other = dir.join("other.gmap");
        std::fs::write(&other, b"not a zip").unwrap();
        assert!(old_layout_pack(&old.display().to_string()));
        assert!(!old_layout_pack(&other.display().to_string()));
        assert!(!old_layout_pack(
            &dir.join("gone.gmap").display().to_string()
        ));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
