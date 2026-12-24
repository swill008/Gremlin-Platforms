// SPDX-License-Identifier: GPL-3.0-only

//! The open profile's owner in the app: the profile's load, new and save, and the Backend's
//! recovery. One writer per file: the profile file a Save
//! writes, and the recovery copies, go through [`ProfileHost`] only (the profiles that aren't
//! open are `core::library_profiles`'s, through the same [`ProfileFiles`] write).
//!
//! What it holds:
//! - the open profile, a `core::profile_model::ProfileModel` read with
//!   `LoadContext.rules = actions::validity::rules()` (the unfinished-action rules a Save
//!   prunes with and the unsaved check leaves out), the action types the program has
//!   and OSC's rows;
//! - the profile being read (`create_pending` / `read_pending` / `adopt_pending`, the steps
//!   the main window's `BackendRules` calls);
//! - the recovery copies (`core::recovery::ProfileRecovery`) and their minute timer
//!   (`RecoveryTimer`), with Restore built here
//!   (RUST-RECOVERY-WIRING).
//!
//! What only the rest of the program knows comes through [`ProfileEnv`]; History's record
//! of a save and Search's re-read through `library_profiles::ProfileHistory`
//! ([`HistoryRecorder`] over `core::history`). It is also the Device Library's
//! `library_profiles::OpenProfile` (`library_host.rs`), the binding fixes' `EditEnv` and
//! Search's `Labels` ([`HostEditEnv`]), and makes the `CreateEnv` a new action reads.
//!
//! Locks: the open profile's lock is taken before the recovery keeper's, never the other
//! way, and no lock is held while the env is asked to save the other files, so a recovery
//! tick, a load and a Library change on other threads wait for each other instead of
//! interleaving. [`ProfileHost::with_slots`] is the one place that takes the open profile's
//! lock. While this thread has the profile:
//! - nothing is told: notices and the held layouts' listeners wait and run, in order, right
//!   after the lock is let go, on the same thread (`notices::hub::hold_back`);
//! - asking for the profile again is logged, with both places, and panics: waiting for a lock
//!   this thread holds never ends.
//!
//! The profile's device list ([`ProfileHost::profile_devices`], device names) is answered from
//! a copy kept beside the profile, so neither this thread nor the input thread waits for a
//! lend (F-EXPORTHANG).

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::panic::Location;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Weak};

use gremlin_core::binding_edit::{self, EditEnv, InputId, Target};
use gremlin_core::clock::Clock;
use gremlin_core::device_aliases::DeviceAliases;
use gremlin_core::event::InputType;
use gremlin_core::fingerprint::profile_recovery_key;
use gremlin_core::history::History;
use gremlin_core::history_profile;
use gremlin_core::library_profiles::{OpenProfile, ProfileFiles, ProfileHistory};
use gremlin_core::module_file_io;
use gremlin_core::notices::hub::hold_back;
use gremlin_core::notices::{Delivery, Notice, NoticeHub, Origin, Topic};
use gremlin_core::os_errors::{os_error_class, os_error_text, OsStyle};
use gremlin_core::profile_model::{
    normalize_uuid, ActionDefaults, ActionRules, CreateEnv, InputKey, LoadContext, OscLookup,
    OutsideEdits, ProfileLoadError, ProfileModel,
};
use gremlin_core::profile_xml::Element;
use gremlin_core::recovery::{Offer, ProfileRecovery, RecoveryTimer, INTERVAL};
use gremlin_core::references::{self as refs, IdKey};
use gremlin_core::search_index;
#[cfg(test)]
use gremlin_core::search_index::FactsLabels;
use gremlin_core::sync::lock;
use gremlin_core::usages::{self, UsageFacts};

use crate::runtime::device_env::{AppDeviceEnv, Gone};

/// A file the profile's Save also writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OtherFile {
    /// `logical_device_file.save_if_dirty`.
    Logical,
    /// `osc_device_file.save_if_dirty`.
    Osc,
    /// `module_store.save_pending`: the Device Bindings page's held groups, order and names.
    Layouts,
}

impl OtherFile {
    /// In the order the files are written.
    pub const ALL: [OtherFile; 3] = [OtherFile::Logical, OtherFile::Osc, OtherFile::Layouts];

    /// The words the save message names it with.
    pub fn label(self) -> &'static str {
        match self {
            OtherFile::Logical => "the Logical Device's file",
            OtherFile::Osc => "OSC's file",
            OtherFile::Layouts => "a Device Bindings layout's module file",
        }
    }
}

/// Why one of the other files wasn't written: what the failure report reads off the
/// exception.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StepFailure {
    /// `error.filename` (an `OSError`'s file), if any.
    pub filename: Option<String>,
    /// `error.strerror`, if any.
    pub strerror: Option<String>,
    /// `str(error)`.
    pub text: String,
    /// `type(error).__name__`.
    pub class: String,
}

impl StepFailure {
    /// A save error as the Save's "not written" line reads it: a file error is its plain reason
    /// (the file's name comes from `failed_file`), Windows' full text goes to the log
    /// (question 22 a).
    pub fn from_error(error: &gremlin_core::error::GremlinError) -> Self {
        Self {
            filename: None,
            strerror: None,
            text: gremlin_core::os_errors::plain_error_reason(error),
            class: "OSError".to_owned(),
        }
    }
}

/// `profile._failed_file(label, where, error)`: "<label> (<file name>): <reason>".
pub fn failed_file(label: &str, place: Option<&Path>, error: &StepFailure) -> String {
    let name = error
        .filename
        .clone()
        .filter(|n| !n.is_empty())
        .or_else(|| place.map(|p| p.to_string_lossy().into_owned()));
    let reason = [error.strerror.as_deref(), Some(error.text.as_str())]
        .into_iter()
        .flatten()
        .find(|t| !t.is_empty())
        .unwrap_or(&error.class)
        .to_owned();
    match name.filter(|n| !n.is_empty()) {
        None => format!("{label}: {reason}"),
        Some(name) => format!("{label} ({}): {reason}", file_name(&name)),
    }
}

/// `Path(name).name`.
fn file_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

/// Why a Save did not simply succeed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveIssue {
    /// `profile.SaveIncomplete`: the profile was written and counts as saved; `message` is
    /// `str(error)`, `failed` its list.
    Incomplete {
        message: String,
        failed: Vec<String>,
    },
    /// The profile itself wasn't written: the exception's class and `str()`.
    Failed { class: String, text: String },
}

/// An OS error (class and `str()`, e.g. naming the temporary file), carried
/// inside an `io::Error` from a write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PyOsError {
    pub class: String,
    pub text: String,
}

