// SPDX-License-Identifier: GPL-3.0-only

//! The app's host of Tools > History (`core::history::HistoryHost`): everything the
//! History owner asks of the rest of the program. Each method is the Rust twin of the Python
//! it names: `gremlin/history_restore.py` (`_restore_input`, `_restore_module`,
//! `_restore_settings`, `_changed_everywhere`, `_plugin_name`), `gremlin/device_pack.py`
//! (`module_text`), `gremlin/settings_layout.py` (`entry_title`, `shown_choice`),
//! `gremlin/config.py` (`settings_history_title`), `gremlin/device_library.py`
//! (`history_text`, `restore_history`), `gremlin/history.py` (`_limits`, `_save_settings_now`)
//! and `gremlin/util.py` (`same_path`, `is_inside`, `profiles_dir`).
//!
//! The restores go through the owners that hold the thing: the open profile
//! ([`ProfileHost`]), the Device Library ([`LibraryHost`]), the module files and their pictures
//! ([`StoreHost`]) and the settings ([`ConfigOwner`]). One writer per file: nothing here
//! writes a module file, a picture or a setting except through its owner.
//!
//! History, the settings, the open profile and the module store all hold History (or are
//! held by it), so the host is made first and handed to `History::shared`; the owners it
//! restores into are given afterwards with [`AppHistoryHost::bind`]. Before that, the texts
//! work and every restore answers that the program is still starting.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock, Weak};

use gremlin_core::action_registry::shown_name;
use gremlin_core::activity_log::{self, ActivityLog};
use gremlin_core::clock::Clock;
use gremlin_core::config::{self, PropertyType, TitleFn, Value as Setting};
use gremlin_core::device_pack::{history_module_text, parse_guid};
use gremlin_core::device_zip::{dumps_indent2, normal_ref, picture_ref};
use gremlin_core::event::InputType;
use gremlin_core::history::{Entry, History, HistoryHost, KeptFiles};
use gremlin_core::history_modules::IMPORTED_REF;
use gremlin_core::history_profile;
use gremlin_core::module_file_io::{encode, write_bytes, write_bytes_unnoted, Encoding, Newline};
use gremlin_core::module_pictures::{
    module_file_in, picture_path, ModulePicturesOwner, PictureSrc, DEVICE_PHOTO,
};
use gremlin_core::module_store::norm_key;
use gremlin_core::notices::{Notice, NoticeHub, Origin, Topic};
use gremlin_core::owners::{ConfigOwner, ModuleStoreOwner};
use gremlin_core::profile_model::{InputKey, InputSnapshot};
use gremlin_core::py_repr::{str_repr, value_str};
use gremlin_core::pyfloat::{python_float, python_int};
use gremlin_core::pyjson::{self, Style};
use gremlin_core::store_host::StoreHost;
use serde_json::{Map, Value};

use crate::library_host::LibraryHost;
use crate::profile_host::ProfileHost;

pub(super) use gremlin_core::json_value::truthy;

/// The names and choices Options shows (`gremlin/settings_layout.py`): the one table the
/// Options window and History share. The program gives the Options window's own functions
/// (`gremlin_ui::options_window::layout`); tests give the same ones.
pub trait SettingsWords: Send + Sync {
    /// `entry_title(name, key)`: an option's name as Options shows it; `key`
    /// ("section/group/name") puts a repeated name's group first.
    fn entry_title(&self, name: &str, key: &str) -> String;
    /// `shown_choice((section, group, name), stored)` for a stored text.
    fn shown_choice(&self, section: &str, group: &str, name: &str, stored: &str) -> String;
}

/// What the program knows that History needs and no owner holds.
pub trait HistoryWorld: Send + Sync {
    /// Seconds to add to a Unix time for local clock time at that moment (the time zone
    /// and daylight saving, `datetime.fromtimestamp`).
    fn local_offset(&self, at: f64) -> i64;
    /// Whether a profile is running (Clear History waits for Run to stop).
    fn profile_running(&self) -> bool;
    /// `device_pack._key_label(ident)`: a Keyboard key's name from its key id.
    fn key_label(&self, ident: &str) -> String;
    /// `util.profiles_dir()`.
    fn profiles_dir(&self) -> PathBuf;
}

/// The running program's answers.
pub struct SystemWorld {
    profiles_dir: PathBuf,
    running: Arc<dyn Fn() -> bool + Send + Sync>,
    key_label: Arc<dyn Fn(&str) -> String + Send + Sync>,
}

