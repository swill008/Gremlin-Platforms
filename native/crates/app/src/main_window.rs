// SPDX-License-Identifier: GPL-3.0-only

//! MAIN-HOSTS (J3, feature `qt`): the main window's `backend` and `uiState` over the app's
//! owners. [`build`] makes the open profile's owner ([`ProfileHost`], Python `Backend.__init__`'s
//! `Profile()` and `ProfileRecovery()`), implements the ports `gremlin_ui::backends::main_backend`
//! asks for, and installs the two objects (`main_backend::install`); the shell sets them as the
//! engine's context properties before `Main.qml` loads.
//!
//! What the app does not own yet answers loudly (`TODO (TMP-83)` on the system log, the
//! default value): the Run, the modes and input highlighting (the runtime's Run over the
//! `ProfileHost` is J3 assembly's), History's record of a save (J3-HISTORY), Health's count,
//! the Logical Device and OSC files' reload, the device facts other than the device lists.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use gremlin_core::clock::Clock;
use gremlin_core::config::Config;
use gremlin_core::data_folder::DataFolders;
use gremlin_core::event::InputType;
use gremlin_core::library_profiles::ProfileHistory;
use gremlin_core::notices::NoticeHub;
use gremlin_core::owners::ConfigOwner;
use gremlin_core::recovery::{ProfileRecovery, StdFs};
use gremlin_core::references::IdKey;
use gremlin_core::sync::lock;
use gremlin_ui::backends::main_backend::{
    self, Installed, MainPorts, ProfilePort, ProgramPort, Restored, RunPort, RustFacts,
};
use gremlin_ui::main_window::backend::{InputCommand, SaveIssue};
use gremlin_ui::main_window::device::{
    DeviceFacts, DeviceInfo as FactsInfo, DeviceInputFacts, DeviceRow, DeviceSource, LogicalFacts,
    LogicalInput,
};
use gremlin_ui::main_window::PyError;
use serde_json::Value;

use crate::profile_host::{
    AppProfileFiles, OtherFile, ProfileEnv, ProfileHost, RestoreOutcome, StepFailure,
};
use crate::runtime::devices::{DeviceInfo, DeviceList};

/// What is not built yet: logged once per name, as a loud TODO.
// TEMP (TMP-83): removed at J3 (each owner wired: the Run, History, Health, the stores)
fn todo(what: &str) {
    static SAID: Mutex<Vec<String>> = Mutex::new(Vec::new());
    let mut said = lock(&SAID);
    if !said.iter().any(|s| s == what) {
        said.push(what.to_owned());
        ::log::error!(
            target: "system",
            "TODO (TMP-83): the main window's {what} is not wired to its Rust owner yet (J3)"
        );
    }
}

fn not_built<T>(what: &str) -> Result<T, PyError> {
    todo(what);
    Err(PyError::new(
        "RuntimeError",
        format!("TODO (TMP-83): {what} is not built in the Rust program yet"),
    ))
}

// ---- the open profile ----------------------------------------------------------------

/// What only the rest of the program knows, for the open profile.
struct AppProfileEnv {
    config: Arc<Config>,
}

impl ProfileEnv for AppProfileEnv {
    fn options_macro_delay(&self) -> f64 {
        // `profile.options_macro_delay()`: the setting, else the fallback.
        match self.config.value("action", "macro", "default-delay") {
            Ok(gremlin_core::config::Value::Float(f)) => f,
            Ok(gremlin_core::config::Value::Int(i)) => i as f64,
            _ => 0.05,
        }
    }
    fn save_other(&self, file: OtherFile) -> Result<(), StepFailure> {
        todo(&format!("save of {}", file.label()));
        Ok(())
    }
}

/// History's record of a save: History's app host is not built (J3-HISTORY).
struct NoHistory;

impl ProfileHistory for NoHistory {
    fn record_save(&self, _path: &str, _before: Option<&str>, _text: &str) {
        todo("History record of a save");
    }
}

