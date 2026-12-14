// SPDX-License-Identifier: GPL-3.0-only

//! J3-BACKEND-WIRING group 2 (WIRE-2): the Search and Health windows' program side. The two
//! Rust backends (`gremlin_ui::backends::{search, health}`) read the program through small
//! ports; this file implements them over the Rust owners and installs both:
//!
//! - [`ProgramLabels`] (`SearchLabels`: `references.input_label`, `search_query._device_name`)
//!   and [`ProgramPlugged`] (`PluggedDevices`: `hardware.plugged_in`) over the program's
//!   facts ([`crate::test_mode::EngineFacts`], read live);
//! - [`EngineDeviceChanges`] (`DeviceChanges`: `device_change_event`) over the engine's hot-plug;
//! - [`AppEditHost`] (`EditHost`: `shared_state.current_profile` and the edit environment)
//!   over the [`ProfileHost`] and its [`HostEditEnv`];
//! - the search index (`default_index`: the profiles folder, the open profile, the program's
//!   facts), following the profile, binding, action, mode and can't-send notices
//!   (`search_index._follow_program`).
//!
//! The window's own state is the settings (`ConfigOwner`, the `Config` of the program).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock, Weak};

use crate::listener_host::{ProgramListen, ProgramOsc, ProgramWords};
use gremlin_core::activity_log::{self, ActivityLog};
use gremlin_core::binding_edit::{EditEnv, InputId, Target as EditTarget};
use gremlin_core::clock::Clock;
use gremlin_core::config::Config;
use gremlin_core::data_folder::DataFolders;
use gremlin_core::device_aliases::DeviceAliases;
use gremlin_core::event::InputType;
use gremlin_core::health::Facts;
use gremlin_core::history::History;
use gremlin_core::library_profiles::ProfileHistory;
use gremlin_core::modules;
use gremlin_core::notices::{Delivery, Handler, NoticeHub, SubscriptionId, Topic};
use gremlin_core::owners::ConfigOwner;
use gremlin_core::profile_model::{normalize_uuid, ActionDefaults, OscLookup, ProfileModel};
use gremlin_core::profile_xml::Element;
use gremlin_core::recovery::{ProfileRecovery, StdFs};
use gremlin_core::search_index::{
    self, Callback, FactsLabels, IndexConfig, IndexFacts, SearchIndex,
};
use gremlin_core::search_query::Labels;
use gremlin_core::store_host::StoreHost;
use gremlin_core::usages::UsageFacts;
use gremlin_ui::backends::binding_edits::EditHost;
use gremlin_ui::backends::health::{DeviceChanges, HealthFacts, HealthResults, RustHealthBackend};
use gremlin_ui::backends::search::{PluggedDevices, RustSearchBackend, SearchSink};
use gremlin_ui::backends::{health, search, Clipboard};
use serde_json::Value;

use crate::editor_worlds::creation::CreationSlot;
use crate::library_store::is_module_file_in;
use crate::profile_host::{
    AppProfileFiles, HistoryRecorder, HostEditEnv, OtherFile, ProfileEnv, ProfileHost, StepFailure,
};
use crate::program_owners::ProgramOwners;
use crate::runtime::devices::DeviceList;
use crate::runtime::Runtime;
use crate::test_mode::{Engine, EngineFacts};

// ---- labels and the plugged-in check --------------------------------------------------------

/// The program's names for controls and devices over its facts (`FactsLabels`, owned).
pub(crate) struct ProgramLabels<F>(pub Arc<F>);

impl<F: UsageFacts + Send + Sync> Labels for ProgramLabels<F> {
    fn input_label(&self, input_type: i64, input_id: &Value) -> Option<String> {
        FactsLabels(self.0.as_ref()).input_label(input_type, input_id)
    }

    fn device_name(&self, guid: &Value) -> String {
        FactsLabels(self.0.as_ref()).device_name(guid)
    }
}

/// `hardware.plugged_in` over the program's facts.
pub(crate) struct ProgramPlugged<F>(pub Arc<F>);