impl SystemWorld {
    /// `running` tells whether a profile runs; `key_label` is `key_names.key_name(
    /// key_code(int(ident)))` (the program's key table).
    pub fn new(
        profiles_dir: PathBuf,
        running: Arc<dyn Fn() -> bool + Send + Sync>,
        key_label: Arc<dyn Fn(&str) -> String + Send + Sync>,
    ) -> Self {
        Self {
            profiles_dir,
            running,
            key_label,
        }
    }
}

impl HistoryWorld for SystemWorld {
    fn local_offset(&self, at: f64) -> i64 {
        gremlin_os_win::process_paths::local_offset(at.floor() as i64).map_or(0, i64::from)
    }
    fn profile_running(&self) -> bool {
        (self.running)()
    }
    fn key_label(&self, ident: &str) -> String {
        (self.key_label)(ident)
    }
    fn profiles_dir(&self) -> PathBuf {
        self.profiles_dir.clone()
    }
}

/// The owners a restore puts things back into.
pub struct Targets {
    /// The settings file (`Configuration()`).
    pub config: Arc<dyn ConfigOwner>,
    /// The open profile.
    pub profile: Arc<ProfileHost>,
    /// The Device Library.
    pub library: Arc<LibraryHost>,
    /// The module files and their pictures.
    pub store: Arc<StoreHost>,
    /// History's kept copies (weak: History holds this host).
    pub history: Weak<History>,
}

/// The app's [`HistoryHost`].
pub struct AppHistoryHost {
    world: Arc<dyn HistoryWorld>,
    words: Arc<dyn SettingsWords>,
    notices: Arc<dyn NoticeHub>,
    activity: Arc<ActivityLog>,
    clock: Arc<dyn Clock>,
    targets: OnceLock<Targets>,
}

/// What a restore says before the owners are bound.
const STARTING: &str = "The program is still starting.";

impl AppHistoryHost {
    pub fn new(
        world: Arc<dyn HistoryWorld>,
        words: Arc<dyn SettingsWords>,
        notices: Arc<dyn NoticeHub>,
        activity: Arc<ActivityLog>,
        clock: Arc<dyn Clock>,
    ) -> Arc<Self> {
        Arc::new(Self {
            world,
            words,
            notices,
            activity,
            clock,
            targets: OnceLock::new(),
        })
    }

    /// Gives the owners the restores go to. Once; a second call is ignored.
    pub fn bind(&self, targets: Targets) {
        let _ = self.targets.set(targets);
    }

    fn targets(&self) -> Option<&Targets> {
        self.targets.get()
    }

    /// `_changed_everywhere`: `signal.configChanged.emit()` then `signal.profileChanged.emit()`.
    fn changed_everywhere(&self) {
        self.notices
            .send(Notice::Plain(Topic::ConfigChanged), Origin::Rust);
        self.notices
            .send(Notice::Plain(Topic::ProfileChanged), Origin::Rust);
    }
}

// ---- Python-alike helpers --------------------------------------------------------------

/// `str(v or "")`.
fn text_or_empty(v: Option<&Value>) -> String {
    match v {
        Some(v) if truthy(v) => value_str(v),
        _ => String::new(),
    }
}

/// `str(v or default)`.
fn text_or(v: Option<&Value>, default: &str) -> String {
    match v {
        Some(v) if truthy(v) => value_str(v),
        _ => default.to_owned(),
    }
}

/// `str(v)` of a possibly missing value (`None` when missing).
fn text_of(v: Option<&Value>) -> String {
    value_str(v.unwrap_or(&Value::Null))
}

/// `" ".join(text.split())`.
fn collapsed(text: &str) -> String {
    gremlin_core::naming::clean(text)
}

/// The text of an error as Python's `str(exc)` says it: a program error (`GremlinError` and
/// its subclasses) as the repr of its message, an I/O error as the OS says it.
fn plain(error: &gremlin_core::error::GremlinError) -> String {
    use gremlin_core::error::GremlinError as E;
    match error {
        E::Io { context, .. } => context.clone(),
        E::Timeout(_) | E::NotRunning(_) | E::ThreadStart { .. } | E::LoggerInstalled => {
            error.to_string()
        }
        other => str_repr(&other.to_string()),
    }
}

