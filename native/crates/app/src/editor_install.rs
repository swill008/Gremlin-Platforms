// SPDX-License-Identifier: GPL-3.0-only

//! The action editors over the running program (WIRE-ACT; Python `rust_install`'s
//! `install_action_editors`): [`install_program`] makes the program's one profile port
//! ([`AppProfileQmlPort`]), the input feed, the editors' sources and inputs from the
//! runtime's owners, registers every family's calls (`editor_worlds::install_editors`) and
//! fills the slot a new action's first controls are read from. [`close`] is the program's end.
//!
//! Call it after `program_screens::install_owners` and the device names' install, before
//! `Main.qml` loads; call [`close`] where `program_screens::close_owners` is called.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use gremlin_core::clock::Clock;
use gremlin_core::config::Config;
use gremlin_core::event::UUID_LOGICAL_DEVICE;
use gremlin_core::modules::UUID_OSC;
use gremlin_core::notices::{Notice, NoticeHub, Origin};
use gremlin_core::owners::{ConfigOwner, ModuleStoreOwner, OscFilesOwner};
use gremlin_core::wiring::KeyService;

use crate::editor_world::{EditorSources, LaterFn, QtEditorUi, SoundKeeper};
use crate::editor_worlds::claims::{AppOutputClaims, EngineClaims};
use crate::editor_worlds::condition_world::InputNamesPort;
use crate::editor_worlds::creation::AppCreation;
use crate::editor_worlds::macro_world::EngineOscRecording;
use crate::editor_worlds::objects::QtEditorObjects;
use crate::editor_worlds::{install_editors, InstalledEditors, WorldInputs};
use crate::host::Host;
use crate::profile_host::ProfileHost;
use crate::profile_port::AppProfileQmlPort;
use crate::program_owners::ProgramOwners;
use crate::runtime::Runtime;

/// What the program gives the editors besides the runtime.
pub(crate) struct EditorInstallParts<'a> {
    pub runtime: &'a Runtime,
    /// The program's one open profile.
    pub profile: Arc<ProfileHost>,
    pub config: Arc<Config>,
    pub notices: Arc<dyn NoticeHub>,
    pub clock: Arc<dyn Clock>,
    /// The Logical Device's rows, OSC's rows, the key table and layout.
    pub owners: Arc<ProgramOwners>,
    /// The names a stick gives its inputs (`device_names`' `AppInputNames`).
    pub names: Arc<dyn InputNamesPort>,
    /// The program's `action_plugins` folder (Python's `core_plugins:` search path).
    pub plugins_dir: PathBuf,
}

/// What [`install_program`] keeps for [`close`].
static INSTALLED: Mutex<Option<InstalledEditors>> = Mutex::new(None);

/// The signal `QTimer.singleShot(0, lambda: signal.<name>.emit(arg))` emits: the editors ask
/// for `inputItemChanged(int)` only.
fn later_notice(name: &str, arg: i64) -> Option<Notice> {
    match name {
        "inputItemChanged" => i32::try_from(arg).ok().map(Notice::InputItemChanged),
        _ => None,
    }
}

/// `QTimer.singleShot(0, ...)` then the signal's emit: the notice goes out at the main
/// thread's next turn, after the slot that asked has returned.
fn later(hub: Arc<dyn NoticeHub>) -> LaterFn {
    Arc::new(move |name, arg| {
        let Some(notice) = later_notice(name, arg) else {
            ::log::error!(target: "system", "An editor asked for the unknown signal '{name}'");
            return;
        };
        let hub = Arc::clone(&hub);
        gremlin_ui::main_thread_qt::next_turn(Box::new(move || hub.send(notice, Origin::Rust)));
    })
}

/// `tts.TTSManager().speech_available()` for the editors' warnings: asked of the speech host
/// each time (it caches its first answer, as Python's manager did).
fn speech_source(host: Host) -> Arc<dyn Fn() -> bool + Send + Sync> {
    Arc::new(move || host.speech_available())
}