impl<F: Facts + Send + Sync> PluggedDevices for ProgramPlugged<F> {
    fn plugged(&self, guid: &str, name: &str) -> bool {
        self.0.plugged(guid, name)
    }
}

// ---- device changes ---------------------------------------------------------------------------

/// `event_handler.EventListener().device_change_event.connect(..)` over the engine's hot-plug.
pub(crate) struct EngineDeviceChanges(pub Weak<Engine>);

impl DeviceChanges for EngineDeviceChanges {
    fn follow(&self, callback: Callback) -> Result<(), String> {
        let engine = self
            .0
            .upgrade()
            .ok_or_else(|| "the program is closing".to_owned())?;
        engine.follow_device_changes(callback);
        Ok(())
    }
}

// ---- the open profile -------------------------------------------------------------------------

/// What an edit sees when the program has no facts to name things with: nothing is edited.
struct NoEnv;

impl EditEnv for NoEnv {
    fn editing_locked(&self) -> bool {
        true
    }

    fn targets(&self, _action: &Element) -> Vec<EditTarget> {
        Vec::new()
    }

    fn input_label(&self, input_type: InputType, input_id: &InputId) -> String {
        format!("{input_type:?} {input_id:?}")
    }
}

/// [`HostEditEnv`] that holds back the `actionsChanged` notice until the profile is let go:
/// a handler of the notice may read the open profile, which the host holds while an edit runs.
struct HeldNotice<'a> {
    env: &'a HostEditEnv,
    changed: AtomicBool,
}

impl EditEnv for HeldNotice<'_> {
    fn editing_locked(&self) -> bool {
        self.env.editing_locked()
    }

    fn targets(&self, action: &Element) -> Vec<EditTarget> {
        self.env.targets(action)
    }

    fn input_label(&self, input_type: InputType, input_id: &InputId) -> String {
        self.env.input_label(input_type, input_id)
    }

    fn action_label(&self, action: &Element) -> String {
        self.env.action_label(action)
    }

    fn internal_name(&self, uid: &str) -> Option<String> {
        self.env.internal_name(uid)
    }

    fn alias_name(&self, uid: &str) -> String {
        self.env.alias_name(uid)
    }

    fn connected_name(&self, uid: &str) -> String {
        self.env.connected_name(uid)
    }

    fn module_name(&self, uid: &str) -> String {
        self.env.module_name(uid)
    }

    fn driver_name(&self, uid: &str) -> String {
        self.env.driver_name(uid)
    }

    fn actions_changed(&self) {
        self.changed.store(true, Ordering::SeqCst);
    }
}

/// The open profile and its edit environment for Search's and Health's fixes.
pub(crate) struct AppEditHost {
    host: Arc<ProfileHost>,
}

impl AppEditHost {
    pub(crate) fn new(host: Arc<ProfileHost>) -> Self {
        Self { host }
    }
}

impl EditHost for AppEditHost {
    fn profile_serial(&self) -> Option<u64> {
        Some(self.host.serial())
    }

    fn with_profile(&self, f: &mut dyn FnMut(Option<&mut ProfileModel>, &dyn EditEnv)) {
        let Some(env) = HostEditEnv::new(&self.host) else {
            f(None, &NoEnv);
            return;
        };
        let held = HeldNotice {
            env: &env,
            changed: AtomicBool::new(false),
        };
        self.host.with_open(|model| f(Some(model), &held));
        if held.changed.load(Ordering::SeqCst) {
            env.actions_changed();
        }
    }
}

// ---- what the open profile's owner asks of the program ------------------------------------------

/// The program's side of [`ProfileHost`]: the settings, the device list, the Run, and (through
/// [`ProfileOwnersSlot`], the module store and the activity log) OSC's rows, the other files'
/// paths, the device names, module names and module-file writes.
pub(crate) struct ProgramProfileEnv {
    config: Arc<Config>,
    devices: Option<Arc<DeviceList>>,
    engine: Weak<Engine>,
    facts: Arc<EngineFacts>,
    /// The Device Bindings page's unsaved layouts (unsaved check, Save).
    held: crate::layout_pages::HeldSlot,
    /// What a new action takes from the program (the Logical Device, the vJoy outputs, OSC).
    creation: CreationSlot,
    /// The Logical Device's and OSC's owners and the device names' owner, set once they are
    /// built (after this env).
    owners: ProfileOwnersSlot,
    /// The module store (a profile written onto a module file goes through it, so History
    /// keeps it) and the modules folder; none in a world without them.
    store: Option<(Arc<StoreHost>, PathBuf)>,
    /// The activity log the profile's reads and saves trace to.
    activity: Option<Arc<ActivityLog>>,
    /// The scripts folder below the user folder; none in a world without one.
    scripts: Option<PathBuf>,
}