/// `util.path_key(path)`: the path resolved as far as it exists, in Windows case and slashes
/// (another spelling of the same file gives the same key).
fn path_key(path: &Path) -> String {
    let full = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let mut rest: Vec<std::ffi::OsString> = Vec::new();
    let mut here = full.clone();
    let resolved = loop {
        if let Ok(done) = std::fs::canonicalize(&here) {
            break done;
        }
        match (here.parent(), here.file_name()) {
            (Some(parent), Some(name)) => {
                rest.push(name.to_owned());
                here = parent.to_path_buf();
            }
            _ => break full.clone(),
        }
    };
    let mut out = resolved;
    for part in rest.iter().rev() {
        out.push(part);
    }
    let text = out.display().to_string();
    let text = match text.strip_prefix(r"\\?\UNC\") {
        Some(unc) => format!(r"\\{unc}"),
        None => text.strip_prefix(r"\\?\").unwrap_or(&text).to_owned(),
    };
    text.replace('/', "\\").to_lowercase()
}

/// `util.is_inside(path, folder)`: `path` is `folder` or something in it.
fn is_inside(path: &Path, folder: &Path) -> bool {
    let (key, base) = (path_key(path), path_key(folder));
    if key == base {
        return true;
    }
    let prefix = if base.ends_with('\\') {
        base
    } else {
        format!("{base}\\")
    };
    key.starts_with(&prefix)
}

/// `Path(text).stem`.
fn stem_of(text: &str) -> String {
    let name = text
        .replace('\\', "/")
        .rsplit('/')
        .find(|p| !p.is_empty())
        .unwrap_or("")
        .to_owned();
    match name.rfind('.') {
        Some(i) if i > 0 && i + 1 < name.len() => name[..i].to_owned(),
        _ => name,
    }
}

// ---- the settings, as History puts them back -----------------------------------------

/// `property_from_string(kind, text)` for a stored value (`_restore_settings`): the setting
/// as Python converts it, or Python's error text. `subject` (the setting's title) is worked
/// out only when the value can't be read.
fn setting_of(
    kind: PropertyType,
    value: &Value,
    subject: impl Fn() -> String,
) -> Result<Setting, String> {
    use PropertyType as T;
    // A list or a dict (action priorities) is kept as itself; so is any type Python has no
    // string conversion for.
    let text = match value {
        Value::String(s) => s.clone(),
        other => pyjson::dumps(other, &Style::DEFAULT),
    };
    match kind {
        T::String | T::Selection => Ok(Setting::Text(text)),
        T::Int => python_int(&text)
            .map(Setting::Int)
            .ok_or_else(|| saved_value_is_not(&text, Some(&subject()), "a whole number")),
        T::Float => python_float(&text)
            .map(Setting::Float)
            .ok_or_else(|| saved_value_is_not(&text, Some(&subject()), "a decimal number")),
        T::Bool => gremlin_core::action_write::parse_bool(Some(&text))
            .map(Setting::Bool)
            .ok_or_else(|| saved_value_is_not(&text, Some(&subject()), "yes or no")),
        T::InputType => InputType::from_name(&text)
            .map(|_| Setting::Text(text))
            .map_err(|e| plain(&e)),
        T::HatDirection => gremlin_core::config::HatDirection::from_name(&text)
            .map(Setting::Hat)
            .ok_or_else(|| saved_value_is_not(&text, Some(&subject()), "a hat direction")),
        T::AxisMode | T::ActivationMode | T::Uuid | T::Point2D => Ok(Setting::Text(text)),
        T::Path => Ok(Setting::path(&text)),
        _ => Ok(Setting::Json(value.clone())),
    }
}

/// The reason History gives when a saved value can't be put back: `the saved value 'abc' of
/// 'Axis deadzone' isn't a decimal number.` (a setting: the subject is its title as Options
/// shows it, or its key) or `the saved value 'x' isn't a whole number` (an input has none).
fn saved_value_is_not(text: &str, subject: Option<&str>, what: &str) -> String {
    match subject {
        Some(subject) => format!(
            "the saved value {} of {} isn't {what}.",
            str_repr(text),
            str_repr(subject)
        ),
        None => format!("the saved value {} isn't {what}", str_repr(text)),
    }
}

/// A converted setting as the JSON `HistoryHost::settings_values` hands to History (and to
/// a setting's "apply now" callback).
pub(crate) fn json_of(setting: &Setting) -> Value {
    match setting {
        Setting::Text(s) | Setting::Path(s) => Value::String(s.clone()),
        Setting::Int(i) => Value::from(*i),
        Setting::Float(f) => serde_json::Number::from_f64(*f).map_or(Value::Null, Value::Number),
        Setting::Bool(b) => Value::Bool(*b),
        Setting::Hat(h) => Value::String(h.name().to_owned()),
        Setting::Json(j) => j.clone(),
    }
}

/// The setting for a value `settings_values` made.
pub(crate) fn setting_from_json(kind: PropertyType, value: &Value) -> Setting {
    use PropertyType as T;
    match (kind, value) {
        (T::Int, Value::Number(n)) => n
            .as_i64()
            .map_or_else(|| Setting::Json(value.clone()), Setting::Int),
        (T::Float, Value::Number(n)) => n
            .as_f64()
            .map_or_else(|| Setting::Json(value.clone()), Setting::Float),
        (T::Bool | T::Int, Value::Bool(b)) => Setting::Bool(*b),
        (T::Path, Value::String(s)) => Setting::path(s),
        (T::HatDirection, Value::String(s)) => gremlin_core::config::HatDirection::from_name(s)
            .map_or_else(|| Setting::Text(s.clone()), Setting::Hat),
        (_, Value::String(s))
            if matches!(
                kind,
                T::String
                    | T::Selection
                    | T::InputType
                    | T::AxisMode
                    | T::ActivationMode
                    | T::Uuid
                    | T::Point2D
            ) =>
        {
            Setting::Text(s.clone())
        }
        _ => Setting::Json(value.clone()),
    }
}

// ---- a module file's pictures ---------------------------------------------------------

/// `_swap_refs(node, refs)`: the document with each picture ref ("image", an image shape's
/// "src") swapped for its new form.
fn swap_refs(node: &Value, refs: &std::collections::BTreeMap<String, String>) -> Value {
    match node {
        Value::Array(items) => Value::Array(items.iter().map(|i| swap_refs(i, refs)).collect()),
        Value::Object(map) => {
            let mut out = Map::new();
            for (key, value) in map {
                let swapped = match value {
                    Value::String(s) if key == "image" || key == "src" => {
                        refs.get(s).map(|r| Value::String(r.clone()))
                    }
                    _ => None,
                };
                out.insert(
                    key.clone(),
                    swapped.unwrap_or_else(|| swap_refs(value, refs)),
                );
            }
            Value::Object(out)
        }
        other => other.clone(),
    }
}

impl AppHistoryHost {
    /// `_restore_target(subject, doc)` (08 S43): the device's folder today, found by its id
    /// (it may have been renamed since), else the folder named after the device (made now).
    fn restore_target(
        &self,
        t: &Targets,
        subject: &Map<String, Value>,
        doc: &Map<String, Value>,
    ) -> Result<PathBuf, String> {
        let mut guid = text_or_empty(doc.get("boundGuidLocal")).trim().to_owned();
        let device_id = text_or_empty(subject.get("deviceId")).trim().to_owned();
        let dirs = t.store.device_dirs();
        for key in [&guid, &device_id] {
            if key.is_empty() {
                continue;
            }
            let wanted = norm_key(key);
            if wanted.is_empty() {
                continue;
            }
            if let Some((_, folder)) = dirs.iter().find(|(id, _)| *id == wanted) {
                return Ok(folder.clone());
            }
        }
        let named = {
            let from_subject = text_or_empty(subject.get("device"));
            let text = if from_subject.is_empty() {
                text_or_empty(doc.get("device"))
            } else {
                from_subject
            };
            collapsed(&text)
        };
        let device = if named.is_empty() {
            stem_of(&text_or(subject.get("fileName"), "Device"))
        } else {
            named
        };
        if guid.is_empty() && !device_id.is_empty() && !device_id.starts_with("name:") {
            guid = device_id;
        }
        t.store
            .ensure_device_dir(&device, &guid)
            .map_err(|e| plain(&e))
    }

    /// `_put_pictures_back(was)`: the pictures as they were before a Restore that failed
    /// (no History: nothing was changed in the end).
    fn put_pictures_back(&self, was: &[(PathBuf, Option<Vec<u8>>)]) {
        for (dest, data) in was {
            let done = match data {
                None => match std::fs::remove_file(dest) {
                    Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e.to_string()),
                    _ => Ok(()),
                },
                Some(data) => {
                    write_bytes_unnoted(dest, data, self.clock.as_ref()).map_err(|e| e.text)
                }
            };
            if let Err(why) = done {
                log::error!(
                    "History: {} could not be put back as it was: {why}",
                    dest.display()
                );
            }
        }
    }

    fn restore_module_inner(
        &self,
        t: &Targets,
        entry: &Entry,
        side: &Entry,
        kept: &dyn KeptFiles,
        word: &str,
    ) -> Result<(bool, String), String> {
        let Some(text) = side.get("text").filter(|v| !v.is_null()) else {
            return Ok((false, "There's no file to restore.".into()));
        };
        let empty = Map::new();
        let subject = entry
            .get("subject")
            .and_then(Value::as_object)
            .unwrap_or(&empty);
        let mut text = value_str(text);
        let doc: Option<Map<String, Value>> = match pyjson::parse(&text) {
            Ok(Value::Object(map)) => Some(map),
            _ => None,
        };
        let folder = self.restore_target(t, subject, doc.as_ref().unwrap_or(&empty))?;
        let path = module_file_in(&folder);
        // Refs from before device folders ("<slug>/photo.png") as they are today
        // ("pictures/photo.png"); exactly that version otherwise, also a damaged file (one
        // way to mend it).
        if let Some(doc) = &doc {
            let named = t
                .store
                .with_pictures(|w| w.named_refs(&Value::Object(doc.clone())));
            let refs: std::collections::BTreeMap<String, String> = named
                .into_iter()
                .filter_map(|r| {
                    let now = normal_ref(&r);
                    (now != r).then_some((r, now))
                })
                .collect();
            if !refs.is_empty() {
                let swapped = swap_refs(&Value::Object(doc.clone()), &refs);
                text = format!("{}\n", dumps_indent2(&swapped));
            }
        }
        let mut missing: Vec<String> = Vec::new();
        // What each picture was, to put back when the module file can't be written: its
        // pictures then still match it (AUD-FILES-05).
        let mut was: Vec<(PathBuf, Option<Vec<u8>>)> = Vec::new();
        let pictures = side.get("pictures").and_then(Value::as_array);
        for picture in pictures.into_iter().flatten() {
            let Some(picture) = picture.as_object() else {
                continue;
            };
            let reference = text_or_empty(picture.get("ref"));
            let outcome: Result<(), ()> = (|| {
                let bytes = kept
                    .kept_file(&text_or_empty(picture.get("keptFile")))
                    .ok_or(())?;
                // An import backup keeps its own place (`imported/...`); a picture ref is
                // brought to today's `pictures/<file>`.
                let dest = if reference.starts_with(IMPORTED_REF) {
                    beside_a_newer_file(folder.join(&reference), &bytes)
                } else {
                    picture_path(&folder, &normal_ref(&reference))
                };
                if !was.iter().any(|(d, _)| *d == dest) {
                    let before = if dest.is_file() {
                        Some(std::fs::read(&dest).map_err(|_| ())?)
                    } else {
                        None
                    };
                    was.push((dest.clone(), before));
                }
                t.store
                    .with_pictures(|w| w.put_picture_at(&dest, &PictureSrc::Bytes(bytes)))
                    .map_err(|_| ())
            })();
            if outcome.is_err() {
                // The device's background picture is made again from the map after the
                // restore (07 S157), so a missing copy of it is no loss.
                if normal_ref(&reference) != picture_ref(DEVICE_PHOTO) {
                    missing.push(reference);
                }
            }
        }
        let shown = format!(
            "{}/{}",
            folder
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            path.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        );
        // History keeps the restore as a new entry.
        if let Err(e) = t.store.write_text(&path, &text, "History") {
            self.put_pictures_back(&was);
            log::error!("History: {shown} could not be restored: {}", e.text);
            return Ok((
                false,
                gremlin_core::stores::plain_save_failure_closed(
                    &path.to_string_lossy(),
                    gremlin_core::module_file_io::error_class(&e.error),
                    &e.text,
                ),
            ));
        }
        self.changed_everywhere();
        if missing.is_empty() {
            Ok((true, format!("{word} {shown}.")))
        } else {
            Ok((
                true,
                format!(
                    "{word} {shown}, without these images (no copy was kept): {}.",
                    missing.join(", ")
                ),
            ))
        }
    }

    fn restore_input_inner(
        &self,
        t: &Targets,
        entry: &Entry,
        side: Option<&Entry>,
    ) -> Result<(bool, String), String> {
        // The open profile is not edited while a Run is going (04 S49): nothing is put back
        // and nothing is said (the program's existing log line only).
        if t.profile.editing_locked() {
            log::info!(target: "system", "{}", gremlin_core::profile_model::EDIT_REFUSED_TEXT);
            return Ok((false, String::new()));
        }
        let empty = Map::new();
        let subject = entry
            .get("subject")
            .and_then(Value::as_object)
            .unwrap_or(&empty);
        let wanted = text_of(subject.get("profile"));
        let theirs = subject.get("profile").filter(|v| !v.is_null());
        let same = match (t.profile.profile_path(), theirs) {
            (Some(open), Some(_)) if !wanted.is_empty() && !open.as_os_str().is_empty() => {
                path_key(&open) == path_key(Path::new(&wanted))
            }
            _ => false,
        };
        if !same {
            let name = text_or(subject.get("profileName"), "that profile");
            return Ok((false, format!("Open {name} first.")));
        }
        let Some(uid) = parse_guid(&text_or_empty(subject.get("deviceId"))) else {
            return Ok((false, "That device isn't known.".into()));
        };
        let kind =
            InputType::from_name(&text_of(subject.get("inputType"))).map_err(|e| plain(&e))?;
        let id_text = text_of(subject.get("inputId"));
        let number = python_int(&id_text)
            .ok_or_else(|| saved_value_is_not(&id_text, None, "a whole number"))?;
        let mode = text_or(subject.get("mode"), "Default");
        let snapshot = side.filter(|s| !s.is_empty()).map(|s| InputSnapshot {
            input: text_or_empty(s.get("input")),
            actions: s
                .get("actions")
                .and_then(Value::as_array)
                .map(|items| items.iter().map(value_str).collect())
                .unwrap_or_default(),
        });
        // ONE-TIME (OT-8): an input saved before the Binding Flow Editor goes back in the new
        // layout (16 S302, 08 S145); the entry on disk is not changed.
        let snapshot = snapshot
            .map(|s| history_profile::old_entry::snapshot_in_new_layout(&s))
            .transpose()?;
        let key = InputKey::new(&uid, kind, number, &mode);
        // UNBUILT: for DISPLAY to build in the VM (post-C batch 2, V3 C6; the box can't build
        // the app). `restore_input` is `put_input` that also gives the other inputs the kept
        // copy changed.
        let (shared, changed) = t
            .profile
            .with_open(|model| {
                let changed = model.restore_input(&key, snapshot.as_ref())?;
                Ok::<_, gremlin_core::error::GremlinError>((
                    shared_boxes(model.document(), &key),
                    changed,
                ))
            })
            .map_err(|e| plain(&e))?;
        self.changed_everywhere();
        let mut said = String::from("Restored into the open profile. Save the profile to keep it.");
        // A box another control also reaches stays one box; the message names that control
        // (08 S40).
        for (name, controls) in shared {
            let controls: Vec<String> = controls
                .iter()
                .map(|c| {
                    let device = t.profile.device_name(&c.device, "");
                    history_profile::control_title(&device, &c.input_type, &c.input_id, &c.mode)
                })
                .collect();
            said += &format!(" {name} is also used by {}.", controls.join(", "));
        }
        // C6 (post-C batch 2, the lead): "a shared box may be restored (04 S74), and the notice
        // names every other input it changed". Both lines are kept: used, then changed.
        if !changed.is_empty() {
            let controls: Vec<String> = changed
                .iter()
                .map(|k| {
                    let device = t.profile.device_name(&k.device_id, "");
                    history_profile::control_title(
                        &device,
                        k.input_type.name(),
                        &k.input_id.to_string(),
                        &k.mode,
                    )
                })
                .collect();
            said += &format!(" This also changed the actions of {}.", controls.join(", "));
        }
        Ok((true, said))
    }
}

