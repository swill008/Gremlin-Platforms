// SPDX-License-Identifier: GPL-3.0-only

//! The Device Mapping Editor's file rules (`gremlin/ui/hardware_profile.py`: `HardwareProfile`
//! and its module-level helpers): layouts of other devices, layout templates, recovery copies,
//! the pictures an edit keeps, and the small decisions around the clipboard, print and export
//! code that stays in the model layer.
//!
//! What the module store owns (`gremlin/modules/store.py`: the folders, the edit's temporary
//! pictures) is reached through [`MapStore`]; what the app owns (the activity trace, the system
//! log) through the same trait. The signals the Python object emitted are collected in
//! [`HardwareRules::signals`] in order; the model emits them after each call.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use gremlin_core::library::{os_error_text, OsStyle};
use gremlin_core::py_repr::value_str;
use gremlin_core::pyjson::{self, Style};
use gremlin_core::pytext;
use serde_json::{json, Map, Value};

use super::pictures::{
    find_picture, is_picture, picture_ref, safe_picture_name, stem, suffix, PICTURES, PICTURE_EXT,
    RESERVED,
};
use super::pynum::truthy;

/// `hardware_profile.TEMPLATE_FILE`.
pub const TEMPLATE_FILE: &str = "template.json";
/// `_TEMPLATE_FILE_PROBLEM`.
pub const TEMPLATE_FILE_PROBLEM: &str = "the file could not be written there";
/// `PDF_PPI`.
pub const PDF_PPI: u32 = 96;
/// The device the object starts on.
pub const DEFAULT_DEVICE: &str = "VKBsim Gladiator EVO R";
/// `export_failure`'s default fallback.
pub const PICTURE_FALLBACK: &str = "the image could not be written there";

/// `PAGE_SIZE`: the page every position is a fraction of, stamped into a saved map.
pub fn page_size() -> Map<String, Value> {
    json!({"page": 32000, "pageW": 32000, "pageH": 18000, "photoWell": 0.75})
        .as_object()
        .cloned()
        .unwrap_or_default()
}

/// A store failure as Python's `str(OSError)` would show it (the store renders the text).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreError(pub String);

/// What a picture added in an edit is made from.
pub enum StageSrc<'a> {
    File(&'a Path),
    Bytes(&'a [u8]),
}

/// What `store.update_path` / `store.commit_edit` let edit the module file's document: owned
/// and `Send`, so the model can hand it to Python as a callable that Python calls under the
/// store's own lock, as it called the Python function.
pub type Change = Box<dyn FnMut(&mut Map<String, Value>) -> bool + Send>;

/// Told a signal's name when it is sent.
pub type SignalHook<'b> = dyn FnMut(&'static str) + 'b;

