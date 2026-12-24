// SPDX-License-Identifier: GPL-3.0-only

//! MAIN-HOSTS (feature `qt`): the main window's `backend` and `uiState` over the app's owners.
//! [`build`] makes the open profile's owner ([`ProfileHost`], with its profile recovery),
//! implements the ports `gremlin_ui::backends::main_backend` asks for, and installs the two objects
//! (`main_backend::install`); the shell sets them as the engine's context properties before
//! `Main.qml` loads.
//!
//! The Run, the modes and input highlighting are `main_run::MainRun` over the engine; Health's
//! count and the can't-send list are `main_health`'s; the device facts are `main_facts`'. The Auto
//! Mapping Tool's mapper is `gremlin_core::auto_mapping` over the open profile, put in the Tools
//! dialog's slot by `mapper_wiring` (MAPPER); nothing in this file answers a `TODO`.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use gremlin_core::clock::Clock;
use gremlin_core::config::Config;
use gremlin_core::data_folder::DataFolders;
use gremlin_core::notices::NoticeHub;
use gremlin_core::owners::ConfigOwner;
use gremlin_core::profile_model::ProfileLoadError;
use gremlin_core::sync::lock;
use gremlin_ui::backends::main_backend::{
    self, Installed, MainPorts, ProfilePort, ProgramPort, Restored, RustFacts,
};
use gremlin_ui::main_window::backend::SaveIssue;
use gremlin_ui::main_window::device::{DeviceRow, DeviceSource};
use gremlin_ui::main_window::MainError;
use serde_json::Value;

use crate::listener_host::HighlightHolds;
use crate::profile_host::{ProfileHost, RestoreOutcome};
use crate::runtime::devices::{DeviceInfo, DeviceList};

// ---- the open profile ----------------------------------------------------------------

struct AppProfile(Arc<ProfileHost>);

/// A profile that didn't load, as the main window's error for what happened.
pub(crate) fn issue(error: ProfileLoadError) -> MainError {
    let text = error.detail().to_owned();
    match error {
        ProfileLoadError::FileMissing(_) => MainError::NotFound(text),
        ProfileLoadError::MissingNumber(_) => MainError::WrongType(text),
        ProfileLoadError::BadNumber(_) => MainError::BadValue(text),
        ProfileLoadError::Refused(_) => MainError::Refused(text),
        ProfileLoadError::NotXml(_) => MainError::NotXml(text),
        // A disk error is the profile's data not read as it should be (not a program error).
        ProfileLoadError::Profile(_) | ProfileLoadError::Disk(_) => MainError::ProfileData(text),
        ProfileLoadError::Other(_) => MainError::Internal(text),
    }
}

impl ProfilePort for AppProfile {
    fn snapshot(&self) -> Result<String, MainError> {
        self.0.snapshot_text().map_err(issue)
    }
    fn mode_names(&self) -> Vec<String> {
        self.0.mode_names()
    }
    fn path(&self) -> Option<String> {
        self.0.profile_path().map(|p| p.display().to_string())
    }
    fn set_path(&self, path: &str) {
        self.0.set_profile_path(Some(PathBuf::from(path)));
    }
    fn has_unsaved_changes(&self) -> bool {
        self.0.has_unsaved_changes()
    }
    fn characters_replaced(&self) -> bool {
        self.0.characters_replaced()
    }
    fn looks_unsaved(&self) -> bool {
        self.0.looks_unsaved()
    }
    fn save(&self, path: &str) -> Result<(), SaveIssue> {
        self.0.save(Path::new(path)).map_err(|e| match e {
            crate::profile_host::SaveIssue::Incomplete { message, failed } => {
                SaveIssue::Incomplete { message, failed }
            }
            crate::profile_host::SaveIssue::Failed { class, text } => {
                SaveIssue::Failed { class, text }
            }
        })
    }
    fn create_pending(&self) {
        self.0.create_pending();
    }
    fn read_pending(&self, path: &str) -> Result<(), MainError> {
        self.0.read_pending(Path::new(path)).map_err(issue)
    }
    fn adopt_pending(&self) {
        self.0.adopt_pending();
    }
    fn open_new(&self) {
        self.0.open_new();
    }
    fn mark_clean(&self) {
        self.0.mark_clean();
    }
    fn load_warnings(&self) -> Vec<String> {
        self.0.load_warnings()
    }
    fn recovery_saved(&self, path: &str) {
        self.0.recovery_saved(Some(path));
    }
    fn recovery_forget_session(&self) {
        self.0.recovery_forget_session();
    }
    fn recovery_offer_for(&self, path: Option<&str>) -> Option<Value> {
        self.0
            .recovery_offer_for(path)
            .map(|offer| serde_json::json!({"path": offer.path, "name": offer.name, "savedAt": offer.saved_at}))
    }
    fn discard_recovery(&self, path: Option<&str>) {
        self.0.discard_recovery(path);
    }
    fn read_recovery(&self, fpath: &str) -> Restored {
        match self.0.read_recovery(fpath) {
            RestoreOutcome::Refused => Restored::Refused,
            RestoreOutcome::Unreadable => Restored::Unreadable,
            RestoreOutcome::Restored => Restored::Done,
        }
    }
    fn adopt_restored(&self) {
        self.0.adopt_restored();
    }
    /// `output.cant_send_bindings(loaded)`: the open profile's uses that can't be sent.
    fn cant_send_bindings(&self) -> Result<Vec<Value>, MainError> {
        let Some(engine) = crate::listener_host::program_engine() else {
            return Ok(Vec::new());
        };
        let document = self.0.with_open(|model| model.document().clone());
        Ok(
            crate::main_health::cant_send_bindings(&document, &*engine.program_facts())
                .iter()
                .map(crate::main_health::CantSendBinding::to_value)
                .collect(),
        )
    }
    fn binding_device_name(&self, guid: &str) -> String {
        self.0.connected_name(guid).unwrap_or_default()
    }
    fn unfinished_actions(&self) -> Result<Vec<String>, MainError> {
        Ok(self.0.unfinished_actions())
    }
    fn unfinished_boxes(&self) -> Result<Vec<String>, MainError> {
        Ok(self.0.unfinished_boxes())
    }
}

