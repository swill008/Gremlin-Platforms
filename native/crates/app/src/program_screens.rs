// SPDX-License-Identifier: GPL-3.0-only

//! Feature `qt`: the screens that need the program's History and Library owners, and the
//! two small ones that need only the engine: History, Device Library, Export / Import Device,
//! What's New and the pages' edit lock. Each `install_*` is one block of
//! `shell/program.rs`'s `install_screens`.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Weak};

use gremlin_core::burst::{Job, Turns};
use gremlin_core::clock::Clock;
use gremlin_core::config::Config;
use gremlin_core::data_folder::DataFolders;
use gremlin_core::device_aliases::DeviceAliases;
use gremlin_core::device_database::DeviceDatabase;
use gremlin_core::notices::MainThread;
use gremlin_core::notices::{Delivery, Notice, NoticeHub, Origin, Topic};
use gremlin_core::owners::{ConfigOwner, OscFilesOwner};
use gremlin_core::pairing::Pairing;
use gremlin_core::usages::UsageFacts;
use gremlin_ui::backends::edit_lock::{self, EditLockBackend};
use gremlin_ui::backends::whats_new::{RustWhatsNewBackend, SystemLogLines};
use gremlin_ui::backends::{device_library, device_map_pairing, device_pack, history};
use gremlin_ui::main_thread_qt::{self, QtMainThread};

use crate::alias_port::AppAliasPort;
use crate::device_names::{self, AppInputNames};
use crate::library_wiring::{self, LibraryParts, ProgramLibrary};
use crate::profile_host::ProfileHost;
use crate::program_history;
use crate::program_owners::{self, OwnerInputs, ProgramOwners};
use crate::runtime::Runtime;
use crate::test_mode::Engine;
use crate::viewer_owners::{self, AppViewerOwners};
use crate::viewer_world::ProgramViewerWorld;
use crate::xbox_wiring::{Desktop, QuietDesktop, RealDesktop};

/// The burst notice's event loop over Qt (`main_thread_qt`): the device names' owner sends its
/// notice on the main thread at the loop's next turn.
pub(crate) struct QtTurns;

impl Turns for QtTurns {
    fn has_app(&self) -> bool {
        !gremlin_ui_shim::app_ffi::app_shim::app_platform_name().is_empty()
    }

    fn is_main(&self) -> bool {
        QtMainThread.is_main()
    }

    fn next_turn(&self, job: Job) {
        main_thread_qt::next_turn(job);
    }

    fn to_main(&self, job: Job) {
        QtMainThread.post(job);
    }
}

/// What the program's device names are made of.
pub(crate) struct DeviceNames {
    /// The user's names for devices (`device_aliases`).
    pub(crate) aliases: Arc<DeviceAliases>,
    /// The names a known stick gives its inputs.
    pub(crate) inputs: Arc<AppInputNames>,
}

/// The device database (`device_db.json` beside the program, read once), the device names'
/// owner over the settings, the device list and the module store, and the input names the
/// screens show. The device list's forget step and the open profile's names are given to the
/// list's env; every device scan and the start-up scan go to `DeviceAliases::scanned`.
pub(crate) fn install_device_names(
    runtime: &Runtime,
    config: &Arc<Config>,
    notices: &Arc<dyn NoticeHub>,
    profile: &Arc<ProfileHost>,
    root: &Path,
) -> Option<DeviceNames> {
    let (engine, devices, store, env) = (
        runtime.engine()?,
        runtime.devices()?,
        runtime.store_host()?,
        runtime.device_env()?,
    );
    let database = Arc::new(DeviceDatabase::load_file(&root.join("device_db.json")));
    let inputs = AppInputNames::new(database, Arc::clone(devices) as _, Arc::clone(config));
    device_names::set_program(Arc::clone(&inputs));
    let port = AppAliasPort::new(
        Arc::clone(config),
        Arc::clone(devices) as _,
        Arc::clone(store) as _,
    );
    let aliases = DeviceAliases::new(port, Arc::clone(notices), Arc::new(QtTurns));
    device_names::set_program_aliases(Arc::clone(&aliases));
    ProfileHost::set_device_hooks(env, Arc::downgrade(profile), Some(Arc::downgrade(&aliases)));
    // The notice starts here (main thread): it follows the settings from now on.
    if let Err(error) = aliases.watch() {
        ::log::error!(target: "system", "Device names: the notice did not start: {error}");
    }
    // The scanned notice, after the start-up scan (already done) and after every later one.
    let scanned = Arc::downgrade(&aliases);
    let scan = move || {
        if let Some(aliases) = scanned.upgrade() {
            if let Err(error) = aliases.scanned() {
                ::log::error!(target: "system", "Device names: a scan raised: {error}");
            }
        }
    };
    scan();
    engine.follow_device_changes(Arc::new(scan));
    Some(DeviceNames { aliases, inputs })
}