/// Where the owners the open profile's env asks late are put: the profile's env is made before
/// the Logical Device's and OSC's rows (`program_owners::build`) and the device names
/// (`DeviceAliases`) are, so it asks the slot each time. Until a part is set its answers are
/// empty (no OSC row, no alias, no file path).
#[derive(Clone, Default)]
pub(crate) struct ProfileOwnersSlot {
    owners: Arc<OnceLock<Arc<ProgramOwners>>>,
    aliases: Arc<OnceLock<Arc<DeviceAliases>>>,
}

impl ProfileOwnersSlot {
    /// Sets the Logical Device's and OSC's owners; false when they were set already.
    pub(crate) fn set_owners(&self, owners: Arc<ProgramOwners>) -> bool {
        self.owners.set(owners).is_ok()
    }

    /// Sets the device names' owner; false when it was set already.
    pub(crate) fn set_aliases(&self, aliases: Arc<DeviceAliases>) -> bool {
        self.aliases.set(aliases).is_ok()
    }
}

impl ProgramProfileEnv {
    pub(crate) fn new(
        config: Arc<Config>,
        devices: Option<Arc<DeviceList>>,
        engine: Weak<Engine>,
        facts: Arc<EngineFacts>,
    ) -> Self {
        Self {
            config,
            devices,
            engine,
            facts,
            held: crate::layout_pages::HeldSlot::default(),
            creation: CreationSlot::default(),
            owners: ProfileOwnersSlot::default(),
            store: None,
            activity: None,
            scripts: None,
        }
    }

    /// The scripts folder (a script inside it is saved with a relative path, 04 S86).
    pub(crate) fn with_scripts_dir(mut self, dir: PathBuf) -> Self {
        self.scripts = Some(dir);
        self
    }

    /// The slot the Logical Device's, OSC's and the device names' owners are set in.
    pub(crate) fn with_owners(mut self, owners: ProfileOwnersSlot) -> Self {
        self.owners = owners;
        self
    }

    /// The module store and the modules folder, for module names and a profile written onto
    /// a module file.
    pub(crate) fn with_store(mut self, store: Arc<StoreHost>, modules: PathBuf) -> Self {
        self.store = Some((store, modules));
        self
    }

    /// The activity log the profile's reads and saves trace to.
    pub(crate) fn with_activity(mut self, activity: Arc<ActivityLog>) -> Self {
        self.activity = Some(activity);
        self
    }

    /// The slot the binding pages' `HeldLayouts` is set in.
    pub(crate) fn with_held(mut self, held: crate::layout_pages::HeldSlot) -> Self {
        self.held = held;
        self
    }

    /// A new action's defaults come from the program's owners: the slot is filled when the
    /// editors are installed (`editor_install::install_program`).
    pub(crate) fn with_creation(mut self, creation: CreationSlot) -> Self {
        self.creation = creation;
        self
    }

    /// The connected device's name; None when it isn't connected.
    fn connected(&self, uid: &str) -> Option<String> {
        let wanted = normalize_uuid(uid);
        self.devices
            .as_ref()?
            .joystick_devices()
            .into_iter()
            .find(|d| normalize_uuid(&d.guid) == wanted)
            .map(|d| d.name)
    }
}

impl ProfileEnv for ProgramProfileEnv {
    fn options_macro_delay(&self) -> f64 {
        crate::test_mode::macro_delay(&self.config)
    }

    fn connected_name(&self, device_id: &str) -> Option<String> {
        self.connected(device_id)
    }