impl std::fmt::Display for PyOsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text)
    }
}

impl std::error::Error for PyOsError {}

/// `type(error).__name__` and `str(error)` of a failed write of `path`.
fn python_os_error(error: &std::io::Error, path: &str) -> (String, String) {
    if let Some(py) = error.get_ref().and_then(|e| e.downcast_ref::<PyOsError>()) {
        return (py.class.clone(), py.text.clone());
    }
    (
        os_error_class(error).to_owned(),
        os_error_text(error, path, OsStyle::Errno),
    )
}

/// What Restore did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestoreOutcome {
    /// Not the open profile's copy (or an Untitled one over a profile with edits): False.
    Refused,
    /// The copy couldn't be read: the main window says "The unsaved edits could not be
    /// read." and answers False.
    Unreadable,
    /// The open profile is now the copy, unsaved: the main window stops the Run and says
    /// the profile changed.
    Restored,
}

/// What only the rest of the program knows. Defaults are an owner that isn't there.
pub trait ProfileEnv: Send + Sync {
    /// Options > Action > Macro > Default delay (`profile.options_macro_delay()`).
    fn options_macro_delay(&self) -> f64;
    /// The action types the program has (`PluginManager().tag_map`); None skips the
    /// unknown-type warning.
    fn known_action_types(&self) -> Option<Vec<String>> {
        Some(known_action_types())
    }
    /// OSC's input rows for OSC inputs (`osc_persist.resolve_osc_reference`).
    fn osc_lookup(&self) -> Option<OscLookup> {
        None
    }
    /// The scripts folder (`util.scripts_dir()`): a script inside it is saved relative
    /// (04 S86); None: scripts keep their full paths.
    fn scripts_dir(&self) -> Option<String> {
        None
    }
    /// A connected device's name (`device_initialization.device_for_uuid(uid).name`);
    /// None when it isn't connected.
    fn connected_name(&self, _device_id: &str) -> Option<String> {
        None
    }
    /// A connected device's name as the screens show it (the one naming rule's connected
    /// step, 02 S151): a twin's "(2)" name, a vJoy device with its number; None when it isn't
    /// connected.
    fn connected_shown_name(&self, device_id: &str) -> Option<String> {
        self.connected_name(device_id)
    }
    /// The program's one edit count, outside the open profile (`edits.note_edit()`).
    /// A test's world gives its own, so other tests' edits in the same process don't move it.
    fn outside_edits(&self) -> Arc<OutsideEdits> {
        OutsideEdits::program()
    }
    /// `_logical_unsaved`: the Logical Device's or OSC's file, or a Device Bindings layout,
    /// has changes the profile's Save writes.
    fn other_unsaved(&self) -> bool {
        false
    }
    /// Saves one of the other files when it changed (`save_if_dirty` /
    /// `save_pending`).
    fn save_other(&self, _file: OtherFile) -> Result<(), StepFailure> {
        Ok(())
    }
    /// Where that file is (`logical_device_file.path()`, `osc_device_file.path()`), for the
    /// save message when the error names none.
    fn other_path(&self, _file: OtherFile) -> Option<PathBuf> {
        None
    }
    /// `activity_log.trace(action, window, function, path, result)`.
    fn trace(&self, _action: &str, _window: &str, _function: &str, _path: &Path, _result: &str) {}
    /// `pairing.notify_bindings()`: what drives what changed.
    fn notify_bindings(&self) {}
    /// `binding_summary.editing_locked()`: nothing is edited while the profile runs.
    fn editing_locked(&self) -> bool {
        false
    }
    /// What the program knows about devices, outputs and inputs (Search, Health, the
    /// binding fixes' names).
    fn facts(&self) -> Option<Arc<dyn UsageFacts + Send + Sync>> {
        None
    }
    /// The name of a built-in input device (Keyboard, Virtual button, OSC, Logical Device):
    /// the one naming rule's first step (02 S151), core's one list; the same for every program.
    fn internal_name(&self, uid: &str) -> Option<String> {
        refs::builtin_name(uid).map(str::to_owned)
    }
    /// The user's name for the device (`device_aliases.display_name`).
    fn alias_name(&self, _uid: &str) -> String {
        String::new()
    }
    /// The device's Device Library module's name.
    fn module_name(&self, _uid: &str) -> String {
        String::new()
    }
    /// The driver's name for the device (`device_initialization.device_name`).
    fn driver_name(&self, _uid: &str) -> String {
        String::new()
    }
    /// A profile path that is a module file is written through the module store, so
    /// History keeps it (`module_file.write_text`'s `is_module_file` check): Some(result)
    /// when it was one, None to write it as a profile file.
    fn write_module_file(&self, _path: &Path, _bytes: &[u8]) -> Option<std::io::Result<()>> {
        None
    }
    /// OSC's first target (id, name), for a new Send OSC action.
    fn osc_first_target(&self) -> Option<(String, String)> {
        None
    }
    /// The Logical Device's first control of this type (number, uid), for a new Map to
    /// Logical Device action.
    fn logical_first(&self, _kind: InputType) -> Option<(i64, String)> {
        None
    }
    /// The Logical Device's first control of this type, made first when it has none (a new
    /// Map to Logical Device on an empty Logical Device, `MapToLogicalDeviceData.create`).
    fn ensure_logical(&self, _kind: InputType) -> Option<(i64, String)> {
        None
    }
    /// The first vJoy output device and its first axis number.
    fn vjoy_first(&self) -> Option<(i64, Option<i64>)> {
        None
    }
    /// Options > Action defaults a new action starts from (`Configuration().value("action",
    /// <tag>, ..)` in each plugin's constructor); none set reads as the settings' own defaults.
    fn action_defaults(&self) -> ActionDefaults {
        ActionDefaults::default()
    }
}

/// The input type of the Logical Device control a binding of `behavior` drives (a key is a
/// button; `MapToLogicalDeviceData`'s control type).
fn logical_control_type(behavior: InputType) -> InputType {
    if behavior == InputType::Keyboard {
        InputType::JoystickButton
    } else {
        behavior
    }
}

/// The action types this program has, sorted.
pub fn known_action_types() -> Vec<String> {
    let mut factory = gremlin_core::wiring::ActionFactory::new();
    gremlin_actions::register_all(&mut factory);
    factory.tags()
}

/// History's record of a save and Search's re-read (`history_profile.record_save`,
/// `search_index.note_saved`), over the program's History: the comparison runs on
/// History's writer thread (`history.later`). Devices are named by the
/// one rule over `env` ([`history_name`]).
pub struct HistoryRecorder {
    history: Arc<History>,
    env: Arc<dyn ProfileEnv>,
}