/// The start belongs to the input `key` names.
fn is_key(key: &InputKey, start: &gremlin_core::flow::StartRef) -> bool {
    gremlin_core::profile_model::normalize_uuid(&start.device) == key.device_id
        && InputType::from_name(&start.input_type).ok() == Some(key.input_type)
        && start.input_id.trim().parse::<i64>().ok() == Some(key.input_id)
        && start.mode == key.mode
}

/// The boxes the input's starts reach that a start of another control reaches too, each with the
/// other controls, in the order the input reaches them (08 S40). `(box name, controls)`.
fn shared_boxes(
    profile: &gremlin_core::profile_xml::Profile,
    key: &InputKey,
) -> Vec<(String, Vec<gremlin_core::flow::StartRef>)> {
    let graph = gremlin_core::flow::FlowGraph::of(profile);
    let mine: Vec<&str> = graph
        .starts()
        .iter()
        .filter(|s| is_key(key, s))
        .map(|s| s.start.as_str())
        .collect();
    let mut out = Vec::new();
    for id in graph.reach(&mine) {
        let mut others: Vec<gremlin_core::flow::StartRef> = Vec::new();
        for s in graph.starts_reaching(&id) {
            let same = is_key(key, &s);
            let known = others.iter().any(|o| {
                (&o.device, &o.input_type, &o.input_id, &o.mode)
                    == (&s.device, &s.input_type, &s.input_id, &s.mode)
            });
            if !same && !known {
                others.push(s);
            }
        }
        if !others.is_empty() {
            out.push((shown_name(graph.kind(&id).unwrap_or_default()), others));
        }
    }
    out
}