    fn scripts_dir(&self) -> Option<String> {
        self.scripts
            .as_ref()
            .map(|dir| dir.to_string_lossy().into_owned())
    }

    /// `DeviceList::shown_name`'s connected part: a vJoy device with its number.
    fn connected_shown_name(&self, device_id: &str) -> Option<String> {
        let wanted = normalize_uuid(device_id);
        self.devices
            .as_ref()?
            .joystick_devices()
            .into_iter()
            .find(|d| normalize_uuid(&d.guid) == wanted)
            .map(|d| {
                if d.is_virtual() && d.vjoy_id > 0 {
                    format!("{} {}", d.name, d.vjoy_id)
                } else {
                    d.name
                }
            })
    }

    fn editing_locked(&self) -> bool {
        self.engine.upgrade().is_some_and(|e| e.run_active())
    }

    /// `pairing.notify_bindings()`: the Device Mapping Editor's lists follow a saved change.
    fn notify_bindings(&self) {
        crate::program_screens::notify_bindings();
    }

    /// `_logical_unsaved`'s Device Bindings part (`module_store.has_pending()`).
    fn other_unsaved(&self) -> bool {
        self.held.has_pending()
    }

    /// `module_store.save_pending` (File > Save Profile's third step).
    fn save_other(&self, file: OtherFile) -> Result<(), StepFailure> {
        let failure = |error: String| StepFailure {
            filename: None,
            strerror: None,
            text: error,
            class: "OSError".to_owned(),
        };
        match file {
            // `logical_device_file.save_if_dirty()` / `osc_device_file.save_if_dirty()`.
            OtherFile::Logical | OtherFile::Osc => {
                let Some(owners) = self.owners.owners.get() else {
                    return Ok(());
                };
                let saved = if file == OtherFile::Logical {
                    owners.logical.save_if_dirty("")
                } else {
                    owners.osc.save_if_dirty("")
                };
                return saved
                    .map(|_| ())
                    .map_err(|error| failure(error.to_string()));
            }
            OtherFile::Layouts => {}
        }
        self.held
            .save_pending()
            .map(|_| ())
            .map_err(|error| StepFailure {
                filename: None,
                strerror: None,
                text: error.to_string(),
                class: "OSError".to_owned(),
            })
    }

    /// `osc_persist.resolve_osc_reference(uid, type, number)` over OSC's rows: a uid wins (one
    /// the file lacks is missing, never re-targeted by number); with none, the type and
    /// number find the row. Asks the owner each time (it is built after this env).
    fn osc_lookup(&self) -> Option<OscLookup> {
        let owners = self.owners.owners.clone();
        Some(OscLookup::new(move |uid, kind, number| {
            let Some(osc) = owners.get().map(|o| &o.osc) else {
                return (None, None);
            };
            if let Some(uid) = uid.filter(|u| !u.is_empty()) {
                return (osc.identifier_of_uid(uid), Some(uid.to_owned()));
            }
            let (Some(kind), Some(number)) = (kind, number) else {
                return (None, None);
            };
            match osc.by_number(kind, number) {
                Some(row) => (
                    Some((row.input_type, row.input_id)),
                    row.uid_text().map(str::to_owned),
                ),
                None => (None, None),
            }
        }))
    }

    /// `logical_device_file.path()` / `osc_device_file.path()`; a layout step has none.
    fn other_path(&self, file: OtherFile) -> Option<PathBuf> {
        let owners = self.owners.owners.get()?;
        match file {
            OtherFile::Logical => owners.logical.file_path().ok(),
            OtherFile::Osc => owners.osc.file_path(),
            OtherFile::Layouts => None,
        }
    }

    /// `activity_log.trace(action, window, function, path, result)`.
    fn trace(&self, action: &str, window: &str, function: &str, path: &Path, result: &str) {
        if let Some(activity) = &self.activity {
            activity.push(activity_log::line(
                action,
                window,
                function,
                &activity_log::shown_path(path),
                result,
            ));
        }
    }