// ---- program facts -----------------------------------------------------------------

struct AppProgram {
    version: String,
    exe: String,
    root: PathBuf,
    data_folder: String,
    profiles_dir: PathBuf,
    scripts_dir: PathBuf,
    config: Arc<Config>,
    /// The program's one open profile (the Run follows it).
    profile: Arc<ProfileHost>,
    script_path: Mutex<Vec<String>>,
    restart_on_exit: Arc<std::sync::atomic::AtomicBool>,
    /// The Device Bindings page's unsaved layouts.
    held: crate::layout_pages::HeldSlot,
    /// A test copy: it is never restarted by the program.
    test_mode: bool,
}

impl ProgramPort for AppProgram {
    fn take_start_warnings(&self) -> (Vec<String>, Vec<String>) {
        crate::program_owners::program().map_or_else(Default::default, |o| o.take_start_warnings())
    }
    fn is_main_thread(&self) -> bool {
        gremlin_core::notices::MainThread::is_main(&gremlin_ui::main_thread_qt::QtMainThread)
    }
    fn thread_name(&self) -> String {
        std::thread::current()
            .name()
            .unwrap_or("unnamed")
            .to_owned()
    }
    fn version(&self) -> String {
        self.version.clone()
    }
    fn release_name(&self) -> String {
        crate::shell::program::release_name(&self.root)
    }
    fn executable(&self) -> String {
        self.exe.clone()
    }
    fn profile_regex(&self, path: &str) -> Option<String> {
        gremlin_core::config::get_profile_with_regex(&self.config, path)
            .ok()
            .flatten()
    }
    fn health_broken_count(&self) -> i32 {
        crate::main_health::program_health().map_or(0, |health| health.count())
    }
    fn ui_scale(&self) -> i32 {
        match self.config.value("ui", "general", "ui-scale") {
            Ok(gremlin_core::config::Value::Int(i)) => {
                i32::try_from(i.clamp(70, 200)).unwrap_or(100)
            }
            _ => 100,
        }
    }
    fn program_folder(&self) -> String {
        self.root.display().to_string()
    }
    fn data_folder(&self) -> String {
        self.data_folder.clone()
    }
    fn profiles_dir(&self) -> PathBuf {
        self.profiles_dir.clone()
    }
    fn scripts_dir(&self) -> PathBuf {
        self.scripts_dir.clone()
    }
    fn open_folder(&self, folder: &str) {
        if gremlin_core::real_mode::refused() {
            return; // the file manager is the real desktop (SAFETY-REAL-MODE)
        }
        gremlin_ui_shim::app_ffi::app_shim::open_local_folder(folder);
    }
    fn set_restart_on_exit(&self, restart: bool) {
        self.restart_on_exit
            .store(restart, std::sync::atomic::Ordering::SeqCst);
        if !restart {
            // A restart called off (or a plain quit) leaves nothing for a later start (01 S241).
            crate::start_flags::clear_next_start();
        }
    }
    fn qml_debug_on(&self) -> bool {
        crate::qml_debug::is_on()
    }
    fn qml_debug_restart_refusal(&self) -> String {
        crate::start_flags::restart_refusal(
            "The QML Debug Server menu item (it restarts the program)",
            self.test_mode,
        )
        .unwrap_or_default()
    }
    fn set_next_start_qml_debug(&self, on: bool) {
        crate::start_flags::set_next_start(crate::qml_debug::menu_next_start(on));
    }
    fn refresh_audio(&self) {
        // `AudioPlayer().refresh()`: the engine's player reads the saved mode again (none is
        // made before the engine, and it reads the setting when it is made).
        if let Some(engine) = crate::listener_host::program_engine() {
            engine.host().refresh_audio(&self.config);
        }
    }
    fn trace_screen_saver(&self, text: &str) {
        gremlin_core::trace::global().screen_saver(text, true, None);
    }
    fn persist_log(&self, _text: &str) {
        // `hardware_profile._persist_log` is False in the program: nothing is printed.
    }
    fn script_path_contains(&self, folder: &str) -> bool {
        lock(&self.script_path).iter().any(|f| f == folder)
    }
    fn script_path_insert(&self, folder: &str) {
        lock(&self.script_path).insert(0, folder.to_owned());
    }
    fn profile_changed(&self) {
        // Forgetting other scripts: the script registries (callbacks, timers,
        // saved variables of a profile before) are the Run's and the Scripts list's here; the
        // list starts the new profile's scripts when its `profileChanged` is heard
        // (`scripts_wiring::follow_profile`), and a Run has its own callbacks and timers.
        // The engine follows the window's copy of the open profile (it reads no file): its
        // vJoy read-back, input modules, can't-send check and scripts, and the start mode.
        let Some(engine) = crate::listener_host::program_engine() else {
            return;
        };
        match self.profile.snapshot_text() {
            Ok(text) => engine.follow_open_profile(text, self.profile.profile_path()),
            Err(error) => ::log::warn!(
                target: "system",
                "The running profile could not follow the open profile: {error}"
            ),
        }
    }
    /// `_logical_unsaved()`: the Logical Device has edits its file doesn't have yet.
    fn logical_unsaved(&self) -> bool {
        crate::program_owners::program().is_some_and(|owners| owners.unsaved().0)
    }
    /// `_osc_unsaved()`: OSC's address list has edits its file doesn't have yet.
    fn osc_unsaved(&self) -> bool {
        crate::program_owners::program().is_some_and(|owners| owners.unsaved().1)
    }
    /// `_load_logical_device()`: reads the file again; the warnings.
    fn reload_logical_device(&self) -> Vec<String> {
        let Some(owners) = crate::program_owners::program() else {
            return Vec::new();
        };
        match owners.logical.load_file() {
            Ok(warnings) => warnings,
            Err(error) => vec![error.to_string()],
        }
    }
    /// `_load_osc_device()`: reads OSC's file again; the warnings.
    fn reload_osc_device(&self) -> Vec<String> {
        let Some(owners) = crate::program_owners::program() else {
            return Vec::new();
        };
        match owners.osc.load_file() {
            Ok(_) => owners.osc.load_warnings(),
            Err(error) => vec![error.to_string()],
        }
    }
    /// `module_store.has_pending()` then `discard_pending()`.
    fn discard_pending_layouts(&self) {
        if self.held.has_pending() {
            self.held.discard_all();
        }
    }
}

