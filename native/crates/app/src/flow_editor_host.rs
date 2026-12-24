// SPDX-License-Identifier: GPL-3.0-only

//! The Binding Flow Editor's program side (16 S54-S114; 06 S202, S203): the
//! [`gremlin_ui::backends::flow_editor::FlowEditorEnv`] over the program's one open profile,
//! its settings, its devices and the Run ([`env`]), and the live layer's Run observer
//! ([`live`]). Installed with the other screens before any QML loads.

pub(crate) mod env;
#[cfg(feature = "qt")]
pub(crate) mod insert_world;
pub(crate) mod live;
#[cfg(feature = "qt")]
pub(crate) mod shared_world;

#[cfg(feature = "qt")]
use std::sync::Arc;

#[cfg(feature = "qt")]
use gremlin_core::action_library::ActionLibrary;
#[cfg(feature = "qt")]
use gremlin_core::config::Config;
#[cfg(feature = "qt")]
use gremlin_core::notices::NoticeHub;
#[cfg(feature = "qt")]
use gremlin_core::owners::OscFilesOwner;

#[cfg(feature = "qt")]
use crate::profile_host::ProfileHost;
#[cfg(feature = "qt")]
use crate::runtime::Runtime;

/// Installs the editor's env (3.15: called from `install_screens` beside the Log Files host).
/// `action_library`: the Action Library's store (Save as Flow, Import, Export; None while the
/// program has none); `osc_files`: OSC's file, read for the targets' addresses (16 S180).
#[cfg(feature = "qt")]
pub(crate) fn install(
    profile: &Arc<ProfileHost>,
    config: &Arc<Config>,
    notices: &Arc<dyn NoticeHub>,
    runtime: &Runtime,
    action_library: Option<Arc<ActionLibrary>>,
    osc_files: Option<Arc<dyn OscFilesOwner>>,
) {
    let env = env::ProgramFlowEnv {
        host: Arc::clone(profile),
        config: Arc::clone(config),
        notices: Arc::clone(notices),
        devices: runtime.devices().cloned(),
        engine: runtime.engine().map(Arc::downgrade),
        watches: live::Watches::new(gremlin_core::wiring::observers(), live::program_sinks()),
        action_library,
        osc_files,
    };
    gremlin_ui::backends::flow_editor::install(Arc::new(env));
}