    /// `device_aliases.display_name(uid, "")`: the user's name for the device; "" for none.
    fn alias_name(&self, uid: &str) -> String {
        let Some(aliases) = self.owners.aliases.get() else {
            return String::new();
        };
        aliases.display_name(uid, "").unwrap_or_else(|error| {
            ::log::debug!(target: "system", "binding_edit: device name lookup failed: {error}");
            String::new()
        })
    }

    /// `binding_edit._module_name`: the name in the device's folder's `device.json`, else the
    /// folder's own name (04 S32a); "" when the id has no folder.
    fn module_name(&self, uid: &str) -> String {
        let Some((_, modules)) = &self.store else {
            return String::new();
        };
        let folders = modules::read_folders(modules);
        let Some(found) = modules::dir_of_id(&folders, &modules::stored_guid_key(uid)) else {
            return String::new();
        };
        if found.shown.is_empty() {
            found.name.clone()
        } else {
            found.shown.clone()
        }
    }

    /// `module_file.write_text`: a profile written onto a module file goes through the module
    /// store, so History keeps it; any other path is written as a profile file.
    fn write_module_file(&self, path: &Path, bytes: &[u8]) -> Option<std::io::Result<()>> {
        let (store, modules) = self.store.as_ref()?;
        if !is_module_file_in(modules, path) {
            return None;
        }
        Some(store.write_file(path, bytes).map_err(|e| e.error))
    }

    fn facts(&self) -> Option<Arc<dyn UsageFacts + Send + Sync>> {
        Some(Arc::clone(&self.facts) as Arc<dyn UsageFacts + Send + Sync>)
    }

    fn driver_name(&self, uid: &str) -> String {
        self.connected(uid).unwrap_or_default()
    }

    fn osc_first_target(&self) -> Option<(String, String)> {
        self.creation.get()?.osc_first_target()
    }

    fn logical_first(&self, kind: InputType) -> Option<(i64, String)> {
        self.creation.get()?.logical_first(kind)
    }

    fn ensure_logical(&self, kind: InputType) -> Option<(i64, String)> {
        self.creation.get()?.ensure_logical(kind)
    }

    fn vjoy_first(&self) -> Option<(i64, Option<i64>)> {
        self.creation.get()?.vjoy_first()
    }

    fn action_defaults(&self) -> ActionDefaults {
        let float = |group: &str, name: &str| match self.config.value("action", group, name) {
            Ok(gremlin_core::config::Value::Float(v)) => Some(v),
            _ => None,
        };
        ActionDefaults {
            axis_delta_threshold: float("axis-delta", "threshold"),
            double_tap_duration: float("double-tap", "duration"),
            tempo_duration: float("tempo", "duration"),
            smart_toggle_duration: float("smart-toggle", "duration"),
        }
    }
}

/// History's record of a save and the index's re-read of a saved file, over the program's
/// History (`history_profile.record_save`, `search_index.note_saved`); devices are named by
/// the one rule over the profile's `env`.
pub(crate) fn program_recorder(
    history: &Arc<History>,
    env: Arc<dyn ProfileEnv>,
) -> Arc<dyn ProfileHistory> {
    Arc::new(HistoryRecorder::new(Arc::clone(history), env))
}

/// `global/internal/recent-profiles`: the Recent list (paths, newest first).
fn recent_profiles(config: &Config) -> Vec<String> {
    match config.value("global", "internal", "recent-profiles") {
        Ok(gremlin_core::config::Value::Json(Value::Array(items))) => items
            .iter()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect(),
        _ => Vec::new(),
    }
}

/// The program's open profile over the profiles folder: its saves are kept by History
/// (`record`) and found again by the index.
pub(crate) fn program_profile(
    env: Arc<dyn ProfileEnv>,
    record: Arc<dyn ProfileHistory>,
    config: &Config,
    notices: &Arc<dyn NoticeHub>,
    folders: &DataFolders,
    clock: &Arc<dyn Clock>,
) -> Arc<ProfileHost> {
    let cwd = std::env::current_dir()
        .map(|p| p.display().to_string())
        .unwrap_or_default();
    let recovery = ProfileRecovery::new(
        PathBuf::from(folders.data_folder()).join("recovery"),
        Box::new(StdFs),
        Arc::clone(clock),
        &cwd,
    );
    ProfileHost::new(
        env,
        record,
        Arc::new(AppProfileFiles::new(
            folders.profiles_dir(),
            recent_profiles(config),
            Arc::clone(clock),
        )),
        Arc::clone(notices),
        Arc::clone(clock),
        recovery,
        &cwd,
    )
}