// ---- device facts ------------------------------------------------------------------

fn row(device: &DeviceInfo) -> DeviceRow {
    DeviceRow {
        guid: device.guid.clone(),
        axis_count: device.axes.len() as i64,
        button_count: i64::from(device.button_count),
        hat_count: i64::from(device.hat_count),
        product_id: i64::from(device.product_id),
        vendor_id: i64::from(device.vendor_id),
        // `DeviceSummary.joystick_id`: the driver's index (not kept by the Rust list).
        joystick_id: -1,
        vjoy_id: i64::from(device.vjoy_id),
    }
}

/// `device_initialization`'s lists over the runtime's device list.
struct AppDevices {
    list: Arc<DeviceList>,
    /// The open profile, for the vJoy devices it marks as inputs.
    profile: Arc<ProfileHost>,
    /// Which devices have a module here (02 S33); `None`: no engine.
    controls: Option<Arc<crate::known_controls::DeviceControls>>,
}

impl DeviceSource for AppDevices {
    fn input_devices(&self) -> Result<Vec<DeviceRow>, MainError> {
        // `input_devices`: the physical devices and the vJoy devices the open profile marks as
        // inputs; a new profile marks none.
        let as_input: std::collections::BTreeSet<i64> = self
            .profile
            .with_open(|model| model.settings().vjoy_inputs())
            .into_iter()
            .collect();
        Ok(self
            .list
            .joystick_devices()
            .iter()
            .filter(|d| !d.is_virtual() || as_input.contains(&i64::from(d.vjoy_id)))
            .map(row)
            .collect())
    }
    fn physical_devices(&self) -> Result<Vec<DeviceRow>, MainError> {
        Ok(self.list.physical_devices().iter().map(row).collect())
    }
    fn has_module(&self, guid: &str) -> Result<bool, MainError> {
        Ok(self
            .controls
            .as_ref()
            .is_some_and(|c| c.of(guid, "").is_some()))
    }
    fn vjoy_devices(&self) -> Result<Vec<DeviceRow>, MainError> {
        Ok(self.list.vjoy_devices().iter().map(row).collect())
    }
    fn joystick_devices(&self) -> Result<Vec<DeviceRow>, MainError> {
        Ok(self.list.joystick_devices().iter().map(row).collect())
    }
    fn information_devices(&self) -> Result<Vec<(DeviceRow, String)>, MainError> {
        Ok(self
            .list
            .information_devices()
            .iter()
            .map(|(d, note)| (row(d), (*note).to_owned()))
            .collect())
    }
    /// The one naming rule's answer for the open profile (02 S151).
    fn shown_name(&self, guid: &str) -> Result<String, MainError> {
        Ok(self.profile.device_name(guid, ""))
    }
}

