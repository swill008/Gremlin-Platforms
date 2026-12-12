// SPDX-License-Identifier: GPL-3.0-only

//! J3 (feature `qt`): the screens that need the program's History and Library owners, and the
//! two small ones that need only the engine: History, Device Library, Export / Import Device,
//! What's New and the pages' edit lock. Each `install_*` is one block of
//! `shell/program.rs`'s `install_screens`.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Weak};

use gremlin_core::clock::Clock;
use gremlin_core::config::Config;
use gremlin_core::data_folder::DataFolders;
use gremlin_core::library_profiles::ProfileHistory;
use gremlin_core::notices::NoticeHub;
use gremlin_core::owners::ConfigOwner;
use gremlin_ui::backends::edit_lock::{self, EditLockBackend};
use gremlin_ui::backends::whats_new::{RustWhatsNewBackend, SystemLogLines};
use gremlin_ui::backends::{device_library, device_pack, history};

use crate::library_wiring::{self, LibraryParts, ProgramLibrary};
use crate::profile_host::ProfileHost;
use crate::program_history;
use crate::runtime::Runtime;
use crate::test_mode::Engine;
use crate::xbox_wiring::{Desktop, QuietDesktop, RealDesktop};

/// What the History, Library and Export / Import Device installs are given.
pub(crate) struct HistoryLibraryParts<'a> {
    pub(crate) runtime: &'a Runtime,
    pub(crate) config: &'a Arc<Config>,
    pub(crate) notices: &'a Arc<dyn NoticeHub>,
    pub(crate) folders: &'a DataFolders,
    pub(crate) clock: &'a Arc<dyn Clock>,
    /// The program's one open profile.
    pub(crate) profile: Arc<ProfileHost>,
    /// How the open profile's saves are recorded (the same one the profile has).
    pub(crate) record: Arc<dyn ProfileHistory>,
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
        record: parts.record,
        desktop,
        clock: Arc::clone(parts.clock),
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
    library_wiring::publish(&library);
    Some(library)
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

/// The main window's `Backend` was made at `address`.
// TEMP (TMP-313): removed at J3 (MAIN-HOSTS' backend install calls it)
#[allow(
    dead_code,
    reason = "the main window's backend install calls it (TMP-313)"
)]
pub(crate) fn set_backend_owner(address: usize) {
    BACKEND_OWNER.store(address, Ordering::SeqCst);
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