impl HistoryRecorder {
    pub fn new(history: Arc<History>, env: Arc<dyn ProfileEnv>) -> Self {
        Self { history, env }
    }
}

/// A device's name in History by the one naming rule (02 S151), its stored step being
/// `held`, the name the saved profile stored. History names on its writer thread, which runs
/// a job under History's own lock, so the open profile's lock is never taken here: the
/// built-in list, the user's names, the device list, the modules folder and the driver are
/// asked, as [`ProfileHost::device_name`] asks them.
fn history_name(env: &dyn ProfileEnv, guid: &str, held: &str) -> String {
    let names = RuleNames {
        env,
        held,
        stored: &[],
    };
    binding_edit::device_name(guid, None, &names)
}

impl ProfileHistory for HistoryRecorder {
    fn note_saved(&self, path: &str) {
        search_index::note_saved(Path::new(path));
    }

    fn record_save(&self, path: &str, before: Option<&str>, text: &str, by_api: &[InputKey]) {
        let path = path.to_owned();
        let by_api = by_api.to_vec();
        let name = file_name(&path).to_owned();
        let before = before.map(str::to_owned);
        let text = text.to_owned();
        let env = Arc::clone(&self.env);
        self.history.later(move |h| {
            let rule = |guid: &str, held: &str| history_name(env.as_ref(), guid, held);
            history_profile::record_save(h, &path, &name, before.as_deref(), &text, &rule, &by_api);
        });
    }
}

/// The open profile and the one being read.
struct Slots {
    open: ProfileModel,
    pending: Option<ProfileModel>,
    /// A recovery copy read for Restore, not yet the open one ([`ProfileHost::adopt_restored`]).
    restored: Option<ProfileModel>,
}

thread_local! {
    /// The profile owners whose lock this thread holds and where each was taken (innermost
    /// last): a second ask on the same thread is refused, not waited for.
    static LENT: RefCell<Vec<(usize, &'static Location<'static>)>> =
        const { RefCell::new(Vec::new()) };
}

/// `current_profile.device_database.devices` as (name, id).
fn devices_of(model: &ProfileModel) -> Vec<(String, String)> {
    model
        .document()
        .devices
        .iter()
        .map(|d| (d.device_name.clone(), d.device_id.clone()))
        .collect()
}

/// This thread's hold of the open profile. At its end (also when the work panics) the device
/// list others read follows the profile, the record goes, then the lock.
struct Lent<'a> {
    host: &'a ProfileHost,
    slots: MutexGuard<'a, Slots>,
}

impl Drop for Lent<'_> {
    fn drop(&mut self) {
        let now = devices_of(&self.slots.open);
        let mut devices = lock(&self.host.devices);
        if *devices != now {
            *devices = now;
        }
        drop(devices);
        // The settings dialogs' two facts, "has edits not applied" (13 S58 (4), 16 S85) and "is
        // open" (05 S36, 16 S84): every lend that turned either (a dialog opened or closed; a
        // draft edited, applied or dropped; a control box dialog's held edits set or cleared; a
        // box deleted under a draft; another profile opened) is told once, after the lock is
        // let go (the hub holds it back until then).
        let edits = self.slots.open.settings_have_edits();
        let open = self.slots.open.settings_open();
        let edits_turned = self.host.edits_told.swap(edits, Ordering::SeqCst) != edits;
        let open_turned = self.host.open_told.swap(open, Ordering::SeqCst) != open;
        if edits_turned || open_turned {
            self.host
                .notices
                .send(Notice::Plain(Topic::SettingsHaveEditsChanged), Origin::Rust);
        }
        LENT.with(|lent| {
            lent.borrow_mut().pop();
        });
    }
}

/// The open profile's owner.
pub struct ProfileHost {
    env: Arc<dyn ProfileEnv>,
    history: Arc<dyn ProfileHistory>,
    files: Arc<dyn ProfileFiles>,
    notices: Arc<dyn NoticeHub>,
    clock: Arc<dyn Clock>,
    rules: Arc<ActionRules>,
    /// The edit count outside the open profile its models count (`ProfileEnv::outside_edits`).
    outside: Arc<OutsideEdits>,
    /// The working folder a relative path is made absolute against (recovery keys).
    cwd: String,
    slots: Mutex<Slots>,
    /// The open profile's devices (name, id) as the last change left them: names are read
    /// here, without waiting for the profile.
    devices: Mutex<Vec<(String, String)>>,
    recovery: Mutex<ProfileRecovery>,
    timer: Mutex<Option<RecoveryTimer>>,
    /// A Library change sent `profileChanged` itself.
    said: Arc<AtomicBool>,
    /// The open profile's `settings_have_edits` as last told (`settingsHaveEditsChanged`).
    edits_told: AtomicBool,
    /// The open profile's `settings_open` as last told (the same notice).
    open_told: AtomicBool,
    /// Counts the profiles that have been the open one: another is open when it changes
    /// (Search's Undo lasts for one profile).
    serial: AtomicU64,
    /// Told (old path, "" when it never had one; new path) after a Save Profile As changed
    /// the open profile's path: the Device Library's Undo follows the profile (10 S41).
    renamed: Mutex<Option<PathRenamed>>,
}

/// What a path change of the open profile is told to.
type PathRenamed = Arc<dyn Fn(&str, &str) + Send + Sync>;

impl ProfileHost {
    /// The owner with a new, untouched profile open (the Backend's start:
    /// `Profile()` then `mark_clean()`).
    pub fn new(
        env: Arc<dyn ProfileEnv>,
        history: Arc<dyn ProfileHistory>,
        files: Arc<dyn ProfileFiles>,
        notices: Arc<dyn NoticeHub>,
        clock: Arc<dyn Clock>,
        recovery: ProfileRecovery,
        cwd: &str,
    ) -> Arc<Self> {
        let rules = Arc::new(gremlin_actions::validity::rules());
        let outside = env.outside_edits();
        let host = Self {
            env,
            outside,
            history,
            files,
            notices,
            clock,
            rules,
            cwd: cwd.to_owned(),
            slots: Mutex::new(Slots {
                open: ProfileModel::new(),
                pending: None,
                restored: None,
            }),
            devices: Mutex::default(),
            recovery: Mutex::new(recovery),
            timer: Mutex::new(None),
            said: Arc::new(AtomicBool::new(false)),
            edits_told: AtomicBool::new(false),
            open_told: AtomicBool::new(false),
            serial: AtomicU64::new(1),
            renamed: Mutex::new(None),
        };
        let model = host.new_model();
        host.with_slots(|slots| slots.open = model);
        Arc::new(host)
    }