// ---- install ---------------------------------------------------------------------------

/// What the shell gives [`build`].
pub(crate) struct Inputs<'a> {
    pub config: &'a Arc<Config>,
    pub folders: &'a DataFolders,
    pub notices: Arc<dyn NoticeHub>,
    /// The program's one open profile.
    pub profile: Arc<ProfileHost>,
    /// The Device Bindings page's unsaved layouts.
    pub held: crate::layout_pages::HeldSlot,
    pub clock: Arc<dyn Clock>,
    pub devices: Option<&'a Arc<DeviceList>>,
    pub version: String,
    pub exe: &'a Path,
    pub root: &'a Path,
    /// A test copy (`--test-api`).
    pub test_mode: bool,
}

/// The main window's objects and the owners behind them.
pub(crate) struct MainWindow {
    pub installed: Installed,
    pub profile: Arc<ProfileHost>,
    pub restart_on_exit: Arc<std::sync::atomic::AtomicBool>,
}

/// Makes the open profile's owner and installs `backend` and `uiState` (main thread).
pub(crate) fn build(inputs: Inputs<'_>) -> MainWindow {
    // The program's one open profile (made with the screens' installs), its recovery timer.
    let profile = inputs.profile;
    profile.start_recovery_timer();
    let engine = crate::listener_host::program_engine();
    // Which controls a device has, plugged in or not (03 S151).
    let controls = engine
        .as_ref()
        .zip(inputs.devices)
        .map(|(engine, list)| engine.device_controls(Arc::clone(list)));
    let source: Arc<dyn DeviceSource + Send + Sync> = match inputs.devices {
        Some(list) => Arc::new(AppDevices {
            list: Arc::clone(list),
            profile: Arc::clone(&profile),
            controls: controls.clone(),
        }),
        None => Arc::new(NoDevices),
    };
    let mode_notices = Arc::clone(&inputs.notices);
    let facts = Arc::new(crate::main_facts::MainFacts::over_program(
        controls,
        Arc::clone(&profile),
    ));
    let restart_on_exit = Arc::new(std::sync::atomic::AtomicBool::new(false));
    // The Run over the engine the listeners were installed over; the highlight holds are the
    // program's one set (`listener_host::install`).
    let holds = crate::listener_host::program_holds()
        .unwrap_or_else(|| Arc::new(HighlightHolds::new(Arc::clone(&inputs.clock))));
    let backend_at = Arc::new(crate::main_run::BackendAt::default());
    let run = crate::main_run::MainRun::new(crate::main_run::MainRunParts {
        engine: engine.clone(),
        profile: Arc::clone(&profile),
        holds,
        window: Arc::clone(&backend_at) as _,
        waits: crate::main_run::program_waits(),
        clock: Arc::clone(&inputs.clock),
        significance: gremlin_ui::input_listener::significance::program(),
        notices: Arc::clone(&inputs.notices),
        modes: crate::mode_manager::program(inputs.config),
        run_watch: program_run_watch(),
        shown_name: program_shown_name(),
    });
    let ports = MainPorts {
        profile: Arc::new(AppProfile(Arc::clone(&profile))),
        run,
        program: Arc::new(AppProgram {
            version: inputs.version,
            exe: inputs.exe.display().to_string(),
            root: inputs.root.to_path_buf(),
            held: inputs.held.clone(),
            data_folder: inputs.folders.data_folder(),
            profiles_dir: inputs.folders.profiles_dir(),
            scripts_dir: inputs.folders.scripts_dir(),
            config: Arc::clone(inputs.config),
            profile: Arc::clone(&profile),
            script_path: Mutex::new(Vec::new()),
            restart_on_exit: Arc::clone(&restart_on_exit),
            test_mode: inputs.test_mode,
        }),
        config: Arc::clone(inputs.config) as Arc<dyn ConfigOwner>,
        notices: inputs.notices,
        facts: Arc::new(RustFacts {
            identifier: Arc::clone(&facts) as _,
            device: Arc::clone(&facts) as _,
            source,
            logical: facts,
            clock: inputs.clock,
        }),
    };
    let installed = main_backend::install(ports, 0);
    backend_at.set(installed.backend);
    // The device-change event and the device models' connections: each device change reaches the
    // window (02 S32, S33).
    let backend = installed.backend;
    wire_device_change(
        engine.as_ref(),
        Arc::new(gremlin_ui::main_thread_qt::QtMainThread),
        Arc::new(move |what: &str| main_backend::device_change(backend, what)),
    );
    // A renamed or deleted mode moves the window's mode (`profile._follow_editor`).
    let backend = installed.backend;
    crate::mode_manager::program(inputs.config).set_follow(Arc::new(move |old, new| {
        gremlin_ui::backend_model::call_address(
            backend,
            "follow_editor",
            &serde_json::json!([old, new]),
        );
    }));
    // Health's number and its change notice (the health change hook);
    // `state.health` reads the same count.
    if let Some(health) = crate::main_health::program_health() {
        let backend = installed.backend;
        wire_health(
            &health,
            engine.as_ref(),
            Arc::new(gremlin_ui::main_thread_qt::QtMainThread),
            Arc::new(move || {
                gremlin_ui::backend_model::emit_address(backend, "healthChanged", &[])
            }),
        );
    }
    // The pages' edit lock (06 S13) follows the Backend's `activityChanged`.
    crate::program_screens::set_backend_owner(installed.backend);
    // The mode the Mode box shows is told to the program (the Binding Flow Editor's gates
    // show it while the profile is stopped; EDBACK gap).
    gremlin_ui::main_window::ui_state::follow_mode(mode_shown_follower(
        mode_notices,
        Arc::new(gremlin_ui::main_thread_qt::QtMainThread),
    ));
    MainWindow {
        installed,
        profile,
        restart_on_exit,
    }
}