// ---- the clipboard and Listen -------------------------------------------------------------------

/// Search's and Health's Copy: `QGuiApplication.clipboard().setText` through the Qt shim (the
/// same setter as OSC Server's; tests that reach it assert the off-screen platform first).
pub(crate) struct QtClipboard;

impl Clipboard for QtClipboard {
    fn set_text(&self, text: &str) {
        if !gremlin_ui_shim::app_ffi::app_shim::app_clipboard_set_text(text) {
            log::debug!(target: "system", "Copy: there is no clipboard (no application)");
        }
    }
}

// ---- the install ----------------------------------------------------------------------------------

/// What the program gives the two screens.
pub(crate) struct Parts<'a> {
    pub runtime: &'a Runtime,
    pub config: &'a Arc<Config>,
    pub notices: &'a Arc<dyn NoticeHub>,
    pub profile: Arc<ProfileHost>,
    pub facts: Arc<EngineFacts>,
    pub folders: &'a DataFolders,
    pub clock: Arc<dyn Clock>,
}

/// The one search index of the program, over the open profile and the program's facts, and
/// following the program's notices.
pub(crate) fn program_index(parts: &Parts<'_>) -> Arc<SearchIndex> {
    let folder = parts.folders.profiles_dir();
    let facts = Arc::clone(&parts.facts);
    let profile = Arc::clone(&parts.profile);
    let clock = Arc::clone(&parts.clock);
    let index = search_index::default_index(move || {
        let mut config = IndexConfig::new(move || folder.clone(), facts as Arc<dyn IndexFacts>);
        config.ctx = profile.load_context();
        config.clock = clock;
        config.open = Some(profile);
        SearchIndex::new(config)
    });
    follow_program(&index, parts.notices.as_ref());
    index
}

/// The Device Library as a place to search (`register_source("Device Library", library_rows)`).
/// The Library is built after the index (it needs the device names and owners the index does
/// not), so the source is added once it exists and read at once.
pub(crate) fn add_library_source(
    index: &SearchIndex,
    library: Arc<gremlin_core::library::Library>,
    facts: Arc<dyn IndexFacts>,
) -> Option<gremlin_core::threads::ThreadHandle> {
    index.register_source(
        "Device Library",
        search_index::library_source(library, facts),
    );
    index.refresh_sources()
}

/// `search_index._follow_program`: the open profile's rows are rebuilt after each profile,
/// binding, action, mode or can't-send notice.
fn follow_program(index: &Arc<SearchIndex>, hub: &dyn NoticeHub) -> Vec<SubscriptionId> {
    [
        Topic::ProfileChanged,
        Topic::BindingsChanged,
        Topic::ActionsChanged,
        Topic::ModesChanged,
        Topic::CantSendChanged,
    ]
    .into_iter()
    .map(|topic| {
        let index = Arc::downgrade(index);
        let handler: Handler = Arc::new(move |_| {
            if let Some(index) = index.upgrade() {
                index.profile_notice();
            }
        });
        hub.subscribe(topic, Delivery::Auto, handler)
    })
    .collect()
}

/// `Profile._osc_changed` (`profile.py:98-99`): `oscDeviceModified` and `oscDeviceReloaded`
/// make the open profile's OSC inputs take their uid's current number again, or go missing
/// (D-09-OSC-FILE decision 2).
pub(crate) fn follow_osc(profile: &Arc<ProfileHost>, hub: &dyn NoticeHub) -> Vec<SubscriptionId> {
    [Topic::OscDeviceModified, Topic::OscDeviceReloaded]
        .into_iter()
        .map(|topic| {
            let profile = Arc::downgrade(profile);
            let handler: Handler = Arc::new(move |_| {
                if let Some(profile) = profile.upgrade() {
                    profile.with_open(ProfileModel::refresh_osc_items);
                }
            });
            hub.subscribe(topic, Delivery::Auto, handler)
        })
        .collect()
}