/// What the settings hand to the layers above: the activity trace
/// (Live Log Reader), the names Options shows (History's titles) and the History the changed
/// settings are recorded in (`Config::use_hooks`).
pub(crate) fn install_config_hooks(runtime: &Runtime, config: &Arc<Config>) {
    let (Some(activity), Some(history)) = (runtime.activity(), runtime.history()) else {
        return;
    };
    let activity = Arc::clone(activity);
    config.use_hooks(
        Some(Arc::new(move |action, window, function, path, result| {
            activity.push(gremlin_core::activity_log::line(
                action, window, function, path, result,
            ));
        })),
        Some(Arc::new(|name, key| {
            gremlin_ui::backends::options_window::layout::entry_title(name, key)
        })),
        Some(Arc::clone(&history.history)),
    );
}

/// The program's one Logical Device rows, OSC rows and key tables, over the open profile
/// (`program_owners::build`, main thread): kept for the screens and the main window's ports.
pub(crate) fn install_owners(
    runtime: &Runtime,
    notices: &Arc<dyn NoticeHub>,
    profile: &Arc<ProfileHost>,
) -> Option<Arc<ProgramOwners>> {
    let owners = Arc::new(program_owners::build(
        runtime,
        OwnerInputs {
            notices: Arc::clone(notices),
            turns: Arc::new(QtTurns),
            profile: Arc::clone(profile) as _,
            host: Arc::new(gremlin_os_win::osc_discovery::mdns::SystemHost),
        },
    )?);
    program_owners::set_program(Arc::clone(&owners));
    Some(owners)
}

/// Quit: the Logical Device's notice stops listening.
pub(crate) fn close_owners() {
    // The action editors read the owners: they stop first.
    crate::editor_install::close();
    gremlin_ui::profile_qml::uninstall();
    if let Some(owners) = program_owners::program() {
        owners.close();
    }
}

/// Where the Home cards' and Configure Module's models hear the page's notices (class 0 Home,
/// 1 Configure Module's list, 2 the module file watch).
struct ModelNotices;

impl gremlin_ui::backends::modules::ModulesSink for ModelNotices {
    fn notice(&self, class: i32, kind: &str) {
        gremlin_ui::module_model::notice(class, kind, "", "", 0.0, false);
    }
}

/// The Device Mapping Editor's `HardwareProfile` host and what follows its notices (TMP-319
/// ends here): the Rust host over the program's module store, the pictures Qt makes and the
/// program's `HardwareWorld`. Home's cards ask it for their photos. None when a part of the
/// program is missing (the start has failed).
#[allow(clippy::too_many_arguments, reason = "the owners the editor reads")]
pub(crate) fn install_hardware(
    runtime: &Runtime,
    notices: &Arc<dyn NoticeHub>,
    profile: &Arc<ProfileHost>,
    owners: &Arc<ProgramOwners>,
    clock: &Arc<dyn Clock>,
    folders: &DataFolders,
    install_root: &Path,
    test_mode: bool,
) -> Option<Arc<gremlin_ui::backends::hardware_host::RustHardwareHost>> {
    use gremlin_ui::backends::hardware_host::{self, QtPictures, RustHardwareHost};
    let (owner, env) = runtime.pictures()?;
    let world = crate::hardware_world::ProgramHardwareWorld::new(
        runtime.engine()?,
        Arc::clone(profile),
        Arc::clone(owners),
        Arc::clone(notices),
        Arc::clone(clock),
        install_root,
        folders.export_dir(),
        test_mode,
    );
    let host = Arc::new(RustHardwareHost::new(
        owner,
        env,
        Arc::clone(clock),
        Arc::new(world),
        Arc::new(QtPictures),
    ));
    hardware_host::install(Arc::clone(&host));
    // The hub's `bindingsChanged` and `configChanged` reach the editor's models.
    crate::hardware_world::follow_notices(notices);
    Some(host)
}