/// What the main window's mode change calls: `ModeShown` on the hub, queued to the main
/// thread so a reader that asks the window for its mode runs after the window's own call that
/// sent the change has finished (the window's rules are in use while it flushes).
fn mode_shown_follower(
    notices: Arc<dyn NoticeHub>,
    main: Arc<dyn gremlin_core::notices::MainThread>,
) -> Arc<dyn Fn() + Send + Sync> {
    Arc::new(move || {
        let notices = Arc::clone(&notices);
        main.post(Box::new(move || {
            notices.send(
                gremlin_core::notices::Notice::Plain(gremlin_core::notices::Topic::ModeShown),
                gremlin_core::notices::Origin::Rust,
            );
        }));
    })
}

/// Health's number for the engine's `state` and its change notice for the Backend
/// (the health change hook): each change of the results is queued to `main`
/// and `emit` (`healthChanged`) runs there.
fn wire_health(
    health: &Arc<crate::main_health::HealthCount>,
    engine: Option<&Arc<crate::test_mode::Engine>>,
    main: Arc<dyn gremlin_core::notices::MainThread>,
    emit: gremlin_core::search_index::Callback,
) {
    if let Some(engine) = engine {
        let count = Arc::clone(health);
        engine.set_health_count(Arc::new(move || {
            usize::try_from(count.count()).unwrap_or_default()
        }));
    }
    health.follow(main, emit);
}