    /// What a load needs (`LoadContext.rules = validity::rules()`).
    pub fn load_context(&self) -> LoadContext {
        LoadContext {
            options_macro_delay: self.env.options_macro_delay(),
            known_action_types: self.env.known_action_types(),
            rules: Some(Arc::clone(&self.rules)),
            osc: self.env.osc_lookup(),
            scripts_dir: self.env.scripts_dir(),
        }
    }

    /// A profile model bound to the program: the rules,
    /// OSC's rows and the other files' unsaved check.
    fn bind(&self, model: &mut ProfileModel) {
        model.set_rules(Some(Arc::clone(&self.rules)));
        model.set_outside_edits(Arc::clone(&self.outside));
        model.set_osc_lookup(self.env.osc_lookup());
        model.set_options_macro_delay(self.env.options_macro_delay());
        let env = Arc::clone(&self.env);
        model.set_other_unsaved(Some(Box::new(move || env.other_unsaved())));
        // The model's edit lock IS the program's one `editing_locked` (04 S49,
        // D-04-NO-PROFILE-EDITS-RUNNING): the same lock, not a second check.
        let env = Arc::clone(&self.env);
        model.set_edit_lock(Some(Box::new(move || env.editing_locked())));
    }

    /// `profile.Profile()` then `mark_clean()`.
    fn new_model(&self) -> ProfileModel {
        let mut model = ProfileModel::new_in(&self.load_context());
        self.bind(&mut model);
        model.mark_clean();
        model
    }

    /// `f` gets the open profile. Never ask for the profile again inside `f`
    /// ([`Self::with_slots`]).
    #[track_caller]
    pub fn with_open<T>(&self, f: impl FnOnce(&mut ProfileModel) -> T) -> T {
        self.with_slots(|slots| f(&mut slots.open))
    }

    /// Every use of the open profile goes through here: `f` runs under the profile's lock,
    /// what it tells is told once the lock is let go, and an ask from a thread that already
    /// has the profile is logged and panics.
    #[track_caller]
    fn with_slots<T>(&self, f: impl FnOnce(&mut Slots) -> T) -> T {
        let caller = Location::caller();
        let me = std::ptr::from_ref(self).addr();
        let held = LENT.with(|lent| {
            lent.borrow()
                .iter()
                .rev()
                .find(|(owner, _)| *owner == me)
                .map(|(_, at)| *at)
        });
        if let Some(at) = held {
            ::log::error!(
                target: "system",
                "{caller} asks for the open profile while this thread has it (taken at {at})"
            );
            panic!("the open profile is already lent on this thread ({caller}, taken at {at})");
        }
        hold_back(|| {
            let slots = lock(&self.slots);
            LENT.with(|lent| lent.borrow_mut().push((me, caller)));
            let mut lent = Lent { host: self, slots };
            f(&mut lent.slots)
        })
    }

    /// `current_profile.device_database.devices`: (name, id), from the copy beside the
    /// profile: never waits for a lend, and during one answers as the profile was before it.
    pub fn profile_devices(&self) -> Vec<(String, String)> {
        lock(&self.devices).clone()
    }

    /// What the program knows about devices, outputs and inputs (the pages' summaries ask).
    pub fn facts(&self) -> Option<Arc<dyn UsageFacts + Send + Sync>> {
        self.env.facts()
    }

    /// `binding_summary.editing_locked()`: nothing is edited while the profile runs.
    pub fn editing_locked(&self) -> bool {
        self.env.editing_locked()
    }

    /// Sends a notice the pages make (`signal.showNotification`, `actionsChanged`).
    pub fn send_notice(&self, notice: Notice) {
        self.notices.send(notice, Origin::Rust);
    }

    // ---- new, load, save -----------------------------------------------------------

    /// `self.profile = profile.Profile(); self.profile.mark_clean()`.
    pub fn open_new(&self) {
        let model = self.new_model();
        self.with_slots(|slots| slots.open = model);
        self.serial.fetch_add(1, Ordering::SeqCst);
    }

