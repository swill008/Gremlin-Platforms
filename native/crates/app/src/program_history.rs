// SPDX-License-Identifier: GPL-3.0-only

//! J3: the program's one History (`history.get_history()`): the store over its folder, its app
//! host ([`AppHistoryHost`]) and the module files' History view, built once by the runtime
//! (before the module store, which records through it) and bound to the owners a restore puts
//! things back into once they exist ([`bind`]).

use std::path::PathBuf;
use std::sync::{Arc, Weak};

use gremlin_core::activity_log::ActivityLog;
use gremlin_core::clock::Clock;
use gremlin_core::history::{FolderFiles, History, HistoryHost};
use gremlin_core::keys::KeyTables;
use gremlin_core::notices::NoticeHub;
use gremlin_core::owners::ConfigOwner;
use gremlin_core::store_host::StoreHost;
use gremlin_ui::backends::options_window::layout;

use crate::history_host::{AppHistoryHost, SettingsWords, SystemWorld, Targets};
use crate::library_host::LibraryHost;
use crate::profile_host::ProfileHost;

/// The names and choices Options shows (`gremlin/settings_layout.py`), from the Options
/// window's own table.
pub(crate) struct ProgramWords;

impl SettingsWords for ProgramWords {
    fn entry_title(&self, name: &str, key: &str) -> String {
        layout::entry_title(name, key)
    }

    fn shown_choice(&self, section: &str, group: &str, name: &str, stored: &str) -> String {
        layout::shown_choice(
            &(section.to_owned(), group.to_owned(), name.to_owned()),
            stored,
        )
    }
}

/// `device_pack._key_label(ident)`: `key_names.key_name(key_code(int(ident)))`, "Key <ident>"
/// when the id is no number, "Key <scan code>" when the key is unknown.
pub(crate) fn key_label(ident: &str) -> String {
    let Ok(id) = ident.trim().parse::<i64>() else {
        return format!("Key {ident}");
    };
    // `key_code`: the scan code in the low 16 bits, "extended" in bit 16.
    let scan = u32::try_from(id & 0xFFFF).unwrap_or(0);
    let extended = id & 0x1_0000 != 0;
    KeyTables::new()
        .key_from_code(
            crate::program_key_layout::key_layout().as_ref(),
            scan,
            extended,
        )
        .map_or_else(|_| format!("Key {scan}"), |key| key.name().to_owned())
}

/// The program's History and the host it asks.
pub(crate) struct ProgramHistory {
    pub(crate) history: Arc<History>,
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the Qt program binds it (feature qt)")
    )]
    pub(crate) host: Arc<AppHistoryHost>,
}

/// What the History is built over.
pub(crate) struct HistoryParts {
    /// History's folder (`util.history_dir()`).
    pub(crate) history_dir: PathBuf,
    /// The profiles folder (`util.profiles_dir()`).
    pub(crate) profiles_dir: PathBuf,
    /// Whether a profile runs (Clear History waits for Run to stop).
    pub(crate) running: Arc<dyn Fn() -> bool + Send + Sync>,
    pub(crate) notices: Arc<dyn NoticeHub>,
    pub(crate) activity: Arc<ActivityLog>,
    pub(crate) clock: Arc<dyn Clock>,
}

/// Builds the History over its folder; its restores answer "still starting" until [`bind`].
pub(crate) fn build(parts: HistoryParts) -> ProgramHistory {
    let world = SystemWorld::new(parts.profiles_dir, parts.running, Arc::new(key_label));
    let host = AppHistoryHost::new(
        Arc::new(world),
        Arc::new(ProgramWords),
        parts.notices,
        parts.activity,
        Arc::clone(&parts.clock),
    );
    let history = History::shared(
        Box::new(FolderFiles::new(parts.history_dir)),
        Arc::clone(&host) as Arc<dyn HistoryHost>,
        parts.clock,
    );
    ProgramHistory { history, host }
}

/// Gives the host the owners a restore goes to (once they are built).
#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "the Qt program binds it (feature qt)")
)]
pub(crate) fn bind(
    history: &ProgramHistory,
    config: Arc<dyn ConfigOwner>,
    profile: Arc<ProfileHost>,
    library: Arc<LibraryHost>,
    store: Arc<StoreHost>,
) {
    history.host.bind(Targets {
        config,
        profile,
        library,
        store,
        history: Arc::downgrade(&history.history) as Weak<History>,
    });
}

#[cfg(test)]
mod tests;