/// The engine's device changes for the window: each change the hot-plug reports (on its own
/// thread) is queued to `main` and `change` runs there, once per change, after the jobs queued
/// before it. `change` is told what changed ("Name was unplugged.", "Name was plugged in." or
/// ""). No engine (the scan failed): nothing to follow.
fn wire_device_change(
    engine: Option<&Arc<crate::test_mode::Engine>>,
    main: Arc<dyn gremlin_core::notices::MainThread>,
    change: Arc<dyn Fn(&str) + Send + Sync>,
) {
    if let Some(engine) = engine {
        let weak = Arc::downgrade(engine);
        engine.follow_device_changes(Arc::new(move || {
            let what = weak
                .upgrade()
                .map(|engine| engine.last_device_change())
                .unwrap_or_default();
            let change = Arc::clone(&change);
            gremlin_core::notices::MainThread::post(&*main, Box::new(move || change(&what)));
        }));
    }
}

/// No device list (the scan failed: `MainFailure.qml` shows instead).
struct NoDevices;

impl DeviceSource for NoDevices {
    fn input_devices(&self) -> Result<Vec<DeviceRow>, MainError> {
        Ok(Vec::new())
    }
    fn physical_devices(&self) -> Result<Vec<DeviceRow>, MainError> {
        Ok(Vec::new())
    }
    fn vjoy_devices(&self) -> Result<Vec<DeviceRow>, MainError> {
        Ok(Vec::new())
    }
    fn joystick_devices(&self) -> Result<Vec<DeviceRow>, MainError> {
        Ok(Vec::new())
    }
    fn information_devices(&self) -> Result<Vec<(DeviceRow, String)>, MainError> {
        Ok(Vec::new())
    }
    fn shown_name(&self, _: &str) -> Result<String, MainError> {
        Ok(String::new())
    }
}

// ---- the program's QML types (Gremlin.UI, Gremlin.Device, Gremlin.Config) -------------

/// The setting global/internal/last-folders (`folder_memory.ensure()`: registered with what it
/// holds, a dictionary of kind to folder).
struct AppFolders {
    config: Arc<Config>,
    /// `<user>` and `<profiles>` as they are on this PC (05 S184).
    places: gremlin_core::file_refs::Places,
}

impl AppFolders {
    fn ensure(&self) -> serde_json::Map<String, Value> {
        let held = match self.config.value("global", "internal", "last-folders") {
            Ok(gremlin_core::config::Value::Json(Value::Object(map))) => map,
            _ => serde_json::Map::new(),
        };
        if let Err(error) = self.config.register(
            "global",
            "internal",
            "last-folders",
            gremlin_core::config::PropertyType::Dict,
            gremlin_core::config::Value::Json(Value::Object(held.clone())),
            "The last folder used for each kind of file, by kind.",
            serde_json::Map::new(),
            false,
        ) {
            ::log::error!(target: "system", "last-folders not registered: {error}");
        }
        held
    }
}

impl gremlin_ui::folder_memory::FolderStore for AppFolders {
    fn folders(&self) -> serde_json::Map<String, Value> {
        self.ensure()
    }
    fn set_folders(&self, folders: serde_json::Map<String, Value>) {
        self.ensure();
        if let Err(error) = self.config.set(
            "global",
            "internal",
            "last-folders",
            gremlin_core::config::Value::Json(Value::Object(folders)),
        ) {
            ::log::error!(target: "system", "last-folders not written: {error}");
        }
    }
    fn places(&self) -> gremlin_core::file_refs::Places {
        self.places.clone()
    }
}

/// `input_tester_link`: the program's one link (the tester beside the program).
struct AppTester(gremlin_os_win::input_tester_link::TesterLink);

impl gremlin_ui::program_types::TesterLink for AppTester {
    fn built(&self) -> bool {
        self.0.built()
    }
    fn launch(&self) -> String {
        self.0.launch(false)
    }
}

/// The `windowTrace` and `memoryRelease` context properties' hosts (`install_window_trace` and
/// `install_memory_release`), and the objects' addresses for the engine at `engine`:
/// (`memoryRelease`, `windowTrace`). `screen_saver` reads Screen Saver Mode's state for the
/// Save Window State block ("off" without it).
pub(crate) fn window_trace_objects(
    engine: usize,
    screen_saver: Option<gremlin_ui::backends::window_trace::ScreenSaverText>,
) -> (usize, usize) {
    gremlin_ui::backends::window_trace::install(screen_saver);
    let release = gremlin_ui::window_trace_model::memory_release_expose(engine as u64);
    let trace = gremlin_ui::window_trace_model::window_trace_bridge();
    (release as usize, trace as usize)
}