    /// Which profile is open: a number that changes when another becomes the open one (a
    /// new profile, a loaded one, a restored copy).
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "Search and Health (feature qt)")
    )]
    pub fn serial(&self) -> u64 {
        self.serial.load(Ordering::SeqCst)
    }

    /// `self.profile.mark_clean()`.
    pub fn mark_clean(&self) {
        self.with_open(ProfileModel::mark_clean);
    }

    /// `new_profile = profile.Profile()`: made to be read into (not the open one yet).
    pub fn create_pending(&self) {
        let model = self.new_model();
        self.with_slots(|slots| slots.pending = Some(model));
    }

    /// `new_profile.from_xml(Path(path))`. It counts as an edit (`note_edit()` before
    /// the read), traces the read (`READ | Profile | from_xml | <path> | ok/error`, error
    /// when the file can't be read, its declared encoding is refused or the XML can't be
    /// parsed) and raises what it couldn't read. Characters it had to replace are a load
    /// warning ([`gremlin_core::error::CHARACTERS_REPLACED_SENTENCE`]).
    pub fn read_pending(&self, path: &Path) -> Result<(), ProfileLoadError> {
        self.outside.note();
        let bytes = match gremlin_core::trace_response::timed("profile.read_file", || {
            self.files.read(&path.to_string_lossy())
        }) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.env.trace("READ", "Profile", "from_xml", path, "error");
                let (_, text) = python_os_error(&error, &path.to_string_lossy());
                return Err(if error.kind() == std::io::ErrorKind::NotFound {
                    ProfileLoadError::FileMissing(text)
                } else {
                    ProfileLoadError::Disk(text)
                });
            }
        };
        // The one decoder (04, new encoding statement; answer 13 a).
        let decoded = match gremlin_core::file_text::decode(&bytes) {
            Ok(decoded) => decoded,
            Err(refused) => {
                self.env.trace("READ", "Profile", "from_xml", path, "error");
                return Err(ProfileLoadError::Refused(refused.to_string()));
            }
        };
        let mut model = self.read_text(&decoded.text, path, Some(path.to_path_buf()))?;
        if decoded.replaced {
            // Said with the other load warnings, never silently; the window logs them once
            // when the profile opens (`adopt_pending`).
            model.note_characters_replaced();
        }
        self.with_slots(|slots| slots.pending = Some(model));
        Ok(())
    }

    /// Reads a profile's text (`from_xml` after the file is open).
    fn read_text(
        &self,
        text: &str,
        traced: &Path,
        fpath: Option<PathBuf>,
    ) -> Result<ProfileModel, ProfileLoadError> {
        let body = text.strip_prefix('\u{feff}').unwrap_or(text);
        let (parsed, result) = gremlin_core::trace_response::timed("profile.parse", || {
            let parsed = gremlin_core::profile_xml::parse_element(body).is_ok();
            (
                parsed,
                ProfileModel::load_python(body, fpath, &self.load_context()),
            )
        });
        self.env.trace(
            "READ",
            "Profile",
            "from_xml",
            traced,
            if parsed { "ok" } else { "error" },
        );
        match result {
            Ok(mut model) => {
                self.bind(&mut model);
                Ok(model)
            }
            Err(error) => {
                if let ProfileLoadError::Profile(text) = &error {
                    // A GremlinError is logged where it was made.
                    ::log::error!(target: "system", "{text}");
                }
                Err(error)
            }
        }
    }

    /// `self.profile = new_profile`: the profile read becomes the open one.
    pub fn adopt_pending(&self) {
        self.with_slots(|slots| {
            if let Some(model) = slots.pending.take() {
                slots.open = model;
                self.serial.fetch_add(1, Ordering::SeqCst);
            }
        });
    }

    /// `new_profile.load_warnings`: what to say once the profile read opens.
    #[cfg(test)]
    pub fn pending_warnings(&self) -> Vec<String> {
        self.with_slots(|slots| {
            slots
                .pending
                .as_ref()
                .map(|m| m.load_warnings().to_vec())
                .unwrap_or_default()
        })
    }

    /// The open profile's load warnings.
    pub fn load_warnings(&self) -> Vec<String> {
        self.with_open(|open| open.load_warnings().to_vec())
    }

    /// Reads `path` and opens it (`create_pending`, `read_pending`, `adopt_pending`): the
    /// load warnings, or why it couldn't (the open profile stays).
    #[cfg(test)]
    pub fn load(&self, path: &Path) -> Result<Vec<String>, ProfileLoadError> {
        self.create_pending();
        let read = self.read_pending(path);
        if read.is_err() {
            self.with_slots(|slots| slots.pending = None);
        }
        read?;
        let warnings = self.pending_warnings();
        self.adopt_pending();
        Ok(warnings)
    }

    /// `self.profile.to_xml(path)`: unfinished actions pruned, the connected devices' names
    /// filled in, the file written safely (UTF-8 with a byte order mark); from then on the
    /// profile counts as saved, Search reads the file again and History records what
    /// changed; then the other files its Save writes, each tried (one that fails stays
    /// unsaved and is named in `SaveIssue::Incomplete`).
    pub fn save(&self, path: &Path) -> Result<(), SaveIssue> {
        let shown = path.to_string_lossy().into_owned();
        let old = self.profile_path();
        let saved = self.with_open(|open| {
            let env = Arc::clone(&self.env);
            let files = Arc::clone(&self.files);
            let mut failure = None;
            let saved = gremlin_core::trace_response::timed("profile.write", || {
                open.save(
                    path,
                    |device| env.connected_name(device),
                    |target, bytes| {
                        env.write_module_file(target, bytes)
                            .unwrap_or_else(|| files.write(&target.to_string_lossy(), bytes))
                            .map_err(|error| {
                                failure = Some(error);
                                gremlin_core::error::GremlinError::Gremlin(
                                    // Carries the failure out of the save closure (`failure` holds the real error).
                                    // UNLOGGED: this error exists only here.
                                    gremlin_core::error::ErrorText::unlogged("not written"),
                                )
                            })
                    },
                )
            });
            saved.map_err(|_| {
                let error = failure.unwrap_or_else(|| std::io::Error::other("not written"));
                let (class, text) = python_os_error(&error, &shown);
                SaveIssue::Failed { class, text }
            })
        })?;
        gremlin_core::trace_response::timed("profile.history", || {
            self.history.note_saved(&shown);
            // A save in which only places changed records nothing (08 S141).
            if saved.before.as_deref() != Some(saved.text.as_str())
                && !history_profile::only_places_changed(saved.before.as_deref(), &saved.text)
            {
                self.history.record_save(
                    &shown,
                    saved.before.as_deref(),
                    &saved.text,
                    &saved.by_api,
                );
            }
        });
        self.env.trace("SAVE", "Profile", "to_xml", path, "ok");
        // The save gives the open profile this path (Save Profile As, a first save).
        self.tell_renamed(old.as_deref(), Some(path));
        let mut failed = Vec::new();
        for file in OtherFile::ALL {
            let written = gremlin_core::trace_response::timed("profile.save_other", || {
                self.env.save_other(file)
            });
            if let Err(error) = written {
                ::log::error!(target: "system", "Save: {} not written", file.label());
                failed.push(failed_file(
                    file.label(),
                    self.env.other_path(file).as_deref(),
                    &error,
                ));
            }
        }
        if failed.is_empty() {
            return Ok(());
        }
        self.env
            .trace("SAVE", "Profile", "to_xml", path, "incomplete");
        Err(SaveIssue::Incomplete {
            message: format!(
                "The profile was saved to {}, but this was not written: {}. Its changes are \
                 kept; save again to try once more.",
                file_name(&shown),
                failed.join("; ")
            ),
            failed,
        })
    }

    // ---- what the main window reads -------------------------------------------------

    /// `self.profile.fpath`.
    pub fn profile_path(&self) -> Option<PathBuf> {
        self.with_open(|open| open.fpath().map(Path::to_path_buf))
    }

    /// `self.profile.fpath = path`.
    pub fn set_profile_path(&self, path: Option<PathBuf>) {
        let old = self.with_open(|open| {
            let old = open.fpath().map(Path::to_path_buf);
            open.set_fpath(path.clone());
            old
        });
        self.tell_renamed(old.as_deref(), path.as_deref());
    }

    /// Told after the profile's lock is let go: the hook takes no profile lock, and a Save
    /// As never waits for it or fails with it. The same file is no new name.
    fn tell_renamed(&self, old: Option<&Path>, new: Option<&Path>) {
        let text = |p: Option<&Path>| p.map(|p| p.to_string_lossy().into_owned());
        let (old, new) = (text(old).unwrap_or_default(), text(new).unwrap_or_default());
        let same = !old.is_empty() && self.files.key(&old) == self.files.key(&new);
        if new.is_empty() || old == new || same {
            return;
        }
        let hook = lock(&self.renamed).clone();
        if let Some(hook) = hook {
            hook(&old, &new);
        }
    }

    /// Who is told when the open profile is saved under another path
    /// ([`ProfileHost::save`], [`ProfileHost::set_profile_path`]); the Device Library's.
    pub fn on_path_renamed(&self, hook: impl Fn(&str, &str) + Send + Sync + 'static) {
        *lock(&self.renamed) = Some(Arc::new(hook));
    }

    /// `self.profile.has_unsaved_changes()` (exact: the Save / Discard questions).
    pub fn has_unsaved_changes(&self) -> bool {
        self.with_open(|open| open.has_unsaved_changes())
    }

    /// `self.profile.looks_unsaved()` (the title's "*").
    pub fn looks_unsaved(&self) -> bool {
        self.with_open(|open| open.looks_unsaved())
    }

    /// `self.profile.modes.mode_names()`.
    pub fn mode_names(&self) -> Vec<String> {
        self.with_open(|open| open.mode_names())
    }

    /// Whether the open profile was read with replaced characters and not saved since: its
    /// Save asks first (04 S110).
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the main window's Save question (feature qt)")
    )]
    pub fn characters_replaced(&self) -> bool {
        self.with_open(|open| open.characters_replaced())
    }

    /// `self.profile.library.unfinished_actions()`.
    pub fn unfinished_actions(&self) -> Vec<String> {
        self.with_open(|open| open.unfinished_actions())
    }

    /// The same boxes named with their controls and modes, for the control API's
    /// `profile.save` and `program.exit {save}` (13 S61; 04 S11).
    #[cfg(feature = "qt")]
    pub fn unfinished_boxes(&self) -> Vec<String> {
        self.with_open(|open| open.unfinished_boxes())
    }

    /// `code_runner.profile_snapshot(self.profile)`: the Run's own copy, as text: read from
    /// the open profile's text with its unfinished actions, then pruned as a save prunes
    /// (J1D2-RECOVERY-UNFINISHED: left out of the text, their parents couldn't be read).
    /// Why the copy couldn't be read.
    pub fn snapshot_text(&self) -> Result<String, ProfileLoadError> {
        let (text, fpath) = self.with_open(|open| {
            (
                open.xml_text_keeping_unfinished(),
                open.fpath().map(Path::to_path_buf),
            )
        });
        let mut copy = ProfileModel::load_python(&text, fpath, &self.load_context())?;
        copy.prune_for_save();
        Ok(copy.xml_text())
    }

    /// `device_initialization._profile_names`: device id (upper case) -> name, of the
    /// devices the open profile has seen.
    pub fn profile_names(&self) -> BTreeMap<String, String> {
        self.profile_devices()
            .into_iter()
            .map(|(name, id)| (normalize_uuid(&id).to_uppercase(), name))
            .collect()
    }

    /// A device's name by the one naming rule (02 S151, `binding_edit::device_name`), from any
    /// spelling of its id: built-in, the user's name, connected, module, stored, driver, else
    /// the id. The stored step is `held` (the name the profile holding the binding stored for
    /// the device; "" when there is none or the caller has no holding profile, as the live
    /// screens), else the open profile's. The open profile's names are read as
    /// [`Self::profile_devices`] reads them (a copy: a name asked while the profile is lent,
    /// by the search index or on the input thread, doesn't wait for it, F-EXPORTHANG); no lock
    /// is held while the program's owners are asked.
    pub fn device_name(&self, guid: &str, held: &str) -> String {
        let stored = self.profile_devices();
        let names = RuleNames {
            env: self.env.as_ref(),
            held,
            stored: &stored,
        };
        binding_edit::device_name(guid, None, &names)
    }

    /// How this profile's saves are recorded (History and Search's re-read); the Library
    /// records the other profiles it saves the same way.
    #[cfg(feature = "qt")]
    pub(crate) fn record(&self) -> Arc<dyn ProfileHistory> {
        Arc::clone(&self.history)
    }

    /// A connected device's name (`device_for_uuid(uid).name`), for the profiles a Library
    /// change saves.
    pub fn connected_name(&self, device_id: &str) -> Option<String> {
        self.env.connected_name(device_id)
    }

    /// The `CreateEnv` a new action of `behavior` reads (`create(Create,
    /// behavior)` asking OSC, the Logical Device and vJoy).
    pub fn create_env(&self, behavior: InputType) -> CreateEnv {
        CreateEnv {
            osc_target: self.env.osc_first_target(),
            logical_first: self.env.logical_first(logical_control_type(behavior)),
            vjoy_first: self.env.vjoy_first(),
            defaults: self.env.action_defaults(),
        }
    }

    /// [`ProfileHost::create_env`] for a new action of type `tag`: a Map to Logical Device
    /// first makes the Logical Device's control of its type when there is none
    /// (`MapToLogicalDeviceData.create`), so the action has a control to drive.
    pub fn create_env_for(&self, tag: &str, behavior: InputType) -> CreateEnv {
        if tag == "map-to-logical-device" {
            self.env.ensure_logical(logical_control_type(behavior));
        }
        self.create_env(behavior)
    }

    // ---- recovery copies (04 S94) ---------------------------------------------------

    /// Starts the minute timer (`Backend._recovery_timer.start()`).
    pub fn start_recovery_timer(self: &Arc<Self>) {
        let me: Weak<Self> = Arc::downgrade(self);
        let timer = RecoveryTimer::start(
            Arc::clone(&self.clock),
            INTERVAL,
            Arc::new(move || {
                if let Some(host) = me.upgrade() {
                    host.keep_recovery_copy();
                }
            }),
        );
        *lock(&self.timer) = Some(timer);
    }

    /// Stops the timer; no copy is kept after this returns.
    pub fn stop_recovery_timer(&self) {
        let timer = lock(&self.timer).take();
        if let Some(timer) = timer {
            timer.stop();
        }
    }

    /// Keeps the recovery copy: the recovery's `tick` over the open profile.
    pub fn keep_recovery_copy(&self) {
        gremlin_core::trace_response::timed("file.autosave", || self.keep_recovery_copy_steps());
    }

    fn keep_recovery_copy_steps(&self) {
        self.with_open(|open| {
            let (id, count) = (open.id(), open.edit_count());
            let fpath = open.fpath().map(|p| p.to_string_lossy().into_owned());
            let snapshot = open.saved_snapshot().map(str::to_owned);
            let model: &ProfileModel = open;
            lock(&self.recovery).tick_copy(
                id,
                count,
                fpath.as_deref(),
                &|| model.xml_text(),
                &|| model.xml_text_keeping_unfinished(),
                snapshot.as_deref(),
            );
        });
    }

    /// After a Save (or Save As to `path`): drops this session's recovery copies and the copy kept
    /// for `path`, since the edits are in the file now.
    pub fn recovery_saved(&self, path: Option<&str>) {
        lock(&self.recovery).saved(path);
    }

    /// Drops the recovery copies this session wrote: the profile was replaced, or the program closed
    /// cleanly. A copy put off with Not now stays.
    pub fn recovery_forget_session(&self) {
        lock(&self.recovery).forget_session();
    }

    /// The recovery copy kept for the profile at `path` (None: Untitled), or None when there is no
    /// copy or this session wrote it itself, since that one is no crash's copy.
    pub fn recovery_offer_for(&self, path: Option<&str>) -> Option<Offer> {
        lock(&self.recovery).offer_for(path)
    }

    /// [`Self::recovery_offer_for`] as the main window's start dialog reads it (`takeRecoveryOffer`):
    /// `{path, name, savedAt}`, and `warning` when a byte had to be replaced to read the copy
    /// (the shared sentence, R1). `setAside`: what the recovery said of the copies it kept aside
    /// since the last check, this one's read included (R2, `take_set_aside`), each once; with
    /// those and no copy to offer, `{setAside}` alone. None when there is nothing to show.
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the main window's start dialog (feature qt)")
    )]
    pub fn recovery_offer_shown(&self, path: Option<&str>) -> Option<serde_json::Value> {
        let offer = self.recovery_offer_for(path);
        let set_aside = lock(&self.recovery).take_set_aside();
        let mut shown = match offer {
            Some(offer) => {
                let mut shown = serde_json::json!({
                    "path": offer.path,
                    "name": offer.name,
                    "savedAt": offer.saved_at,
                });
                if let Some(warning) = offer.warning {
                    shown["warning"] = serde_json::Value::String(warning);
                }
                shown
            }
            None if set_aside.is_empty() => return None,
            None => serde_json::json!({}),
        };
        if !set_aside.is_empty() {
            shown["setAside"] = serde_json::json!(set_aside);
        }
        Some(shown)
    }

    /// Deletes the recovery copy kept for `path`: the offer's Discard.
    pub fn discard_recovery(&self, path: Option<&str>) {
        lock(&self.recovery).discard(path);
    }

    /// A clean close (`app.aboutToQuit` -> `forget_session`), the timer stopped first.
    pub fn quit(&self) {
        self.stop_recovery_timer();
        self.recovery_forget_session();
    }

    /// `Backend._restore_recovery(fpath)`'s read ("" for Untitled): only the open profile's
    /// copy; an Untitled one replaces a profile with no edits. The copy read is kept, not
    /// open yet: the Run is stopped (`activate_gremlin(False)`) between the read and
    /// `self.profile = restored` ([`ProfileHost::adopt_restored`]). The restored profile is
    /// unsaved against the open one's saved text when it is the same profile.
    pub fn read_recovery(&self, fpath: &str) -> RestoreOutcome {
        let path = Some(fpath).filter(|p| !p.is_empty());
        self.with_slots(|slots| {
            let current = slots.open.fpath().map(|p| p.to_string_lossy().into_owned());
            let key = |p: Option<&str>| profile_recovery_key(p.unwrap_or(""), &self.cwd);
            if key(current.as_deref()) != key(path)
                && (path.is_some() || slots.open.has_unsaved_changes())
            {
                return RestoreOutcome::Refused;
            }
            let snapshot = slots.open.saved_snapshot().map(str::to_owned);
            let restored = lock(&self.recovery).restore_with(
                path,
                current.as_deref(),
                snapshot.as_deref(),
                |copy, scratch| {
                    let fpath = copy.path.as_ref().map(PathBuf::from);
                    self.outside.note();
                    match self.read_text(&copy.xml, scratch, None) {
                        Ok(mut model) => {
                            model.set_fpath(fpath);
                            model.set_saved_base(copy.saved_base.clone());
                            model.note_edit();
                            Some(model)
                        }
                        Err(_) => {
                            let target = scratch.with_extension("").with_extension("json");
                            ::log::error!(
                                target: "system",
                                "The recovery copy {} couldn't be read.",
                                target.display()
                            );
                            None
                        }
                    }
                },
            );
            match restored {
                None => RestoreOutcome::Unreadable,
                Some(model) => {
                    slots.restored = Some(model);
                    RestoreOutcome::Restored
                }
            }
        })
    }

    /// `self.profile = restored`: the copy [`ProfileHost::read_recovery`] read becomes the open
    /// profile (nothing when there is none).
    pub fn adopt_restored(&self) {
        self.with_slots(|slots| {
            if let Some(model) = slots.restored.take() {
                slots.open = model;
                self.serial.fetch_add(1, Ordering::SeqCst);
            }
        });
    }

    // ---- notices ---------------------------------------------------------------------

    /// The open profile was edited in memory by a Library change: every page follows
    /// (`configChanged`, `profileChanged`, unless the change sent `profileChanged` itself),
    /// then what drives what is announced (`notify_bindings`).
    fn announce_change(&self) {
        if !self.said.swap(false, Ordering::SeqCst) {
            self.notices
                .send(Notice::Plain(Topic::ConfigChanged), Origin::Rust);
            self.notices
                .send(Notice::Plain(Topic::ProfileChanged), Origin::Rust);
        }
        self.env.notify_bindings();
    }

    // ---- the device list's hooks (group D's) ------------------------------------------

    /// Sets the device list's steps the open profile and the device names own:
    /// `_profile_names` and `device_aliases.forget(device_gone)` ("Aliases not cleaned up"
    /// logged when it fails).
    pub(crate) fn set_device_hooks(
        env: &AppDeviceEnv,
        profile: Weak<ProfileHost>,
        aliases: Option<Weak<DeviceAliases>>,
    ) {
        env.set_hooks(|hooks| {
            hooks.profile_names = Some(Arc::new(move || {
                profile
                    .upgrade()
                    .map(|host| host.profile_names())
                    .unwrap_or_default()
            }));
            if let Some(aliases) = aliases {
                hooks.forget_aliases = Some(Arc::new(move |device_gone: Gone<'_>| {
                    let Some(aliases) = aliases.upgrade() else {
                        return;
                    };
                    if let Err(error) = aliases.forget(&|uid| Ok(device_gone(uid))) {
                        ::log::error!(target: "system", "Aliases not cleaned up\n{error}");
                    }
                }));
            }
        });
    }
}

