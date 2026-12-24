// SPDX-License-Identifier: GPL-3.0-only

//! The Action Library window's program side (16 S151-S175; 01 S262; contract B 3.2): the
//! [`ActionLibraryEnv`] over the program's one store (`ProgramLibrary::action_library`, LIBHOST),
//! the settings Search keeps its filters in (`global/internal`, `tool-rows`), the program's hub
//! and File Explorer for Show in Folder (quiet in test mode). Installed with the other screens
//! before any QML loads.

use std::path::Path;
use std::sync::Arc;

use gremlin_core::action_library::ActionLibrary;
use gremlin_core::config::Config;
use gremlin_core::notices::NoticeHub;
use gremlin_core::owners::ConfigOwner;
use gremlin_ui::backends::action_library::{self, ActionLibraryEnv};
use gremlin_ui::backends::search::ConfigStore;
use gremlin_ui::window_placement::Store;

use crate::library_wiring::ProgramLibrary;
use crate::xbox_wiring::{Desktop, QuietDesktop, RealDesktop};

/// The program's side of the Action Library window.
pub(crate) struct ProgramActionLibraryEnv {
    store: Arc<ActionLibrary>,
    settings: Arc<ConfigStore>,
    desktop: Arc<dyn Desktop>,
    notices: Arc<dyn NoticeHub>,
}

impl ProgramActionLibraryEnv {
    pub(crate) fn new(
        store: Arc<ActionLibrary>,
        config: &Arc<Config>,
        notices: &Arc<dyn NoticeHub>,
        desktop: Arc<dyn Desktop>,
    ) -> Self {
        Self {
            store,
            settings: Arc::new(ConfigStore::new(Arc::clone(config) as Arc<dyn ConfigOwner>)),
            desktop,
            notices: Arc::clone(notices),
        }
    }
}

impl ActionLibraryEnv for ProgramActionLibraryEnv {
    fn store(&self) -> Arc<ActionLibrary> {
        Arc::clone(&self.store)
    }

    fn settings(&self) -> Arc<dyn Store + Send + Sync> {
        Arc::clone(&self.settings) as _
    }

    /// File Explorer on the folder, as the Device Library's Show in Folder opens it.
    fn show_folder(&self, folder: &Path) {
        self.desktop.open_url(&folder_url(folder));
    }

    fn hub(&self) -> Arc<dyn NoticeHub> {
        Arc::clone(&self.notices)
    }
}

/// A folder as the `file:///` address the shell opens (`E:\a b` is `file:///E:/a b`).
pub(crate) fn folder_url(folder: &Path) -> String {
    let text = folder.display().to_string().replace('\\', "/");
    format!("file:///{}", text.trim_start_matches('/'))
}

/// Installs the window's env over the program's store (contract B 2.2: called from
/// `install_screens` beside the Binding Flow Editor's host). In test mode nothing opens.
pub(crate) fn install(
    library: &ProgramLibrary,
    config: &Arc<Config>,
    notices: &Arc<dyn NoticeHub>,
    test_mode: bool,
) {
    let desktop: Arc<dyn Desktop> = if test_mode {
        Arc::new(QuietDesktop)
    } else {
        Arc::new(RealDesktop)
    };
    action_library::install(Arc::new(ProgramActionLibraryEnv::new(
        Arc::clone(&library.action_library),
        config,
        notices,
        desktop,
    )));
}

#[cfg(test)]
mod tests;