/// Home's cards, Configure Module and the module file watch (the modules install):
/// the Rust `ModulesBackend` over the program's owners, following the program's notices and the
/// device changes.
#[allow(clippy::too_many_arguments, reason = "the owners the cards read")]
pub(crate) fn install_modules(
    runtime: &Runtime,
    config: &Arc<Config>,
    notices: &Arc<dyn NoticeHub>,
    profile: &Arc<ProfileHost>,
    names: &DeviceNames,
    owners: &Arc<ProgramOwners>,
    hardware: Arc<gremlin_ui::backends::hardware_host::RustHardwareHost>,
    clock: &Arc<dyn Clock>,
    user_folder: &Path,
    library: Option<&ProgramLibrary>,
) -> bool {
    use gremlin_ui::backends::modules::{self, ModulesSink, RustModulesBackend};
    let (Some(engine), Some(devices), Some(store), Some(activity)) = (
        runtime.engine(),
        runtime.devices(),
        runtime.store_host(),
        runtime.activity(),
    ) else {
        return false;
    };
    let world = crate::modules_world::ProgramModulesWorld::new(
        engine,
        Arc::clone(devices),
        Arc::clone(profile),
        Arc::clone(&names.aliases),
        Arc::clone(owners),
        Arc::clone(notices),
        Arc::clone(activity),
        hardware,
        user_folder.to_path_buf(),
        crate::modules_world::Seams {
            // The divider is kept in the program's settings (`pane-splits`), as the HidHide
            // window's is.
            splits: Arc::new(gremlin_ui::backends::hidhide::PlacementSplits(Arc::new(
                gremlin_ui::window_placement::BackendStore(Arc::new(
                    crate::main_window::AppPlacement {
                        config: Arc::clone(config),
                        main_window: Arc::default(),
                    },
                )),
            ))),
            typing: Arc::new(gremlin_ui::module_model::typing_in_a_text_box),
        },
    );
    // Import from, Undo import, Delete Device, Delete File and Start Fresh (GAP-IMPORT): the
    // module store, the Device Library's automatic copy and History.
    let world = match (library, runtime.history()) {
        (Some(library), Some(history)) => world.with_store(
            crate::modules_world::store_calls::StoreParts::new(
                Arc::clone(&library.store),
                Arc::clone(&library.host),
                Arc::clone(&history.history),
            )
            .sharing_import_undo(device_pack::PackOwners::import_undo(&*library.pack_owners)),
        ),
        _ => world,
    }
    .with_held(runtime.held().clone());
    // Live presses (03 S41): Home from the module feed, Configure Module's list from the
    // program bus's raw streams, each queued to the models' thread (the modules feed).
    let deliver: crate::modules_feed::Deliver = Arc::new(|class, kind, a, b, n| {
        gremlin_ui::module_model::notice(class, kind, a, b, n, true);
    });
    world.hold_feed(crate::modules_feed::follow(
        engine,
        &engine.program_bus(),
        &deliver,
    ));
    let backend = Arc::new(RustModulesBackend::new(
        Arc::clone(store) as Arc<dyn gremlin_core::module_pictures::ModulePicturesOwner>,
        Arc::clone(config) as Arc<dyn ConfigOwner>,
        Arc::new(world),
        Arc::clone(clock),
    ));
    modules::install(backend);
    let sink: Arc<dyn ModulesSink> = Arc::new(ModelNotices);
    // The subscriptions live as long as the hub (the program).
    let _ = RustModulesBackend::follow(&**notices, Arc::clone(&sink));
    // A device came or went: the cards and the list read the devices again.
    engine.follow_device_changes(Arc::new(move || {
        sink.notice(0, "devices");
        sink.notice(1, "devices");
    }));
    true
}