/// The `devicePhotoMaker` context property (the install step's photo maker): the maker
/// works through the module files' owner and Qt's picture code, follows the module-files
/// notice, and is a child of the engine at `engine`. The `QObject*` address.
pub(crate) fn device_photo_maker(
    owner: Arc<dyn gremlin_core::module_pictures::ModulePicturesOwner>,
    env: Arc<dyn gremlin_core::store_host::StoreEnv>,
    engine: usize,
) -> usize {
    use gremlin_ui::backends::map_store::{install_photo, QtPhotoWork, RustPhotoStore};
    install_photo(Arc::new(RustPhotoStore::new(
        owner,
        env,
        Arc::new(QtPhotoWork),
    )));
    gremlin_ui::device_photo_model::new_following(
        engine as u64,
        gremlin_ui::signal_object::address() as u64,
    )
}

/// Registers the program's QML types and their hosts (before `Main.qml` loads).
pub(crate) fn install_program_types(
    config: &Arc<Config>,
    main_window: &Arc<std::sync::atomic::AtomicUsize>,
    notices: Arc<dyn NoticeHub>,
    tester: gremlin_os_win::input_tester_link::TesterLink,
    places: gremlin_core::file_refs::Places,
) {
    // The `Gremlin.Profile` models follow the program's notices for the program's life (the
    // hub closes at quit, S13); their port over the open profile is installed later by the
    // shell, once the editors' port exists (`shell/program.rs`, `profile_qml::install`).
    let _ = gremlin_ui::profile_qml_model::install_notices(&notices);
    // A text box is left by Esc or a click outside it (01 S134); the application owns the filter.
    gremlin_ui::main_thread_qt::install_leave_text();
    gremlin_ui::tools_window::set_backend(Arc::new(AppTools {
        config: Arc::clone(config),
        notices: Arc::clone(&notices),
        mapper: crate::mapper_wiring::program_slot(),
    }));
    gremlin_ui::window_placement::set_backend(Arc::new(AppPlacement {
        config: Arc::clone(config),
        main_window: Arc::clone(main_window),
    }));
    gremlin_ui::program_types::install(gremlin_ui::program_types::Hosts {
        folders: Arc::new(AppFolders {
            config: Arc::clone(config),
            places,
        }),
        tester: Arc::new(AppTester(tester)),
        notices,
    });
}

// ---- WindowPlacement ---------------------------------------------------------------------

/// The window placement settings (global/internal) and the main window, for the
/// Rust `WindowPlacement`.
pub(crate) struct AppPlacement {
    pub config: Arc<Config>,
    /// The main window's address once `Main.qml` is up.
    pub main_window: Arc<std::sync::atomic::AtomicUsize>,
}

/// `window_placement`'s keys: (name, type, initial) as `_ensure()` registers them.
const PLACEMENT_KEYS: [(&str, gremlin_core::config::PropertyType, i64); 10] = {
    use gremlin_core::config::PropertyType::{Bool, Int, String as Text};
    [
        ("window-x", Int, 0),
        ("window-y", Int, 0),
        ("window-width", Int, 1400),
        ("window-height", Int, 900),
        ("window-maximized", Bool, 0),
        ("display-panels", Text, 0),
        ("tool-windows", Text, 0),
        ("pane-splits", Text, 0),
        ("tool-rows", Text, 0),
        ("list-appearance", Text, 0),
    ]
};

impl gremlin_ui::window_placement::PlacementBackend for AppPlacement {
    fn ensure(&self) {
        use gremlin_core::config::{PropertyType, Value as V};
        for (name, data_type, initial) in PLACEMENT_KEYS {
            let initial = match data_type {
                PropertyType::Int => V::Int(initial),
                PropertyType::Bool => V::Bool(false),
                _ => V::Text("{}".to_owned()),
            };
            let value = if self.config.exists("global", "internal", name) {
                self.config
                    .value("global", "internal", name)
                    .unwrap_or(initial)
            } else {
                initial
            };
            let props = if data_type == PropertyType::Int {
                serde_json::json!({"min": -100000, "max": 100000})
                    .as_object()
                    .cloned()
                    .unwrap_or_default()
            } else {
                serde_json::Map::new()
            };
            if let Err(error) = self.config.register(
                "global",
                "internal",
                name,
                data_type,
                value,
                "Saved main window placement.",
                props,
                false,
            ) {
                ::log::error!(target: "system", "WindowPlacement: {name} not registered: {error}");
            }
        }
    }

    fn value(&self, key: &str) -> String {
        match self.config.value("global", "internal", key) {
            Ok(value) => main_backend::config_json(&value).to_string(),
            Err(error) => {
                ::log::error!(target: "system", "WindowPlacement: value raised: {error}");
                "null".to_owned()
            }
        }
    }