/// The one naming rule's questions ([`ProfileHost::device_name`]) put to the owner's env.
/// The rule reads its "stored in the profile" step from a model; the open model may be lent, so that step is answered here, in the rule's own place: after the module's
/// name and before the driver's (only the driver's step comes after it): the holding
/// profile's name (`held`), else the open profile's. Nothing else is asked of this env.
struct RuleNames<'a> {
    env: &'a dyn ProfileEnv,
    /// The name the profile holding the binding stored ("" when none).
    held: &'a str,
    /// The open profile's devices: (name, id).
    stored: &'a [(String, String)],
}

impl EditEnv for RuleNames<'_> {
    fn editing_locked(&self) -> bool {
        self.env.editing_locked()
    }

    fn targets(&self, _action: &Element) -> Vec<Target> {
        Vec::new()
    }

    fn input_label(&self, _input_type: InputType, _input_id: &InputId) -> String {
        String::new()
    }

    fn internal_name(&self, uid: &str) -> Option<String> {
        self.env.internal_name(uid)
    }

    fn alias_name(&self, uid: &str) -> String {
        self.env.alias_name(uid)
    }

    fn connected_name(&self, uid: &str) -> String {
        self.env.connected_shown_name(uid).unwrap_or_default()
    }

    fn module_name(&self, uid: &str) -> String {
        self.env.module_name(uid)
    }

    /// The name the holding profile stored, else the open profile's, else the driver's.
    fn driver_name(&self, uid: &str) -> String {
        let held = self.held.trim();
        if !held.is_empty() {
            return held.to_owned();
        }
        let wanted = normalize_uuid(uid);
        self.stored
            .iter()
            .find(|(name, id)| normalize_uuid(id) == wanted && !name.trim().is_empty())
            .map_or_else(|| self.env.driver_name(uid), |(name, _)| name.clone())
    }
}