/// What the History, Library and Export / Import Device installs are given.
pub(crate) struct HistoryLibraryParts<'a> {
    pub(crate) runtime: &'a Runtime,
    pub(crate) config: &'a Arc<Config>,
    pub(crate) notices: &'a Arc<dyn NoticeHub>,
    pub(crate) folders: &'a DataFolders,
    pub(crate) clock: &'a Arc<dyn Clock>,
    /// The program's one open profile.
    pub(crate) profile: Arc<ProfileHost>,
    /// The device names' owner.
    pub(crate) aliases: Arc<DeviceAliases>,
    /// The program's Logical Device and OSC rows.
    pub(crate) owners: Arc<ProgramOwners>,
    /// The program's own folder (pictures it ships).
    pub(crate) install_root: &'a Path,
    pub(crate) version: &'a str,
    /// The modules folder the module store was built over.
    pub(crate) modules: PathBuf,
    pub(crate) test_mode: bool,
}

/// History (Tools > History), the Device Library window's owners and Export / Import Device:
/// builds the Library over the program's module store and History, gives History's host the
/// owners a restore goes to, installs the three backends. None when a part of the program is
/// missing (the start has failed).
pub(crate) fn install_history_library(parts: HistoryLibraryParts<'_>) -> Option<ProgramLibrary> {
    let runtime = parts.runtime;
    let (engine, devices, history, store_host, activity) = (
        runtime.engine()?,
        runtime.devices()?,
        runtime.history()?,
        runtime.store_host()?,
        runtime.activity()?,
    );
    let desktop: Arc<dyn Desktop> = if parts.test_mode {
        Arc::new(QuietDesktop)
    } else {
        Arc::new(RealDesktop)
    };
    let library = library_wiring::build(LibraryParts {
        engine,
        devices: Arc::clone(devices),
        profile: Arc::clone(&parts.profile),
        store_host: Arc::clone(store_host),
        history,
        notices: Arc::clone(parts.notices),
        activity: Arc::clone(activity),
        record: parts.profile.record(),
        desktop,
        clock: Arc::clone(parts.clock),
        aliases: parts.aliases,
        owners: parts.owners,
        osc_files: Arc::clone(runtime.osc_files()?) as Arc<dyn OscFilesOwner>,
        config: parts.config,
        folders: parts.folders,
        install_root: parts.install_root.to_path_buf(),
        version: parts.version.to_owned(),
        modules: parts.modules,
    });
    program_history::bind(
        history,
        Arc::clone(parts.config) as Arc<dyn ConfigOwner>,
        parts.profile,
        Arc::clone(&library.host),
        Arc::clone(store_host),
    );
    // Tools > History: the window's backend, the models read again after each write.
    history::install(Arc::clone(&history.history));
    // The Device Library models: History's Clear empties each model's Undo steps. The models
    // are made over `library.library_owners` by the window's model factory.
    device_library::install(&history.history);
    // Export / Import Device.
    device_pack::install(Arc::clone(&library.pack_owners) as Arc<dyn device_pack::PackOwners>);
    Some(library)
}

/// An open Device Library reads the Library again when a device's shown name changes and when
/// a module file changes (a Delete Device from Home, a new device folder; gripe 36: a Library
/// left open kept showing a deleted device), and, bundled to one read per 300 ms, when the
/// open profile or the bindings change (10 S82: "edited since saved" follows every change).
/// `refresh` runs on any thread.
fn follow_library_changes(
    notices: &Arc<dyn NoticeHub>,
    refresh: Arc<dyn Fn() + Send + Sync>,
    forget_readings: Arc<dyn Fn() + Send + Sync>,
) {
    // What the Library's readings say in words of live facts (vJoy module names, control
    // names, an unclaimed output) follows these notices; there is none for the vJoy list.
    for topic in [
        Topic::DeviceNamesChanged,
        Topic::ModuleFilesChanged,
        Topic::XboxPadsChanged,
    ] {
        let (refresh, forget) = (Arc::clone(&refresh), Arc::clone(&forget_readings));
        notices.subscribe(
            topic,
            Delivery::Direct,
            Arc::new(move |_| {
                forget();
                refresh();
            }),
        );
    }
    let bundled = crate::library_host::bundled(gremlin_core::clock::program(), refresh);
    for topic in [Topic::ProfileChanged, Topic::BindingsChanged] {
        let bundled = Arc::clone(&bundled);
        notices.subscribe(topic, Delivery::Direct, Arc::new(move |_| bundled()));
    }
}

