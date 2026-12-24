// SPDX-License-Identifier: GPL-3.0-only

//! The Action Library window's program side (16 S151-S175): what the window's rules
//! ([`crate::action_library_window`]) need of the rest of the program, as one installed
//! [`ActionLibraryEnv`] (`app/action_library_window_host.rs` installs it before any QML loads),
//! in the `backends/flow_editor.rs` pattern.

use std::path::Path;
use std::sync::{Arc, Mutex};

use gremlin_core::action_library::ActionLibrary;
use gremlin_core::notices::NoticeHub;

use crate::window_placement::Store;

/// The program's side of the Action Library window (installed by
/// `app/action_library_window_host.rs`).
pub trait ActionLibraryEnv: Send + Sync {
    /// Group A's store (`ProgramLibrary::action_library`).
    fn store(&self) -> Arc<ActionLibrary>;
    /// The settings as `window_placement` reads them (`global/internal`), for `tool-rows`
    /// (01 S262).
    fn settings(&self) -> Arc<dyn Store + Send + Sync>;
    /// Show in Folder (16 S171): File Explorer on the folder. A port: quiet in test mode, a
    /// fake in tests.
    fn show_folder(&self, folder: &Path);
    /// RunStarted and RunStopped, and the store's change notice: the window's list and buttons
    /// follow them. `Topic::ActionLibraryChanged` is not one of the signal hub's topics
    /// (`Topic::ALL`), so the Qt element subscribes to it here and passes it on as its own Qt
    /// signal, as the `SettingsHaveEditsChanged` and `ModeShown` followers do.
    fn hub(&self) -> Arc<dyn NoticeHub>;
    /// Whether the profile is running (16 S164, S175, S199). The one reading is the Binding
    /// Flow Editor's installed env (`backends::flow_editor::env().run_state().running`); a test
    /// fake answers its own.
    fn running(&self) -> bool {
        super::flow_editor::env().is_some_and(|env| env.run_state().running)
    }
}

static ENV: Mutex<Option<Arc<dyn ActionLibraryEnv>>> = Mutex::new(None);

/// Installs the program's side (the app, at start-up; replaces an earlier one).
pub fn install(env: Arc<dyn ActionLibraryEnv>) {
    *ENV.lock().unwrap_or_else(|e| e.into_inner()) = Some(env);
}

/// Takes the program's side away (program end, tests).
pub fn uninstall() {
    *ENV.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// The installed env. The lock is let go before the caller uses it.
pub fn env() -> Option<Arc<dyn ActionLibraryEnv>> {
    ENV.lock().unwrap_or_else(|e| e.into_inner()).clone()
}