/// Where an import backup is put back: its own place, unless a file of that name is there
/// now with other bytes (the folder was made again and has newer backups). That file stays,
/// as the module file's own text is kept by History when a restore replaces it, and the
/// restored copy goes beside it as `<name> (2)`, `(3)`, ...
fn beside_a_newer_file(dest: PathBuf, bytes: &[u8]) -> PathBuf {
    let same = |path: &Path| std::fs::read(path).is_ok_and(|now| now == bytes);
    if !dest.is_file() || same(&dest) {
        return dest;
    }
    let stem = dest
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ext = dest
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    let mut n = 2;
    loop {
        let next = dest.with_file_name(format!("{stem} ({n}){ext}"));
        if !next.is_file() || same(&next) {
            return next;
        }
        n += 1;
    }
}

/// Python's `exception -> "It couldn't be put back: {exc}"` of `restore()`.
fn couldnt(result: Result<(bool, String), String>) -> (bool, String) {
    result.unwrap_or_else(|why| (false, format!("It couldn't be restored: {why}")))
}

impl HistoryHost for AppHistoryHost {
    /// `_limits()`: Options > History, each at least 1; any trouble reading them gives
    /// `None` (the defaults).
    fn limits(&self) -> Option<(i64, i64)> {
        let config = &self.targets()?.config;
        let read = |name: &str| -> Option<i64> {
            match config.value("global", "history", name).ok()? {
                Setting::Int(i) => Some(i),
                Setting::Float(f) if f.is_finite() => Some(f.trunc() as i64),
                Setting::Bool(b) => Some(i64::from(b)),
                Setting::Text(s) => python_int(&s),
                _ => None,
            }
        };
        let days = read("keep-days")?;
        let megabytes = read("max-megabytes")?;
        Some((days.max(1), megabytes.max(1)))
    }