/// The module store's calls the editor's slots make (names as in `gremlin.modules.store`),
/// and the app hooks.
pub trait MapStore {
    fn folder(&self) -> PathBuf;
    fn device_dir(&self, name: &str, guid: &str) -> PathBuf;
    fn module_file(&self, name: &str, guid: &str) -> PathBuf;
    fn module_file_in(&self, dir: &Path) -> PathBuf;
    fn templates_dir(&self) -> PathBuf;
    fn template_dir(&self, name: &str) -> PathBuf;
    fn recovery_path(&self, name: &str, guid: &str) -> PathBuf;
    fn ensure_device_dir(&self, name: &str, guid: &str) -> Result<(), StoreError>;
    fn module_files(&self) -> Vec<PathBuf>;
    /// `store.read_path`: the module file's content; empty when missing or damaged.
    fn read_path(&self, path: &Path) -> Map<String, Value>;
    fn staged_dir(&self, name: &str, guid: &str, owner: &str) -> PathBuf;
    fn stage_picture(
        &self,
        name: &str,
        guid: &str,
        src: StageSrc<'_>,
        as_name: &str,
        owner: &str,
    ) -> Result<String, StoreError>;
    fn stage_copied(
        &self,
        name: &str,
        guid: &str,
        src_dir: &Path,
        refs: &BTreeSet<String>,
        owner: &str,
    ) -> Result<BTreeMap<String, String>, StoreError>;
    fn put_picture_at(&self, dest: &Path, src: &Path) -> Result<(), StoreError>;
    /// `module_file.write_bytes` (atomic).
    fn write_bytes(&self, path: &Path, data: &[u8]) -> Result<(), StoreError>;
    fn damage_of(&self, path: &Path) -> String;
    /// `store.named_refs`.
    fn named_refs(&self, doc: &Value) -> BTreeSet<String>;
    fn device_image_name(&self, src: &Path) -> String;
    /// `activity_log.trace(action, window, function, target, result)`.
    fn trace(&self, action: &str, who: &str, function: &str, target: &str, result: &str);
    /// `syslog.warning(text)`.
    fn warn(&self, text: &str);
    /// `module_file.report_refused(ModuleFileDamaged(path, reason))`.
    fn report_refused(&self, path: &Path, reason: &str);
    /// `store.read_text`: the file's text; None when it is not UTF-8 (damaged).
    fn read_text(&self, path: &Path) -> Option<String>;
    /// `store.update_path`: reads the module file fresh, lets `change` edit it and writes it
    /// back; `change` returning false writes nothing. True when written.
    fn update_path(&self, path: &Path, change: Change, who: &str) -> Result<bool, StoreError>;
    /// `store.commit_edit`: the edit's pictures go into the device's folder, the map is
    /// written and pictures nothing names go (Module Setup's Save). The error text, or "".
    fn commit_edit(&self, name: &str, guid: &str, change: Change, owner: &str, who: &str)
        -> String;
    /// `commit_edit` for the mapping editor's Save: the pictures nothing names stay until
    /// the edit ends (07 S106), so Undo after a Save can bring one back.
    fn commit_map_edit(
        &self,
        name: &str,
        guid: &str,
        change: Change,
        owner: &str,
        who: &str,
    ) -> String;
    fn edit_temp_dir(&self, name: &str, guid: &str, owner: &str) -> PathBuf;
    fn begin_edit(&self, name: &str, guid: &str, owner: &str) -> Result<(), StoreError>;
    fn cancel_edit(&self, name: &str, guid: &str, owner: &str);
    fn recover_edit(&self, name: &str, guid: &str, owner: &str) -> String;
    fn remove_unused_pictures(&self, name: &str, guid: &str);
    /// `store.picture_size(folder, ref)`: (0, 0) when it can't be read.
    fn picture_size(&self, folder: &Path, reference: &str) -> (i64, i64);
}

// --- small rules ---------------------------------------------------------------------------

