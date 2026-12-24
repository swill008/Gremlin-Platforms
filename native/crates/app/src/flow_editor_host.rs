// SPDX-License-Identifier: GPL-3.0-only

//! The Binding Flow Editor's program side (16 S54-S114; 06 S202, S203): the
//! [`gremlin_ui::backends::flow_editor::FlowEditorEnv`] over the program's one open profile,
//! its settings, its devices and the Run ([`env`]), and the live layer's Run observer
//! ([`live`]). Installed with the other screens before any QML loads.

pub(crate) mod env;
pub(crate) mod live;

#[cfg(feature = "qt")]
use std::sync::Arc;

#[cfg(feature = "qt")]
use gremlin_core::config::Config;
#[cfg(feature = "qt")]
use gremlin_core::notices::NoticeHub;

#[cfg(feature = "qt")]
use crate::profile_host::ProfileHost;
#[cfg(feature = "qt")]
use crate::runtime::Runtime;

/// Installs the editor's env (3.15: called from `install_screens` beside the Log Files host).
#[cfg(feature = "qt")]
pub(crate) fn install(
    profile: &Arc<ProfileHost>,
    config: &Arc<Config>,
    notices: &Arc<dyn NoticeHub>,
    runtime: &Runtime,
) {
    let env = env::ProgramFlowEnv {
        host: Arc::clone(profile),
        config: Arc::clone(config),
        notices: Arc::clone(notices),
        devices: runtime.devices().cloned(),
        engine: runtime.engine().map(Arc::downgrade),
        watches: live::Watches::new(gremlin_core::wiring::observers()),
        edits: std::sync::Mutex::new(std::sync::Weak::new()),
    };
    gremlin_ui::backends::flow_editor::install(Arc::new(env));
}