    fn local_offset(&self, at: f64) -> i64 {
        self.world.local_offset(at)
    }

    fn profile_running(&self) -> bool {
        self.world.profile_running()
    }

    /// `_plugin_name(tag)`: the action type's name, the tag itself when unknown.
    fn plugin_name(&self, tag: &str) -> String {
        shown_name(tag)
    }

    fn module_text(&self, doc: &Entry, shown: Option<&[String]>) -> String {
        history_module_text(doc, shown, &|ident| self.world.key_label(ident))
    }

    fn entry_title(&self, name: &str, key: &str) -> String {
        self.words.entry_title(name, key)
    }

    fn shown_choice(&self, section: &str, group: &str, name: &str, value: &Value) -> String {
        match value {
            Value::String(stored) => self.words.shown_choice(section, group, name, stored),
            other => gremlin_core::history::shown_value(other),
        }
    }

    fn settings_history_title(&self, keys: &[String]) -> String {
        let words = Arc::clone(&self.words);
        let title: TitleFn = Arc::new(move |name, key| words.entry_title(name, key));
        config::settings_history_title(Some(&title), keys)
    }

    fn library_text(&self, side: Option<&Entry>) -> String {
        library_text::history_text(side)
    }

    fn restore_library(&self, entry: &Entry, side: Option<&Entry>) -> (bool, String) {
        let Some(t) = self.targets() else {
            return (false, STARTING.into());
        };
        let Some(side) = side.filter(|s| !s.is_empty()) else {
            return (false, "There's nothing to restore.".into());
        };
        // `which = "before" if side is entry.get("before") else "after"`.
        let before = entry.get("before").and_then(Value::as_object);
        let which = if before.is_some_and(|b| std::ptr::eq(b, side)) {
            "before"
        } else {
            "after"
        };
        let Some(history) = t.history.upgrade() else {
            return (false, STARTING.into());
        };
        t.library
            .library()
            .restore_history(entry, which, history.as_ref())
    }

