// SPDX-License-Identifier: GPL-3.0-only

//! The Xbox page, Xbox Setup and the Auto Mapping Tool lists installed (feature `qt`): the
//! one call the program makes before any QML loads ([`install_program`], the block marked
//! `WIRE-3` in `shell/program.rs`).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gremlin_core::notices::NoticeHub;
use gremlin_core::owners::{HistoryOwner, ModuleStoreOwner};
use gremlin_core::usages::UsageFacts;
use gremlin_ui::backends::auto_mapping::{
    self, AutoMappingSink, ModuleRegistry, RustAutoMappingBackend,
};
use gremlin_ui::backends::xbox_page::{self, RustXboxBackend};
use gremlin_ui::backends::xbox_setup::{self, RustPadBackend};

use super::{
    AppModules, AppPadUsages, AppXboxWorld, Desktop, ProgramNames, QuietDesktop, RealDesktop,
};
use crate::mapper_wiring::{self, MapperInputs, ProgramFacts};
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
    /// The program's kept ViGEmBus answer; the page's driver checks refresh it (05, fix 2).
    pub bus_state: Arc<super::XboxBusState>,
    /// The modules folder (`<user folder>/modules`).
    pub folder: PathBuf,
    /// `output.refresh`.
    pub refresh: Arc<dyn Fn() + Send + Sync>,
    pub context: Arc<dyn Fn() -> gremlin_core::modules::DeviceContext + Send + Sync>,
    pub vjoy_modules: Arc<dyn Fn() -> Vec<(u32, gremlin_core::modules::Module)> + Send + Sync>,
    pub desktop: Arc<dyn Desktop>,
}

/// Installs the three backends; the returned sink is the Auto Mapping lists' device change
/// event (the listener's device change event): the event handler calls `changed()`.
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
    )
    .with_bus_state(inputs.bus_state);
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
    let (Some(engine), Some(store), Some(history)) =
        (runtime.engine(), runtime.store(), runtime.history())
    else {
        return None;
    };
    let facts = engine.program_facts();
    // The ViGEmBus check, read at start off the UI thread (05, fix 2); test mode keeps its
    // fake "available" and asks no driver.
    let bus_state = engine.xbox_state();
    if !test_mode {
        bus_state.check_in_background();
    }
    let names = Arc::new(ProgramNames::new(Arc::clone(&profile)));
    let weak = Arc::downgrade(engine);
    let (context, refresh, vjoy) = (weak.clone(), weak.clone(), weak);
    let context: Arc<dyn Fn() -> gremlin_core::modules::DeviceContext + Send + Sync> =
        Arc::new(move || {
            context
                .upgrade()
                .map(|e| e.device_context())
                .unwrap_or_default()
        });
    let vjoy_modules: Arc<dyn Fn() -> Vec<(u32, gremlin_core::modules::Module)> + Send + Sync> =
        Arc::new(move || {
            vjoy.upgrade()
                .map(|e| e.vjoy_module_objects())
                .unwrap_or_default()
        });
    // The Auto Mapping Tool's mapper (Create 1:1 Actions): the module lists, the open profile
    // and the devices, filled into the Tools dialog's slot.
    let folder = user_folder.join("modules");
    mapper_wiring::install_program(MapperInputs {
        profile: Arc::clone(&profile),
        registry: Arc::new(AppModules::new(
            folder.clone(),
            Arc::clone(&context),
            Arc::clone(&vjoy_modules),
        )) as Arc<dyn ModuleRegistry>,
        store: Arc::clone(store) as Arc<dyn ModuleStoreOwner>,
        facts: Arc::new(ProgramFacts::new(engine, runtime.devices().cloned())),
        history: Some(Arc::clone(&history.history)),
    });
    Some(install(XboxInputs {
        profile,
        history: Arc::clone(&history.history) as Arc<dyn HistoryOwner>,
        store: Arc::clone(store),
        notices: Arc::clone(notices),
        facts,
        names,
        bus: engine.xbox_bus(),
        bus_state,
        folder,
        refresh: Arc::new(move || {
            if let Some(engine) = refresh.upgrade() {
                engine.refresh_output();
            }
        }),
        context,
        vjoy_modules,
        desktop: if test_mode {
            Arc::new(QuietDesktop)
        } else {
            Arc::new(RealDesktop)
        },
    }))
}