/// `Backend.__init__`'s profile: a new, clean `Profile()` with its recovery copies.
pub(crate) fn profile_host(
    config: &Arc<Config>,
    folders: &DataFolders,
    notices: Arc<dyn NoticeHub>,
    clock: Arc<dyn Clock>,
) -> Arc<ProfileHost> {
    let cwd = std::env::current_dir()
        .map(|p| p.display().to_string())
        .unwrap_or_default();
    let recent = match config.value("global", "internal", "recent-profiles") {
        Ok(gremlin_core::config::Value::Json(Value::Array(items))) => items
            .iter()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect(),
        _ => Vec::new(),
    };
    let recovery = ProfileRecovery::new(
        PathBuf::from(folders.data_folder()).join("recovery"),
        Box::new(StdFs),
        Arc::clone(&clock),
        &cwd,
    );
    ProfileHost::new(
        Arc::new(AppProfileEnv {
            config: Arc::clone(config),
        }),
        Arc::new(NoHistory),
        Arc::new(AppProfileFiles::new(
            folders.profiles_dir(),
            recent,
            Arc::clone(&clock),
        )),
        notices,
        clock,
        recovery,
        &cwd,
    )
}

struct AppProfile(Arc<ProfileHost>);

fn issue(issue: crate::profile_host::LoadIssue) -> PyError {
    PyError::new(&issue.class, issue.text)
}