/// The Device Library window's model, the `deviceLibrary` context property: one model over the
/// Library's owners. It reads the Library again when a device's shown name changes and when a
/// device comes or goes, and says its Undo steps are empty after History's Clear
/// (`device_library::install`).
pub(crate) fn install_library_model(
    engine_address: usize,
    runtime: &Runtime,
    notices: &Arc<dyn NoticeHub>,
    library: &ProgramLibrary,
) -> bool {
    let owners = Arc::clone(&library.library_owners) as Arc<dyn device_library::LibraryOwners>;
    // 10 section 6: inside the model's changes (on this, the Qt thread) a saved profile's file
    // work runs on a program thread while this thread turns the event loop without user input.
    gremlin_core::library_profiles::set_pump(Some(Arc::new(
        gremlin_ui_shim::app_ffi::app_shim::app_events_turn,
    )));
    let model = device_library::new_model(owners);
    follow_library_changes(
        notices,
        Arc::new(gremlin_ui::device_library_model::refresh_all),
        {
            let owners = Arc::clone(&library.library_owners);
            Arc::new(move || owners.forget_readings())
        },
    );
    if let Some(engine) = runtime.engine() {
        engine.follow_device_changes(Arc::new(gremlin_ui::device_library_model::refresh_all));
    }
    gremlin_ui_shim::set_context_property(engine_address, "deviceLibrary", model)
}

/// The Update window's model, the `updater` context property:
/// made after What's New, because it records the running version (01 S121). Its backend is
/// WIRE-4's (`tool_hosts`): in test mode no request leaves and no page opens. The model's
/// address, for the start's update check (`UpdateModel.startup`).
pub(crate) fn install_updater_model(engine_address: usize) -> Option<usize> {
    let model = gremlin_ui::update_model::new_address();
    gremlin_ui_shim::set_context_property(engine_address, "updater", model).then_some(model)
}

/// The viewer's lists' facts, one snapshot per build (`Engine::build_facts`): the joysticks and
/// the vJoy devices are listed at most once for the build. With the engine gone (quitting), the
/// program's facts that answer "nothing".
fn viewer_build_facts(engine: &Arc<Engine>) -> viewer_owners::FactsForBuild {
    let weak = Arc::downgrade(engine);
    let quitting = engine.program_facts();
    Arc::new(
        move |f: &mut dyn FnMut(&dyn UsageFacts)| match weak.upgrade() {
            Some(engine) => f(&engine.build_facts()),
            None => f(&*quitting),
        },
    )
}

