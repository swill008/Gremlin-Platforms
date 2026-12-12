// SPDX-License-Identifier: GPL-3.0-only

//! The Xbox page, Xbox Setup and the Auto Mapping Tool lists installed (feature `qt`): the
//! one call the program makes before any QML loads ([`install_program`], the block marked
//! `WIRE-3` in `shell/program.rs`).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gremlin_core::clock::Clock;
use gremlin_core::config::Config;
use gremlin_core::data_folder::DataFolders;
use gremlin_core::notices::NoticeHub;
use gremlin_core::owners::{FileOwner, HistoryOwner, ModuleStoreOwner};
use gremlin_core::recovery::{ProfileRecovery, StdFs};
use gremlin_core::usages::UsageFacts;
use gremlin_ui::backends::auto_mapping::{self, AutoMappingSink, RustAutoMappingBackend};
use gremlin_ui::backends::xbox_page::{self, RustXboxBackend};
use gremlin_ui::backends::xbox_setup::{self, RustPadBackend};

use super::{
    AppModules, AppPadUsages, AppXboxWorld, Desktop, ProgramNames, QuietDesktop, RealDesktop,
};
use crate::profile_host::{AppProfileFiles, ProfileEnv, ProfileHost};
use crate::runtime::Runtime;

/// What the three screens read, however the program holds it.
pub(crate) struct XboxInputs {
    pub profile: Arc<ProfileHost>,
    pub history: Arc<dyn HistoryOwner>,
    pub store: Arc<dyn ModuleStoreOwner>,
    pub notices: Arc<dyn NoticeHub>,
    pub facts: Arc<dyn UsageFacts + Send + Sync>,
    pub names: Arc<ProgramNames>,
    pub bus: Arc<dyn gremlin_drivers::xbox_output::XboxOutput>,
    /// The modules folder (`<user folder>/modules`).
    pub folder: PathBuf,
    /// `output.refresh`.
    pub refresh: Arc<dyn Fn() + Send + Sync>,
    pub context: Arc<dyn Fn() -> gremlin_core::modules::DeviceContext + Send + Sync>,
    pub vjoy_modules: Arc<dyn Fn() -> Vec<(u32, gremlin_core::modules::Module)> + Send + Sync>,
    pub desktop: Arc<dyn Desktop>,
}

/// Installs the three backends; the returned sink is the Auto Mapping lists' device change
/// event (`EventListener().device_change_event`): the event handler calls `changed()`.
pub(crate) fn install(inputs: XboxInputs) -> Arc<dyn AutoMappingSink> {
    let hub = Arc::clone(&inputs.notices);
    // The Xbox page.
    let world = AppXboxWorld::new(
        Arc::clone(&inputs.profile),
        Arc::clone(&inputs.facts),
        Arc::clone(&inputs.names),
        Arc::clone(&inputs.bus),
        inputs.folder.clone(),
        inputs.desktop,
        AppXboxWorld::default_driver_file(),
    );
    xbox_page::install(Arc::new(RustXboxBackend::new(Arc::new(world))));
    RustXboxBackend::subscribe(
        &hub,
        Arc::new(|kind: &str| gremlin_ui::xbox_device_model::page_changed(kind)),
    );
    // Xbox Setup.
    xbox_setup::install(
        RustPadBackend::new(
            inputs.store,
            inputs.folder.clone(),
            inputs.refresh,
            Arc::new(AppPadUsages::new(
                inputs.profile,
                inputs.facts,
                inputs.names,
            )),
            inputs.history,
            Arc::clone(&hub),
        ),
        hub.as_ref(),
    );
    // Auto Mapping lists.
    let registry = AppModules::new(inputs.folder, inputs.context, inputs.vjoy_modules);
    let (_subscriptions, sink) = auto_mapping::install(
        RustAutoMappingBackend::new(Arc::new(registry)),
        hub.as_ref(),
    );
    sink
}