impl OpenProfile for ProfileHost {
    /// The Library's changes to the open profile; while one runs, a `profileChanged` it
    /// sends itself is heard.
    fn with(&self, f: &mut dyn FnMut(Option<&mut ProfileModel>)) {
        self.said.store(false, Ordering::SeqCst);
        let said = Arc::clone(&self.said);
        let heard = self.notices.subscribe(
            Topic::ProfileChanged,
            Delivery::Direct,
            Arc::new(move |_| said.store(true, Ordering::SeqCst)),
        );
        self.with_open(|open| f(Some(open)));
        self.notices.unsubscribe(heard);
    }

    fn announce(&self) {
        self.announce_change();
    }
}

/// The Scripts page's owner (`core::script_list`) reaches the one open profile here
/// (WIRE5-SCRIPTS): the same profile every other owner edits, never a second.
impl gremlin_core::script_list::ScriptProfile for ProfileHost {
    fn with_profile(&self, f: &mut dyn FnMut(Option<&mut ProfileModel>)) {
        self.with_open(|open| f(Some(open)));
    }
}

/// The binding fixes' (`core::binding_edit`) and Search's view of the program, over the
/// owner's env and the program's facts.
pub struct HostEditEnv {
    env: Arc<dyn ProfileEnv>,
    facts: Arc<dyn UsageFacts + Send + Sync>,
    notices: Arc<dyn NoticeHub>,
}