/// The vJoy Viewer's and the Device Mapping Editor's lists: `AppViewerOwners` over the
/// program's owners, installed as the Viewer's backend (TMP-240 closed).
pub(crate) fn install_viewer(
    runtime: &Runtime,
    notices: &Arc<dyn NoticeHub>,
    profile: &Arc<ProfileHost>,
    names: &DeviceNames,
    owners: &ProgramOwners,
    modules: &Path,
) -> Option<Arc<gremlin_ui::backends::viewer::RustViewerBackend>> {
    let (engine, devices, store) = (runtime.engine()?, runtime.devices()?, runtime.store_host()?);
    let weak = Arc::downgrade(engine);
    let context: crate::store_env::Devices = Arc::new(move || {
        weak.upgrade()
            .map(|e| e.device_context())
            .unwrap_or_default()
    });
    let world = Arc::new(ProgramViewerWorld::new(
        Arc::clone(&names.aliases),
        Arc::clone(devices),
        Arc::clone(&names.inputs),
        Arc::clone(&owners.osc),
        engine,
    ));
    let owners = AppViewerOwners::new(
        Arc::clone(devices),
        modules.to_path_buf(),
        context,
        Arc::clone(store),
        engine.output_module(),
        engine.vjoy_devices(),
        Arc::clone(profile),
        viewer_build_facts(engine),
        world,
    )
    .with_history(runtime.history().map(|h| Arc::clone(&h.history)));
    let backend = viewer_owners::install_program(Arc::new(owners));
    // The input module runtime's event to the live device states (`viewer_live_forward`): the Device
    // Bindings page's rows tint from them (05 S131). From the input thread, so queued.
    engine.follow_module_events(Arc::new(|event: &gremlin_core::event::Event| {
        let feed = viewer_live_args(event);
        gremlin_ui::input_viewer_model::live_event(
            &feed.device_key,
            &feed.device_uuid,
            feed.kind,
            feed.identifier,
            ("int", 0.0, ""),
            feed.value,
            feed.pressed,
            feed.hat,
            true,
        );
    }));
    // the input module runtime's event to the vJoy Viewer's cards (the live forward).
    engine.follow_module_events(Arc::new(|event: &gremlin_core::event::Event| {
        let feed = viewer_card_args(event);
        gremlin_ui::input_viewer_model::event(
            &feed.device_key,
            feed.kind,
            feed.identifier,
            feed.value,
            feed.pressed,
            feed.hat,
            feed.hat_a,
            feed.hat_b,
            true,
        );
    }));
    // The notices the Viewer's models read again on (`install_viewer`'s connections).
    follow_viewer_notices(notices, Arc::new(gremlin_ui::input_viewer_model::notice));
    // 3: a device came or went.
    engine.follow_device_changes(Arc::new(|| gremlin_ui::input_viewer_model::notice(3)));
    Some(backend)
}

/// The hub's notices the Viewer's models follow, as the number `input_viewer_model::notice`
/// takes: 0 bindings, 1 config, 2 device names, 5 profile, 6 an input item. Direct: the model's
/// own slot queues a call from another thread.
pub(crate) fn follow_viewer_notices(
    notices: &Arc<dyn NoticeHub>,
    tell: Arc<dyn Fn(i32) + Send + Sync>,
) {
    for (topic, code) in [
        (Topic::BindingsChanged, 0),
        (Topic::ConfigChanged, 1),
        (Topic::DeviceNamesChanged, 2),
        (Topic::ProfileChanged, 5),
        (Topic::InputItemChanged, 6),
    ] {
        let tell = Arc::clone(&tell);
        let _ = notices.subscribe(topic, Delivery::Direct, Arc::new(move |_| tell(code)));
    }
}

/// An input module event as the vJoy Viewer's cards take it (the viewer event arguments).
#[derive(Debug, PartialEq)]
pub(crate) struct ViewerCardArgs {
    pub device_key: String,
    pub kind: &'static str,
    pub identifier: Option<i64>,
    pub value: Option<f64>,
    pub pressed: Option<bool>,
    pub hat: &'static str,
    pub hat_a: f64,
    pub hat_b: f64,
}

pub(crate) fn viewer_card_args(event: &gremlin_core::event::Event) -> ViewerCardArgs {
    use gremlin_core::event::{InputId, InputType, InputValue};
    let kind = match event.event_type {
        InputType::JoystickAxis => "axis",
        InputType::JoystickButton => "button",
        InputType::JoystickHat => "hat",
        _ => "other",
    };
    let identifier = match event.identifier {
        InputId::Index(i) => Some(i64::from(i)),
        InputId::Key { .. } => None,
    };
    let value = match (&event.value, kind) {
        (InputValue::Axis(v), "axis") => Some(*v),
        _ => None,
    };
    let pressed = match (&event.value, kind) {
        (InputValue::Button(p), "button") => Some(*p),
        _ => None,
    };
    let (hat, hat_a, hat_b) = match (&event.value, kind) {
        (InputValue::Hat(h), "hat") => {
            let (x, y) = h.xy();
            ("pair", f64::from(x), f64::from(y))
        }
        _ => ("neutral", 0.0, 0.0),
    };
    ViewerCardArgs {
        device_key: gremlin_core::modules::guid_key(&event.device_guid),
        kind,
        identifier,
        value,
        pressed,
        hat,
        hat_a,
        hat_b,
    }
}