/// Installs the Search and Health backends (before any QML loads).
pub(crate) fn install(parts: Parts<'_>) {
    let Some(engine) = parts.runtime.engine() else {
        return;
    };
    let index = program_index(&parts);
    let edit: Arc<dyn EditHost> = Arc::new(AppEditHost::new(Arc::clone(&parts.profile)));
    let clipboard: Arc<dyn Clipboard> = Arc::new(QtClipboard);
    // Search.
    let backend = RustSearchBackend::new(
        Arc::clone(&index),
        Arc::clone(&edit),
        Arc::new(ProgramLabels(Arc::clone(&parts.facts))),
        Arc::clone(parts.config) as Arc<dyn ConfigOwner>,
        Arc::new(ProgramPlugged(Arc::clone(&parts.facts))),
        Arc::clone(&clipboard),
        Arc::new(ProgramListen::new(
            Arc::new(ProgramWords {
                facts: Arc::clone(&parts.facts),
                labels: Arc::new(ProgramLabels(Arc::clone(&parts.facts))),
            }),
            Arc::new(|heard| search::QtSearchSink.listened(heard)),
            Arc::new(ProgramOsc {
                host: engine.osc_host(),
                manager: engine.osc_manager(),
            }),
            Arc::new(|address| search::QtSearchSink.osc(address)),
        )),
    );
    search::install(backend, parts.notices.as_ref());
    // Health.
    let results = HealthResults::new(
        Arc::clone(&index),
        Arc::clone(&parts.facts) as Arc<dyn HealthFacts>,
    );
    // The main window's Health number follows the same results (MAIN-HEALTH).
    crate::main_health::set_program_health(crate::main_health::HealthCount::new(
        Arc::clone(&index),
        Arc::clone(&results),
    ));
    let backend = RustHealthBackend::new(
        index,
        results,
        edit,
        clipboard,
        Arc::new(EngineDeviceChanges(Arc::downgrade(engine))),
        Arc::new(health::QtHealthSink),
    );
    health::install(backend, parts.notices.as_ref());
}

/// The program's open profile, Search and Health. Nothing is installed when the engine, the
/// History or the data folders are missing (the start has failed).
pub(crate) fn install_program(
    runtime: &Runtime,
    config: &Arc<Config>,
    notices: &Arc<dyn NoticeHub>,
    folders: Option<&DataFolders>,
    clock: &Arc<dyn Clock>,
    owners: &ProfileOwnersSlot,
) -> Option<Arc<ProfileHost>> {
    let (Some(engine), Some(folders), Some(history)) =
        (runtime.engine(), folders, runtime.history())
    else {
        return None;
    };
    let facts = engine.program_facts();
    let mut env = ProgramProfileEnv::new(
        Arc::clone(config),
        runtime.devices().cloned(),
        Arc::downgrade(engine),
        Arc::clone(&facts),
    )
    .with_held(runtime.held().clone())
    .with_creation(runtime.creation().clone())
    .with_owners(owners.clone())
    .with_scripts_dir(folders.scripts_dir());
    if let Some(store) = runtime.store_host() {
        env = env.with_store(Arc::clone(store), engine.modules_dir());
    }
    if let Some(activity) = runtime.activity() {
        env = env.with_activity(Arc::clone(activity));
    }
    let env: Arc<dyn ProfileEnv> = Arc::new(env);
    let profile = program_profile(
        Arc::clone(&env),
        program_recorder(&history.history, env),
        config,
        notices,
        folders,
        clock,
    );
    follow_osc(&profile, notices.as_ref());
    // The program's facts name devices by the one rule for this profile (02 S151).
    engine.set_open_profile(&profile);
    install(Parts {
        runtime,
        config,
        notices,
        profile: Arc::clone(&profile),
        facts,
        folders,
        clock: Arc::clone(clock),
    });
    Some(profile)
}

/// Quit: the index's builds are asked to stop.
pub(crate) fn stop() {
    if let Some(index) = search_index::current_index() {
        index.stop();
    }
}

#[cfg(test)]
mod tests;