    fn set(&self, key: &str, json_text: &str) {
        let result = serde_json::from_str::<Value>(json_text)
            .map_err(|e| e.to_string())
            .and_then(|json| {
                let data_type = self
                    .config
                    .data_type("global", "internal", key)
                    .map_err(|e| e.to_string())?;
                main_backend::config_value_of(data_type, &json)
                    .ok_or_else(|| format!("{json_text} does not fit {key}"))
            })
            .and_then(|value| {
                self.config
                    .set("global", "internal", key, value)
                    .map_err(|e| e.to_string())
            });
        if let Err(error) = result {
            ::log::error!(target: "system", "WindowPlacement: set raised: {error}");
        }
    }

    fn main_window_address(&self) -> usize {
        self.main_window.load(std::sync::atomic::Ordering::SeqCst)
    }
}

// ---- Tools (the Auto Mapping Tool dialog) ------------------------------------------------

/// The Tools backend over the app: the settings auto-mapping-tool/mapper, the hub and
/// the mapper (`AutoMappingTool.generate_module_mappings`, `gremlin_core::auto_mapping`) in the
/// slot `mapper_wiring` fills once the runtime is up.
pub(crate) struct AppTools {
    pub config: Arc<Config>,
    pub notices: Arc<dyn NoticeHub>,
    pub mapper: Arc<crate::mapper_wiring::MapperSlot>,
}

impl AppTools {
    fn flag(&self, name: &str) -> bool {
        self.config.exists("auto-mapping-tool", "mapper", name)
            && self
                .config
                .value("auto-mapping-tool", "mapper", name)
                .is_ok_and(|v| gremlin_ui::main_window::py_truthy(&main_backend::config_json(&v)))
    }
}

impl gremlin_ui::tools_window::ToolsBackend for AppTools {
    fn profile_open(&self) -> bool {
        // The program always has a profile open.
        true
    }
    fn run_mapper(
        &self,
        mode: &str,
        sources: &[String],
        dests: &[String],
        overwrite: bool,
        repeat: bool,
        claim_outputs: bool,
        toolbar_mode: &str,
    ) -> Result<String, String> {
        self.mapper.run(
            sources,
            dests,
            &gremlin_core::auto_mapping::Options {
                mode: mode.to_owned(),
                repeat_vjoy_inputs: repeat,
                overwrite_used_inputs: overwrite,
                claim_outputs,
                toolbar_mode: toolbar_mode.to_owned(),
            },
        )
    }
    fn can_undo_run(&self) -> Result<bool, gremlin_core::history::StillWriting> {
        self.mapper.can_undo()
    }
    fn undo_run(&self) -> Result<String, gremlin_ui::tools_window::UndoRefused> {
        self.mapper.undo()
    }
    fn emit_changed(&self) {
        use gremlin_core::notices::{Notice, Origin, Topic};
        for topic in [
            Topic::ProfileChanged,
            Topic::ReloadCurrentInputItem,
            Topic::ConfigChanged,
        ] {
            self.notices.send(Notice::Plain(topic), Origin::Rust);
        }
    }
    fn remember_overwrite(&self) -> bool {
        self.flag("remember-overwrite")
    }
    fn set_overwrite_used(&self, overwrite: bool) {
        if let Err(error) = self.config.set(
            "auto-mapping-tool",
            "mapper",
            "overwrite-used-inputs",
            gremlin_core::config::Value::Bool(overwrite),
        ) {
            ::log::error!(target: "system", "Tools: overwrite-used-inputs not set: {error}");
        }
    }
    fn overwrite_used(&self) -> bool {
        self.flag("overwrite-used-inputs")
    }
}

/// The name the mode pill shows for a device: the user's own name when set, else the
/// profile's (04 S102; `DeviceAliases::display_name`).
fn program_shown_name() -> crate::main_run::ShownName {
    Arc::new(|id, profile_name| {
        crate::device_names::program_aliases()
            .and_then(|aliases| aliases.display_name(id, profile_name).ok())
            .unwrap_or_else(|| profile_name.to_owned())
    })
}

/// What the program does after each Run start and stop: the live device states ask again
/// whether they are locked, and the plugins' windows are told (`profileRunning` changes,
/// PLG-RUNNING; the one owner is the Run's own event, no polling).
fn program_run_watch() -> crate::main_run::RunWatch {
    Arc::new(|| {
        gremlin_ui::input_viewer_model::run_changed(false);
        gremlin_ui::plugins_port::tell(gremlin_ui::plugins_port::PortEvent::RunningChanged);
    })
}

#[cfg(test)]
mod tests;