/// An input module event as `DeviceLiveState` takes it (the live event arguments).
#[derive(Debug, PartialEq)]
pub(crate) struct ViewerLiveArgs {
    pub device_key: String,
    /// The device as a lower-case UUID text; empty when it is none.
    pub device_uuid: String,
    pub kind: &'static str,
    pub identifier: Option<i64>,
    pub value: Option<f64>,
    pub pressed: bool,
    pub hat: (i64, i64),
}

pub(crate) fn viewer_live_args(event: &gremlin_core::event::Event) -> ViewerLiveArgs {
    use gremlin_core::event::{InputId, InputType, InputValue};
    let kind = match event.event_type {
        InputType::JoystickAxis => "axis",
        InputType::JoystickButton => "button",
        InputType::JoystickHat => "hat",
        _ => "other",
    };
    let uuid = gremlin_ui::input_viewer_window::live_state::extract_uuid(&event.device_guid);
    let identifier = match event.identifier {
        InputId::Index(i) => Some(i64::from(i)),
        InputId::Key { .. } => None,
    };
    let value = match (&event.value, kind) {
        (InputValue::Axis(v), "axis") => Some(*v),
        _ => None,
    };
    let pressed = matches!((&event.value, kind), (InputValue::Button(true), "button"));
    let hat = match (&event.value, kind) {
        (InputValue::Hat(h), "hat") => {
            let (x, y) = h.xy();
            (i64::from(x), i64::from(y))
        }
        _ => (0, 0),
    };
    ViewerLiveArgs {
        device_key: gremlin_core::modules::guid_key(&event.device_guid),
        device_uuid: if uuid.len() == 36 {
            uuid
        } else {
            String::new()
        },
        kind,
        identifier,
        value,
        pressed,
        hat,
    }
}

/// The Device Mapping Editor's pairing (the open profile's inputs of a device and their
/// uses): the mapped-control models read through it.
pub(crate) fn install_device_map_pairing(
    runtime: &Runtime,
    profile: &Arc<ProfileHost>,
    library: &ProgramLibrary,
) {
    let (Some(engine), Some(devices), Some(store)) =
        (runtime.engine(), runtime.devices(), runtime.store())
    else {
        return;
    };
    let world = crate::device_map_world::ProgramDeviceMapWorld::new(
        engine,
        Arc::clone(devices),
        Arc::clone(profile),
        Arc::clone(&library.store),
        Arc::clone(&library.owners),
    );
    device_map_pairing::install(Arc::new(device_map_pairing::RustDeviceMapPairing::new(
        Arc::new(world),
        Arc::clone(store),
    )));
}

/// The Device Mapping Editor's options model host: the settings it reads and writes are the
/// program's `Config` (its `Settings`), the titles are Options' own (`settings_layout`), and
/// `configChanged` goes out on the hub, where `hardware_world::follow_notices` hands it to every
/// model. The device map backend's `group_title`, `entry_title` and `config_changed`, made
/// only by `set_device_map_backend`.
struct ProgramOptionsHost {
    config: Arc<Config>,
    notices: Arc<dyn NoticeHub>,
}

impl gremlin_ui::device_map_options_model::OptionsHost for ProgramOptionsHost {
    fn settings(&self) -> &dyn gremlin_ui::device_map::options::Settings {
        &*self.config
    }

    fn group_title(&self, key: &str) -> String {
        gremlin_ui::backends::options_window::layout::group_title(key)
    }

    fn entry_title(&self, name: &str) -> String {
        gremlin_ui::backends::options_window::layout::entry_title(name, "")
    }

    fn config_changed(&self) {
        self.notices
            .send(Notice::Plain(Topic::ConfigChanged), Origin::Rust);
    }
}

/// Installs the Device Mapping Editor's options model host (side panels, styles, labels,
/// print area), before any QML loads. Without it the editor's options answer nothing.
pub(crate) fn install_device_map_options(config: &Arc<Config>, notices: &Arc<dyn NoticeHub>) {
    gremlin_ui::device_map_options_model::set_host(Arc::new(ProgramOptionsHost {
        config: Arc::clone(config),
        notices: Arc::clone(notices),
    }));
}