impl HostEditEnv {
    /// None while the program has no facts to name things with.
    pub fn new(host: &ProfileHost) -> Option<Self> {
        Some(Self {
            facts: host.env.facts()?,
            env: Arc::clone(&host.env),
            notices: Arc::clone(&host.notices),
        })
    }

    /// Search's labels (`search_query.Labels`) over the program's facts.
    #[cfg(test)]
    pub fn labels(&self) -> FactsLabels<'_> {
        FactsLabels(self.facts.as_ref())
    }
}

fn id_key(id: &InputId) -> IdKey {
    match id {
        InputId::Number(n) => IdKey::Num(*n),
        InputId::Key { scan, extended } => IdKey::Key(*scan, *extended),
        InputId::Other(text) => IdKey::Text(text.clone()),
    }
}

impl EditEnv for HostEditEnv {
    fn editing_locked(&self) -> bool {
        self.env.editing_locked()
    }

    fn targets(&self, action: &Element) -> Vec<Target> {
        usages::references_of(self.facts.as_ref(), action)
            .into_iter()
            .map(|r| match r.target.to_value() {
                serde_json::Value::Array(parts) => parts
                    .iter()
                    .map(gremlin_core::search_query::value_str)
                    .collect(),
                other => vec![gremlin_core::search_query::value_str(&other)],
            })
            .collect()
    }

    fn input_label(&self, input_type: InputType, input_id: &InputId) -> String {
        refs::input_label(self.facts.as_ref(), input_type, &id_key(input_id))
    }

    fn internal_name(&self, uid: &str) -> Option<String> {
        self.env.internal_name(uid)
    }

    fn alias_name(&self, uid: &str) -> String {
        self.env.alias_name(uid)
    }

    fn connected_name(&self, uid: &str) -> String {
        self.env.connected_shown_name(uid).unwrap_or_default()
    }

    fn module_name(&self, uid: &str) -> String {
        self.env.module_name(uid)
    }

    fn driver_name(&self, uid: &str) -> String {
        self.env.driver_name(uid)
    }

    fn actions_changed(&self) {
        self.notices
            .send(Notice::Plain(Topic::ActionsChanged), Origin::Rust);
    }
}

/// The profile files on disk: `core::library_profiles::DiskFiles` for the folder and the
/// Recent list, written by `module_file::write_text(path, text, "utf-8-sig",
/// newline="")` writes them (`module_file_io::write_bytes`: a temporary file of its own
/// name, then a swap tried again while another program holds the file), for the open
/// profile's Save and the Library's edits to profiles that aren't open alike.
pub struct AppProfileFiles {
    disk: gremlin_core::library_profiles::DiskFiles,
    clock: Arc<dyn Clock>,
}

impl AppProfileFiles {
    pub fn new(folder: PathBuf, recent: Vec<String>, clock: Arc<dyn Clock>) -> Self {
        Self {
            disk: gremlin_core::library_profiles::DiskFiles { folder, recent },
            clock,
        }
    }
}

impl ProfileFiles for AppProfileFiles {
    fn profile_files(&self) -> std::io::Result<Vec<String>> {
        self.disk.profile_files()
    }

    fn recent(&self) -> Vec<String> {
        self.disk.recent()
    }

    fn is_file(&self, path: &str) -> bool {
        self.disk.is_file(path)
    }

    fn read(&self, path: &str) -> std::io::Result<Vec<u8>> {
        self.disk.read(path)
    }

    fn write(&self, path: &str, bytes: &[u8]) -> std::io::Result<()> {
        module_file_io::write_bytes(Path::new(path), bytes, self.clock.as_ref()).map_err(|e| {
            let class = os_error_class(&e.error).to_owned();
            std::io::Error::new(
                e.error.kind(),
                PyOsError {
                    class,
                    text: e.text,
                },
            )
        })
    }

    fn key(&self, path: &str) -> String {
        self.disk.key(path)
    }
}

#[cfg(test)]
mod encoding_tests;
#[cfg(test)]
pub(crate) mod tests;
#[cfg(test)]
mod xi_fix_x4_tests;