    /// 15 S27: files a plugin changed outside Gremlin's folders go back through the plugin
    /// host's file writer (its folder check, backup and read-back), never written here.
    fn restore_plugin_files(
        &self,
        entry: &Entry,
        which: &str,
        kept: &dyn KeptFiles,
    ) -> (bool, String) {
        crate::plugin_host::files::restore_from_history(entry, which, kept)
    }

    fn restore_input(&self, entry: &Entry, side: Option<&Entry>) -> (bool, String) {
        let Some(t) = self.targets() else {
            return (false, STARTING.into());
        };
        couldnt(self.restore_input_inner(t, entry, side))
    }

    fn restore_module(&self, entry: &Entry, side: &Entry, kept: &dyn KeptFiles) -> (bool, String) {
        let Some(t) = self.targets() else {
            return (false, STARTING.into());
        };
        couldnt(self.restore_module_inner(t, entry, side, kept, "Restored"))
    }

    fn restore_module_in_library_step(
        &self,
        entry: &Entry,
        side: &Entry,
        kept: &dyn KeptFiles,
        word: &str,
    ) -> (bool, String) {
        let Some(t) = self.targets() else {
            return (false, STARTING.into());
        };
        couldnt(self.restore_module_inner(t, entry, side, kept, word))
    }

    /// `_restore_settings` step 1: every value worked out first, so one that can't be read
    /// puts back nothing.
    fn settings_values(
        &self,
        side: Option<&Entry>,
    ) -> Result<Vec<(String, String, String, Value)>, String> {
        let Some(t) = self.targets() else {
            return Err(STARTING.into());
        };
        let fail = |why: String| format!("It couldn't be restored: {why}");
        let mut values = Vec::new();
        for (key, value) in side.into_iter().flatten() {
            let mut parts = key.splitn(3, '/');
            let (Some(section), Some(group), Some(name)) =
                (parts.next(), parts.next(), parts.next())
            else {
                return Err(fail(format!(
                    "the saved setting name {} isn't in the form section/group/name.",
                    str_repr(key)
                )));
            };
            if !t.config.exists(section, group, name) {
                continue;
            }
            let kind = t
                .config
                .data_type(section, group, name)
                .map_err(|e| fail(plain(&e)))?;
            let subject = || {
                self.words
                    .entry_title(name, &format!("{section}/{group}/{name}"))
            };
            let setting = setting_of(kind, value, subject).map_err(fail)?;
            values.push((
                section.to_owned(),
                group.to_owned(),
                name.to_owned(),
                json_of(&setting),
            ));
        }
        Ok(values)
    }