impl ProfilePort for AppProfile {
    fn snapshot(&self) -> Result<String, PyError> {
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
    fn looks_unsaved(&self) -> bool {
        self.0.looks_unsaved()
    }
    fn save(&self, path: &str) -> Result<(), SaveIssue> {
        self.0.save(Path::new(path)).map_err(|e| match e {
            crate::profile_host::SaveIssue::Incomplete { message, failed } => {
                SaveIssue::Incomplete { message, failed }
            }
            crate::profile_host::SaveIssue::Failed { class, text } => {
                SaveIssue::Failed(PyError::new(&class, text))
            }
        })
    }
    fn create_pending(&self) {
        self.0.create_pending();
    }
    fn read_pending(&self, path: &str) -> Result<(), PyError> {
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
    fn cant_send_bindings(&self) -> Result<Vec<Value>, PyError> {
        not_built("cant-send check (output.cant_send_bindings)")
    }
    fn binding_device_name(&self, guid: &str) -> String {
        self.0.connected_name(guid).unwrap_or_default()
    }
    fn unfinished_actions(&self) -> Result<Vec<String>, PyError> {
        Ok(self.0.unfinished_actions())
    }
}

// ---- the Run (not wired yet) -----------------------------------------------------------

/// The Run, the modes and input highlighting: the runtime's Run is not over the
/// `ProfileHost` yet (J3 assembly). Nothing runs; the modes are the open profile's.
// TEMP (TMP-83): removed at J3 (the runtime's Run and mode manager wired)
struct NoRun {
    profile: Arc<ProfileHost>,
    held: Mutex<Vec<String>>,
}

impl RunPort for NoRun {
    fn is_running(&self) -> bool {
        false
    }
    fn paused(&self) -> bool {
        false
    }
    fn current_mode(&self) -> String {
        todo("mode manager");
        self.profile
            .mode_names()
            .into_iter()
            .next()
            .unwrap_or_else(|| "Default".to_owned())
    }
    fn reset_modes(&self) -> String {
        self.current_mode()
    }
    fn input_is_running(&self) -> bool {
        false
    }
    fn input_is_inline(&self) -> bool {
        false
    }
    fn input_call(&self, _command: &InputCommand) -> Result<(), PyError> {
        not_built("Run (input thread)")
    }
    fn run_direct(&self, _command: &InputCommand) -> Result<(), PyError> {
        not_built("Run")
    }
    fn hold_highlight(&self, holder: &str) {
        let mut held = lock(&self.held);
        if !held.iter().any(|h| h == holder) {
            held.push(holder.to_owned());
        }
    }
    fn release_highlight(&self, holder: &str) {
        lock(&self.held).retain(|h| h != holder);
    }
    fn suspend_highlight(&self) -> bool {
        !lock(&self.held).is_empty()
    }
    fn devices_switching(&self) -> bool {
        false
    }
    fn should_process(&self) -> bool {
        todo("input highlight's significance check");
        false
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
    script_path: Mutex<Vec<String>>,
    restart_on_exit: Arc<std::sync::atomic::AtomicBool>,
}

impl ProgramPort for AppProgram {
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
    fn executable(&self) -> String {
        self.exe.clone()
    }
    fn profile_regex(&self, path: &str) -> Option<String> {
        gremlin_core::config::get_profile_with_regex(&self.config, path)
            .ok()
            .flatten()
    }
    fn health_broken_count(&self) -> i32 {
        todo("Health count");
        0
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
        gremlin_ui_shim::app_ffi::app_shim::open_local_folder(folder);
    }
    fn set_restart_on_exit(&self, restart: bool) {
        self.restart_on_exit
            .store(restart, std::sync::atomic::Ordering::SeqCst);
    }
    fn refresh_audio(&self) {
        todo("audio player refresh");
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
        todo("profile change's scripts step (user_script.forget_other_scripts)");
    }
    fn logical_unsaved(&self) -> bool {
        false
    }
    fn osc_unsaved(&self) -> bool {
        false
    }
    fn reload_logical_device(&self) -> Vec<String> {
        todo("Logical Device file reload");
        Vec::new()
    }
    fn reload_osc_device(&self) -> Vec<String> {
        todo("OSC file reload");
        Vec::new()
    }
    fn discard_pending_layouts(&self) {
        todo("Device Bindings layouts' discard");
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
}

impl DeviceSource for AppDevices {
    fn input_devices(&self) -> Result<Vec<DeviceRow>, PyError> {
        // `input_devices`: the physical devices and the vJoy devices the open profile marks as
        // inputs; a new profile marks none.
        todo("vJoy as input (profile settings)");
        Ok(self.list.physical_devices().iter().map(row).collect())
    }
    fn physical_devices(&self) -> Result<Vec<DeviceRow>, PyError> {
        Ok(self.list.physical_devices().iter().map(row).collect())
    }
    fn vjoy_devices(&self) -> Result<Vec<DeviceRow>, PyError> {
        Ok(self.list.vjoy_devices().iter().map(row).collect())
    }
    fn joystick_devices(&self) -> Result<Vec<DeviceRow>, PyError> {
        Ok(self.list.joystick_devices().iter().map(row).collect())
    }
    fn information_devices(&self) -> Result<Vec<(DeviceRow, String)>, PyError> {
        Ok(self
            .list
            .information_devices()
            .iter()
            .map(|(d, note)| (row(d), (*note).to_owned()))
            .collect())
    }
    fn shown_name(&self, guid: &str) -> Result<String, PyError> {
        let key = gremlin_core::modules::guid_key(guid);
        let found = self
            .list
            .joystick_devices()
            .into_iter()
            .find(|d| gremlin_core::modules::guid_key(&d.guid) == key);
        Ok(match found {
            Some(d) if d.is_virtual() && d.vjoy_id > 0 => format!("{} {}", d.name, d.vjoy_id),
            Some(d) => d.name,
            None => {
                todo("unplugged device names");
                String::new()
            }
        })
    }
}

/// The identifier and device facts the Rust owners do not give yet.
// TEMP (TMP-83): removed at J3 (input labels, OSC labels, the device database)
struct NoFacts;

impl DeviceFacts for NoFacts {
    fn osc_label(&self, _: InputType, _: i64) -> Result<String, PyError> {
        not_built("OSC input labels")
    }
    fn shown_name(&self, _: &str) -> Result<String, PyError> {
        not_built("device names (aliases)")
    }
    fn input_label(&self, _: InputType, _: &IdKey, _: &str) -> Result<String, PyError> {
        not_built("input labels")
    }
    fn device_info(&self, _: &str) -> Result<FactsInfo, PyError> {
        not_built("device facts (hardware.device_info)")
    }
    fn load_mapping(&self, _: &str) -> Result<(), PyError> {
        not_built("device database mapping")
    }
}

impl DeviceInputFacts for NoFacts {
    fn mapped_input_label(&self, _: InputType, _: i64, _: &str) -> Result<String, PyError> {
        not_built("mapped input labels")
    }
    fn input_description(
        &self,
        _: &str,
        _: InputType,
        _: i64,
        _: &str,
    ) -> Result<Option<String>, PyError> {
        not_built("input descriptions")
    }
}

impl LogicalFacts for NoFacts {
    fn label_count(&self, _: &[InputType]) -> usize {
        todo("Logical Device inputs");
        0
    }
    fn inputs_of_type(&self, _: &[InputType]) -> Vec<LogicalInput> {
        todo("Logical Device inputs");
        Vec::new()
    }
    fn device_guid(&self) -> String {
        gremlin_core::event::UUID_LOGICAL_DEVICE.to_owned()
    }
}

// ---- install ---------------------------------------------------------------------------

/// What the shell gives [`build`].
pub(crate) struct Inputs<'a> {
    pub config: &'a Arc<Config>,
    pub folders: &'a DataFolders,
    pub notices: Arc<dyn NoticeHub>,
    pub clock: Arc<dyn Clock>,
    pub devices: Option<&'a Arc<DeviceList>>,
    pub version: String,
    pub exe: &'a Path,
    pub root: &'a Path,
}

/// The main window's objects and the owners behind them.
pub(crate) struct MainWindow {
    pub installed: Installed,
    pub profile: Arc<ProfileHost>,
    pub restart_on_exit: Arc<std::sync::atomic::AtomicBool>,
}

/// Makes the open profile's owner and installs `backend` and `uiState` (main thread).
pub(crate) fn build(inputs: Inputs<'_>) -> MainWindow {
    let profile = profile_host(
        inputs.config,
        inputs.folders,
        Arc::clone(&inputs.notices),
        Arc::clone(&inputs.clock),
    );
    profile.start_recovery_timer();
    let source: Arc<dyn DeviceSource + Send + Sync> = match inputs.devices {
        Some(list) => Arc::new(AppDevices {
            list: Arc::clone(list),
        }),
        None => Arc::new(NoDevices),
    };
    let no_facts = Arc::new(NoFacts);
    let restart_on_exit = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let ports = MainPorts {
        profile: Arc::new(AppProfile(Arc::clone(&profile))),
        run: Arc::new(NoRun {
            profile: Arc::clone(&profile),
            held: Mutex::new(Vec::new()),
        }),
        program: Arc::new(AppProgram {
            version: inputs.version,
            exe: inputs.exe.display().to_string(),
            root: inputs.root.to_path_buf(),
            data_folder: inputs.folders.data_folder(),
            profiles_dir: inputs.folders.profiles_dir(),
            scripts_dir: inputs.folders.scripts_dir(),
            config: Arc::clone(inputs.config),
            script_path: Mutex::new(Vec::new()),
            restart_on_exit: Arc::clone(&restart_on_exit),
        }),
        config: Arc::clone(inputs.config) as Arc<dyn ConfigOwner>,
        notices: inputs.notices,
        facts: Arc::new(RustFacts {
            identifier: Arc::clone(&no_facts) as _,
            device: Arc::clone(&no_facts) as _,
            source,
            logical: no_facts,
            clock: inputs.clock,
        }),
    };
    let installed = main_backend::install(ports, 0);
    // The pages' edit lock (06 S13) follows the Backend's `activityChanged`. The Run is not
    // wired yet, so its scope never runs: nothing is locked.
    // TEMP (TMP-83): removed at J3 (the runtime's Run gives its RunScope)
    let owner = installed.backend;
    gremlin_ui::backends::edit_lock::install(Arc::new(
        gremlin_ui::backends::edit_lock::RustEditLockBackend::new(
            gremlin_core::run_scope::RunScope::new(),
            Arc::new(move || owner),
        ),
    ));
    MainWindow {
        installed,
        profile,
        restart_on_exit,
    }
}

/// No device list (the scan failed: `MainFailure.qml` shows instead).
struct NoDevices;

impl DeviceSource for NoDevices {
    fn input_devices(&self) -> Result<Vec<DeviceRow>, PyError> {
        Ok(Vec::new())
    }
    fn physical_devices(&self) -> Result<Vec<DeviceRow>, PyError> {
        Ok(Vec::new())
    }
    fn vjoy_devices(&self) -> Result<Vec<DeviceRow>, PyError> {
        Ok(Vec::new())
    }
    fn joystick_devices(&self) -> Result<Vec<DeviceRow>, PyError> {
        Ok(Vec::new())
    }
    fn information_devices(&self) -> Result<Vec<(DeviceRow, String)>, PyError> {
        Ok(Vec::new())
    }
    fn shown_name(&self, _: &str) -> Result<String, PyError> {
        Ok(String::new())
    }
}

// ---- the program's QML types (Gremlin.UI, Gremlin.Device, Gremlin.Config) -------------

/// The setting global/internal/last-folders (`folder_memory.ensure()`: registered with what it
/// holds, a dictionary of kind to folder).
struct AppFolders {
    config: Arc<Config>,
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
}

/// `input_tester_link`: the tester next to the program (installed), or the dev build in
/// `dist\Gremlin Input Tester\` of the program folder. Starting it is not built yet.
struct AppTester {
    exe: PathBuf,
    root: PathBuf,
}

/// `TESTER_EXE`, `TESTER_FOLDER`.
const TESTER_EXE: &str = "Gremlin Input Tester.exe";
const TESTER_FOLDER: &str = "Gremlin Input Tester";

impl AppTester {
    fn tester_path(&self) -> Option<PathBuf> {
        let installed = self.exe.parent().map(|p| p.join(TESTER_EXE));
        let dev = self.root.join("dist").join(TESTER_FOLDER).join(TESTER_EXE);
        installed.into_iter().chain([dev]).find(|p| p.is_file())
    }
}

impl gremlin_ui::program_types::TesterLink for AppTester {
    fn built(&self) -> bool {
        self.tester_path().is_some()
    }
    fn launch(&self) -> String {
        if self.tester_path().is_none() {
            // `NOT_BUILT`.
            return "The Input Tester isn't built. From the program folder run: \
                    python tools/build_input_tester.py"
                .to_owned();
        }
        todo("Input Tester start (input_tester_link.launch)");
        "TODO (TMP-83): starting the Input Tester is not built in the Rust program yet".to_owned()
    }
}

/// The `whatsNew` context property: the "Updated" banner and What's New window's model
/// (`rust_install.new_whats_new_model`), over the settings, the running version and the
/// `release-notes` folder; made before the Update model records the running version (01 S121).
/// The `QObject*` address (parentless, the program's for its life).
pub(crate) fn whats_new_model(config: &Arc<Config>, version: &str, root: &Path) -> usize {
    use gremlin_ui::backends::whats_new::{RustWhatsNewBackend, SystemLogLines};
    RustWhatsNewBackend::new(
        Arc::clone(config) as Arc<dyn ConfigOwner>,
        version,
        root.join("release-notes"),
        Arc::new(SystemLogLines),
    )
    .new_model_address()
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

/// The `devicePhotoMaker` context property (`rust_install.new_device_photo_maker`): the maker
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
    exe: &Path,
    root: &Path,
) {
    // The `Gremlin.Profile` models follow the program's notices for the program's life (the
    // hub closes at quit, S13). Their port over the open profile is not built yet: they
    // show empty lists until it is (TMP-83).
    todo("Gremlin.Profile models' port (profile_qml::install)");
    // Home's status cards and Configure Module (`module_model::set_backend`): no Rust
    // `ModulesBackend` yet; the models show nothing until it is built.
    todo("Home status cards' backend (module_model::ModulesBackend)");
    let _ = gremlin_ui::profile_qml_model::install_notices(&notices);
    gremlin_ui::tools_window::set_backend(Arc::new(AppTools {
        config: Arc::clone(config),
        notices: Arc::clone(&notices),
    }));
    gremlin_ui::window_placement::set_backend(Arc::new(AppPlacement {
        config: Arc::clone(config),
        main_window: Arc::clone(main_window),
    }));
    gremlin_ui::program_types::install(gremlin_ui::program_types::Hosts {
        folders: Arc::new(AppFolders {
            config: Arc::clone(config),
        }),
        tester: Arc::new(AppTester {
            exe: exe.to_path_buf(),
            root: root.to_path_buf(),
        }),
        notices,
    });
}

// ---- WindowPlacement ---------------------------------------------------------------------

/// `gremlin.ui.window_placement`'s settings (global/internal) and the main window, for the
/// Rust `WindowPlacement` (`rust_install._PlacementBackend`).
pub(crate) struct AppPlacement {
    pub config: Arc<Config>,
    /// The main window's address once `Main.qml` is up (Python's `app.main_window`).
    pub main_window: Arc<std::sync::atomic::AtomicUsize>,
}

/// `window_placement`'s keys: (name, type, initial) as `_ensure()` registers them.
const PLACEMENT_KEYS: [(&str, gremlin_core::config::PropertyType, i64); 12] = {
    use gremlin_core::config::PropertyType::{Bool, Int, String as Text};
    [
        ("window-x", Int, 0),
        ("window-y", Int, 0),
        ("window-width", Int, 1400),
        ("window-height", Int, 900),
        ("window-maximized", Bool, 0),
        ("display-panels", Text, 0),
        ("close-pane-after-ok", Bool, 0),
        ("action-pane-width", Int, 560),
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

/// `rust_install._ToolsBackend` over the app: the settings auto-mapping-tool/mapper and the
/// hub. The mapper itself (`AutoMappingTool.generate_module_mappings`) is not ported.
pub(crate) struct AppTools {
    pub config: Arc<Config>,
    pub notices: Arc<dyn NoticeHub>,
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
        // `shared_state.current_profile is not None`: the program always has one open.
        true
    }
    fn run_mapper(
        &self,
        _mode: &str,
        _sources: &[String],
        _dests: &[String],
        _overwrite: bool,
        _repeat: bool,
        _claim_outputs: bool,
        _toolbar_mode: &str,
    ) -> Result<String, String> {
        todo("Auto Mapping Tool's mapper (generate_module_mappings)");
        Err(
            "RuntimeError: TODO (TMP-83): the Auto Mapping Tool's mapper is not built in \
             the Rust program yet"
                .to_owned(),
        )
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