/// `_is_hex_colour`: "#" and six hex digits (`str(value or "")` first).
pub fn is_hex_colour(value: &Value) -> bool {
    let text = if truthy(Some(value)) {
        value_str(value)
    } else {
        String::new()
    };
    text.chars().count() == 7
        && text.starts_with('#')
        && text[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// `_look_values`: (bright, contrast, grey) from a picture layer's look; missing or bad values
/// are neutral.
pub fn look_values(look: &Value) -> (f64, f64, f64) {
    let number = |key: &str| -> f64 {
        // `float(source.get(key) or 0)`.
        let parsed = match look.get(key) {
            Some(v) if truthy(Some(v)) => super::pynum::float_of(v),
            _ => Some(0.0),
        };
        match parsed {
            None => 0.0,
            Some(f) if f.is_nan() => 0.0,
            Some(f) => f.clamp(-1.0, 1.0),
        }
    };
    (
        number("bright"),
        number("contrast"),
        number("grey").max(0.0),
    )
}

/// `_setup`: Print & Export's settings from QML (JSON), `{}` when unreadable.
pub fn setup_of(text: &str) -> Value {
    let source = if text.is_empty() { "{}" } else { text };
    match pyjson::parse(source) {
        Ok(v) if v.is_object() => v,
        _ => json!({}),
    }
}

fn file_name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// `str(path.parent)`: "." for a bare name (Python's `Path("x").parent`).
fn parent_text(p: &Path) -> String {
    match p.parent() {
        Some(d) if !d.as_os_str().is_empty() => d.display().to_string(),
        _ => ".".to_owned(),
    }
}

/// `_missing_template`: a template that can't be read (gone or damaged): which, where.
pub fn missing_template(lead: &str, path: Option<&Path>, name: &str) -> String {
    match path {
        None => format!("{lead} {name} is not a name a template file can have."),
        Some(p) => format!(
            "{lead} {} could not be read in {}: it is missing or damaged.",
            file_name(p),
            parent_text(p)
        ),
    }
}

/// `_pack_options`: ({"modes"} or None, notes {author, note}, the chosen row's id).
pub fn pack_options(options: &str) -> (Option<Vec<String>>, Value, String) {
    let chosen = if pytext::strip(options).is_empty() {
        json!({})
    } else {
        pyjson::parse(options).unwrap_or_else(|_| json!({}))
    };
    let chosen = if chosen.is_object() {
        chosen
    } else {
        json!({})
    };
    let modes = chosen
        .get("modes")
        .and_then(Value::as_array)
        .map(|a| a.iter().map(value_str).collect());
    let guid = chosen
        .get("guid")
        .and_then(Value::as_str)
        .map(|g| pytext::strip(g).to_owned())
        .unwrap_or_default();
    let notes = json!({
        "author": chosen.get("author").cloned().unwrap_or(Value::Null),
        "note": chosen.get("note").cloned().unwrap_or(Value::Null),
    });
    (modes, notes, guid)
}

/// `_layout_dir`: another device's folder by its folder name (savedLayouts' slug).
pub fn layout_dir(store: &dyn MapStore, slug: &str) -> Option<PathBuf> {
    if slug.is_empty()
        || slug.chars().any(|c| matches!(c, '/' | '\\' | ':'))
        || slug == "."
        || slug == ".."
    {
        return None;
    }
    if RESERVED.contains(&pytext::lower(slug).as_str()) {
        return None;
    }
    let path = store.folder().join(slug);
    path.is_dir().then_some(path)
}

/// `_image_files`: the local picture files among these paths, in order.
pub fn image_files(paths: &[PathBuf]) -> Vec<PathBuf> {
    paths
        .iter()
        .filter(|p| {
            let ext = pytext::lower(suffix(&file_name(p)));
            PICTURE_EXT.contains(&ext.as_str()) && p.is_file()
        })
        .cloned()
        .collect()
}

/// `Path.read_text`'s newline translation: "\r\n" and "\r" become "\n".
pub fn universal_newlines(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// `_read_template`: a template file's document, None when it can't be read or has no layout.
pub fn read_template(path: &Path) -> Option<Value> {
    let bytes = fs::read(path).ok()?;
    let text = std::str::from_utf8(&bytes).ok()?;
    let doc = pyjson::parse(&universal_newlines(text)).ok()?;
    match doc.get("nodes") {
        Some(Value::Array(nodes)) if !nodes.is_empty() && doc.is_object() => Some(doc),
        _ => None,
    }
}

/// `_rewrite_refs`: pictures named by `moved`'s old references get the new ones; the screen-only
/// URLs go.
pub fn rewrite_refs(value: &mut Value, moved: &BTreeMap<String, String>) {
    match value {
        Value::Object(map) => {
            if is_picture(map) {
                let old = pytext::strip(&value_str(&map["src"])).to_owned();
                if let Some(new) = moved.get(&old).filter(|n| !n.is_empty()) {
                    map.insert("src".into(), Value::String(new.clone()));
                }
                map.shift_remove("srcUrl");
                map.shift_remove("lookUrl");
            }
            for inner in map.values_mut() {
                rewrite_refs(inner, moved);
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|i| rewrite_refs(i, moved)),
        _ => {}
    }
}

/// Python's `exc.strerror` of an OS error (the Windows text).
fn strerror(e: &std::io::Error) -> String {
    let text = os_error_text(e, "", OsStyle::WinError);
    text.split_once("] ")
        .map_or_else(|| text.clone(), |(_, rest)| rest.to_owned())
}

/// `write_failure._write_problem`: why a file could not be written at `path`, in a few words.
pub fn write_problem(path: &Path, fallback: &str) -> String {
    // Python's `Path("")` is ".".
    let path = if path.as_os_str().is_empty() {
        Path::new(".")
    } else {
        path
    };
    let folder = match path.parent() {
        Some(d) if !d.as_os_str().is_empty() => d,
        _ => Path::new("."),
    };
    if !folder.is_dir() {
        return "the folder does not exist".to_owned();
    }
    if path.is_dir() {
        return "a folder has that name".to_owned();
    }
    if path.exists() {
        match fs::OpenOptions::new().read(true).write(true).open(path) {
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                return "the file is read-only or open in another program".to_owned();
            }
            Err(e) => return strerror(&e),
            Ok(_) => {}
        }
    } else {
        let probe = folder.join(format!(".gremlin-probe-{}.tmp", std::process::id()));
        let made = fs::File::create(&probe);
        let _ = fs::remove_file(&probe);
        match made {
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                return "the folder is read-only".to_owned();
            }
            Err(e) => return strerror(&e),
            Ok(_) => {}
        }
    }
    fallback.to_owned()
}

/// `write_failure.export_failure`: which file, which folder and why (07 Q19, S80).
pub fn export_failure(path: &Path, lead: &str, reason: &str, fallback: &str) -> String {
    let why = if reason.is_empty() {
        write_problem(path, fallback)
    } else {
        reason.to_owned()
    };
    format!(
        "{lead} {} could not be written to {}: {why}.",
        file_name(path),
        parent_text(path)
    )
}

fn squeeze(text: &str) -> String {
    text.split(pytext::is_space)
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn dumps_default(value: &Value) -> String {
    pyjson::dumps(value, &Style::DEFAULT)
}

fn dumps_indent1(value: &Value) -> String {
    pyjson::dumps(value, &Style::indent(1))
}

fn ext_of(src: &Path, default: &str) -> String {
    let ext = pytext::lower(suffix(&file_name(src)));
    let ext = if ext.is_empty() {
        default.to_owned()
    } else {
        ext
    };
    if PICTURE_EXT.contains(&ext.as_str()) {
        ext
    } else {
        default.to_owned()
    }
}

/// `_local_image`: the picture file a chosen URL or path names, None when it is no file.
/// `to_local` turns the text (a `file:` URL or a path) into its local path (Qt's
/// `QUrl.toLocalFile`, else `to_local_path`).
pub fn local_image(source_url: &str, to_local: &dyn Fn(&str) -> PathBuf) -> Option<PathBuf> {
    let raw = source_url.trim_matches(pytext::is_space);
    let raw = raw.split('?').next().unwrap_or("");
    let raw = raw.split('#').next().unwrap_or("");
    if raw.is_empty() {
        return None;
    }
    let src = to_local(raw);
    src.is_file().then_some(src)
}

// --- the object ----------------------------------------------------------------------------

/// The Python object's own fields the rules read and assign (`_device_name`, `_device_guid`,
/// `_owner` ("" the Button Map, "setup" Module Setup), `_template_error`, `_path`, `_text`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fields {
    pub device_name: String,
    pub device_guid: String,
    pub owner: String,
    pub template_error: String,
    pub path: String,
    pub text: String,
}

impl Default for Fields {
    fn default() -> Self {
        Self {
            device_name: DEFAULT_DEVICE.to_owned(),
            device_guid: String::new(),
            owner: String::new(),
            template_error: String::new(),
            path: String::new(),
            text: "{}".to_owned(),
        }
    }
}

/// Where the fields live: the rules' own, or the model's (shared with a call back into it).
enum FieldsCell<'a> {
    Own(RefCell<Fields>),
    Shared(&'a RefCell<Fields>),
}

/// `HardwareProfile`'s state and file rules. A field is read where Python read it and written
/// where Python assigned it, each a short borrow of the cell, never held across a call out:
/// a call back into the model (a signal's handler, a dialog Python shows) sees and changes
/// the same fields, and the last assignment wins as in Python.
pub struct HardwareRules<'a> {
    pub store: &'a dyn MapStore,
    fields: FieldsCell<'a>,
    /// `datetime.now().isoformat(timespec="seconds")`.
    pub now: &'a dyn Fn() -> String,
    /// `_install_root()`: the program folder.
    pub install_root: PathBuf,
    /// The signals the calls emitted, in order (`pathChanged`, `documentChanged`).
    pub signals: Vec<&'static str>,
    /// Told each signal at the point Python sent it (the model sends it there).
    pub on_signal: Option<&'a mut SignalHook<'a>>,
}

impl<'a> HardwareRules<'a> {
    pub fn new(
        store: &'a dyn MapStore,
        now: &'a dyn Fn() -> String,
        install_root: PathBuf,
    ) -> Self {
        Self {
            store,
            fields: FieldsCell::Own(RefCell::new(Fields::default())),
            now,
            install_root,
            signals: Vec::new(),
            on_signal: None,
        }
    }

    /// The rules over a model's own fields.
    pub fn over(
        store: &'a dyn MapStore,
        now: &'a dyn Fn() -> String,
        install_root: PathBuf,
        fields: &'a RefCell<Fields>,
    ) -> Self {
        let mut rules = Self::new(store, now, install_root);
        rules.fields = FieldsCell::Shared(fields);
        rules
    }

    fn cell(&self) -> &RefCell<Fields> {
        match &self.fields {
            FieldsCell::Own(cell) => cell,
            FieldsCell::Shared(cell) => cell,
        }
    }

    /// The fields now (a copy).
    pub fn fields(&self) -> Fields {
        self.cell().borrow().clone()
    }

    /// Assigns fields now (`self._x = ...`).
    pub fn assign(&self, f: impl FnOnce(&mut Fields)) {
        f(&mut self.cell().borrow_mut());
    }

    pub fn device_name(&self) -> String {
        self.cell().borrow().device_name.clone()
    }
    pub fn device_guid(&self) -> String {
        self.cell().borrow().device_guid.clone()
    }
    pub fn owner(&self) -> String {
        self.cell().borrow().owner.clone()
    }
    pub fn template_error(&self) -> String {
        self.cell().borrow().template_error.clone()
    }
    pub fn path(&self) -> String {
        self.cell().borrow().path.clone()
    }
    pub fn text(&self) -> String {
        self.cell().borrow().text.clone()
    }

    /// `_name`: the device a slot is about (this object's last one when "").
    pub fn name(&mut self, device_name: &str) -> String {
        let name = squeeze(device_name);
        if !name.is_empty() {
            self.assign(|f| f.device_name = name);
        }
        self.device_name()
    }

    pub(crate) fn dir(&mut self, device_name: &str) -> PathBuf {
        let name = self.name(device_name);
        self.store.device_dir(&name, &self.device_guid())
    }

    fn file_for(&mut self, device_name: &str) -> PathBuf {
        let name = self.name(device_name);
        self.store.module_file(&name, &self.device_guid())
    }

    fn staged(&mut self, device_name: &str) -> Option<PathBuf> {
        let name = self.name(device_name);
        let added = self
            .store
            .staged_dir(&name, &self.device_guid(), &self.owner());
        added.is_dir().then_some(added)
    }

    /// A signal Python sent here (`self.<signal>.emit()`).
    pub(crate) fn signal(&mut self, name: &'static str) {
        self.signals.push(name);
        if let Some(on_signal) = self.on_signal.as_mut() {
            on_signal(name);
        }
    }

    /// `setDeviceGuid`.
    pub fn set_device_guid(&mut self, guid: &str) {
        self.assign(|f| f.device_guid = guid.to_owned());
    }

    /// `_stage`: a picture added during the edit, kept until Save. Its reference, "" when it
    /// can't be kept.
    pub fn stage(&mut self, device_name: &str, src: StageSrc<'_>, as_name: &str) -> String {
        let name = self.name(device_name);
        match self
            .store
            .stage_picture(&name, &self.device_guid(), src, as_name, &self.owner())
        {
            Ok(reference) => {
                self.store
                    .trace("SAVE", "Device Mapping Editor", "stage", &reference, "ok");
                reference
            }
            Err(e) => {
                self.store
                    .warn(&format!("Device map picture not kept for {name}: {}", e.0));
                String::new()
            }
        }
    }

    /// `_resolve_existing`: the file of a stored picture: the edit's waiting pictures first,
    /// then the device's own folder, or one of the program's own pictures.
    pub fn resolve_existing(
        &mut self,
        stored: &str,
        base: Option<&Path>,
        staged: Option<&Path>,
    ) -> Option<PathBuf> {
        let (base, staged) = match base {
            Some(b) => (b.to_path_buf(), staged.map(Path::to_path_buf)),
            None => (self.dir(""), self.staged("")),
        };
        if let Some(found) = find_picture(&base, stored, staged.as_deref()) {
            return Some(found);
        }
        let s = pytext::strip(stored).replace('\\', "/");
        if s.is_empty() || s.starts_with("file:") || Path::new(&s).is_absolute() {
            return None;
        }
        let installed = self.install_root.join(&s);
        installed.is_file().then_some(installed)
    }

    /// `_stage_from`: a layout from another device or a template, its pictures kept in this
    /// device's edit.
    fn stage_from(&mut self, device_name: &str, src_dir: &Path, mut nodes: Value) -> Value {
        let name = squeeze(device_name);
        if name.is_empty() {
            return nodes;
        }
        self.name(&name);
        let refs = self.store.named_refs(&json!({"nodes": nodes}));
        if refs.is_empty() {
            return nodes;
        }
        let moved =
            match self
                .store
                .stage_copied(&name, &self.device_guid(), src_dir, &refs, &self.owner())
            {
                Ok(m) => m,
                Err(e) => {
                    self.store.warn(&format!(
                        "Pictures of {} not copied for {name}: {}",
                        src_dir.display(),
                        e.0
                    ));
                    BTreeMap::new()
                }
            };
        rewrite_refs(&mut nodes, &moved);
        nodes
    }

    // --- layouts of other devices ----------------------------------------------------------

    /// `savedLayouts`: other devices' module files that hold a layout, [{name, slug}] by name.
    pub fn saved_layouts(&mut self, device_name: &str) -> Vec<Value> {
        let own = if device_name.is_empty() {
            None
        } else {
            Some(self.dir(device_name))
        };
        let mut rows: Vec<(String, String)> = Vec::new();
        for path in self.store.module_files() {
            let folder = path.parent().map(Path::to_path_buf).unwrap_or_default();
            if own.as_ref() == Some(&folder) {
                continue;
            }
            let doc = self.store.read_path(&path);
            if !truthy(doc.get("nodes")) {
                continue;
            }
            let slug = file_name(&folder);
            let name = match doc.get("device") {
                Some(d) if truthy(Some(d)) => value_str(d),
                _ => slug.clone(),
            };
            rows.push((name, slug));
        }
        rows.sort_by_cached_key(|(name, _)| pytext::lower(name));
        rows.into_iter()
            .map(|(name, slug)| json!({"name": name, "slug": slug}))
            .collect()
    }

    /// `layoutNodes`: the layout in another device's module file, as JSON text; "" when none.
    pub fn layout_nodes(&mut self, slug: &str, device_name: &str) -> String {
        let Some(folder) = layout_dir(self.store, slug) else {
            return String::new();
        };
        let doc = self.store.read_path(&self.store.module_file_in(&folder));
        let nodes = match doc.get("nodes") {
            Some(n @ Value::Array(a)) if !a.is_empty() => n.clone(),
            _ => return String::new(),
        };
        dumps_default(&self.stage_from(device_name, &folder, nodes))
    }

    // --- templates -------------------------------------------------------------------------

    fn template_dir(&self, name: &str) -> Option<PathBuf> {
        let text = pytext::strip(name);
        if text.is_empty() {
            return None;
        }
        Some(self.store.template_dir(text))
    }

    fn template_file(&self, name: &str) -> Option<PathBuf> {
        self.template_dir(name).map(|d| d.join(TEMPLATE_FILE))
    }

    /// `templates`: saved layout templates, [{name, savedAt, count}] by name.
    pub fn templates(&self) -> Vec<Value> {
        let folder = self.store.templates_dir();
        let mut found: Vec<PathBuf> = if folder.is_dir() {
            fs::read_dir(&folder)
                .map(|it| it.filter_map(|e| e.ok().map(|e| e.path())).collect())
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        // `sorted(folder.iterdir())`: Windows paths compare case-insensitively.
        found.sort_by_cached_key(|p| pytext::lower(&file_name(p)));
        let mut rows: Vec<(String, Value)> = Vec::new();
        for sub in found {
            let doc = if sub.is_dir() {
                read_template(&sub.join(TEMPLATE_FILE))
            } else {
                None
            };
            let Some(doc) = doc else { continue };
            let name = match doc.get("name") {
                Some(n) if truthy(Some(n)) => value_str(n),
                _ => file_name(&sub),
            };
            let saved = match doc.get("savedAt") {
                Some(n) if truthy(Some(n)) => value_str(n),
                _ => String::new(),
            };
            let count = doc["nodes"].as_array().map_or(0, Vec::len);
            rows.push((
                name.clone(),
                json!({"name": name, "savedAt": saved, "count": count}),
            ));
        }
        rows.sort_by_cached_key(|(name, _)| pytext::lower(name));
        rows.into_iter().map(|(_, v)| v).collect()
    }

    /// `templateExists`.
    pub fn template_exists(&self, name: &str) -> bool {
        self.template_file(name).is_some_and(|p| p.is_file())
    }

    /// `saveTemplate`: a layout under a name, with its own copies of the pictures it uses.
    pub fn save_template(&mut self, name: &str, nodes_json: &str, device_name: &str) -> bool {
        gremlin_core::module_file_io::begin_save();
        let folder = self.template_dir(name);
        let Ok(mut nodes) = pyjson::parse(nodes_json) else {
            return false;
        };
        let Some(folder) = folder else { return false };
        if !nodes.as_array().is_some_and(|a| !a.is_empty()) {
            return false;
        }
        let dev = self.name(device_name);
        let base = self.dir(&dev);
        let staged = self.staged(&dev);
        let pictures_dir = folder.join(PICTURES);
        let mut kept: BTreeSet<String> = BTreeSet::new();
        let mut moved: BTreeMap<String, String> = BTreeMap::new();
        let refs = self.store.named_refs(&json!({"nodes": nodes}));
        let mut failed = false;
        for reference in refs {
            let Some(src) = self.resolve_existing(&reference, Some(&base), staged.as_deref())
            else {
                continue;
            };
            let fname = safe_picture_name(&file_name(&src), "picture.png");
            if self
                .store
                .put_picture_at(&pictures_dir.join(&fname), &src)
                .is_err()
            {
                failed = true;
                break;
            }
            kept.insert(pytext::casefold(&fname));
            moved.insert(reference, picture_ref(&fname));
        }
        if failed {
            return false;
        }
        rewrite_refs(&mut nodes, &moved);
        let doc = json!({
            "kind": "device-map-template",
            "name": pytext::strip(name),
            "device": dev,
            "savedAt": (self.now)(),
            "nodes": nodes,
        });
        let written = self
            .store
            .write_bytes(&folder.join(TEMPLATE_FILE), dumps_indent1(&doc).as_bytes());
        if written.is_err() {
            return false;
        }
        // A replaced template's pictures it no longer uses go.
        if pictures_dir.is_dir() {
            if let Ok(entries) = fs::read_dir(&pictures_dir) {
                for old in entries.filter_map(|e| e.ok().map(|e| e.path())) {
                    if old.is_file() && !kept.contains(&pytext::casefold(&file_name(&old))) {
                        let _ = fs::remove_file(&old);
                    }
                }
            }
        }
        true
    }

    /// `templateNodes`: a template's layout as JSON text ("" when none).
    pub fn template_nodes(&mut self, name: &str, device_name: &str) -> String {
        let Some(path) = self.template_file(name) else {
            return String::new();
        };
        let Some(doc) = read_template(&path) else {
            return String::new();
        };
        let folder = path.parent().map(Path::to_path_buf).unwrap_or_default();
        dumps_default(&self.stage_from(device_name, &folder, doc["nodes"].clone()))
    }

    /// `deleteTemplate`.
    pub fn delete_template(&self, name: &str) -> bool {
        match self.template_file(name) {
            Some(path) if path.is_file() => {
                fs::remove_dir_all(path.parent().unwrap_or(Path::new(""))).is_ok()
            }
            _ => false,
        }
    }

    /// `renameTemplate`: renames a template's folder and the name inside it.
    pub fn rename_template(&mut self, name: &str, new_name: &str) -> bool {
        let lead = "Rename failed.";
        gremlin_core::module_file_io::begin_save();
        self.assign(|f| f.template_error.clear());
        let path = self.template_file(name);
        let target = self.template_file(new_name);
        let doc = path.as_ref().and_then(|p| read_template(p));
        let (Some(path), Some(mut doc)) = (path, doc) else {
            let p = self.template_file(name);
            let error = missing_template(lead, p.as_deref(), name);
            self.assign(|f| f.template_error = error);
            return false;
        };
        let Some(target) = target else {
            let error = missing_template(lead, None, new_name);
            self.assign(|f| f.template_error = error);
            return false;
        };
        let pf = path.parent().map(Path::to_path_buf).unwrap_or_default();
        let tf = target.parent().map(Path::to_path_buf).unwrap_or_default();
        let same = pytext::casefold(&file_name(&tf)) == pytext::casefold(&file_name(&pf));
        if tf.exists() && !same {
            let error = export_failure(
                &tf,
                lead,
                "a template already has that name",
                PICTURE_FALLBACK,
            );
            self.assign(|f| f.template_error = error);
            return false;
        }
        // The name is written first and the folder moved second, so a failure at either step
        // leaves the template as it was.
        let old_name = doc.get("name").cloned().unwrap_or(Value::Null);
        doc["name"] = Value::String(pytext::strip(new_name).to_owned());
        if self
            .store
            .write_bytes(&path, dumps_indent1(&doc).as_bytes())
            .is_err()
        {
            let error = export_failure(&path, lead, "", TEMPLATE_FILE_PROBLEM);
            self.assign(|f| f.template_error = error);
            return false;
        }
        if file_name(&tf) != file_name(&pf) {
            if let Err(e) = fs::rename(&pf, &tf) {
                let error = export_failure(&tf, lead, &strerror(&e), PICTURE_FALLBACK);
                self.assign(|f| f.template_error = error);
                doc["name"] = old_name;
                let _ = self
                    .store
                    .write_bytes(&path, dumps_indent1(&doc).as_bytes());
                return false;
            }
        }
        true
    }

    // --- recovery copies -------------------------------------------------------------------

    fn recovery_file(&mut self, device_name: &str) -> PathBuf {
        let name = self.name(device_name);
        self.store.recovery_path(&name, &self.device_guid())
    }

    /// `saveRecovery`: a copy of unsaved edits in the device's folder, stamped with the time.
    pub fn save_recovery(&mut self, device_name: &str, payload: &str) -> bool {
        let Ok(mut doc) = pyjson::parse(payload) else {
            return false;
        };
        if !doc.is_object() || !doc.get("nodes").is_some_and(Value::is_array) {
            return false;
        }
        let name = self.name(device_name);
        doc["device"] = Value::String(name.clone());
        doc["savedAt"] = Value::String((self.now)());
        if self
            .store
            .ensure_device_dir(&name, &self.device_guid())
            .is_err()
        {
            return false;
        }
        let file = self.recovery_file(&name);
        self.store
            .write_bytes(&file, dumps_default(&doc).as_bytes())
            .is_ok()
    }

    /// `loadRecovery`: the recovery copy as JSON text, "" when none.
    pub fn load_recovery(&mut self, device_name: &str) -> String {
        let path = self.recovery_file(device_name);
        let Ok(bytes) = fs::read(&path) else {
            return String::new();
        };
        let Ok(text) = std::str::from_utf8(&bytes) else {
            return String::new();
        };
        let text = universal_newlines(text);
        match pyjson::parse(&text) {
            Ok(doc) if doc.is_object() && doc.get("nodes").is_some_and(Value::is_array) => text,
            _ => String::new(),
        }
    }

    /// `clearRecovery`.
    pub fn clear_recovery(&mut self, device_name: &str) {
        let path = self.recovery_file(device_name);
        let _ = fs::remove_file(path);
    }

    // --- pictures added in an edit ---------------------------------------------------------

    /// Why a chosen file can't be added as a picture ("" when it can): judged by its
    /// content at the store's one owner, so every Add Picture / Image says the same (32).
    pub fn picture_refusal(&self, src: &Path) -> String {
        gremlin_core::module_pictures::picture_refusal(src)
    }

    /// Why the device's module file can't be read ("" when it reads, or has none yet): the
    /// windows that open on it say so in their own window (gripe 35).
    pub fn module_damage(&mut self, device_name: &str) -> String {
        let path = self.file_for(device_name);
        self.store.damage_of(&path)
    }

    /// `copyOverlay`: Import Picture / a dropped file: the picture waits in the edit until
    /// Save. Its reference.
    pub fn copy_overlay(&mut self, src: &Path, device_name: &str) -> String {
        if !src.is_file() {
            return String::new();
        }
        let fname = file_name(src);
        let ext = ext_of(src, ".png");
        let as_name = safe_picture_name(&format!("{}{ext}", stem(&fname)), &fname);
        self.stage(device_name, StageSrc::File(src), &as_name)
    }

    /// `copyImage`: Choose Photo / Import Image (`photo.<ext>`); a damaged module file is
    /// refused before anything is kept.
    pub fn copy_image(&mut self, src: Option<&Path>, device_name: &str) -> String {
        let Some(src) = src else { return String::new() };
        let ext = ext_of(src, ".jpg");
        let name = self.name(device_name);
        let path = self.file_for(&name);
        let reason = self.store.damage_of(&path);
        if !reason.is_empty() {
            self.store.trace(
                "SAVE",
                "Device Mapping Editor",
                "copyImage",
                &path.display().to_string(),
                "damaged",
            );
            self.store.report_refused(&path, &reason);
            return String::new();
        }
        let rel = self.stage(&name, StageSrc::File(src), &format!("photo{ext}"));
        if rel.is_empty() {
            return String::new();
        }
        self.assign(|f| f.path = path.display().to_string());
        self.signal("pathChanged");
        self.signal("documentChanged");
        rel
    }

    /// `keepImage`: Module Setup's Add Image / Change Image on an input module.
    pub fn keep_image(&mut self, device_name: &str, src: Option<&Path>) -> String {
        let Some(src) = src else { return String::new() };
        let name = self.name(device_name);
        let path = self.file_for(&name);
        let reason = self.store.damage_of(&path);
        if !reason.is_empty() {
            self.store.trace(
                "SAVE",
                "Configure Module",
                "keepImage",
                &path.display().to_string(),
                "damaged",
            );
            self.store.report_refused(&path, &reason);
            return String::new();
        }
        let as_name = self.store.device_image_name(src);
        self.stage(&name, StageSrc::File(src), &as_name)
    }

    /// `choosePictureFor`: Choose Picture on a missing picture; the reference to put in its
    /// place ("" when it can't be kept).
    pub fn choose_picture_for(&mut self, src: Option<&Path>) -> String {
        let Some(src) = src else { return String::new() };
        let fname = file_name(src);
        if !PICTURE_EXT.contains(&pytext::lower(suffix(&fname)).as_str()) {
            return String::new();
        }
        let as_name = safe_picture_name(&fname, &fname);
        let name = self.device_name();
        self.stage(&name, StageSrc::File(src), &as_name)
    }
}

#[cfg(test)]
mod tests;