/// The program's "bindings changed" notice (the pairing): the sole sender of
/// `Topic::BindingsChanged`. None until [`install_bindings_notice`].
static BINDINGS: std::sync::Mutex<Option<Arc<Pairing>>> = std::sync::Mutex::new(None);

fn bindings() -> Option<Arc<Pairing>> {
    BINDINGS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The notice that what drives what changed: made over the hub and the main thread's loop, and
/// started when a mapped-control model is made (`pairing.watch_bindings()`, the mapped models'
/// watch). Replaces an earlier one.
pub(crate) fn install_bindings_notice(notices: &Arc<dyn NoticeHub>) {
    let pairing = Arc::new(Pairing::new(Arc::clone(notices), Arc::new(QtTurns)));
    *BINDINGS.lock().unwrap_or_else(|e| e.into_inner()) = Some(pairing);
    gremlin_ui::mapped_model::set_watch(Arc::new(|| {
        if let Some(pairing) = bindings() {
            if let Err(error) = pairing.watch_bindings() {
                ::log::error!(target: "system", "The bindings notice could not start: {error}");
            }
        }
    }));
}

/// `pairing.notify_bindings()`: which inputs drive which outputs may have changed (any thread).
pub(crate) fn notify_bindings() {
    if let Some(pairing) = bindings() {
        if let Err(error) = pairing.notify_bindings() {
            ::log::error!(target: "system", "The bindings notice could not be sent: {error}");
        }
    }
}

/// What's New: the model the banner and window read, made before the Update model records the
/// running version (01 S121), as the engine's `whatsNew` context property. `engine` is the QML
/// engine's address.
pub(crate) fn install_whats_new(
    engine: usize,
    config: &Arc<Config>,
    version: &str,
    root: &Path,
) -> bool {
    let backend = RustWhatsNewBackend::new(
        Arc::clone(config) as Arc<dyn ConfigOwner>,
        version,
        root.join("release-notes"),
        Arc::new(SystemLogLines),
    );
    let model = backend.new_model_address();
    gremlin_ui_shim::set_context_property(engine, "whatsNew", model)
}

/// The address of the main window's `Backend` object (0 until it exists): the pages' edit lock
/// follows its `activityChanged`.
static BACKEND_OWNER: AtomicUsize = AtomicUsize::new(0);

/// The main window's `Backend` was made at `address` (`main_window::build` calls it).
pub(crate) fn set_backend_owner(address: usize) {
    BACKEND_OWNER.store(address, Ordering::SeqCst);
}

/// The main window's `Backend` address; none before the window exists. Save Diagnostics'
/// Running now reads the window's own `state` fields through it (01 S254).
pub(crate) fn backend_owner() -> Option<usize> {
    let address = BACKEND_OWNER.load(Ordering::SeqCst);
    (address != 0).then_some(address)
}

/// The mode the main window's Mode box shows (Device Bindings' mode): None before the window
/// exists, off the main thread, or when it shows none. A plugin's new binding goes into it
/// (15 S16, PLG-MODE).
pub(crate) fn shown_mode() -> Option<String> {
    let address = BACKEND_OWNER.load(Ordering::SeqCst);
    if address == 0 {
        return None;
    }
    gremlin_ui::backend_model::call_address(address, "current_mode", &serde_json::json!([]))
        .get("ok")
        .and_then(serde_json::Value::as_str)
        .filter(|m| !m.is_empty())
        .map(str::to_owned)
}

/// The edit lock: nothing in a profile is edited while it runs (`editing_locked`, 06 S13).
struct ProgramEditLock {
    engine: Weak<Engine>,
}

impl EditLockBackend for ProgramEditLock {
    fn locked(&self) -> bool {
        self.engine.upgrade().is_some_and(|e| e.run_active())
    }

    fn owner(&self) -> usize {
        BACKEND_OWNER.load(Ordering::SeqCst)
    }
}

/// Installs the edit lock over the program's Run.
pub(crate) fn install_edit_lock(runtime: &Runtime) {
    let Some(engine) = runtime.engine() else {
        return;
    };
    edit_lock::set_backend(Arc::new(ProgramEditLock {
        engine: Arc::downgrade(engine),
    }));
}

#[cfg(test)]
pub(crate) mod tests;