/// The program's call: installs the three screens over the runtime's owners. Nothing is
/// installed (and the screens stay without a backend) when the engine or the store is
/// missing: the start has failed. Returns the device change sink for the event handler.
pub(crate) fn install_program(
    runtime: &Runtime,
    config: &Arc<Config>,
    notices: &Arc<dyn NoticeHub>,
    folders: Option<&DataFolders>,
    user_folder: &Path,
    clock: &Arc<dyn Clock>,
    test_mode: bool,
) -> Option<Arc<dyn AutoMappingSink>> {
    let (Some(engine), Some(store), Some(folders)) = (runtime.engine(), runtime.store(), folders)
    else {
        return None;
    };
    let facts = engine.program_facts();
    let profile = stopgap_profile(config, folders, clock, notices, &facts);
    let names = Arc::new(ProgramNames::new(
        runtime.devices().cloned(),
        Arc::clone(&profile),
    ));
    let weak = Arc::downgrade(engine);
    let (context, refresh, vjoy) = (weak.clone(), weak.clone(), weak);
    Some(install(XboxInputs {
        profile,
        history: Arc::new(NoGroups),
        store: Arc::clone(store),
        notices: Arc::clone(notices),
        facts,
        names,
        bus: engine.xbox_bus(),
        folder: user_folder.join("modules"),
        refresh: Arc::new(move || {
            if let Some(engine) = refresh.upgrade() {
                engine.refresh_output();
            }
        }),
        context: Arc::new(move || {
            context
                .upgrade()
                .map(|e| e.device_context())
                .unwrap_or_default()
        }),
        vjoy_modules: Arc::new(move || {
            vjoy.upgrade().map(|e| e.vjoy_modules()).unwrap_or_default()
        }),
        desktop: if test_mode {
            Arc::new(QuietDesktop)
        } else {
            Arc::new(RealDesktop)
        },
    }))
}

// ---- what the program does not have yet ------------------------------------------------------

/// The open profile until the profile group's `ProfileHost` is built once for the program
/// (WIRE-2 makes its own too; J3-ASM passes the shared one to [`install`]).
// TEMP (TMP-90): removed at J3 (the program's one ProfileHost, shared by every screen)
fn stopgap_profile(
    config: &Arc<Config>,
    folders: &DataFolders,
    clock: &Arc<dyn Clock>,
    notices: &Arc<dyn NoticeHub>,
    facts: &Arc<crate::test_mode::EngineFacts>,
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
        Arc::new(StopgapEnv {
            config: Arc::clone(config),
            facts: Arc::clone(facts),
        }),
        Arc::new(NoSaveRecord),
        Arc::new(AppProfileFiles::new(
            folders.profiles_dir(),
            Vec::new(),
            Arc::clone(clock),
        )),
        Arc::clone(notices),
        Arc::clone(clock),
        recovery,
        &cwd,
    )
}

// TEMP (TMP-90): removed at J3 (the program's one ProfileHost, shared by every screen)
struct StopgapEnv {
    config: Arc<Config>,
    facts: Arc<crate::test_mode::EngineFacts>,
}

impl ProfileEnv for StopgapEnv {
    fn options_macro_delay(&self) -> f64 {
        crate::test_mode::macro_delay(&self.config)
    }

    fn facts(&self) -> Option<Arc<dyn UsageFacts + Send + Sync>> {
        Some(Arc::clone(&self.facts) as Arc<dyn UsageFacts + Send + Sync>)
    }
}

// TEMP (TMP-90): removed at J3 (History's app host records the saves)
struct NoSaveRecord;

impl gremlin_core::library_profiles::ProfileHistory for NoSaveRecord {
    fn record_save(&self, _path: &str, _before: Option<&str>, _text: &str) {}
}

/// History without a store: `begin_group` and `end_group` do nothing, as the module store
/// (`NoModuleHistory`, test mode's) keeps nothing either.
// TEMP (TMP-91): removed at J3 (the program's one `History::shared` with its app host)
struct NoGroups;

impl FileOwner for NoGroups {
    fn owner_name(&self) -> &'static str {
        "history"
    }
    fn owned_paths(&self) -> Vec<PathBuf> {
        Vec::new()
    }
    fn flush(&self) {}
}

impl HistoryOwner for NoGroups {
    fn entries(&self, _area: Option<&str>) -> Vec<gremlin_core::history::Entry> {
        Vec::new()
    }
    fn summary(&self) -> (u64, u64) {
        (0, 0)
    }
    fn clear_all(&self) -> (bool, String, u64, u64) {
        (true, String::new(), 0, 0)
    }
    fn begin_group(
        &self,
        _title: &str,
        _area: &str,
        _extra: Option<gremlin_core::history::Entry>,
    ) -> String {
        String::new()
    }
    fn end_group(&self, _token: &str) {}
    fn add_written_listener(&self, _listener: Box<dyn Fn() + Send>) {}
    fn add_cleared_listener(&self, _listener: Box<dyn Fn() + Send>) {}
    fn close(&self) {}
}