    fn set_setting(&self, section: &str, group: &str, name: &str, value: &Value) {
        let Some(t) = self.targets() else { return };
        let Ok(kind) = t.config.data_type(section, group, name) else {
            return;
        };
        let setting = setting_from_json(kind, value);
        if let Err(e) = t.config.set(section, group, name, setting) {
            log::warn!("History: {section}/{group}/{name} could not be put back: {e}");
        }
    }

    /// `signal.configChanged.emit()` after settings were put back.
    fn settings_changed(&self) {
        self.notices
            .send(Notice::Plain(Topic::ConfigChanged), Origin::Rust);
    }

    /// `_save_settings_now`: settings changed in the group are saved (and so recorded) now,
    /// not a second later, so they join it.
    fn save_settings_now(&self) {
        if let Some(t) = self.targets() {
            t.config.flush();
        }
    }

    /// `trace("SAVE", "History", "record", path, ...)` into the activity log.
    fn traced(&self, path: &str, ok: bool) {
        self.activity.push(activity_log::line(
            "SAVE",
            "History",
            "record",
            &activity_log::shown_path(Path::new(path)),
            if ok { "ok" } else { "error" },
        ));
    }

    fn same_path(&self, a: &str, b: &str) -> bool {
        !a.is_empty() && !b.is_empty() && path_key(Path::new(a)) == path_key(Path::new(b))
    }

    fn file_exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn inside_profiles_dir(&self, folder: &Path) -> bool {
        is_inside(folder, &self.world.profiles_dir())
    }

    /// `module_file.write_text(copy, text, encoding="utf-8-sig", newline="")`: a profile
    /// copy is the user's file, not a module file.
    fn write_profile_copy(&self, path: &Path, text: &str) -> io::Result<()> {
        let data = encode(text, Encoding::Utf8Sig, Newline::Keep);
        write_bytes(path, &data, self.clock.as_ref()).map_err(|e| io::Error::other(e.text))
    }
}

mod library_text;
#[cfg(test)]
mod tests;
