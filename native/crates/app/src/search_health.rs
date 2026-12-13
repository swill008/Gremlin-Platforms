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

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};

use crate::listener_host::{ProgramListen, ProgramOsc, ProgramWords};
use gremlin_core::binding_edit::{EditEnv, InputId, Target as EditTarget};
use gremlin_core::clock::Clock;
use gremlin_core::config::Config;
use gremlin_core::data_folder::DataFolders;
use gremlin_core::event::{InputType, UUID_KEYBOARD, UUID_LOGICAL_DEVICE};
use gremlin_core::health::Facts;
use gremlin_core::history::History;
use gremlin_core::library_profiles::ProfileHistory;
use gremlin_core::modules::UUID_OSC;
use gremlin_core::notices::{Delivery, Handler, NoticeHub, SubscriptionId, Topic};
use gremlin_core::owners::ConfigOwner;
use gremlin_core::profile_model::{normalize_uuid, ProfileModel};
use gremlin_core::profile_xml::Element;
use gremlin_core::recovery::{ProfileRecovery, StdFs};
use gremlin_core::search_index::{
    self, Callback, FactsLabels, IndexConfig, IndexFacts, SearchIndex,
};
use gremlin_core::search_query::Labels;
use gremlin_core::usages::UsageFacts;
use gremlin_ui::backends::binding_edits::EditHost;
use gremlin_ui::backends::health::{DeviceChanges, HealthFacts, HealthResults, RustHealthBackend};
use gremlin_ui::backends::search::{PluggedDevices, RustSearchBackend, SearchSink};
use gremlin_ui::backends::{health, search, Clipboard};
use serde_json::Value;

use crate::editor_worlds::creation::CreationSlot;
use crate::profile_host::{
    AppProfileFiles, HistoryRecorder, HostEditEnv, OtherFile, ProfileEnv, ProfileHost, StepFailure,
};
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

    fn device_name(&self, guid: &Value) -> Option<String> {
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

/// The program's side of [`ProfileHost`]: the settings, the device list and the Run.
// TEMP (TMP-90): removed at J3 (the profile group builds the program's ProfileHost over its own env)
pub(crate) struct ProgramProfileEnv {
    config: Arc<Config>,
    devices: Option<Arc<DeviceList>>,
    engine: Weak<Engine>,
    facts: Arc<EngineFacts>,
    /// The Device Bindings page's unsaved layouts (unsaved check, Save).
    held: crate::layout_pages::HeldSlot,
    /// What a new action takes from the program (the Logical Device, the vJoy outputs, OSC).
    creation: CreationSlot,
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
        }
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
                let Some(owners) = crate::program_owners::program() else {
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

    fn facts(&self) -> Option<Arc<dyn UsageFacts + Send + Sync>> {
        Some(Arc::clone(&self.facts) as Arc<dyn UsageFacts + Send + Sync>)
    }

    /// `device_class.INTERNAL_INPUTS`.
    fn internal_name(&self, uid: &str) -> Option<String> {
        let uid = normalize_uuid(uid);
        [
            (UUID_KEYBOARD, "Keyboard"),
            (UUID_OSC, "OSC"),
            (UUID_LOGICAL_DEVICE, "Logical Device"),
        ]
        .iter()
        .find(|(id, _)| normalize_uuid(id) == uid)
        .map(|(_, name)| (*name).to_owned())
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

    fn vjoy_first(&self) -> Option<(i64, Option<i64>)> {
        self.creation.get()?.vjoy_first()
    }
}

/// History's record of a save and the index's re-read of a saved file, over the program's
/// History (`history_profile.record_save`, `search_index.note_saved`). The built-in inputs'
/// names are `device_class.INTERNAL_INPUTS`' (lower-case ids).
pub(crate) fn program_recorder(history: &Arc<History>) -> Arc<dyn ProfileHistory> {
    let internal = [
        (UUID_KEYBOARD, "Keyboard"),
        (UUID_OSC, "OSC"),
        (UUID_LOGICAL_DEVICE, "Logical Device"),
    ]
    .iter()
    .map(|(id, name)| (id.to_lowercase(), (*name).to_owned()))
    .collect();
    Arc::new(HistoryRecorder::new(Arc::clone(history), internal))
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
) -> Option<Arc<ProfileHost>> {
    let (Some(engine), Some(folders), Some(history)) =
        (runtime.engine(), folders, runtime.history())
    else {
        return None;
    };
    let facts = engine.program_facts();
    let env = Arc::new(
        ProgramProfileEnv::new(
            Arc::clone(config),
            runtime.devices().cloned(),
            Arc::downgrade(engine),
            Arc::clone(&facts),
        )
        .with_held(runtime.held().clone())
        .with_creation(runtime.creation().clone()),
    );
    let profile = program_profile(
        env,
        program_recorder(&history.history),
        config,
        notices,
        folders,
        clock,
    );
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