/// Copies a chosen sound into the `sounds` folder of the device's own folder, made through the
/// module store like any other save makes it (03 S152). The Logical Device and OSC have the
/// names their files use; a stick or the Keyboard has its shown name.
fn sound_keeper(
    store: Option<Arc<dyn ModuleStoreOwner>>,
    clock: Arc<dyn Clock>,
    profile: std::sync::Weak<ProfileHost>,
) -> SoundKeeper {
    Arc::new(move |device, source| {
        let Some(store) = &store else {
            return Err("The device folders aren't available. Nothing was changed.".to_owned());
        };
        let name = match device {
            UUID_LOGICAL_DEVICE => gremlin_core::logical_store::WHO.to_owned(),
            UUID_OSC => gremlin_core::osc_files::WHO.to_owned(),
            _ => profile
                .upgrade()
                .map(|profile| profile.device_name(device, ""))
                .unwrap_or_default(),
        };
        let folder = store.ensure_device_dir(&name, device).map_err(|e| {
            // Plain words on screen, Windows' full text in the log (question 22 a).
            ::log::info!(target: "system", "The device's folder couldn't be made: {e}");
            let why = match &e {
                gremlin_core::error::GremlinError::Io { source, .. } => {
                    gremlin_core::os_errors::plain_reason(source).into_owned()
                }
                other => other.to_string(),
            };
            format!("The device's folder couldn't be made: {why}. Nothing was changed.")
        })?;
        gremlin_core::device_sounds::keep(&folder, source, &*clock)
    })
}

/// Installs the action editors over the program. `None` (logged) when the runtime has no
/// engine or OSC file owner (the start has failed). Otherwise the program's profile port,
/// which the main window's `Gremlin.Profile` models take through `profile_qml::install`.
pub(crate) fn install_program(parts: EditorInstallParts<'_>) -> Option<Arc<AppProfileQmlPort>> {
    let EditorInstallParts {
        runtime,
        profile,
        config,
        notices,
        clock,
        owners,
        names,
        plugins_dir,
    } = parts;
    let (Some(engine), Some(osc_files)) = (runtime.engine(), runtime.osc_files()) else {
        ::log::error!(target: "system", "The action editors are not installed: the runtime has no engine or OSC file owner");
        return None;
    };
    let osc_files: Arc<dyn OscFilesOwner> = Arc::clone(osc_files) as _;
    let port = Arc::new(AppProfileQmlPort::new(
        Arc::clone(&profile),
        Arc::clone(&config),
        engine,
        crate::mode_manager::program(&config),
    ));
    // A new action's first Logical Device control, vJoy output and OSC target.
    runtime.creation().set(Arc::new(AppCreation::new(
        Arc::clone(&owners.logical),
        Arc::new(EngineClaims::new(engine)),
        Arc::clone(&osc_files),
    )));
    // The condition's device name (`device_aliases.shown_name`: the user's name, else the
    // device's): the one naming rule (02 S151), no holding profile. A Weak link: the editors
    // never keep the profile's owner alive.
    let named = Arc::downgrade(&profile);
    let sounds = sound_keeper(
        runtime.module_store().cloned(),
        Arc::clone(&clock),
        named.clone(),
    );
    let src = Arc::new(EditorSources {
        host: profile,
        config: Arc::clone(&config) as Arc<dyn ConfigOwner>,
        osc_files,
        facts: engine.program_facts(),
        keys: Arc::new(KeyService::new(Arc::clone(&owners.key_layout))),
        logical: Arc::clone(&owners.logical),
        ui: Arc::new(QtEditorUi {
            later: later(Arc::clone(&notices)),
        }),
        claims: Arc::new(AppOutputClaims::new(Arc::new(EngineClaims::new(engine)))),
        speech: speech_source(engine.host()),
        plugins_dir,
        sounds,
    });
    let output = Arc::downgrade(engine);
    let installed = install_editors(
        src,
        WorldInputs {
            profile: Arc::clone(&port) as _,
            osc: Arc::clone(&owners.osc),
            names,
            shown_name: Arc::new(move |guid| {
                named
                    .upgrade()
                    .map(|profile| profile.device_name(guid, ""))
                    .unwrap_or_default()
            }),
            vjoy_module_name: Arc::new(move |vjoy_id| {
                output
                    .upgrade()
                    .map(|e| e.output_module().vjoy_module_name(vjoy_id))
                    .unwrap_or_default()
            }),
            keys: Arc::clone(&owners.keys),
            layout: Arc::clone(&owners.key_layout),
            clock,
            objects: Arc::new(QtEditorObjects::new(engine.main_thread())),
            bus: engine.program_bus(),
            engine: Arc::downgrade(engine),
            osc_recording: Arc::new(EngineOscRecording::new(engine)),
            hooks: Arc::new(crate::hook_host::ProgramRecorderHooks::program()),
        },
        &notices,
    );
    let earlier = INSTALLED
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .replace(installed);
    if let Some(earlier) = earlier {
        earlier.close();
    }
    Some(port)
}

/// The program's end: the editors' backend is taken away and the device names' notice stops
/// reaching the open editors.
pub(crate) fn close() {
    gremlin_ui::action_editor_backend::uninstall();
    let installed = INSTALLED.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some(installed) = installed {
        installed.close();
    }
}

#[cfg(test)]
mod tests;
