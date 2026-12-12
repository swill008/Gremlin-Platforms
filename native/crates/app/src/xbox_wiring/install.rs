// SPDX-License-Identifier: GPL-3.0-only

//! The Xbox page, Xbox Setup and the Auto Mapping Tool lists installed (feature `qt`): the
//! one call the program makes before any QML loads ([`install_program`], the block marked
//! `WIRE-3` in `shell/program.rs`).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gremlin_core::notices::NoticeHub;
use gremlin_core::owners::{FileOwner, HistoryOwner, ModuleStoreOwner};
use gremlin_core::usages::UsageFacts;
use gremlin_ui::backends::auto_mapping::{self, AutoMappingSink, RustAutoMappingBackend};
use gremlin_ui::backends::xbox_page::{self, RustXboxBackend};
use gremlin_ui::backends::xbox_setup::{self, RustPadBackend};

use super::{
    AppModules, AppPadUsages, AppXboxWorld, Desktop, ProgramNames, QuietDesktop, RealDesktop,
};
use crate::profile_host::ProfileHost;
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
    notices: &Arc<dyn NoticeHub>,
    profile: Arc<ProfileHost>,
    user_folder: &Path,
    test_mode: bool,
) -> Option<Arc<dyn AutoMappingSink>> {
    let (Some(engine), Some(store)) = (runtime.engine(), runtime.store()) else {
        return None;
    };
    let facts = engine.program_facts();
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

/// History without a store: `begin_group` and `end_group` do nothing, as the module store
/// (`NoModuleHistory`, test mode's) keeps nothing either.
// TEMP (TMP-98): removed at J3 (the program's one `History::shared` with its app host)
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
